import { useEffect, useState } from 'react'
import { CalendarClock, Loader2, MapPin } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, myShifts } from '@/lib/api'
import { addDaysISO, formatMinutes, formatWeekday, todayISO } from '@/lib/format'
import { isOvernight } from '@/lib/shifts'
import { Card, CardContent } from '@/components/ui/card'
import type { Shift } from '@/lib/bindings/Shift'

const dayFormatter = new Intl.DateTimeFormat('es-ES', {
  day: 'numeric',
  month: 'short',
})

function relativeDay(iso: string): string {
  const today = todayISO()
  if (iso === today) return 'Hoy'
  if (iso === addDaysISO(today, 1)) return 'Mañana'

  const date = new Date(`${iso}T00:00:00`)
  return `${formatWeekday(date)} ${dayFormatter.format(date)}`
}

export function NextShiftCard() {
  const [shift, setShift] = useState<Shift | null>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    let active = true
    // Desde ayer, por si el turno de anoche aún no ha terminado.
    const today = todayISO()
    myShifts(addDaysISO(today, -1), addDaysISO(today, 14))
      .then((rows) => {
        const now = Date.now()
        if (active) setShift(rows.find((row) => new Date(row.ends_at).getTime() > now) ?? null)
      })
      .catch(
        (e: unknown) =>
          active &&
          toast.error('No se pudo cargar tu próximo turno', { description: errorMessage(e) }),
      )
      .finally(() => active && setLoading(false))

    return () => {
      active = false
    }
  }, [])

  const overnight = shift !== null && isOvernight(shift.start_time, shift.end_time)

  return (
    <Card>
      <CardContent className="p-6">
        <p className="mb-3 flex items-center gap-2 text-sm font-semibold">
          <CalendarClock className="size-4 text-primary" />
          Próximo turno
        </p>

        {loading ? (
          <div className="flex h-16 items-center justify-center">
            <Loader2 className="size-5 animate-spin text-muted-foreground" />
          </div>
        ) : shift ? (
          <div className="space-y-1.5">
            <p className="text-lg font-bold">{relativeDay(shift.shift_date)}</p>
            <p className="font-mono text-2xl font-semibold tabular-nums tracking-tight">
              {shift.start_time} – {shift.end_time}
              {overnight && (
                <span className="ml-1 align-middle text-xs font-medium text-muted-foreground">
                  +1 día
                </span>
              )}
            </p>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
              <span>{formatMinutes(shift.minutes)}</span>
              <span>Pausa {formatMinutes(shift.break_minutes)}</span>
              {shift.location && (
                <span className="flex items-center gap-1">
                  <MapPin className="size-3" />
                  {shift.location}
                </span>
              )}
            </div>
          </div>
        ) : (
          <p className="py-2 text-sm text-muted-foreground">
            Sin turnos publicados.
          </p>
        )}
      </CardContent>
    </Card>
  )
}
