import { diffMinutes } from '@/lib/format'
import type { Action } from '@/lib/bindings/Action'
import type { ClockState } from '@/lib/bindings/ClockState'
import type { Source } from '@/lib/bindings/Source'

export const EMPTY_CLOCK: ClockState = { entry: null, breaks: [] }

export const ACTION_LABELS: Record<Action, string> = {
  in: 'Entrada',
  break_start: 'Inicio de pausa',
  break_end: 'Fin de pausa',
  out: 'Salida',
}

export const SOURCE_LABELS: Record<Source, string> = {
  kiosk: 'Pantalla de fichar',
  app: 'Mi espacio',
  admin: 'Administración',
}

/**
 * Minutos netos. Con la jornada cerrada son los que guardó Rust; abierta, una
 * estimación hasta `now` con la misma cuenta: bruto menos pausas.
 */
export function workedMinutes({ entry, breaks }: ClockState, now: Date): number {
  if (!entry) return 0
  if (entry.total_minutes !== null) return entry.total_minutes
  const paused = breaks.reduce(
    (total, b) =>
      total + (b.ended_at ? b.duration_minutes : diffMinutes(b.started_at, now)),
    0,
  )
  return Math.max(diffMinutes(entry.clock_in, now) - paused, 0)
}
