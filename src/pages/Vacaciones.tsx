import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  CalendarRange,
  ChevronLeft,
  ChevronRight,
  Loader2,
  Plus,
} from 'lucide-react'
import { toast } from 'sonner'

import {
  cancelAbsence,
  errorMessage,
  listUsers,
  myAbsences,
  pendingAbsences,
  reviewAbsence,
  userAbsences,
} from '@/lib/api'
import { useAuthStore, isAdmin } from '@/stores/auth-store'
import {
  ABSENCE_TYPES,
  absenceMeta,
  formatDays,
  groupAbsences,
  vacationDayValue,
  type AbsenceGroup,
} from '@/lib/absences'
import { todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { useAttention } from '@/stores/attention'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { AbsenceCalendar } from '@/components/absences/AbsenceCalendar'
import { AbsenceDialog } from '@/components/absences/AbsenceDialog'
import { PendingAbsences } from '@/components/absences/PendingAbsences'
import type { AbsenceType } from '@/lib/bindings/AbsenceType'
import type { AbsenceYear } from '@/lib/bindings/AbsenceYear'
import type { Holiday } from '@/lib/bindings/Holiday'
import type { Profile } from '@/lib/bindings/Profile'

const EMPTY_YEAR: AbsenceYear = {
  days: [],
  balance: { allowance: 0, approved: 0, pending: 0, remaining: 0 },
}

export default function Vacaciones() {
  const profile = useAuthStore((s) => s.profile)
  const admin = isAdmin(profile?.role)

  const [year, setYear] = useState(() => new Date().getFullYear())
  const [{ days, balance }, setAbsences] = useState(EMPTY_YEAR)
  const [pending, setPending] = useState<Holiday[]>([])
  const [employees, setEmployees] = useState<Profile[]>([])
  const [targetId, setTargetId] = useState(profile?.id ?? null)
  const [loading, setLoading] = useState(true)
  const [dialogDate, setDialogDate] = useState<string | null>(null)
  const [busyGroupId, setBusyGroupId] = useState<string | null>(null)

  // Al cambiar deprisa de persona o de año, solo cuenta la última respuesta.
  const lastLoad = useRef(0)

  const load = useCallback(
    async (silent = false) => {
      if (!targetId) return
      const current = ++lastLoad.current
      if (!silent) setLoading(true)
      try {
        const [next, waiting] = await Promise.all([
          admin ? userAbsences(targetId, year) : myAbsences(year),
          admin ? pendingAbsences() : [],
        ])
        if (current !== lastLoad.current) return
        setAbsences(next)
        setPending(waiting)
      } catch (e) {
        toast.error('No se pudo cargar el calendario', { description: errorMessage(e) })
      } finally {
        if (current === lastLoad.current) setLoading(false)
      }
    },
    [admin, targetId, year],
  )

  useEffect(() => {
    void load()
  }, [load])

  useEffect(() => {
    if (!admin) return
    listUsers().then(setEmployees, (e: unknown) =>
      toast.error('No se pudo cargar la plantilla', { description: errorMessage(e) }),
    )
  }, [admin])

  const targetProfile = useMemo(() => {
    if (!targetId) return null
    return (
      employees.find((employee) => employee.id === targetId) ??
      (profile?.id === targetId ? profile : null)
    )
  }, [employees, profile, targetId])

  const festivos = useMemo(
    () => new Set(days.filter((row) => row.type === 'festivo').map((row) => row.holiday_date)),
    [days],
  )

  const targetRows = useMemo(() => days.filter((row) => row.user_id !== null), [days])

  const groups = useMemo(() => groupAbsences(targetRows), [targetRows])

  const { allowance, approved: approvedVacation, pending: pendingVacation, remaining } = balance

  const otherBreakdown = useMemo(() => {
    const map = new Map<AbsenceType, { approved: number; pending: number }>()

    for (const row of targetRows) {
      if (row.type === 'vacaciones' || row.type === 'festivo') continue
      const current = map.get(row.type) ?? { approved: 0, pending: 0 }
      if (row.status === 'aprobado') {
        current.approved += vacationDayValue(row)
      } else if (row.status === 'pendiente') {
        current.pending += vacationDayValue(row)
      }
      map.set(row.type, current)
    }

    return [...map.entries()]
      .map(([type, counts]) => ({ meta: absenceMeta(type), ...counts }))
      .sort((a, b) => a.meta.label.localeCompare(b.meta.label))
  }, [targetRows])

  const pendingGroups = useMemo(() => groupAbsences(pending), [pending])

  const dayGroups = useMemo(() => {
    if (!dialogDate) return []
    return groups.filter((group) =>
      group.rows.some((row) => row.holiday_date === dialogDate),
    )
  }, [groups, dialogDate])

  const displayName =
    targetProfile?.full_name || 'Empleado'
  const initials = displayName
    .split(' ')
    .map((word) => word[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()

  function nameFor(userId: string): string {
    const employee = employees.find((item) => item.id === userId)
    return employee?.full_name ?? 'Empleado'
  }

  const today = todayISO()
  const currentYear = Number(today.slice(0, 4))
  const initialDate = year === currentYear ? today : `${year}-01-01`
  const canCreate = admin || year >= currentYear

  const presentTypes = useMemo(
    () =>
      ABSENCE_TYPES.filter(
        (meta) =>
          meta.value !== 'festivo' &&
          targetRows.some(
            (row) => row.type === meta.value && row.status !== 'rechazado',
          ),
      ),
    [targetRows],
  )

  async function handleReview(
    group: AbsenceGroup,
    status: 'aprobado' | 'rechazado',
  ) {
    setBusyGroupId(group.groupId)
    try {
      const updated = await reviewAbsence(group.groupId, status)
      void useAttention.getState().refresh()
      toast.success(
        status === 'aprobado'
          ? 'Solicitud aprobada'
          : 'Solicitud rechazada',
        {
          description: `${formatDays(group.days)} ${
            group.days === 1 ? 'día' : 'días'
          } · ${updated} ${
            updated === 1 ? 'registro actualizado' : 'registros actualizados'
          }`,
        },
      )
      await load(true)
    } catch (e) {
      toast.error('No se pudo revisar la solicitud', {
        description: errorMessage(e),
      })
    } finally {
      setBusyGroupId(null)
    }
  }

  async function handleCancelGroup(groupId: string) {
    try {
      const removed = await cancelAbsence(groupId)
      toast.success('Ausencia eliminada', {
        description: `${removed} ${removed === 1 ? 'día retirado' : 'días retirados'}`,
      })
      setDialogDate(null)
      await load(true)
    } catch (e) {
      toast.error('No se pudo eliminar la ausencia', {
        description: errorMessage(e),
      })
    }
  }

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
            <CalendarRange className="size-7 text-primary" />
            Vacaciones y ausencias
          </h1>
          <p className="text-muted-foreground">
            {admin
              ? 'Calendario anual por persona: aprueba solicitudes, registra bajas y consulta saldos.'
              : 'Tu calendario anual: solicita vacaciones, permisos y formación.'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {admin && (
            <Select
              value={targetId ?? ''}
              onValueChange={(value) => {
                setTargetId(value)
                setDialogDate(null)
              }}
            >
              <SelectTrigger className="h-11 w-56">
                <SelectValue placeholder="Elige empleado" />
              </SelectTrigger>
              <SelectContent>
                {employees.map((employee) => (
                  <SelectItem key={employee.id} value={employee.id}>
                    {employee.active ? employee.full_name : `${employee.full_name} (de baja)`}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}

          <div className="flex h-11 items-center rounded-xl border bg-card p-1">
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setYear((value) => value - 1)}
              aria-label="Año anterior"
            >
              <ChevronLeft />
            </Button>
            <span className="w-14 text-center text-sm font-semibold tabular-nums">
              {year}
            </span>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setYear((value) => value + 1)}
              aria-label="Año siguiente"
            >
              <ChevronRight />
            </Button>
          </div>

          {canCreate && (
            <Button
              className="h-11 gap-1.5"
              onClick={() => setDialogDate(initialDate)}
            >
              <Plus className="size-4" />
              {admin ? 'Añadir ausencia' : 'Solicitar ausencia'}
            </Button>
          )}
        </div>
      </div>

      <Card>
        <CardContent className="flex flex-col gap-5 p-5 sm:p-6">
          <div className="flex flex-col gap-5 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex items-center gap-3">
              <div className="flex size-11 shrink-0 items-center justify-center rounded-full bg-secondary text-sm font-semibold">
                {initials}
              </div>
              <div>
                <p className="flex flex-wrap items-center gap-2 font-semibold">
                  {displayName}
                  {pendingVacation > 0 && (
                    <Badge
                      variant="secondary"
                      className="bg-amber-100 px-1.5 py-0 text-[10px] font-normal text-amber-800"
                    >
                      {formatDays(pendingVacation)} pendientes
                    </Badge>
                  )}
                </p>
                <p className="text-sm text-muted-foreground">
                  {formatDays(allowance)} días al año ·{' '}
                  <span className="font-medium text-foreground">
                    {formatDays(approvedVacation)} aprobados
                  </span>
                  {pendingVacation > 0 &&
                    ` · ${formatDays(pendingVacation)} pendientes`}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-6">
              <div>
                <p className="text-3xl font-bold tabular-nums">
                  {formatDays(remaining)}
                </p>
                <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
                  días disponibles
                </p>
              </div>
              <div className="hidden h-12 w-px bg-border sm:block" />
              <div className="space-y-1 text-sm text-muted-foreground">
                <p>
                  <span className="font-semibold text-foreground">
                    {formatDays(approvedVacation)}
                  </span>{' '}
                  aprobados
                </p>
                <p>
                  <span className="font-semibold text-amber-700">
                    {formatDays(pendingVacation)}
                  </span>{' '}
                  por aprobar
                </p>
              </div>
            </div>
          </div>

          <div className="border-t pt-3">
            <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
              Otras ausencias
            </p>
            {otherBreakdown.length === 0 ? (
              <p className="mt-1 text-sm text-muted-foreground">
                Sin otras ausencias registradas este año.
              </p>
            ) : (
              <div className="mt-2 flex flex-wrap gap-2">
                {otherBreakdown.map(({ meta, approved, pending }) => (
                  <span
                    key={meta.value}
                    className={cn(
                      'inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium',
                      meta.color,
                    )}
                  >
                    {meta.label}
                    <span className="tabular-nums">{formatDays(approved)}</span>
                    {pending > 0 && (
                      <span className="opacity-70">
                        (+{formatDays(pending)} pend.)
                      </span>
                    )}
                  </span>
                ))}
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      <PendingAbsences
        groups={pendingGroups}
        nameFor={nameFor}
        busyGroupId={busyGroupId}
        onReview={(group, status) => void handleReview(group, status)}
      />

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-4 text-xs text-muted-foreground">
          {presentTypes.map((meta) => (
            <span key={meta.value} className="flex items-center gap-1.5">
              <span className={cn('size-3 rounded-sm', meta.dot)} />
              {meta.short}
            </span>
          ))}
          {festivos.size > 0 && (
            <span className="flex items-center gap-1.5">
              <span className="size-3 rounded-sm bg-rose-50 ring-1 ring-rose-200 ring-inset" />
              Festivo
            </span>
          )}
          <span className="flex items-center gap-1.5">
            <span className="size-3 rounded-sm border border-dashed border-amber-400 bg-amber-50" />
            Pendiente
          </span>
          <span className="flex items-center gap-1.5">
            <span className="size-3 rounded-sm border border-rose-200 bg-rose-50" />
            Rechazada
          </span>
          <span className="flex items-center gap-1.5">
            <span className="size-3 rounded-sm ring-2 ring-primary/70" />
            Hoy
          </span>
        </div>
        <p className="text-xs text-muted-foreground">
          {admin
            ? 'Toca un día para gestionar ausencias.'
            : 'Toca un día para solicitar o revisar una ausencia.'}
        </p>
      </div>

      {loading ? (
        <div className="flex h-64 items-center justify-center gap-2 text-sm text-muted-foreground">
          <Loader2 className="size-5 animate-spin" />
          Cargando calendario…
        </div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-4">
          {Array.from({ length: 12 }, (_, month) => (
            <AbsenceCalendar
              key={month}
              year={year}
              month={month}
              entries={targetRows}
              festivos={festivos}
              today={today}
              onPick={setDialogDate}
            />
          ))}
        </div>
      )}

      <AbsenceDialog
        open={dialogDate !== null}
        date={dialogDate}
        target={
          targetProfile
            ? { id: targetProfile.id, name: displayName }
            : null
        }
        admin={admin}
        festivos={festivos}
        dayGroups={dayGroups}
        onClose={() => setDialogDate(null)}
        onSaved={() => void load(true)}
        onCancelGroup={handleCancelGroup}
      />
    </div>
  )
}
