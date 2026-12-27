import { useEffect, useState } from 'react'
import { Loader2, Save } from 'lucide-react'
import { toast } from 'sonner'

import { editEntry, errorMessage } from '@/lib/api'
import { formatDate, toMadridInput } from '@/lib/format'
import { cn } from '@/lib/utils'
import { useAttention } from '@/stores/attention'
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

interface EditEntryDialogProps {
  entry: ClockEntry | null
  employeeName: string
  onClose: () => void
  onSaved: () => void
}

export function EditEntryDialog({
  entry,
  employeeName,
  onClose,
  onSaved,
}: EditEntryDialogProps) {
  const [clockIn, setClockIn] = useState('')
  const [clockOut, setClockOut] = useState('')
  const [breakMinutes, setBreakMinutes] = useState('0')
  const [reason, setReason] = useState('')
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (!entry) return
    setClockIn(toMadridInput(entry.clock_in))
    setClockOut(toMadridInput(entry.clock_out))
    setBreakMinutes(String(entry.total_break_minutes ?? 0))
    setReason('')
    setError(null)
  }, [entry])

  if (!entry) return null

  async function handleSave() {
    if (!entry) return
    const breaks = Number(breakMinutes)
    if (!clockIn) {
      setError('La hora de entrada es obligatoria.')
      return
    }
    if (!Number.isInteger(breaks) || breaks < 0) {
      setError('La pausa debe ser un número entero de minutos, 0 o más.')
      return
    }

    setSaving(true)
    setError(null)
    try {
      await editEntry(entry.id, {
        clock_in: clockIn,
        clock_out: clockOut || null,
        break_minutes: breaks,
        reason,
      })
      void useAttention.getState().refresh()
    } catch (e) {
      setError(errorMessage(e))
      return
    } finally {
      setSaving(false)
    }
    toast.success('Fichaje actualizado', {
      description: 'La modificación ha quedado registrada en la auditoría.',
    })
    onSaved()
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Editar fichaje</DialogTitle>
          <DialogDescription>
            {employeeName} · {formatDate(entry.work_date)}
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="clock-in">Entrada</Label>
            <Input
              id="clock-in"
              type="datetime-local"
              className="h-12 text-base"
              value={clockIn}
              onChange={(e) => setClockIn(e.target.value)}
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="clock-out">
              Salida <span className="text-muted-foreground">(vacío = jornada abierta)</span>
            </Label>
            <Input
              id="clock-out"
              type="datetime-local"
              className="h-12 text-base"
              value={clockOut}
              onChange={(e) => setClockOut(e.target.value)}
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="breaks">Minutos de pausa</Label>
            <Input
              id="breaks"
              type="number"
              min={0}
              inputMode="numeric"
              className="h-12 text-base"
              value={breakMinutes}
              onChange={(e) => setBreakMinutes(e.target.value)}
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="edit-reason">Motivo de la edición</Label>
            <Textarea
              id="edit-reason"
              rows={3}
              className="text-base"
              placeholder="Ej.: el empleado olvidó fichar la salida"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
            />
            <p className="text-xs text-muted-foreground">
              Obligatorio. Se guarda con el fichaje y aparece en el registro de
              jornada.
            </p>
          </div>
          {error && (
            <p className={cn('rounded-lg bg-red-50 px-3 py-2 text-sm text-red-600')}>
              {error}
            </p>
          )}
        </div>

        <DialogFooter className="gap-2">
          <Button
            variant="outline"
            className="h-12"
            onClick={onClose}
            disabled={saving}
          >
            Cancelar
          </Button>
          <Button className="h-12 gap-2" onClick={() => void handleSave()} disabled={saving}>
            {saving ? <Loader2 className="size-4 animate-spin" /> : <Save className="size-4" />}
            Guardar cambios
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
