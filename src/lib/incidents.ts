import { diffMinutes, toMadridISO } from '@/lib/format'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'

/** Una jornada de un día anterior que quedó abierta (sin salida o en pausa). */
export interface OpenIncident {
  entry: ClockEntry
  daysOpen: number
}

/** Un turno de noche sigue abierto al día siguiente sin que nadie haya olvidado nada. */
const LONGEST_SHIFT_MINUTES = 16 * 60

/**
 * Rust no permite dos jornadas abiertas a la vez, así que como mucho hay una y es
 * la que devuelve `clock_state`.
 */
export function openIncident(
  entry: ClockEntry | null,
  now: Date,
): OpenIncident | null {
  const today = toMadridISO(now)
  if (!entry || entry.status === 'off' || entry.work_date >= today) return null
  if (diffMinutes(entry.clock_in, now) < LONGEST_SHIFT_MINUTES) return null
  return {
    entry,
    daysOpen: Math.round(diffMinutes(entry.work_date, today) / (60 * 24)),
  }
}
