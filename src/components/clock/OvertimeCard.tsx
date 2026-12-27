import { useCallback, useEffect, useState } from 'react'
import { Clock, Loader2, Plus } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, myOvertime, requestOvertime } from '@/lib/api'
import { formatDate, formatMinutes, todayISO } from '@/lib/format'
import { Badge } from '@/components/ui/badge'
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
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import type { OvertimeSummary } from '@/lib/bindings/OvertimeSummary'

const statusLabel = {
  pendiente: 'Pendiente',
  aprobado: 'Aprobada',
  rechazado: 'Rechazada',
} as const

export function OvertimeCard() {
  const [{ balance_minutes, records }, setSummary] = useState<OvertimeSummary>({
    balance_minutes: 0,
    records: [],
  })
  const [open, setOpen] = useState(false)
  const [workDate, setWorkDate] = useState(todayISO())
  const [minutes, setMinutes] = useState('60')
  const [note, setNote] = useState('')
  const [saving, setSaving] = useState(false)

  const load = useCallback(async () => {
    try {
      setSummary(await myOvertime())
    } catch (e) {
      toast.error('No se pudieron cargar las horas extra', {
        description: errorMessage(e),
      })
    }
  }, [])

  useEffect(() => {
    void load()
  }, [load])

  async function submit() {
    const value = Number(minutes)
    if (!Number.isInteger(value) || value <= 0) {
      toast.error('La duración debe ser un número entero de minutos, mayor que cero')
      return
    }

    setSaving(true)
    try {
      await requestOvertime({ work_date: workDate, minutes: value, note })
      toast.success('Solicitud de horas extra enviada')
      setOpen(false)
      setNote('')
      await load()
    } catch (e) {
      toast.error('No se pudo solicitar la hora extra', {
        description: errorMessage(e),
      })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between space-y-0 pb-3">
        <CardTitle className="flex items-center gap-2 text-base">
          <Clock className="size-5 text-primary" />
          Horas extra
        </CardTitle>
        <Button
          variant="outline"
          size="sm"
          className="gap-1.5"
          onClick={() => setOpen(true)}
        >
          <Plus className="size-4" />
          Solicitar
        </Button>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="rounded-xl bg-muted/60 p-4 text-center">
          <p className="text-xs text-muted-foreground">Saldo disponible</p>
          <p className="mt-1 text-2xl font-bold tabular-nums">
            {formatMinutes(balance_minutes)}
          </p>
        </div>

        {records.length === 0 ? (
          <p className="text-center text-sm text-muted-foreground">
            Todavía no hay registros.
          </p>
        ) : (
          <ul className="divide-y text-sm">
            {records.slice(0, 5).map((record) => (
              <li key={record.id} className="flex items-center justify-between gap-2 py-2">
                <div className="min-w-0">
                  <p className="font-medium">
                    {record.kind === 'extra' ? 'Hora extra' : 'Compensación'} ·{' '}
                    {formatMinutes(record.minutes)}
                  </p>
                  <p className="truncate text-xs text-muted-foreground">
                    {formatDate(record.work_date)}
                    {record.note ? ` · ${record.note}` : ''}
                  </p>
                </div>
                <Badge variant="secondary">{statusLabel[record.status]}</Badge>
              </li>
            ))}
          </ul>
        )}
      </CardContent>

      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Solicitar horas extra</DialogTitle>
            <DialogDescription>
              El administrador revisará y aprobará la solicitud.
            </DialogDescription>
          </DialogHeader>

          <div className="grid gap-4">
            <div className="space-y-1.5">
              <Label htmlFor="overtime-date">Fecha</Label>
              <Input
                id="overtime-date"
                type="date"
                value={workDate}
                onChange={(e) => setWorkDate(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="overtime-minutes">Minutos</Label>
              <Input
                id="overtime-minutes"
                type="number"
                min={1}
                step={5}
                value={minutes}
                onChange={(e) => setMinutes(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="overtime-note">Motivo (opcional)</Label>
              <Textarea
                id="overtime-note"
                rows={3}
                value={note}
                onChange={(e) => setNote(e.target.value)}
              />
            </div>
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button onClick={() => void submit()} disabled={saving} className="gap-2">
              {saving && <Loader2 className="size-4 animate-spin" />}
              Enviar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Card>
  )
}
