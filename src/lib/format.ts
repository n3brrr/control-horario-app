/** Los instantes se muestran en la hora de Madrid, sea cual sea la zona del equipo. */
const timeZone = 'Europe/Madrid'

const timeFormatter = new Intl.DateTimeFormat('es-ES', {
  timeZone,
  hour: '2-digit',
  minute: '2-digit',
})

const longDateFormatter = new Intl.DateTimeFormat('es-ES', {
  timeZone,
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  year: 'numeric',
})

// El formato sueco es YYYY-MM-DD.
const isoDateFormatter = new Intl.DateTimeFormat('sv-SE', { timeZone })

const isoMinuteFormatter = new Intl.DateTimeFormat('sv-SE', {
  timeZone,
  dateStyle: 'short',
  timeStyle: 'short',
})

const dateFormatter = new Intl.DateTimeFormat('es-ES', {
  timeZone,
  day: '2-digit',
  month: 'short',
  year: 'numeric',
})

const dateTimeFormatter = new Intl.DateTimeFormat('es-ES', {
  timeZone,
  day: '2-digit',
  month: 'short',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
})

const weekdayFormatter = new Intl.DateTimeFormat('es-ES', {
  weekday: 'long',
})

const monthFormatter = new Intl.DateTimeFormat('es-ES', {
  month: 'long',
  year: 'numeric',
})

export function formatTime(iso: string | null | undefined): string {
  if (!iso) return '—'
  return timeFormatter.format(new Date(iso))
}

/** martes, 22 de diciembre de 2026 */
export function formatLongDate(date: Date): string {
  return longDateFormatter.format(date)
}

export function formatDate(iso: string | Date | null | undefined): string {
  if (!iso) return '—'
  return dateFormatter.format(new Date(iso))
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—'
  return dateTimeFormatter.format(new Date(iso))
}

export function formatWeekday(date: Date): string {
  return weekdayFormatter.format(date).replace(/^\w/, (c) => c.toUpperCase())
}

export function formatMonth(date: Date): string {
  return monthFormatter.format(date).replace(/^\w/, (c) => c.toUpperCase())
}

/** Convierte minutos a "h" y "min": 95 -> "1 h 35 min" */
export function formatMinutes(total: number | null | undefined): string {
  if (total === null || total === undefined || Number.isNaN(total)) return '—'
  const abs = Math.abs(total)
  const h = Math.floor(abs / 60)
  const m = Math.round(abs % 60)
  const sign = total < 0 ? '-' : ''
  if (h === 0) return `${sign}${m} min`
  if (m === 0) return `${sign}${h} h`
  return `${sign}${h} h ${m} min`
}

/** Convierte minutos a "HH:MM" para PDF/Excel: 95 -> "1:35" */
export function minutesToHm(total: number | null | undefined): string {
  if (total === null || total === undefined || Number.isNaN(total)) return '0:00'
  const abs = Math.abs(total)
  const h = Math.floor(abs / 60)
  const m = Math.round(abs % 60)
  const sign = total < 0 ? '-' : ''
  return `${sign}${h}:${String(m).padStart(2, '0')}`
}

/** Diferencia en minutos entre dos instantes (redondeo al minuto más próximo) */
export function diffMinutes(from: string | Date, to: string | Date): number {
  return Math.round(
    (new Date(to).getTime() - new Date(from).getTime()) / 60000,
  )
}

export function toLocalISO(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

/** Fecha de jornada (YYYY-MM-DD) de un instante, en Madrid. */
export function toMadridISO(date: Date): string {
  return isoDateFormatter.format(date)
}

/** Instante como lo pide un campo `datetime-local`, en Madrid: 2026-12-22T09:05 */
export function toMadridInput(iso: string | null | undefined): string {
  return iso ? isoMinuteFormatter.format(new Date(iso)).replace(' ', 'T') : ''
}

export function addDaysISO(iso: string, days: number): string {
  const date = new Date(`${iso}T00:00:00`)
  date.setDate(date.getDate() + days)
  return toLocalISO(date)
}

export function todayISO(): string {
  return toMadridISO(new Date())
}

export function monthBounds(month: Date): { start: string; end: string } {
  const start = new Date(month.getFullYear(), month.getMonth(), 1)
  const end = new Date(month.getFullYear(), month.getMonth() + 1, 0)
  return { start: toLocalISO(start), end: toLocalISO(end) }
}

/** Lunes de la semana de una fecha YYYY-MM-DD. */
export function startOfWeekISO(day: string): string {
  const date = new Date(`${day}T00:00:00`)
  date.setDate(date.getDate() - ((date.getDay() + 6) % 7))
  return toLocalISO(date)
}
