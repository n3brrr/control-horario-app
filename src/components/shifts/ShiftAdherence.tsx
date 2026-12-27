import { useEffect, useState } from 'react'
import { Loader2 } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, weekAdherence } from '@/lib/api'
import { formatMinutes, formatTime, todayISO, toMadridISO } from '@/lib/format'
import { isOvernight } from '@/lib/shifts'
import { cn } from '@/lib/utils'
import type { AdherenceStatus } from '@/lib/bindings/AdherenceStatus'
import type { Profile } from '@/lib/bindings/Profile'
import type { Shift } from '@/lib/bindings/Shift'
import type { ShiftAdherence as Adherence } from '@/lib/bindings/ShiftAdherence'

interface ShiftAdherenceProps {
  weekStart: string
  /** Turnos cargados en el cuadrante: si cambian, se vuelve a comparar. */
  shifts: Shift[]
  employees: Profile[]
}

const STATUS_META: Record<AdherenceStatus, { label: string; className: string }> = {
  ok: { label: 'OK', className: 'bg-emerald-100 text-emerald-700' },
  late: { label: 'Tarde', className: 'bg-amber-100 text-amber-800' },
  early_leave: { label: 'Salida anticipada', className: 'bg-orange-100 text-orange-800' },
  missing: { label: 'Ausente', className: 'bg-red-100 text-red-700' },
  excused: { label: 'Con ausencia', className: 'bg-sky-100 text-sky-800' },
  pending: { label: 'Pendiente', className: 'bg-muted text-muted-foreground' },
}

const dayFormatter = new Intl.DateTimeFormat('es-ES', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
})

function dayLabel(iso: string) {
  const label = dayFormatter.format(new Date(`${iso}T00:00:00`))
  return label.replace(/^\w/, (char) => char.toUpperCase())
}

export function ShiftAdherence({ weekStart, shifts, employees }: ShiftAdherenceProps) {
  const [loaded, setLoaded] = useState<{ week: string; rows: Adherence[] } | null>(null)

  useEffect(() => {
    let active = true
    weekAdherence(weekStart).then(
      (rows) => active && setLoaded({ week: weekStart, rows }),
      (e: unknown) =>
        active &&
        toast.error('No se pudo comparar la semana con los fichajes', {
          description: errorMessage(e),
        }),
    )
    return () => {
      active = false
    }
  }, [weekStart, shifts])

  const names = new Map(employees.map((employee) => [employee.id, employee.full_name]))
  const nameOf = (shift: Shift) => names.get(shift.user_id) ?? 'Empleado'
  const today = todayISO()

  if (loaded?.week !== weekStart) {
    return (
      <div className="flex h-40 items-center justify-center rounded-xl border bg-card">
        <Loader2 className="size-6 animate-spin text-primary" />
      </div>
    )
  }

  const rows = loaded.rows.toSorted(
    (a, b) =>
      a.shift.shift_date.localeCompare(b.shift.shift_date) ||
      nameOf(a.shift).localeCompare(nameOf(b.shift)),
  )

  if (rows.length === 0) {
    return (
      <div className="rounded-xl border bg-card p-10 text-center text-sm text-muted-foreground">
        No hay turnos publicados esta semana. Publica el cuadrante para
        compararlo con los fichajes reales.
      </div>
    )
  }

  const lateCount = rows.filter((row) => row.late_minutes > 0).length
  const earlyCount = rows.filter((row) => row.early_leave_minutes > 0).length
  const absentCount = rows.filter((row) => row.status === 'missing').length

  return (
    <div className="space-y-4">
      <p className="text-sm text-muted-foreground">
        {rows.length === 1 ? '1 turno publicado' : `${rows.length} turnos publicados`}
        {lateCount > 0 && ` · ${lateCount} con retraso`}
        {earlyCount > 0 && ` · ${earlyCount} con salida anticipada`}
        {absentCount > 0 && ` · ${absentCount} sin fichaje`}
      </p>

      <div className="overflow-x-auto rounded-xl border bg-card">
        <table className="w-full min-w-[920px] text-sm">
          <thead className="bg-muted/50 text-[11px] uppercase tracking-wide text-muted-foreground">
            <tr>
              <th className="px-3 py-2 text-left font-semibold">Empleado</th>
              <th className="px-3 py-2 text-left font-semibold">Día</th>
              <th className="px-3 py-2 text-left font-semibold">Planificado</th>
              <th className="px-3 py-2 text-left font-semibold">Fichado</th>
              <th className="px-3 py-2 text-right font-semibold">Entrada</th>
              <th className="px-3 py-2 text-right font-semibold">Salida</th>
              <th className="px-3 py-2 text-left font-semibold">Estado</th>
            </tr>
          </thead>
          <tbody className="divide-y">
            {rows.map((row) => {
              const meta = STATUS_META[row.status]
              const overnight = isOvernight(row.shift.start_time, row.shift.end_time)
              const outNextDay = row.entry?.clock_out
                ? toMadridISO(new Date(row.entry.clock_out)) !==
                  toMadridISO(new Date(row.entry.clock_in))
                : false

              return (
                <tr
                  key={row.shift.id}
                  className={cn(row.shift.shift_date === today && 'bg-primary/5')}
                >
                  <td className="px-3 py-2.5">
                    <p className="font-medium">
                      {nameOf(row.shift)}
                    </p>
                    {row.shift.location && (
                      <p className="text-xs text-muted-foreground">
                        {row.shift.location}
                      </p>
                    )}
                  </td>
                  <td className="px-3 py-2.5 whitespace-nowrap">
                    {dayLabel(row.shift.shift_date)}
                  </td>
                  <td className="px-3 py-2.5 whitespace-nowrap">
                    <p className="font-mono font-medium tabular-nums">
                      {row.shift.start_time} –{' '}
                      {row.shift.end_time}
                      {overnight && (
                        <span className="ml-1 text-[10px] text-muted-foreground">
                          +1
                        </span>
                      )}
                    </p>
                    <p className="text-xs text-muted-foreground">
                      {formatMinutes(row.shift.minutes)}
                    </p>
                  </td>
                  <td className="px-3 py-2.5 whitespace-nowrap">
                    {row.entry ? (
                      <>
                        <p className="font-mono tabular-nums">
                          {formatTime(row.entry.clock_in)} –{' '}
                          {row.entry.clock_out
                            ? formatTime(row.entry.clock_out)
                            : '…'}
                          {outNextDay && (
                            <span className="ml-1 text-[10px] text-muted-foreground">
                              +1
                            </span>
                          )}
                        </p>
                        <p className="text-xs text-muted-foreground">
                          {row.entry.total_minutes === null
                            ? 'En curso'
                            : formatMinutes(row.entry.total_minutes)}
                        </p>
                      </>
                    ) : (
                      <span className="text-muted-foreground">Sin fichaje</span>
                    )}
                  </td>
                  <td
                    className={cn(
                      'px-3 py-2.5 text-right font-mono tabular-nums',
                      row.late_minutes > 0 && 'font-semibold text-amber-700',
                    )}
                  >
                    {row.late_minutes > 0 ? `+${row.late_minutes} min` : '—'}
                  </td>
                  <td
                    className={cn(
                      'px-3 py-2.5 text-right font-mono tabular-nums',
                      row.early_leave_minutes > 0 &&
                        'font-semibold text-orange-700',
                    )}
                  >
                    {row.early_leave_minutes > 0
                      ? `-${row.early_leave_minutes} min`
                      : '—'}
                  </td>
                  <td className="px-3 py-2.5">
                    <span
                      className={cn(
                        'inline-flex rounded-full px-2 py-0.5 text-xs font-semibold',
                        meta.className,
                      )}
                    >
                      {meta.label}
                    </span>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    </div>
  )
}
