import { useEffect, useMemo, useState } from 'react'
import { CalendarClock, CalendarX2, Loader2, MapPin } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, myShifts } from '@/lib/api'
import { addDaysISO, formatDate, formatMinutes, todayISO } from '@/lib/format'
import { currentWeek, isOvernight } from '@/lib/shifts'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent } from '@/components/ui/card'
import type { Shift } from '@/lib/bindings/Shift'

const dayFormatter = new Intl.DateTimeFormat('es-ES', {
  weekday: 'long',
  day: 'numeric',
  month: 'short',
})

function dayLabel(iso: string) {
  const label = dayFormatter.format(new Date(`${iso}T00:00:00`))
  return label.replace(/^\w/, (char) => char.toUpperCase())
}

export default function MiPlanificacion() {
  const [weekStarts] = useState(() =>
    Array.from({ length: 4 }, (_, index) =>
      addDaysISO(currentWeek(), index * 7),
    ),
  )
  const [shifts, setShifts] = useState<Shift[]>([])
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    let active = true
    myShifts(todayISO(), addDaysISO(weekStarts[0], 27))
      .then((rows) => active && setShifts(rows))
      .catch(
        (e: unknown) =>
          active &&
          toast.error('No se pudo cargar tu planificación', { description: errorMessage(e) }),
      )
      .finally(() => active && setLoading(false))

    return () => {
      active = false
    }
  }, [weekStarts])

  const groups = useMemo(
    () =>
      weekStarts
        .map((weekStart) => ({
          weekStart,
          rows: shifts.filter(
            (shift) =>
              shift.shift_date >= weekStart &&
              shift.shift_date <= addDaysISO(weekStart, 6),
          ),
        }))
        .filter((group) => group.rows.length > 0),
    [shifts, weekStarts],
  )

  const totalMinutes = shifts.reduce(
    (acc, shift) => acc + shift.minutes,
    0,
  )
  const today = todayISO()

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
      <div>
        <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
          <CalendarClock className="size-6 text-primary" />
          Mi planificación
        </h1>
        <p className="text-muted-foreground">
          Tus turnos publicados de las próximas 4 semanas.
        </p>
      </div>

      {loading ? (
        <div className="flex h-48 items-center justify-center rounded-xl border bg-card">
          <Loader2 className="size-6 animate-spin text-primary" />
        </div>
      ) : shifts.length === 0 ? (
        <Card>
          <CardContent className="flex flex-col items-center gap-3 py-14 text-center">
            <div className="flex size-14 items-center justify-center rounded-2xl bg-muted">
              <CalendarX2 className="size-7 text-muted-foreground" />
            </div>
            <div className="space-y-1">
              <p className="font-semibold">
                No tienes turnos publicados en las próximas 4 semanas
              </p>
              <p className="text-sm text-muted-foreground">
                Cuando tu administrador publique el cuadrante, aparecerá aquí.
              </p>
            </div>
          </CardContent>
        </Card>
      ) : (
        <>
          <p className="text-sm text-muted-foreground">
            {shifts.length === 1 ? '1 turno' : `${shifts.length} turnos`} ·{' '}
            {formatMinutes(totalMinutes)} planificadas
          </p>

          {groups.map(({ weekStart, rows }) => (
            <Card key={weekStart}>
              <CardContent className="p-6">
                <p className="mb-2 text-sm font-semibold">
                  {formatDate(weekStart)} — {formatDate(addDaysISO(weekStart, 6))}
                </p>
                <ul className="divide-y">
                  {rows.map((shift) => {
                    const isToday = shift.shift_date === today
                    const overnight = isOvernight(shift.start_time, shift.end_time)

                    return (
                      <li
                        key={shift.id}
                        className={cn(
                          'flex flex-wrap items-center justify-between gap-3 py-3',
                          isToday && '-mx-2 rounded-lg bg-primary/5 px-2',
                        )}
                      >
                        <div className="min-w-0">
                          <p className="flex items-center gap-2 font-medium">
                            {dayLabel(shift.shift_date)}
                            {isToday && (
                              <Badge className="px-2 py-0 text-[10px]">Hoy</Badge>
                            )}
                          </p>
                          <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                            <span>
                              {formatMinutes(shift.minutes)} · Pausa{' '}
                              {formatMinutes(shift.break_minutes)}
                            </span>
                            {shift.location && (
                              <span className="flex items-center gap-1">
                                <MapPin className="size-3" />
                                {shift.location}
                              </span>
                            )}
                          </div>
                          {shift.notes && (
                            <p className="mt-1 text-xs text-muted-foreground">
                              {shift.notes}
                            </p>
                          )}
                        </div>
                        <p className="font-mono text-lg font-semibold tabular-nums">
                          {shift.start_time} – {shift.end_time}
                          {overnight && (
                            <span className="ml-1 align-middle text-[11px] font-medium text-muted-foreground">
                              +1 día
                            </span>
                          )}
                        </p>
                      </li>
                    )
                  })}
                </ul>
              </CardContent>
            </Card>
          ))}
        </>
      )}
    </div>
  )
}
