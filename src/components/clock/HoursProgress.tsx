import { useMyEntries } from '@/hooks/use-my-entries'
import { formatMinutes, startOfWeekISO, todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'

function barColor(minutes: number, target: number) {
  if (minutes >= target) return 'bg-red-500'
  if (minutes / target >= 0.75) return 'bg-amber-500'
  return 'bg-emerald-500'
}

function formatHours(hours: number): string {
  const value = Number.isInteger(hours) ? String(hours) : hours.toFixed(1).replace('.', ',')
  return `${value} h`
}

interface HoursProgressProps {
  workedTodayMinutes: number
  dailyHours: number
  weeklyHours: number
}

export function HoursProgress({
  workedTodayMinutes,
  dailyHours,
  weeklyHours,
}: HoursProgressProps) {
  const today = todayISO()
  const week = useMyEntries(startOfWeekISO(today), today)
  const pastWeekMinutes = (week ?? [])
    .filter((entry) => entry.work_date < today)
    .reduce((total, entry) => total + (entry.total_minutes ?? 0), 0)

  const dailyTargetMinutes = Math.max(dailyHours, 0.5) * 60
  const weeklyTargetMinutes = Math.max(weeklyHours, 1) * 60
  const todayMinutes = Math.max(workedTodayMinutes, 0)
  const weekTotal = pastWeekMinutes + todayMinutes

  return (
    <div className="w-full max-w-md space-y-4">
      <div>
        <div className="flex items-baseline justify-between text-sm">
          <span className="font-medium">Hoy</span>
          <span className="tabular-nums text-muted-foreground">
            {formatMinutes(todayMinutes)} / {formatHours(dailyHours)}
          </span>
        </div>
        <div className="mt-2 h-3 overflow-hidden rounded-full bg-muted">
          <div
            className={cn(
              'h-full rounded-full transition-all duration-500',
              barColor(todayMinutes, dailyTargetMinutes),
            )}
            style={{
              width: `${Math.min((todayMinutes / dailyTargetMinutes) * 100, 100)}%`,
            }}
          />
        </div>
      </div>

      <div>
        <div className="flex items-baseline justify-between text-sm">
          <span className="font-medium">Esta semana</span>
          <span className="tabular-nums text-muted-foreground">
            {formatMinutes(weekTotal)} / {formatHours(weeklyHours)}
          </span>
        </div>
        <div className="mt-2 h-3 overflow-hidden rounded-full bg-muted">
          <div
            className={cn(
              'h-full rounded-full transition-all duration-500',
              barColor(weekTotal, weeklyTargetMinutes),
            )}
            style={{
              width: `${Math.min((weekTotal / weeklyTargetMinutes) * 100, 100)}%`,
            }}
          />
        </div>
      </div>
    </div>
  )
}
