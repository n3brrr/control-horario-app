import { useState } from 'react'
import { Check, ClipboardCheck, Loader2, X } from 'lucide-react'
import { toast } from 'sonner'

import { answerMonth, ApiError, errorMessage, reviewMyMonth } from '@/lib/api'
import { formatDateTime } from '@/lib/format'
import { REVIEW_LABELS } from '@/lib/months'
import { MonthStateBadge } from '@/components/reports/MonthStateBadge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import type { MonthSummary } from '@/lib/bindings/MonthSummary'

interface MonthReviewCardProps {
  summary: MonthSummary
  /** Es el mes de quien ha iniciado la sesión. */
  own: boolean
  admin: boolean
  onChange: (summary: MonthSummary) => void
  /** Rust ha visto un mes distinto del que hay en pantalla. */
  onStale: () => void
}

export function MonthReviewCard({ summary, own, admin, onChange, onStale }: MonthReviewCardProps) {
  const [comment, setComment] = useState('')
  const [writing, setWriting] = useState(false)
  const [busy, setBusy] = useState(false)
  const { state } = summary
  const canReview = own && ['pending', 'changed', 'answered'].includes(state)
  const canAnswer = admin && summary.open_dispute

  async function send(task: () => Promise<MonthSummary>, done: string) {
    setBusy(true)
    try {
      onChange(await task())
      setWriting(false)
      setComment('')
      toast.success(done)
    } catch (error) {
      toast.error('No se pudo guardar', { description: errorMessage(error) })
      if (error instanceof ApiError && error.code === 'conflict') onStale()
    } finally {
      setBusy(false)
    }
  }

  const review = (agree: boolean) =>
    send(
      () =>
        reviewMyMonth({
          month: summary.month,
          fingerprint: summary.fingerprint,
          agree,
          comment: agree ? '' : comment,
        }),
      agree ? 'Has marcado el mes como conforme' : 'Tu disconformidad ha quedado registrada',
    )

  return (
    <Card>
      <CardHeader className="pb-4">
        <CardTitle className="flex flex-wrap items-center gap-2 text-lg">
          <ClipboardCheck className="size-5 text-primary" />
          Revisión del mes
          <MonthStateBadge state={state} />
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 text-sm">
        <p className="text-muted-foreground">{explain(summary, own)}</p>

        {summary.reviews.length > 0 && (
          <ul className="space-y-2">
            {summary.reviews.map((review) => (
              <li key={review.created_at} className="rounded-xl bg-muted/60 px-4 py-3">
                <p className="font-medium">
                  {REVIEW_LABELS[review.kind]} · {review.author}
                  <span className="font-normal text-muted-foreground">
                    {' '}
                    · {formatDateTime(review.created_at)}
                    {!review.current && ' · sobre un resumen anterior'}
                  </span>
                </p>
                {review.comment && <p className="mt-1 break-words">{review.comment}</p>}
              </li>
            ))}
          </ul>
        )}

        {(canAnswer || (canReview && writing)) && (
          <div className="grid gap-2">
            <Label htmlFor="month-comment">
              {canAnswer ? 'Tu respuesta' : '¿Con qué no estás conforme?'}
            </Label>
            <Textarea
              id="month-comment"
              autoFocus={!canAnswer}
              value={comment}
              maxLength={500}
              onChange={(event) => setComment(event.target.value)}
            />
            {!canAnswer && (
              <p className="text-xs text-muted-foreground">
                Si falta un fichaje o está mal, pide además una corrección en «Mi jornada».
              </p>
            )}
          </div>
        )}

        <div className="flex flex-wrap gap-3">
          {canAnswer && (
            <Button
              className="h-11"
              disabled={busy || comment.trim() === ''}
              onClick={() =>
                void send(
                  () => answerMonth(summary.user_id, summary.month, comment),
                  'Respuesta guardada',
                )
              }
            >
              {busy && <Loader2 className="size-4 animate-spin" />}
              Responder y cerrar
            </Button>
          )}
          {canReview && !writing && (
            <>
              <Button className="h-11 gap-2" disabled={busy} onClick={() => void review(true)}>
                {busy ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" />}
                Conforme
              </Button>
              <Button
                variant="outline"
                className="h-11 gap-2"
                disabled={busy}
                onClick={() => setWriting(true)}
              >
                <X className="size-4" />
                No conforme
              </Button>
            </>
          )}
          {canReview && writing && (
            <>
              <Button
                className="h-11"
                disabled={busy || comment.trim() === ''}
                onClick={() => void review(false)}
              >
                {busy && <Loader2 className="size-4 animate-spin" />}
                Enviar
              </Button>
              <Button
                variant="ghost"
                className="h-11"
                disabled={busy}
                onClick={() => setWriting(false)}
              >
                Cancelar
              </Button>
            </>
          )}
        </div>
      </CardContent>
    </Card>
  )
}

function explain({ state, blocked_by, open_dispute }: MonthSummary, own: boolean): string {
  if (!own && open_dispute && state !== 'disputed') {
    return 'No estaba conforme y el resumen ha cambiado desde entonces. Puedes responder o esperar a que lo revise de nuevo.'
  }
  switch (state) {
    case 'empty':
      return 'No hay jornadas en este mes, así que no hay nada que revisar.'
    case 'in_progress':
      return 'Se podrá revisar cuando termine el mes.'
    case 'blocked':
      return `${blocked_by}. Se podrá revisar cuando se resuelva.`
    case 'pending':
      return own
        ? 'Comprueba las horas de arriba y di si estás conforme.'
        : 'Esta persona todavía no ha revisado el mes.'
    case 'changed':
      return own
        ? 'El resumen ha cambiado desde que lo revisaste. Compruébalo de nuevo.'
        : 'El resumen ha cambiado desde que lo revisó. Tiene que revisarlo de nuevo.'
    case 'agreed':
      return own ? 'Has dicho que estás conforme.' : 'Está conforme con este resumen.'
    case 'disputed':
      return own
        ? 'Tu administrador verá tu comentario y te responderá aquí.'
        : 'No está conforme. Corrige la jornada que haga falta o responde para cerrarlo.'
    case 'answered':
      return own
        ? 'Tu administrador ha respondido. Si quieres, puedes volver a revisarlo.'
        : 'La disconformidad está respondida.'
  }
}
