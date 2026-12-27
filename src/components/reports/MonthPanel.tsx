import { useCallback, useEffect, useState } from 'react'
import { useSearchParams } from 'react-router-dom'
import { CalendarCheck2, ChevronLeft, ChevronRight, FileText, Loader2 } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, loadMonth, monthsOverview, myMonth, savePdf } from '@/lib/api'
import { formatDate, formatMinutes, formatTime, minutesToHm } from '@/lib/format'
import { addMonths, currentMonth, isMonth, monthLabel } from '@/lib/months'
import { useExport } from '@/hooks/use-export'
import { useAttention } from '@/stores/attention'
import { isAdmin, useAuthStore } from '@/stores/auth-store'
import { ExportButton } from '@/components/reports/ExportButton'
import { Figures } from '@/components/reports/Figures'
import { MonthReviewCard } from '@/components/reports/MonthReviewCard'
import { MonthTeam } from '@/components/reports/MonthTeam'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { MonthOverview } from '@/lib/bindings/MonthOverview'
import type { MonthSummary } from '@/lib/bindings/MonthSummary'

/** Resumen de un mes y su revisión. El mes y la persona van en la dirección: `?mes=2026-11`. */
export function MonthPanel() {
  const profile = useAuthStore((s) => s.profile)
  const admin = isAdmin(profile?.role)
  const ownId = profile?.id ?? ''
  const [params, setParams] = useSearchParams()
  const asked = params.get('mes')
  // Lo normal es revisar el último mes terminado.
  const month = isMonth(asked) ? asked : addMonths(currentMonth(), -1)
  const userId = (admin && params.get('persona')) || ownId
  const own = userId === ownId

  const [loaded, setLoaded] = useState<{ key: string; summary: MonthSummary } | null>(null)
  const [team, setTeam] = useState<{ month: string; people: MonthOverview[] } | null>(null)
  const [error, setError] = useState<{ key: string; message: string } | null>(null)
  const [reload, setReload] = useState(0)
  const { exporting, run } = useExport<'pdf'>()

  const key = `${userId}/${month}`
  useEffect(() => {
    let current = true
    const request = own ? myMonth(month) : loadMonth(userId, month)
    request.then(
      (summary) => current && setLoaded({ key, summary }),
      (reason: unknown) => current && setError({ key, message: errorMessage(reason) }),
    )
    return () => {
      current = false
    }
  }, [own, userId, month, key, reload])

  const loadTeam = useCallback(async () => {
    if (!admin) return
    try {
      setTeam({ month, people: await monthsOverview(month) })
    } catch (reason) {
      toast.error('No se pudo leer la plantilla', { description: errorMessage(reason) })
    }
  }, [admin, month])
  useEffect(() => {
    // La respuesta llega después: no se cambia el estado durante el efecto.
    void loadTeam()
  }, [loadTeam])

  function show(next: { month?: string; person?: string }) {
    const person = next.person ?? userId
    setParams(
      { mes: next.month ?? month, ...(person === ownId ? {} : { persona: person }) },
      { replace: true },
    )
  }

  const summary = loaded?.key === key ? loaded.summary : null
  const savePdfMonth = (data: MonthSummary) =>
    run('pdf', async () => {
      const { monthPdf } = await import('@/lib/month-pdf')
      return savePdf(await monthPdf(data), `resumen-${data.month}-${data.employee}.pdf`)
    })

  return (
    <div className="space-y-6">
      <Card>
        <CardContent className="flex flex-wrap items-center gap-3 p-6">
          <Button
            variant="outline"
            className="size-11"
            aria-label="Mes anterior"
            onClick={() => show({ month: addMonths(month, -1) })}
          >
            <ChevronLeft className="size-5" />
          </Button>
          <p className="min-w-48 text-center text-lg font-semibold" aria-live="polite">
            {monthLabel(month)}
          </p>
          <Button
            variant="outline"
            className="size-11"
            aria-label="Mes siguiente"
            disabled={month >= currentMonth()}
            onClick={() => show({ month: addMonths(month, 1) })}
          >
            <ChevronRight className="size-5" />
          </Button>
          <div className="flex-1" />
          <ExportButton
            label="PDF del mes"
            icon={FileText}
            primary
            busy={exporting === 'pdf'}
            disabled={summary === null || exporting !== null}
            onClick={() => summary && void savePdfMonth(summary)}
          />
        </CardContent>
      </Card>

      {admin && team?.month === month && (
        <MonthTeam
          people={team.people}
          selected={userId}
          onSelect={(person) => show({ person })}
        />
      )}

      {!summary ? (
        error?.key === key ? (
          <p role="alert" className="py-12 text-center text-sm font-medium text-destructive">
            {error.message}
          </p>
        ) : (
          <Loader2 className="mx-auto my-16 size-8 animate-spin text-primary" />
        )
      ) : (
        <>
          <Card>
            <CardHeader className="pb-4">
              <CardTitle className="flex items-center gap-2 text-lg">
                <CalendarCheck2 className="size-5 text-primary" />
                {summary.employee} · {monthLabel(month)}
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <Figures
                items={[
                  ['Horas trabajadas', `${minutesToHm(summary.totals.total_minutes)} h`],
                  ['Pausas', `${minutesToHm(summary.totals.break_minutes)} h`],
                  ['Horas extra', `${minutesToHm(summary.extra_minutes)} h`],
                  ['Compensadas', `${minutesToHm(summary.compensated_minutes)} h`],
                ]}
              />
              {summary.days.length > 0 && <Days summary={summary} />}
            </CardContent>
          </Card>
          <MonthReviewCard
            key={key}
            summary={summary}
            own={own}
            admin={admin}
            onChange={(next) => {
              setLoaded({ key, summary: next })
              void loadTeam()
              if (admin) void useAttention.getState().refresh()
            }}
            onStale={() => setReload((count) => count + 1)}
          />
        </>
      )}
    </div>
  )
}

function Days({ summary }: { summary: MonthSummary }) {
  return (
    <div className="max-h-120 overflow-y-auto rounded-xl border">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Fecha</TableHead>
            <TableHead>Entrada</TableHead>
            <TableHead>Salida</TableHead>
            <TableHead>Pausas</TableHead>
            <TableHead>Total</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {summary.days.map((day) => (
            <TableRow key={day.work_date} className="tabular-nums">
              <TableCell className="font-medium">
                {formatDate(day.work_date)}
                {day.edit_reason && (
                  <Badge
                    variant="secondary"
                    className="ml-2 px-1.5 py-0 text-[10px] font-normal"
                    title={day.edit_reason}
                  >
                    Corregido
                  </Badge>
                )}
              </TableCell>
              <TableCell>{formatTime(day.clock_in)}</TableCell>
              <TableCell>{day.clock_out ? formatTime(day.clock_out) : 'Sin cerrar'}</TableCell>
              <TableCell>{formatMinutes(day.break_minutes)}</TableCell>
              <TableCell className="font-semibold">{formatMinutes(day.total_minutes)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}
