import { useEffect, useMemo, useState } from 'react'
import { CalendarDays, Loader2, Plus, Trash2 } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, registerAbsence, requestAbsence } from '@/lib/api'
import {
  EMPLOYEE_REQUESTABLE_TYPES,
  REQUESTABLE_TYPES,
  absenceMeta,
  formatDays,
  listAbsenceDates,
  type AbsenceGroup,
} from '@/lib/absences'
import { formatDate, todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { AbsenceType } from '@/lib/bindings/AbsenceType'
import type { HalfDay } from '@/lib/bindings/HalfDay'
import type { NewAbsence } from '@/lib/bindings/NewAbsence'
import type { RequestStatus } from '@/lib/bindings/RequestStatus'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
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

type Mode = 'single' | 'range'

const HALF_LABEL: Record<HalfDay, string> = {
  none: 'Jornada completa',
  am: 'Mañana',
  pm: 'Tarde',
}

const STATUS_LABEL: Record<RequestStatus, string> = {
  pendiente: 'Pendiente',
  aprobado: 'Aprobada',
  rechazado: 'Rechazada',
}

function rangeLabel(start: string, end: string): string {
  return start === end
    ? formatDate(start)
    : `${formatDate(start)} – ${formatDate(end)}`
}

interface AbsenceDialogProps {
  open: boolean
  date: string | null
  target: { id: string; name: string } | null
  admin: boolean
  festivos: Set<string>
  dayGroups: AbsenceGroup[]
  onClose: () => void
  onSaved: () => void
  onCancelGroup: (groupId: string) => Promise<void>
}

export function AbsenceDialog({
  open,
  date,
  target,
  admin,
  festivos,
  dayGroups,
  onClose,
  onSaved,
  onCancelGroup,
}: AbsenceDialogProps) {
  const [mode, setMode] = useState<Mode>('single')
  const [type, setType] = useState<AbsenceType>('vacaciones')
  const [start, setStart] = useState('')
  const [end, setEnd] = useState('')
  const [startHalf, setStartHalf] = useState<HalfDay>('none')
  const [endHalf, setEndHalf] = useState<HalfDay>('none')
  const [note, setNote] = useState('')
  const [includeWeekends, setIncludeWeekends] = useState(false)
  const [saving, setSaving] = useState(false)
  const [cancellingId, setCancellingId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  const typeOptions = admin ? REQUESTABLE_TYPES : EMPLOYEE_REQUESTABLE_TYPES
  const meta = absenceMeta(type)

  useEffect(() => {
    if (!open || !date) return
    setMode('single')
    setType('vacaciones')
    setStart(date)
    setEnd(date)
    setStartHalf('none')
    setEndHalf('none')
    setNote('')
    setIncludeWeekends(false)
    setError(null)
  }, [open, date])

  const activeDayRows = useMemo(
    () =>
      dayGroups
        .filter((group) => group.status !== 'rechazado')
        .flatMap((group) =>
          group.rows.filter(
            (row) => row.holiday_date === date && row.status !== 'rechazado',
          ),
        ),
    [dayGroups, date],
  )

  const takenHalves = useMemo(() => {
    const halves = new Set<HalfDay>()
    for (const row of activeDayRows) {
      if (row.half_day !== 'none') halves.add(row.half_day)
    }
    return halves
  }, [activeDayRows])

  const fullDayTaken = activeDayRows.some((row) => row.half_day === 'none')
  const noRoom =
    fullDayTaken || (takenHalves.has('am') && takenHalves.has('pm'))

  const freeHalf: HalfDay | null =
    takenHalves.has('am') && !takenHalves.has('pm')
      ? 'pm'
      : takenHalves.has('pm') && !takenHalves.has('am')
        ? 'am'
        : null

  const singleHalfValue: HalfDay =
    mode === 'single' &&
    freeHalf !== null &&
    (startHalf === 'none' || takenHalves.has(startHalf))
      ? freeHalf
      : startHalf

  const effectiveStartHalf = mode === 'single' ? singleHalfValue : startHalf
  const effectiveEnd = mode === 'single' ? start : end || start

  const preview = useMemo(() => {
    if (!start) return { days: 0, dates: [] as string[] }
    const dates = listAbsenceDates(
      start,
      effectiveEnd,
      type,
      festivos,
      includeWeekends,
    )
    let days = dates.length
    if (dates.length === 1) {
      if (effectiveStartHalf !== 'none' || endHalf !== 'none') days -= 0.5
    } else if (dates.length > 1) {
      if (effectiveStartHalf !== 'none') days -= 0.5
      if (endHalf !== 'none') days -= 0.5
    }
    return { days: Math.max(days, 0), dates }
  }, [
    start,
    effectiveEnd,
    type,
    festivos,
    includeWeekends,
    effectiveStartHalf,
    endHalf,
  ])

  function switchMode(next: Mode) {
    setMode(next)
    setError(null)
    if (next === 'single') {
      setEnd(start)
      setEndHalf('none')
    }
  }

  async function submit() {
    if (!target) {
      setError('Selecciona un empleado antes de continuar.')
      return
    }
    if (!start) {
      setError('Indica la fecha de inicio.')
      return
    }
    if (mode === 'range' && !end) {
      setError('Indica la fecha de fin.')
      return
    }
    if (mode === 'range' && end < start) {
      setError('La fecha de fin no puede ser anterior al inicio.')
      return
    }
    if (!admin && start < todayISO()) {
      setError('No puedes solicitar ausencias con fecha pasada.')
      return
    }
    if (type === 'vacaciones' && start.slice(0, 4) !== effectiveEnd.slice(0, 4)) {
      setError('Las vacaciones deben estar dentro del mismo año.')
      return
    }
    if (preview.days <= 0) {
      setError('El rango no contiene días laborables para ese tipo de ausencia.')
      return
    }
    if (meta.requiresJustification && !note.trim()) {
      setError('Indica el motivo o la justificación de la ausencia.')
      return
    }

    setSaving(true)
    setError(null)
    try {
      const absence: NewAbsence = {
        type,
        start,
        end: effectiveEnd,
        start_half: effectiveStartHalf,
        end_half: mode === 'single' ? 'none' : endHalf,
        note,
        include_non_working: includeWeekends,
      }
      await (admin ? registerAbsence(target.id, absence) : requestAbsence(absence))

      toast.success(admin ? 'Ausencia registrada' : 'Solicitud enviada', {
        description: `${rangeLabel(start, effectiveEnd)} · ${formatDays(
          preview.days,
        )} ${preview.days === 1 ? 'día' : 'días'}`,
      })
      onSaved()
      onClose()
    } catch (e) {
      const message = errorMessage(e)
      setError(message)
      toast.error('No se pudo registrar la ausencia', { description: message })
    } finally {
      setSaving(false)
    }
  }

  async function cancelGroup(groupId: string) {
    setCancellingId(groupId)
    try {
      await onCancelGroup(groupId)
    } finally {
      setCancellingId(null)
    }
  }

  const startHalfOptions =
    mode === 'single'
      ? (['none', 'am', 'pm'] as HalfDay[]).filter((half) => {
          if (takenHalves.size === 0) return true
          if (half === 'none') return false
          return !takenHalves.has(half)
        })
      : (['none', 'am', 'pm'] as HalfDay[])

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!value) onClose()
      }}
    >
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <CalendarDays className="size-5 text-primary" />
            {date ? formatDate(date) : ''}
          </DialogTitle>
          <DialogDescription>
            {admin
              ? `Ausencias de ${target?.name ?? 'el empleado'}. Las altas del admin quedan aprobadas.`
              : 'Solicita uno o varios días y revisa el estado de tus ausencias.'}
          </DialogDescription>
        </DialogHeader>

        {dayGroups.length > 0 && (
          <div className="space-y-2">
            {dayGroups.map((group) => {
              const groupMeta = absenceMeta(group.type)
              const canCancel = admin || group.status === 'pendiente'
              return (
                <div
                  key={group.groupId}
                  className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2"
                >
                  <div className="min-w-0">
                    <p className="flex flex-wrap items-center gap-1.5 truncate font-medium">
                      <span
                        className={cn('size-2 shrink-0 rounded-full', groupMeta.dot)}
                      />
                      {groupMeta.label}
                      <Badge
                        variant="secondary"
                        className={cn(
                          'px-1.5 py-0 text-[10px] font-normal',
                          group.status === 'pendiente' && 'bg-amber-100 text-amber-800',
                          group.status === 'rechazado' && 'bg-rose-100 text-rose-700',
                        )}
                      >
                        {STATUS_LABEL[group.status]}
                      </Badge>
                    </p>
                    <p className="mt-0.5 text-xs text-muted-foreground">
                      {rangeLabel(group.startDate, group.endDate)} ·{' '}
                      {formatDays(group.days)}{' '}
                      {group.days === 1 ? 'día' : 'días'}
                    </p>
                    {group.note && (
                      <p className="truncate text-xs text-muted-foreground">
                        “{group.note}”
                      </p>
                    )}
                  </div>
                  {canCancel && (
                    <Button
                      size="sm"
                      variant="ghost"
                      className="h-8 shrink-0 gap-1 text-red-600 hover:bg-red-50 hover:text-red-700"
                      disabled={cancellingId === group.groupId}
                      onClick={() => void cancelGroup(group.groupId)}
                    >
                      {cancellingId === group.groupId ? (
                        <Loader2 className="size-4 animate-spin" />
                      ) : (
                        <Trash2 className="size-4" />
                      )}
                      {admin ? 'Eliminar' : 'Retirar'}
                    </Button>
                  )}
                </div>
              )
            })}
          </div>
        )}

        {noRoom ? (
          <div className="rounded-lg bg-muted px-3 py-2 text-sm text-muted-foreground">
            Este día ya tiene una ausencia que ocupa la jornada completa. Elimina
            la existente si necesitas cambiarla.
          </div>
        ) : (
          <div className="space-y-4">
            <div className="flex gap-2">
              <Button
                type="button"
                size="sm"
                variant={mode === 'single' ? 'default' : 'outline'}
                onClick={() => switchMode('single')}
              >
                Un día
              </Button>
              <Button
                type="button"
                size="sm"
                variant={mode === 'range' ? 'default' : 'outline'}
                onClick={() => switchMode('range')}
              >
                Varios días
              </Button>
            </div>

            <div className="grid gap-2">
              <Label>Tipo de ausencia</Label>
              <Select
                value={type}
                onValueChange={(value) => {
                  setType(value as AbsenceType)
                  setError(null)
                }}
              >
                <SelectTrigger className="h-11">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {typeOptions.map((option) => (
                    <SelectItem key={option.value} value={option.value}>
                      <span className={cn('size-2 rounded-full', option.dot)} />
                      {option.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {!admin && (
                <p className="text-xs text-muted-foreground">
                  Bajas y permisos justificados los registra el administrador.
                </p>
              )}
            </div>

            <div className={cn('grid gap-3', mode === 'range' && 'sm:grid-cols-2')}>
              <div className="grid gap-2">
                <Label htmlFor="absence-start">
                  {mode === 'single' ? 'Fecha' : 'Desde'}
                </Label>
                <Input
                  id="absence-start"
                  type="date"
                  className="h-11"
                  value={start}
                  min={admin ? undefined : todayISO()}
                  onChange={(event) => {
                    setStart(event.target.value)
                    if (mode === 'single' || !end || end < event.target.value) {
                      setEnd(event.target.value)
                    }
                    setError(null)
                  }}
                />
              </div>
              {mode === 'range' && (
                <div className="grid gap-2">
                  <Label htmlFor="absence-end">Hasta</Label>
                  <Input
                    id="absence-end"
                    type="date"
                    className="h-11"
                    value={end}
                    min={start || undefined}
                    onChange={(event) => {
                      setEnd(event.target.value)
                      setError(null)
                    }}
                  />
                </div>
              )}
            </div>

            {mode === 'single' ? (
              <div className="grid gap-2">
                <Label htmlFor="absence-half">Tramo del día</Label>
                <Select
                  value={singleHalfValue}
                  onValueChange={(value) => setStartHalf(value as HalfDay)}
                >
                  <SelectTrigger id="absence-half" className="h-11">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {startHalfOptions.map((half) => (
                      <SelectItem key={half} value={half}>
                        {HALF_LABEL[half]}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                {takenHalves.size > 0 && (
                  <p className="text-xs text-muted-foreground">
                    Ya hay un medio día registrado; puedes solicitar el otro tramo.
                  </p>
                )}
              </div>
            ) : (
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="grid gap-2">
                  <Label htmlFor="absence-start-half">Tramo del primer día</Label>
                  <Select
                    value={startHalf}
                    onValueChange={(value) => setStartHalf(value as HalfDay)}
                  >
                    <SelectTrigger id="absence-start-half" className="h-11">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {startHalfOptions.map((half) => (
                        <SelectItem key={half} value={half}>
                          {HALF_LABEL[half]}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="absence-end-half">Tramo del último día</Label>
                  <Select
                    value={endHalf}
                    onValueChange={(value) => setEndHalf(value as HalfDay)}
                  >
                    <SelectTrigger id="absence-end-half" className="h-11">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {(['none', 'am', 'pm'] as HalfDay[]).map((half) => (
                        <SelectItem key={half} value={half}>
                          {HALF_LABEL[half]}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              </div>
            )}

            <div className="rounded-lg border bg-muted/40 px-3 py-2 text-sm">
              <span className="font-semibold">
                {formatDays(preview.days)}{' '}
                {preview.days === 1 ? 'día' : 'días'}
              </span>{' '}
              <span className="text-muted-foreground">
                {preview.dates.length === 0
                  ? 'sin días laborables en el rango'
                  : `· del ${formatDate(preview.dates[0])} al ${formatDate(
                      preview.dates[preview.dates.length - 1],
                    )}`}
              </span>
              {meta.countsAsVacation && (
                <span className="text-muted-foreground"> · descuenta vacaciones</span>
              )}
            </div>

            {admin && !meta.includesNonWorkingDays && (
              <label className="flex items-center gap-2 text-sm">
                <Checkbox
                  checked={includeWeekends}
                  onCheckedChange={(value) => setIncludeWeekends(value === true)}
                />
                Incluir fines de semana y festivos
              </label>
            )}

            <div className="grid gap-2">
              <Label htmlFor="absence-note">
                {meta.requiresJustification ? 'Justificación' : 'Nota (opcional)'}
              </Label>
              <Textarea
                id="absence-note"
                rows={3}
                maxLength={300}
                value={note}
                onChange={(event) => setNote(event.target.value)}
                placeholder={
                  meta.requiresJustification
                    ? 'Describe el motivo de la ausencia'
                    : 'Ej.: viaje familiar'
                }
              />
            </div>

            {error && (
              <div className="rounded-lg bg-destructive/10 px-3 py-2 text-sm text-destructive">
                {error}
              </div>
            )}
          </div>
        )}

        <DialogFooter className="gap-2">
          <Button variant="outline" onClick={onClose} disabled={saving}>
            Cerrar
          </Button>
          {!noRoom && (
            <Button onClick={() => void submit()} disabled={saving || !target}>
              {saving ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Plus className="size-4" />
              )}
              {admin ? 'Añadir aprobada' : 'Solicitar'}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
