import { addDaysISO, startOfWeekISO, todayISO } from '@/lib/format'

/** Lunes de la semana actual. */
export const currentWeek = () => startOfWeekISO(todayISO())

/** Los siete días ISO de la semana que empieza en `weekStart`. */
export function weekDates(weekStart: string): string[] {
  return Array.from({ length: 7 }, (_, index) => addDaysISO(weekStart, index))
}

/** Si el fin no es posterior al inicio, el turno acaba al día siguiente. */
export function isOvernight(start: string, end: string): boolean {
  return start !== '' && end !== '' && end <= start
}
