import { Plus } from 'lucide-react'

import { formatMinutes, todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { Profile } from '@/lib/bindings/Profile'
import type { Shift } from '@/lib/bindings/Shift'

interface WeekGridProps {
  days: string[]
  employees: Profile[]
  shifts: Shift[]
  showDrafts: boolean
  onAdd: (employeeId: string, date: string) => void
  onEdit: (shift: Shift) => void
}

const weekdayFormatter = new Intl.DateTimeFormat('es-ES', { weekday: 'short' })
const dayFormatter = new Intl.DateTimeFormat('es-ES', {
  day: 'numeric',
  month: 'short',
})

function capitalize(value: string) {
  return value.replace(/^\w/, (char) => char.toUpperCase())
}

function parseDay(day: string) {
  return new Date(`${day}T00:00:00`)
}

function initials(name: string) {
  return name
    .split(' ')
    .map((word) => word[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()
}

export function WeekGrid({
  days,
  employees,
  shifts,
  showDrafts,
  onAdd,
  onEdit,
}: WeekGridProps) {
  const visible = showDrafts
    ? shifts
    : shifts.filter((shift) => shift.status === 'published')
  const today = todayISO()

  if (employees.length === 0) {
    return (
      <div className="rounded-xl border bg-card p-10 text-center text-sm text-muted-foreground">
        No hay empleados dados de alta.
      </div>
    )
  }

  return (
    <div className="overflow-x-auto rounded-xl border bg-card">
      <div className="min-w-[1000px]">
        <div className="grid grid-cols-[200px_repeat(7,minmax(0,1fr))] border-b bg-muted/50">
          <div className="flex items-end p-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            Empleado
          </div>
          {days.map((day) => {
            const count = visible.filter(
              (shift) => shift.shift_date === day,
            ).length
            const isToday = day === today

            return (
              <div
                key={day}
                className={cn(
                  'border-l p-2 text-center',
                  isToday && 'bg-primary/5',
                )}
              >
                <p
                  className={cn(
                    'text-[11px] font-semibold uppercase tracking-wide',
                    isToday ? 'text-primary' : 'text-muted-foreground',
                  )}
                >
                  {capitalize(weekdayFormatter.format(parseDay(day)))}
                </p>
                <p className="text-sm font-bold">
                  {dayFormatter.format(parseDay(day))}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {count === 1 ? '1 turno' : `${count} turnos`}
                </p>
              </div>
            )
          })}
        </div>

        {employees.map((employee) => {
          const displayName = employee.full_name

          return (
            <div
              key={employee.id}
              className="grid grid-cols-[200px_repeat(7,minmax(0,1fr))] border-b last:border-b-0"
            >
              <div className="flex items-center gap-3 p-3">
                <div className="flex size-9 shrink-0 items-center justify-center rounded-full bg-secondary text-xs font-semibold">
                  {initials(displayName)}
                </div>
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">{displayName}</p>
                  <p className="text-xs text-muted-foreground">
                    {employee.active
                      ? `Número ${String(employee.user_code).padStart(2, '0')}`
                      : 'De baja'}
                  </p>
                </div>
              </div>

              {days.map((day) => {
                const cellShifts = visible.filter(
                  (shift) =>
                    shift.user_id === employee.id &&
                    shift.shift_date === day,
                )
                const isToday = day === today

                return (
                  <div
                    key={day}
                    className={cn(
                      'flex min-h-28 flex-col gap-1.5 border-l p-1.5',
                      isToday && 'bg-primary/5',
                    )}
                  >
                    {cellShifts.map((shift) => (
                      <button
                        key={shift.id}
                        type="button"
                        onClick={() => onEdit(shift)}
                        className={cn(
                          'w-full rounded-lg border px-2 py-1.5 text-left text-xs transition-colors',
                          shift.status === 'published'
                            ? 'border-primary/20 bg-primary/10 text-primary hover:bg-primary/15'
                            : 'border-dashed border-amber-300 bg-amber-50 text-amber-800 hover:bg-amber-100',
                        )}
                      >
                        <span className="block font-semibold tabular-nums">
                          {shift.start_time} – {shift.end_time}
                        </span>
                        {shift.location && (
                          <span className="block truncate opacity-80">
                            {shift.location}
                          </span>
                        )}
                        <span className="block text-[10px] uppercase tracking-wide opacity-70">
                          {shift.status === 'published'
                            ? formatMinutes(shift.minutes)
                            : `Borrador · ${formatMinutes(shift.minutes)}`}
                        </span>
                      </button>
                    ))}

                    <button
                      type="button"
                      disabled={!employee.active}
                      onClick={() => onAdd(employee.id, day)}
                      aria-label={`Añadir turno a ${displayName} el ${dayFormatter.format(parseDay(day))}`}
                      className="mt-auto flex items-center justify-center gap-1 rounded-md border border-dashed py-1 text-[11px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:invisible"
                    >
                      <Plus className="size-3" />
                      Añadir
                    </button>
                  </div>
                )
              })}
            </div>
          )
        })}
      </div>
    </div>
  )
}
