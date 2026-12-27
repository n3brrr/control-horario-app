import { useEffect, useState } from 'react'
import { Loader2, Moon, Send } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, requestCorrection } from '@/lib/api'
import { addDaysISO, toMadridInput, todayISO } from '@/lib/format'
import { Button } from '@/components/ui/button'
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
import type { ClockEntry } from '@/lib/bindings/ClockEntry'

interface CorrectionRequestDialogProps {
  open: boolean
  entry: ClockEntry | null
  onClose: () => void
  onSaved: () => void
}

export function CorrectionRequestDialog({
  open,
  entry,
  onClose,
  onSaved,
}: CorrectionRequestDialogProps) {
  const [workDate, setWorkDate] = useState(todayISO())
  const [clockIn, setClockIn] = useState('')
  const [clockOut, setClockOut] = useState('')
  const [breakMinutes, setBreakMinutes] = useState('0')
  const [reason, setReason] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!open) return
    setWorkDate(entry?.work_date ?? todayISO())
    setClockIn(toMadridInput(entry?.clock_in).slice(11))
    setClockOut(toMadridInput(entry?.clock_out).slice(11))
    setBreakMinutes(String(entry?.total_break_minutes ?? 0))
    setReason('')
  }, [open, entry])

  const overnight = clockIn !== '' && clockOut !== '' && clockOut <= clockIn

  async function submit() {
    const breakValue = Number(breakMinutes)

    if (!workDate || !clockIn || !clockOut) {
      toast.error('Indica la fecha, la entrada y la salida')
      return
    }
    if (!reason.trim()) {
      toast.error('Indica el motivo de la corrección')
      return
    }
    if (!Number.isInteger(breakValue) || breakValue < 0) {
      toast.error('La pausa debe ser un número entero de minutos, 0 o más')
      return
    }

    setSaving(true)
    try {
      await requestCorrection({
        work_date: workDate,
        clock_in: `${workDate}T${clockIn}`,
        clock_out: `${overnight ? addDaysISO(workDate, 1) : workDate}T${clockOut}`,
        break_minutes: breakValue,
        reason,
      })
      toast.success('Solicitud enviada', {
        description: 'Tu administrador la revisará y aplicará el cambio.',
      })
      onSaved()
      onClose()
    } catch (e) {
      toast.error('No se pudo enviar la solicitud', {
        description: errorMessage(e),
      })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Solicitar corrección</DialogTitle>
          <DialogDescription>
            Indica cómo debería quedar el fichaje. El administrador revisará la
            solicitud antes de aplicarla.
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="space-y-1.5">
            <Label htmlFor="correction-date">Fecha</Label>
            <Input
              id="correction-date"
              type="date"
              value={workDate}
              max={todayISO()}
              disabled={entry !== null}
              onChange={(e) => setWorkDate(e.target.value)}
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="correction-in">Entrada</Label>
              <Input
                id="correction-in"
                type="time"
                value={clockIn}
                onChange={(e) => setClockIn(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="correction-out">Salida</Label>
              <Input
                id="correction-out"
                type="time"
                value={clockOut}
                onChange={(e) => setClockOut(e.target.value)}
              />
            </div>
          </div>

          {overnight && (
            <p className="flex items-center gap-2 rounded-lg bg-sky-50 px-3 py-2 text-xs text-sky-800">
              <Moon className="size-4 shrink-0" />
              La salida es del día siguiente.
            </p>
          )}

          <div className="space-y-1.5">
            <Label htmlFor="correction-break">Minutos de pausa</Label>
            <Input
              id="correction-break"
              type="number"
              min={0}
              step={1}
              value={breakMinutes}
              onChange={(e) => setBreakMinutes(e.target.value)}
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="correction-reason">Motivo</Label>
            <Textarea
              id="correction-reason"
              rows={3}
              value={reason}
              placeholder="Ej.: olvidé fichar la salida al terminar el turno"
              onChange={(e) => setReason(e.target.value)}
            />
          </div>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void submit()} disabled={saving} className="gap-2">
            {saving ? (
              <Loader2 className="size-4 animate-spin" />
            ) : (
              <Send className="size-4" />
            )}
            Enviar solicitud
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
