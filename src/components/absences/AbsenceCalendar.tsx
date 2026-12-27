import { cn } from '@/lib/utils'
import { toLocalISO } from '@/lib/format'
import { absenceMeta } from '@/lib/absences'
import type { Holiday } from '@/lib/bindings/Holiday'

const WEEKDAYS = ['L', 'M', 'X', 'J', 'V', 'S', 'D']
const monthFormatter = new Intl.DateTimeFormat('es-ES', { month: 'long' })

function monthLabel(year: number, month: number) {
  const label = monthFormatter.format(new Date(year, month, 1))
  return label.charAt(0).toUpperCase() + label.slice(1)
}

interface AbsenceCalendarProps {
  year: number
  month: number
  entries: Holiday[]
  festivos: Set<string>
  today: string
  onPick: (iso: string) => void
}

export function AbsenceCalendar({
  year,
  month,
  entries,
  festivos,
  today,
  onPick,
}: AbsenceCalendarProps) {
  const firstWeekday = (new Date(year, month, 1).getDay() + 6) % 7
  const daysInMonth = new Date(year, month + 1, 0).getDate()
  const cells: (Date | null)[] = [
    ...Array.from({ length: firstWeekday }, () => null),
    ...Array.from({ length: daysInMonth }, (_, i) => new Date(year, month, i + 1)),
  ]
  const label = monthLabel(year, month)

  return (
    <div className="rounded-xl border bg-card p-4 shadow-xs">
      <h2 className="mb-3 text-sm font-semibold">{label}</h2>
      <div className="grid grid-cols-7 gap-0.5">
        {WEEKDAYS.map((day) => (
          <span
            key={day}
            className="pb-1 text-center text-[11px] font-medium text-muted-foreground"
          >
            {day}
          </span>
        ))}
        {cells.map((cell, index) => {
          if (!cell) return <span key={`empty-${index}`} />

          const iso = toLocalISO(cell)
          const dayRows = entries.filter(
            (row) => row.holiday_date === iso && row.user_id !== null,
          )
          const active = dayRows.filter((row) => row.status !== 'rechazado')
          const approved = active.find((row) => row.status === 'aprobado')
          const pending = active.find((row) => row.status === 'pendiente')
          const main = approved ?? pending ?? dayRows[0] ?? null
          const meta = main ? absenceMeta(main.type) : null
          const festivo = festivos.has(iso)
          const isToday = iso === today
          const weekend = cell.getDay() === 0 || cell.getDay() === 6
          const halves = active
            .map((row) => row.half_day)
            .filter((half) => half !== 'none')

          const description = main
            ? `, ${meta?.label ?? 'ausencia'} ${
                main.status === 'pendiente'
                  ? 'pendiente'
                  : main.status === 'rechazado'
                    ? 'rechazada'
                    : 'aprobada'
              }`
            : festivo
              ? ', festivo'
              : ''

          return (
            <button
              key={iso}
              type="button"
              onClick={() => onPick(iso)}
              aria-label={`${cell.getDate()} de ${label} de ${year}${description}`}
              className={cn(
                'relative flex aspect-square w-full min-w-0 flex-col items-center justify-center rounded-md text-[13px] tabular-nums transition-colors',
                approved && meta?.color,
                approved && 'font-semibold shadow-sm',
                !approved &&
                  pending &&
                  'border border-dashed border-amber-400 bg-amber-50 font-semibold text-amber-700 hover:bg-amber-100',
                !approved &&
                  !pending &&
                  main?.status === 'rechazado' &&
                  'border border-rose-200 bg-rose-50 text-rose-600 hover:bg-rose-100',
                !main && festivo && 'bg-rose-50 font-medium text-rose-600 hover:bg-rose-100',
                !main && !festivo && 'hover:bg-accent',
                !main && !festivo && weekend && 'text-muted-foreground',
                !main && !festivo && isToday && 'ring-2 ring-primary/70',
                main && isToday && 'ring-2 ring-foreground/50 ring-offset-1',
              )}
            >
              {cell.getDate()}
              {halves.length > 0 && (
                <span className="text-[9px] font-semibold tracking-wide">
                  {halves.includes('am') && halves.includes('pm')
                    ? 'AM·PM'
                    : halves[0].toUpperCase()}
                </span>
              )}
              {festivo && !main && (
                <span
                  className="absolute top-1 right-1 size-1 rounded-full bg-rose-400"
                  aria-hidden
                />
              )}
            </button>
          )
        })}
      </div>
    </div>
  )
}
