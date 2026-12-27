import { invoke, isTauri } from '@tauri-apps/api/core'

import type { AbsenceYear } from '@/lib/bindings/AbsenceYear'
import type { Action } from '@/lib/bindings/Action'
import type { AppError } from '@/lib/bindings/AppError'
import type { AppStatus } from '@/lib/bindings/AppStatus'
import type { Attention } from '@/lib/bindings/Attention'
import type { AuditPage } from '@/lib/bindings/AuditPage'
import type { BackupPreview } from '@/lib/bindings/BackupPreview'
import type { BackupStatus } from '@/lib/bindings/BackupStatus'
import type { ChainReport } from '@/lib/bindings/ChainReport'
import type { ClockAlert } from '@/lib/bindings/ClockAlert'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'
import type { ClockState } from '@/lib/bindings/ClockState'
import type { CopyResult } from '@/lib/bindings/CopyResult'
import type { Correction } from '@/lib/bindings/Correction'
import type { Decision } from '@/lib/bindings/Decision'
import type { EntryEdit } from '@/lib/bindings/EntryEdit'
import type { ErrorCode } from '@/lib/bindings/ErrorCode'
import type { ExtraHours } from '@/lib/bindings/ExtraHours'
import type { Holiday } from '@/lib/bindings/Holiday'
import type { LoginHint } from '@/lib/bindings/LoginHint'
import type { MonthAnswer } from '@/lib/bindings/MonthAnswer'
import type { MonthOverview } from '@/lib/bindings/MonthOverview'
import type { MonthSummary } from '@/lib/bindings/MonthSummary'
import type { NewAbsence } from '@/lib/bindings/NewAbsence'
import type { NewCorrection } from '@/lib/bindings/NewCorrection'
import type { NewUser } from '@/lib/bindings/NewUser'
import type { OvertimeKind } from '@/lib/bindings/OvertimeKind'
import type { OvertimeRecord } from '@/lib/bindings/OvertimeRecord'
import type { OvertimeSummary } from '@/lib/bindings/OvertimeSummary'
import type { PendingCorrection } from '@/lib/bindings/PendingCorrection'
import type { PendingOvertime } from '@/lib/bindings/PendingOvertime'
import type { Profile } from '@/lib/bindings/Profile'
import type { Report } from '@/lib/bindings/Report'
import type { Role } from '@/lib/bindings/Role'
import type { SessionInfo } from '@/lib/bindings/SessionInfo'
import type { SessionKind } from '@/lib/bindings/SessionKind'
import type { Setup } from '@/lib/bindings/Setup'
import type { SheetFormat } from '@/lib/bindings/SheetFormat'
import type { Shift } from '@/lib/bindings/Shift'
import type { ShiftAdherence } from '@/lib/bindings/ShiftAdherence'
import type { ShiftInput } from '@/lib/bindings/ShiftInput'
import type { TeamMember } from '@/lib/bindings/TeamMember'
import type { UserSettings } from '@/lib/bindings/UserSettings'
import type { WeeklyExcess } from '@/lib/bindings/WeeklyExcess'
import type { WorkRecord } from '@/lib/bindings/WorkRecord'

/** Error de un comando de Rust. `message` ya viene listo para mostrar. */
export class ApiError extends Error {
  readonly code: ErrorCode

  constructor({ code, message }: AppError) {
    super(message)
    this.name = 'ApiError'
    this.code = code
  }
}

function isAppError(value: unknown): value is AppError {
  return (
    typeof value === 'object' &&
    value !== null &&
    'code' in value &&
    'message' in value
  )
}

let onSessionLost = () => {}

/** Qué hacer cuando Rust responde que la sesión ha terminado. */
export function setSessionLostHandler(handler: () => void) {
  onSessionLost = handler
}

/** Texto de un error para enseñarlo tal cual. */
export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** Único punto de la interfaz que llama a Rust. */
async function call<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (error) {
    if (isAppError(error)) {
      if (error.code === 'unauthenticated') onSessionLost()
      throw new ApiError(error)
    }
    throw error instanceof Error ? error : new Error(String(error))
  }
}

export const isDesktop = isTauri()

export function appStatus(): Promise<AppStatus> {
  return call('app_status')
}

// Primer arranque y acceso

export const newRecoveryCode = () => call<string>('new_recovery_code')

export const setupFirstAdmin = (setup: Setup) =>
  call<null>('setup_first_admin', { setup })

export const lookupCode = (code: number) =>
  call<LoginHint>('lookup_code', { code })

export const login = (code: number, pin: string, kind: SessionKind) =>
  call<SessionInfo>('login', { code, pin, kind })

export const logout = () => call<null>('logout')

export const mySession = () => call<SessionInfo>('my_session')

export const changeOwnPin = (currentPin: string, newPin: string) =>
  call<null>('change_own_pin', { currentPin, newPin })

interface Recovery {
  code: number
  recoveryCode: string
  newPin: string
}

/** Comprueba el código de recuperación sin gastarlo. */
export const checkRecovery = (recovery: Recovery) => call<void>('check_recovery', { ...recovery })

export const recoverAdmin = (recovery: Recovery, nextCode: string) =>
  call<void>('recover_admin', { ...recovery, nextCode })

export const closeApp = (code: number, pin: string) =>
  call<null>('close_app', { code, pin })

/** Pide cerrar la ventana. Si hay un administrador, Rust pide antes su PIN. */
export const requestClose = () => call<null>('request_close')

// Fichaje

export const clockState = () => call<ClockState>('clock_state')

/** Una llamada por pulsación: el identificador impide aplicarla dos veces. */
export const punch = (action: Action) =>
  call<ClockState>('punch', { action, clientId: crypto.randomUUID() })

/** Jornadas propias entre dos fechas `YYYY-MM-DD`, ambas incluidas. */
export const myEntries = (from: string, to: string) =>
  call<ClockEntry[]>('my_entries', { from, to })

// Correcciones y edición de jornadas

export const requestCorrection = (correction: NewCorrection) =>
  call<Correction>('request_correction', { correction })

export const myCorrections = () => call<Correction[]>('my_corrections')

export const pendingCorrections = () => call<PendingCorrection[]>('pending_corrections')

export const reviewCorrection = (id: string, decision: Decision, note: string) =>
  call<Correction>('review_correction', { id, decision, note })

interface EntryFilter {
  userId?: string
  from?: string
  to?: string
}

/** Jornadas de la plantilla, de la más reciente a la más antigua. Devuelve 500 como mucho. */
export const listEntries = (filter: EntryFilter) =>
  call<ClockEntry[]>('list_entries', { ...filter })

export const editEntry = (id: string, edit: EntryEdit) =>
  call<ClockEntry>('edit_entry', { id, edit })

// Ausencias y festivos

export const myAbsences = (year: number) => call<AbsenceYear>('my_absences', { year })

/** Solicitud propia. Devuelve el identificador del grupo de días. */
export const requestAbsence = (absence: NewAbsence) =>
  call<string>('request_absence', { absence })

/** Retira una ausencia completa y devuelve cuántos días tenía. */
export const cancelAbsence = (groupId: string) => call<number>('cancel_absence', { groupId })

export const userAbsences = (userId: string, year: number) =>
  call<AbsenceYear>('user_absences', { userId, year })

export const teamAbsences = (from: string, to: string) =>
  call<Holiday[]>('team_absences', { from, to })

export const pendingAbsences = () => call<Holiday[]>('pending_absences')

/** Alta del administrador, ya aprobada. */
export const registerAbsence = (userId: string, absence: NewAbsence) =>
  call<string>('register_absence', { userId, absence })

export const reviewAbsence = (groupId: string, decision: Decision) =>
  call<number>('review_absence', { groupId, decision })

export const addPublicHoliday = (date: string, name: string) =>
  call<null>('add_public_holiday', { date, name })

export const removePublicHoliday = (id: string) => call<null>('remove_public_holiday', { id })

// Horas extra

export const myOvertime = () => call<OvertimeSummary>('my_overtime')

export const requestOvertime = (hours: ExtraHours) =>
  call<OvertimeRecord>('request_overtime', { hours })

export const pendingOvertime = () => call<PendingOvertime[]>('pending_overtime')

export const reviewOvertime = (id: string, decision: Decision) =>
  call<OvertimeRecord>('review_overtime', { id, decision })

/** Alta del administrador, ya aprobada. */
export const registerOvertime = (userId: string, kind: OvertimeKind, hours: ExtraHours) =>
  call<OvertimeRecord>('register_overtime', { userId, kind, hours })

/** Semanas por encima de la jornada de cada persona, sin lo que ya consta como extra. */
export const weeklyExcess = () => call<WeeklyExcess[]>('weekly_excess')

// Turnos

/** Turnos propios publicados entre dos fechas. */
export const myShifts = (from: string, to: string) => call<Shift[]>('my_shifts', { from, to })

export const listShifts = (from: string, to: string) =>
  call<Shift[]>('list_shifts', { from, to })

/** Sin `id` crea el turno; con él, lo cambia. */
export const saveShift = (id: string | null, shift: ShiftInput) =>
  call<Shift>('save_shift', { id, shift })

export const deleteShift = (id: string) => call<null>('delete_shift', { id })

/** Copia la semana anterior como borradores. */
export const copyWeek = (weekStart: string) => call<CopyResult>('copy_week', { weekStart })

/** Publica los borradores de la semana y devuelve cuántos eran. */
export const publishWeek = (weekStart: string) => call<number>('publish_week', { weekStart })

export const weekAdherence = (weekStart: string) =>
  call<ShiftAdherence[]>('week_adherence', { weekStart })

// Revisión mensual. Los meses son `2026-11`.

/** Meses propios terminados que faltan por revisar. También con la sesión de fichar. */
export const myMonthsToReview = () => call<string[]>('my_months_to_review')

export const myMonth = (month: string) => call<MonthSummary>('my_month', { month })

export const reviewMyMonth = (answer: MonthAnswer) =>
  call<MonthSummary>('review_my_month', { answer })

export const loadMonth = (userId: string, month: string) =>
  call<MonthSummary>('load_month', { userId, month })

export const monthsOverview = (month: string) =>
  call<MonthOverview[]>('months_overview', { month })

/** Responde a un «No conforme» y lo cierra. */
export const answerMonth = (userId: string, month: string, comment: string) =>
  call<MonthSummary>('answer_month', { userId, month, comment })

// Informes y registro anual

export interface ReportFilter {
  from: string
  to: string
  /** Sin él, toda la plantilla. */
  userId?: string
}

export const loadReport = (filter: ReportFilter) => call<Report>('load_report', { ...filter })

export const loadWorkRecord = (userId: string, year: number) =>
  call<WorkRecord>('load_work_record', { userId, year })

export const myWorkRecord = (year: number) => call<WorkRecord>('my_work_record', { year })

// Rust pregunta dónde guardar. Devuelven la ruta, o `null` si la persona cancela.

export const exportReport = (filter: ReportFilter, format: SheetFormat) =>
  call<string | null>('export_report', { ...filter, format })

export const exportWorkRecord = (userId: string, year: number) =>
  call<string | null>('export_work_record', { userId, year })

export const exportMyWorkRecord = (year: number) =>
  call<string | null>('export_my_work_record', { year })

export const savePdf = (bytes: Uint8Array, suggestedName: string) =>
  call<string | null>('save_export', { bytes: Array.from(bytes), suggestedName })

// Copias de seguridad

export const backupStatus = () => call<BackupStatus>('backup_status')

export const backUpNow = () => call<BackupStatus>('back_up_now')

/** Rust pregunta por la carpeta. Devuelve la ruta, o `null` si la persona cancela. */
export const chooseBackupFolder = () => call<string | null>('choose_backup_folder')

/** Base de datos, un CSV por tabla y un manifiesto. Devuelve la carpeta creada. */
export const exportEverything = () => call<string | null>('export_everything')

export const listBackups = () => call<string[]>('list_backups')

/** Comprueba una copia de este PC o, sin nombre, la que elija la persona. No cambia nada. */
export const chooseBackup = (name?: string) =>
  call<BackupPreview | null>('choose_backup', { name })

/** Sustituye los datos por la última copia elegida y termina la sesión. */
export const restoreBackup = (code: number, pin: string) =>
  call<null>('restore_backup', { code, pin })

// Este PC

export const autostartEnabled = () => call<boolean>('autostart_enabled')

export const setAutostart = (enabled: boolean) => call<null>('set_autostart', { enabled })

// Auditoría

/** Página de 50 cambios, de lo más reciente a lo más antiguo. La primera es la 0. */
export const auditPage = (page: number) => call<AuditPage>('audit_page', { page })

/** Comprueba que nadie haya alterado los fichajes ni la auditoría. */
export const verifyRecords = () => call<ChainReport>('verify_records')

// Administración

export const teamStatus = () => call<TeamMember[]>('team_status')

export const clockAlerts = () => call<ClockAlert[]>('clock_alerts')

/** Lo que espera al administrador. No renueva la sesión. */
export const attention = () => call<Attention>('attention')

export const listUsers = () => call<Profile[]>('list_users')

export const createUser = (user: NewUser) =>
  call<Profile>('create_user', { user })

export const updateUser = (userId: string, settings: UserSettings) =>
  call<Profile>('update_user', { userId, settings })

export const setUserActive = (userId: string, active: boolean) =>
  call<Profile>('set_user_active', { userId, active })

export const setUserRole = (userId: string, role: Role, pin: string) =>
  call<Profile>('set_user_role', { userId, role, pin })

export const setUserPin = (userId: string, pin: string) =>
  call<Profile>('set_user_pin', { userId, pin })
