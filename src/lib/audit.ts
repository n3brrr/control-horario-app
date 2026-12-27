import { formatDate, formatDateTime, formatMinutes } from '@/lib/format'
import type { AuditEntry } from '@/lib/bindings/AuditEntry'

type Row = Record<string, unknown>

const TABLES: Record<string, string> = {
  profiles: 'Empleado',
  clock_entries: 'Jornada',
  breaks: 'Pausa',
  holidays: 'Ausencia o festivo',
  correction_requests: 'Corrección',
  overtime_records: 'Horas extra',
  shifts: 'Turno',
  month_reviews: 'Revisión mensual',
  settings: 'Configuración',
  restore: 'Copia restaurada',
}

/** Campos que se enseñan, en este orden. El resto son identificadores internos. */
const FIELDS: Record<string, string> = {
  event: 'Suceso',
  backup_folder: 'Segunda carpeta de copias',
  autostart: 'Arranque automático',
  copied_at: 'Fecha de la copia',
  lost_punches: 'Fichajes perdidos',
  full_name: 'Nombre',
  role: 'Rol',
  user_code: 'Número',
  active: 'Activo',
  pin_changed: 'PIN cambiado',
  failed_attempts: 'Intentos fallidos',
  locked_until: 'Bloqueado hasta',
  vacation_days_year: 'Vacaciones al año',
  weekly_hours: 'Horas semanales',
  daily_hours: 'Horas diarias',
  flexible_hours: 'Horario flexible',
  overtime_enabled: 'Horas extra activadas',
  month: 'Mes',
  work_date: 'Fecha',
  holiday_date: 'Fecha',
  shift_date: 'Fecha',
  name: 'Concepto',
  half_day: 'Tramo',
  clock_in: 'Entrada',
  clock_out: 'Salida',
  requested_clock_in: 'Entrada pedida',
  requested_clock_out: 'Salida pedida',
  requested_break_minutes: 'Pausa pedida',
  started_at: 'Inicio',
  ended_at: 'Fin',
  start_time: 'Inicio',
  end_time: 'Fin',
  duration_minutes: 'Duración',
  break_minutes: 'Pausa',
  total_break_minutes: 'Pausas',
  total_minutes: 'Total',
  minutes: 'Duración',
  kind: 'Tipo',
  status: 'Estado',
  source: 'Origen',
  location: 'Ubicación',
  reason: 'Motivo',
  edit_reason: 'Motivo del cambio',
  review_note: 'Nota de revisión',
  comment: 'Comentario',
  note: 'Nota',
  notes: 'Notas',
}

const VALUES: Record<string, string> = {
  admin: 'Administrador',
  employee: 'Empleado',
  working: 'Trabajando',
  paused: 'En pausa',
  off: 'Terminada',
  pendiente: 'Pendiente',
  aprobado: 'Aprobado',
  rechazado: 'Rechazado',
  draft: 'Borrador',
  published: 'Publicado',
  kiosk: 'Pantalla de fichar',
  app: 'Mi espacio',
  none: 'Día completo',
  am: 'Mañana',
  pm: 'Tarde',
  extra: 'Hora extra',
  compensacion: 'Compensación',
  conforme: 'Conforme',
  no_conforme: 'No conforme',
  respuesta: 'Respuesta',
}

const FLAGS = new Set(['active', 'autostart', 'pin_changed', 'flexible_hours', 'overtime_enabled'])
/** Campos con valores fijos: en los textos libres, «app» es solo una palabra. */
const CODED = new Set(['role', 'status', 'source', 'half_day', 'kind'])

function show(field: string, value: unknown): string {
  if (value === null || value === undefined) return '—'
  if (FLAGS.has(field)) return value === 1 || value === true ? 'Sí' : 'No'
  if (field.endsWith('minutes')) return formatMinutes(Number(value))
  const text = String(value)
  if (field.endsWith('_date')) return formatDate(text)
  if (/^\d{4}-\d\d-\d\dT.*Z$/.test(text)) return formatDateTime(text)
  return CODED.has(field) ? (VALUES[text] ?? text) : text
}

export interface AuditChange {
  label: string
  before: string | null
  after: string | null
}

export interface AuditView {
  subject: string
  /** Empleado al que afecta, si la fila lo dice. */
  userId: string | null
  changes: AuditChange[]
}

/** Traduce una fila de auditoría: qué campos cambiaron, su valor anterior y el nuevo. */
export function describeAudit(entry: AuditEntry): AuditView {
  const before = entry.old_data === null ? null : (JSON.parse(entry.old_data) as Row)
  const after = entry.new_data === null ? null : (JSON.parse(entry.new_data) as Row)
  const changes = Object.entries(FIELDS)
    .filter(([field]) => {
      if (before && after) return (before[field] ?? null) !== (after[field] ?? null)
      return ((before ?? after)?.[field] ?? null) !== null
    })
    .map(([field, label]) => ({
      label,
      before: before && show(field, before[field]),
      after: after && show(field, after[field]),
    }))
  const row = after ?? before
  const owner = entry.table_name === 'profiles' ? row?.id : row?.user_id
  return {
    subject: TABLES[entry.table_name] ?? entry.table_name,
    userId: typeof owner === 'string' ? owner : null,
    changes,
  }
}
