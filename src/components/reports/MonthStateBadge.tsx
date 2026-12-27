import { MONTH_STATE } from '@/lib/months'
import { cn } from '@/lib/utils'
import type { MonthState } from '@/lib/bindings/MonthState'

export function MonthStateBadge({ state }: { state: MonthState }) {
  const { label, className } = MONTH_STATE[state]
  return (
    <span className={cn('inline-flex rounded-full px-2 py-0.5 text-xs font-semibold', className)}>
      {label}
    </span>
  )
}
