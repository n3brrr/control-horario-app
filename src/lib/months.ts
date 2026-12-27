import { formatMonth, todayISO } from '@/lib/format'
import type { MonthState } from '@/lib/bindings/MonthState'
import type { ReviewKind } from '@/lib/bindings/ReviewKind'

/** Los meses viajan como `2026-11`. */
export const currentMonth = () => todayISO().slice(0, 7)

export function addMonths(month: string, count: number): string {
  const [year, number] = month.split('-').map(Number)
  const index = year * 12 + number - 1 + count
  return `${Math.floor(index / 12)}-${String((index % 12) + 1).padStart(2, '0')}`
}

/** 2026-11 -> Noviembre de 2026 */
export const monthLabel = (month: string) => formatMonth(new Date(`${month}-01T00:00:00`))

/** Para una frase: «noviembre de 2026 y diciembre de 2026». */
export const monthList = (months: string[]) =>
  new Intl.ListFormat('es-ES').format(months.map((month) => monthLabel(month).toLowerCase()))

export const isMonth = (text: string | null): text is string =>
  text !== null && /^\d{4}-(0[1-9]|1[0-2])$/.test(text)

export const MONTH_STATE: Record<MonthState, { label: string; className: string }> = {
  empty: { label: 'Sin jornadas', className: 'bg-muted text-muted-foreground' },
  in_progress: { label: 'En curso', className: 'bg-muted text-muted-foreground' },
  blocked: { label: 'En espera', className: 'bg-muted text-muted-foreground' },
  pending: { label: 'Por revisar', className: 'bg-amber-100 text-amber-800' },
  changed: { label: 'Ha cambiado', className: 'bg-amber-100 text-amber-800' },
  agreed: { label: 'Conforme', className: 'bg-emerald-100 text-emerald-700' },
  disputed: { label: 'No conforme', className: 'bg-red-100 text-red-700' },
  answered: { label: 'Respondido', className: 'bg-sky-100 text-sky-800' },
}

export const REVIEW_LABELS: Record<ReviewKind, string> = {
  conforme: 'Conforme',
  no_conforme: 'No conforme',
  respuesta: 'Respuesta',
}
