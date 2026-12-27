import type { AbsenceType } from '@/lib/bindings/AbsenceType'
import type { Holiday } from '@/lib/bindings/Holiday'
import type { RequestStatus } from '@/lib/bindings/RequestStatus'

export interface AbsenceTypeMeta {
  value: AbsenceType
  label: string
  short: string
  color: string
  dot: string
  countsAsVacation: boolean
  employeeCanRequest: boolean
  requiresJustification: boolean
  /** Los fines de semana y festivos forman parte de la ausencia. */
  includesNonWorkingDays: boolean
}

export const ABSENCE_TYPES: AbsenceTypeMeta[] = [
  {
    value: 'vacaciones',
    label: 'Vacaciones',
    short: 'Vacaciones',
    color: 'bg-primary text-primary-foreground',
    dot: 'bg-primary',
    countsAsVacation: true,
    employeeCanRequest: true,
    requiresJustification: false,
    includesNonWorkingDays: false,
  },
  {
    value: 'baja',
    label: 'Baja médica',
    short: 'Baja',
    color: 'bg-rose-100 text-rose-700',
    dot: 'bg-rose-500',
    countsAsVacation: false,
    employeeCanRequest: false,
    requiresJustification: true,
    includesNonWorkingDays: true,
  },
  {
    value: 'permiso_retribuido',
    label: 'Permiso retribuido',
    short: 'Permiso',
    color: 'bg-sky-100 text-sky-700',
    dot: 'bg-sky-500',
    countsAsVacation: false,
    employeeCanRequest: true,
    requiresJustification: true,
    includesNonWorkingDays: false,
  },
  {
    value: 'asuntos_propios',
    label: 'Asuntos propios',
    short: 'Asuntos',
    color: 'bg-amber-100 text-amber-800',
    dot: 'bg-amber-500',
    countsAsVacation: false,
    employeeCanRequest: true,
    requiresJustification: false,
    includesNonWorkingDays: false,
  },
  {
    value: 'formacion',
    label: 'Formación',
    short: 'Formación',
    color: 'bg-violet-100 text-violet-700',
    dot: 'bg-violet-500',
    countsAsVacation: false,
    employeeCanRequest: true,
    requiresJustification: false,
    includesNonWorkingDays: false,
  },
  {
    value: 'maternidad_paternidad',
    label: 'Maternidad / paternidad',
    short: 'Maternidad',
    color: 'bg-pink-100 text-pink-700',
    dot: 'bg-pink-500',
    countsAsVacation: false,
    employeeCanRequest: false,
    requiresJustification: true,
    includesNonWorkingDays: true,
  },
  {
    value: 'ausencia_injustificada',
    label: 'Ausencia injustificada',
    short: 'Injustificada',
    color: 'bg-slate-200 text-slate-700',
    dot: 'bg-slate-500',
    countsAsVacation: false,
    employeeCanRequest: false,
    requiresJustification: true,
    includesNonWorkingDays: true,
  },
  {
    value: 'festivo',
    label: 'Festivo',
    short: 'Festivo',
    color: 'bg-red-100 text-red-700',
    dot: 'bg-red-400',
    countsAsVacation: false,
    employeeCanRequest: false,
    requiresJustification: false,
    includesNonWorkingDays: true,
  },
]

export const REQUESTABLE_TYPES = ABSENCE_TYPES.filter(
  (meta) => meta.value !== 'festivo',
)
export const EMPLOYEE_REQUESTABLE_TYPES = ABSENCE_TYPES.filter(
  (meta) => meta.employeeCanRequest,
)

const FALLBACK_META: AbsenceTypeMeta = {
  value: 'ausencia_injustificada',
  label: 'Ausencia',
  short: 'Ausencia',
  color: 'bg-slate-100 text-slate-700',
  dot: 'bg-slate-400',
  countsAsVacation: false,
  employeeCanRequest: false,
  requiresJustification: false,
  includesNonWorkingDays: false,
}

export function absenceMeta(type: AbsenceType): AbsenceTypeMeta {
  return ABSENCE_TYPES.find((meta) => meta.value === type) ?? FALLBACK_META
}

/** Días que consume una fila: 1 completo, 0,5 medio día. */
export function vacationDayValue(row: Pick<Holiday, 'half_day'>): number {
  return row.half_day === 'none' ? 1 : 0.5
}

/** Formatea días con coma decimal española: 21.5 -> "21,5". */
export function formatDays(value: number): string {
  return Number.isInteger(value) ? String(value) : value.toFixed(1).replace('.', ',')
}

export interface AbsenceGroup {
  groupId: string
  userId: string
  type: AbsenceType
  status: RequestStatus
  startDate: string
  endDate: string
  days: number
  note: string | null
  rows: Holiday[]
}

/** Junta los días de cada solicitud. Los festivos no tienen grupo y se descartan. */
export function groupAbsences(rows: Holiday[]): AbsenceGroup[] {
  const map = new Map<string, Holiday[]>()

  for (const row of rows) {
    if (row.group_id === null) continue
    const list = map.get(row.group_id) ?? []
    list.push(row)
    map.set(row.group_id, list)
  }

  return [...map.entries()]
    .map(([groupId, list]) => {
      const sorted = [...list].sort((a, b) =>
        a.holiday_date.localeCompare(b.holiday_date),
      )
      const first = sorted[0]
      return {
        groupId,
        userId: first.user_id as string,
        type: first.type,
        status: first.status,
        startDate: first.holiday_date,
        endDate: sorted[sorted.length - 1].holiday_date,
        days: sorted.reduce((acc, row) => acc + vacationDayValue(row), 0),
        note: first.note,
        rows: sorted,
      }
    })
    .sort((a, b) => b.startDate.localeCompare(a.startDate))
}

function eachDate(start: string, end: string): string[] {
  const dates: string[] = []
  const cursor = new Date(`${start}T00:00:00`)
  const last = new Date(`${end}T00:00:00`)

  while (cursor <= last) {
    dates.push(
      `${cursor.getFullYear()}-${String(cursor.getMonth() + 1).padStart(2, '0')}-${String(
        cursor.getDate(),
      ).padStart(2, '0')}`,
    )
    cursor.setDate(cursor.getDate() + 1)
  }

  return dates
}

/**
 * Fechas que se van a registrar, descontando fines de semana y festivos
 * salvo que el tipo los incluya o el admin marque la casilla.
 */
export function listAbsenceDates(
  start: string,
  end: string,
  type: AbsenceType,
  festivos: Set<string>,
  includeWeekends = false,
): string[] {
  if (!start || !end || end < start) return []
  const meta = absenceMeta(type)
  const skipNonWorking = !includeWeekends && !meta.includesNonWorkingDays

  return eachDate(start, end).filter((iso) => {
    if (!skipNonWorking) return true
    const day = new Date(`${iso}T00:00:00`).getDay()
    if (day === 0 || day === 6) return false
    return !festivos.has(iso)
  })
}
