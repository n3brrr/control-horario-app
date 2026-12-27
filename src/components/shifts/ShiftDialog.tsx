import { useEffect, useRef, useState } from 'react'
import { Loader2, Moon, Trash2 } from 'lucide-react'
import { toast } from 'sonner'

import { deleteShift, errorMessage, saveShift } from '@/lib/api'
import { isOvernight } from '@/lib/shifts'
import { todayISO } from '@/lib/format'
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import type { Profile } from '@/lib/bindings/Profile'
import type { Shift } from '@/lib/bindings/Shift'
import type { ShiftStatus } from '@/lib/bindings/ShiftStatus'

interface ShiftDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  employees: Profile[]
  /** Turno a editar; null para crear uno nuevo. */
  shift: Shift | null
  defaultDate?: string
  defaultUserId?: string
  onSaved: () => void | Promise<void>
}

export function ShiftDialog({
  open,
  onOpenChange,
  employees,
  shift,
  defaultDate,
  defaultUserId,
  onSaved,
}: ShiftDialogProps) {
  const [userId, setUserId] = useState('')
  const [date, setDate] = useState('')
  const [start, setStart] = useState('09:00')
  const [end, setEnd] = useState('17:00')
  const [breakMinutes, setBreakMinutes] = useState('30')
  const [location, setLocation] = useState('')
  const [notes, setNotes] = useState('')
  const [status, setStatus] = useState<ShiftStatus>('draft')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [confirmingDelete, setConfirmingDelete] = useState(false)

  const wasOpen = useRef(false)

  useEffect(() => {
    if (!open) {
      wasOpen.current = false
      return
    }
    if (wasOpen.current) return
    wasOpen.current = true

    setBusy(false)
    setError(null)
    setConfirmingDelete(false)

    if (shift) {
      setUserId(shift.user_id)
      setDate(shift.shift_date)
      setStart(shift.start_time)
      setEnd(shift.end_time)
      setBreakMinutes(String(shift.break_minutes))
      setLocation(shift.location ?? '')
      setNotes(shift.notes ?? '')
      setStatus(shift.status)
      return
    }

    setUserId(defaultUserId ?? employees[0]?.id ?? '')
    setDate(defaultDate ?? todayISO())
    setStart('09:00')
    setEnd('17:00')
    setBreakMinutes('30')
    setLocation('')
    setNotes('')
    setStatus('draft')
  }, [open, shift, defaultDate, defaultUserId, employees])

  const overnight = isOvernight(start, end)

  async function handleSave() {
    setError(null)

    if (!userId) {
      setError('Selecciona un empleado.')
      return
    }
    if (!date) {
      setError('Indica la fecha del turno.')
      return
    }
    if (!start || !end) {
      setError('Indica la hora de inicio y de fin.')
      return
    }

    const pause = Number(breakMinutes)
    if (!Number.isInteger(pause) || pause < 0) {
      setError('La pausa debe ser un número entero de minutos, 0 o más.')
      return
    }

    setBusy(true)
    try {
      await saveShift(shift?.id ?? null, {
        user_id: userId,
        shift_date: date,
        start_time: start,
        end_time: end,
        break_minutes: pause,
        location,
        notes,
        status,
      })
      toast.success(shift ? 'Turno actualizado' : 'Turno creado')

      await onSaved()
      onOpenChange(false)
    } catch (e) {
      setError(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleDelete() {
    if (!shift) return
    setBusy(true)
    setError(null)
    try {
      await deleteShift(shift.id)
      toast.success('Turno eliminado')
      await onSaved()
      onOpenChange(false)
    } catch (e) {
      setError(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[92dvh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{shift ? 'Editar turno' : 'Nuevo turno'}</DialogTitle>
          <DialogDescription>
            Planifica el turno y guárdalo como borrador o publicado.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-2">
            <Label htmlFor="shift-employee">Empleado</Label>
            <Select value={userId} onValueChange={setUserId}>
              <SelectTrigger id="shift-employee" className="w-full">
                <SelectValue placeholder="Selecciona un empleado" />
              </SelectTrigger>
              <SelectContent>
                {employees.map((employee) => (
                  <SelectItem key={employee.id} value={employee.id}>
                    {employee.active ? employee.full_name : `${employee.full_name} (de baja)`}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-2">
            <Label htmlFor="shift-date">Fecha</Label>
            <Input
              id="shift-date"
              type="date"
              value={date}
              onChange={(event) => setDate(event.target.value)}
            />
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="shift-start">Inicio</Label>
              <Input
                id="shift-start"
                type="time"
                value={start}
                onChange={(event) => setStart(event.target.value)}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="shift-end">Fin</Label>
              <Input
                id="shift-end"
                type="time"
                value={end}
                onChange={(event) => setEnd(event.target.value)}
              />
            </div>
          </div>

          {overnight && (
            <p className="flex items-center gap-2 rounded-lg bg-sky-50 px-3 py-2 text-xs text-sky-800">
              <Moon className="size-4 shrink-0" />
              Turno nocturno: termina al día siguiente.
            </p>
          )}

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="shift-break">Pausa (minutos)</Label>
              <Input
                id="shift-break"
                type="number"
                min={0}
                step={5}
                value={breakMinutes}
                onChange={(event) => setBreakMinutes(event.target.value)}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="shift-status">Estado</Label>
              <Select
                value={status}
                onValueChange={(value) => setStatus(value as ShiftStatus)}
              >
                <SelectTrigger id="shift-status" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="draft">Borrador</SelectItem>
                  <SelectItem value="published">Publicado</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="space-y-2">
            <Label htmlFor="shift-location">Ubicación</Label>
            <Input
              id="shift-location"
              value={location}
              onChange={(event) => setLocation(event.target.value)}
              placeholder="Tienda, oficina, almacén…"
            />
          </div>

          <div className="space-y-2">
            <Label htmlFor="shift-notes">Notas</Label>
            <Textarea
              id="shift-notes"
              value={notes}
              onChange={(event) => setNotes(event.target.value)}
              placeholder="Instrucciones o incidencias del turno"
              rows={3}
            />
          </div>

          {error && (
            <p className="rounded-lg bg-destructive/10 px-3 py-2 text-sm font-medium text-destructive">
              {error}
            </p>
          )}
        </div>

        <DialogFooter className="gap-2 sm:justify-between">
          {shift ? (
            confirmingDelete ? (
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  variant="destructive"
                  onClick={() => void handleDelete()}
                  disabled={busy}
                >
                  {busy ? <Loader2 className="animate-spin" /> : <Trash2 />}
                  Confirmar borrado
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  onClick={() => setConfirmingDelete(false)}
                  disabled={busy}
                >
                  No
                </Button>
              </div>
            ) : (
              <Button
                type="button"
                variant="ghost"
                className="text-destructive hover:text-destructive"
                onClick={() => setConfirmingDelete(true)}
                disabled={busy}
              >
                <Trash2 />
                Eliminar
              </Button>
            )
          ) : (
            <span />
          )}

          <div className="flex gap-2">
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
              disabled={busy}
            >
              Cancelar
            </Button>
            <Button type="button" onClick={() => void handleSave()} disabled={busy}>
              {busy && <Loader2 className="animate-spin" />}
              {shift ? 'Guardar cambios' : 'Crear turno'}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
