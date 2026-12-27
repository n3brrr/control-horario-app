import { useCallback, useEffect, useState } from 'react'
import { Check, Loader2, RefreshCw, Wrench, X } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, pendingCorrections, reviewCorrection } from '@/lib/api'
import { formatDate, formatMinutes, formatTime } from '@/lib/format'
import { Badge } from '@/components/ui/badge'
import { useAttention } from '@/stores/attention'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Textarea } from '@/components/ui/textarea'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { Decision } from '@/lib/bindings/Decision'
import type { PendingCorrection } from '@/lib/bindings/PendingCorrection'

export function CorrectionsReview() {
  const [rows, setRows] = useState<PendingCorrection[]>([])
  const [loading, setLoading] = useState(true)
  const [selected, setSelected] = useState<PendingCorrection | null>(null)
  const [decision, setDecision] = useState<Decision>(
    'aprobado',
  )
  const [note, setNote] = useState('')
  const [saving, setSaving] = useState(false)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      setRows(await pendingCorrections())
    } catch (e) {
      toast.error('No se pudieron cargar las correcciones', {
        description: errorMessage(e),
      })
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void load()
  }, [load])

  function openReview(
    row: PendingCorrection,
    next: Decision,
  ) {
    setSelected(row)
    setDecision(next)
    setNote('')
  }

  async function confirm() {
    if (!selected) return
    setSaving(true)
    try {
      await reviewCorrection(selected.correction.id, decision, note)
      toast.success(
        decision === 'aprobado' ? 'Corrección aprobada' : 'Corrección rechazada',
      )
      setSelected(null)
      void useAttention.getState().refresh()
      await load()
    } catch (e) {
      toast.error('No se pudo revisar la solicitud', {
        description: errorMessage(e),
      })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between space-y-0 pb-4">
        <CardTitle className="flex items-center gap-2 text-lg">
          <Wrench className="size-5 text-primary" />
          Correcciones pendientes
          {rows.length > 0 && (
            <Badge variant="secondary" className="ml-1">
              {rows.length}
            </Badge>
          )}
        </CardTitle>
        <Button
          variant="outline"
          className="h-10 gap-2"
          onClick={() => void load()}
          disabled={loading}
        >
          {loading ? (
            <Loader2 className="size-4 animate-spin" />
          ) : (
            <RefreshCw className="size-4" />
          )}
          Refrescar
        </Button>
      </CardHeader>
      <CardContent>
        {loading ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            Cargando…
          </p>
        ) : rows.length === 0 ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            No hay solicitudes pendientes.
          </p>
        ) : (
          <div className="overflow-x-auto rounded-xl border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Empleado</TableHead>
                  <TableHead>Fecha</TableHead>
                  <TableHead>Actual</TableHead>
                  <TableHead>Solicitado</TableHead>
                  <TableHead>Motivo</TableHead>
                  <TableHead className="text-right">Acciones</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rows.map((row) => {
                  const { correction, current } = row
                  return (
                    <TableRow key={correction.id}>
                      <TableCell>
                        <p className="font-medium">{row.full_name}</p>
                        <p className="text-xs text-muted-foreground">
                          Número {String(row.user_code).padStart(2, '0')}
                        </p>
                      </TableCell>
                      <TableCell>{formatDate(correction.work_date)}</TableCell>
                      <TableCell className="text-xs text-muted-foreground">
                        {current
                          ? `${formatTime(current.clock_in)} – ${formatTime(
                              current.clock_out,
                            )} · ${formatMinutes(current.total_break_minutes)}`
                          : 'Sin fichaje'}
                      </TableCell>
                      <TableCell className="text-xs">
                        {formatTime(correction.clock_in)} –{' '}
                        {formatTime(correction.clock_out)} ·{' '}
                        {formatMinutes(correction.break_minutes)}
                      </TableCell>
                      <TableCell className="max-w-56 whitespace-normal text-xs">
                        {correction.reason}
                      </TableCell>
                      <TableCell>
                        <div className="flex justify-end gap-1">
                          <Button
                            variant="outline"
                            size="sm"
                            className="h-9 gap-1.5 text-emerald-700"
                            onClick={() => openReview(row, 'aprobado')}
                          >
                            <Check className="size-4" />
                            Aprobar
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-9 gap-1.5 text-destructive"
                            onClick={() => openReview(row, 'rechazado')}
                          >
                            <X className="size-4" />
                            Rechazar
                          </Button>
                        </div>
                      </TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          </div>
        )}
      </CardContent>

      <Dialog open={selected !== null} onOpenChange={(open) => !open && setSelected(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {decision === 'aprobado' ? 'Aprobar corrección' : 'Rechazar corrección'}
            </DialogTitle>
            <DialogDescription>
              {selected
                ? `${selected.full_name} · ${formatDate(selected.correction.work_date)}`
                : ''}
            </DialogDescription>
          </DialogHeader>

          <div className="space-y-1.5">
            <p className="text-sm font-medium">Nota de revisión (opcional)</p>
            <Textarea
              rows={3}
              value={note}
              placeholder="Se guardará junto a la solicitud y en el motivo del fichaje"
              onChange={(e) => setNote(e.target.value)}
            />
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setSelected(null)} disabled={saving}>
              Cancelar
            </Button>
            <Button onClick={() => void confirm()} disabled={saving} className="gap-2">
              {saving ? (
                <Loader2 className="size-4 animate-spin" />
              ) : decision === 'aprobado' ? (
                <Check className="size-4" />
              ) : (
                <X className="size-4" />
              )}
              {decision === 'aprobado' ? 'Aprobar' : 'Rechazar'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Card>
  )
}
