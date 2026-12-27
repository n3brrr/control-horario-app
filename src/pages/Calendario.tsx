import { useCallback, useEffect, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import {
  CalendarDays,
  CalendarRange,
  ChevronLeft,
  ChevronRight,
  Plus,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'

import {
  addPublicHoliday,
  errorMessage,
  listUsers,
  myAbsences,
  removePublicHoliday,
  teamAbsences,
} from '@/lib/api'
import { useAuthStore, isAdmin } from '@/stores/auth-store'
import {
  ABSENCE_TYPES,
  absenceMeta,
  formatDays,
} from '@/lib/absences'
import { formatDate, formatMonth, monthBounds, toLocalISO, todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { Holiday } from '@/lib/bindings/Holiday'
import type { Profile } from '@/lib/bindings/Profile'
import type { VacationBalance } from '@/lib/bindings/VacationBalance'

const WEEKDAYS = ['L', 'M', 'X', 'J', 'V', 'S', 'D']

export default function Calendario() {
  const profile = useAuthStore((s) => s.profile)
  const admin = isAdmin(profile?.role)

  const [monthStart, setMonthStart] = useState(
    () => new Date(new Date().getFullYear(), new Date().getMonth(), 1),
  )
  const [holidays, setHolidays] = useState<Holiday[]>([])
  const [balance, setBalance] = useState<VacationBalance | null>(null)
  const [employees, setEmployees] = useState<Profile[]>([])
  const [dialogOpen, setDialogOpen] = useState(false)
  const [selectedDate, setSelectedDate] = useState<string | null>(null)
  const [newName, setNewName] = useState('')
  const [saving, setSaving] = useState(false)

  // Al pasar meses deprisa, solo cuenta la última respuesta.
  const lastLoad = useRef(0)

  const load = useCallback(async () => {
    const current = ++lastLoad.current
    const { start, end } = monthBounds(monthStart)
    try {
      const [mine, team] = await Promise.all([
        myAbsences(monthStart.getFullYear()),
        admin ? teamAbsences(start, end) : null,
      ])
      if (current !== lastLoad.current) return
      setBalance(mine.balance)
      setHolidays(
        team ?? mine.days.filter((day) => day.holiday_date >= start && day.holiday_date <= end),
      )
    } catch (e) {
      toast.error('No se pudo cargar el calendario', { description: errorMessage(e) })
    }
  }, [admin, monthStart])

  useEffect(() => {
    void load()
  }, [load])

  useEffect(() => {
    if (!admin) return
    listUsers().then(setEmployees, (e: unknown) =>
      toast.error('No se pudo cargar la plantilla', { description: errorMessage(e) }),
    )
  }, [admin])

  const presentTypes = ABSENCE_TYPES.filter(
    (meta) =>
      meta.value !== 'festivo' &&
      holidays.some(
        (holiday) =>
          holiday.type === meta.value && holiday.status !== 'rechazado',
      ),
  )

  const hasFestivo = holidays.some(
    (holiday) => holiday.type === 'festivo',
  )

  const marksFor = (iso: string) => {
    const entries = holidays.filter(
      (holiday) => holiday.holiday_date === iso,
    )
    const festivo = entries.find((holiday) => holiday.type === 'festivo') ?? null
    const mineRows = entries.filter(
      (holiday) => holiday.user_id === profile?.id,
    )
    const approvedMine =
      mineRows.find((holiday) => holiday.status === 'aprobado') ?? null
    const pendingMine =
      mineRows.find((holiday) => holiday.status === 'pendiente') ?? null
    const rejectedMine =
      !approvedMine && !pendingMine
        ? (mineRows.find((holiday) => holiday.status === 'rechazado') ?? null)
        : null
    const main = approvedMine ?? pendingMine ?? null
    const others = entries.filter(
      (holiday) =>
        holiday.user_id !== profile?.id &&
        holiday.type !== 'festivo' &&
        holiday.status !== 'rechazado',
    )
    const otherMarks = [
      ...new Map(
        others.map((holiday) => [
          `${holiday.user_id}-${holiday.type}`,
          holiday,
        ]),
      ).values(),
    ]
    return {
      festivo,
      mineRows,
      approvedMine,
      pendingMine,
      rejectedMine,
      main,
      otherMarks,
    }
  }

  const year = monthStart.getFullYear()
  const m = monthStart.getMonth()
  const firstWeekday = (new Date(year, m, 1).getDay() + 6) % 7
  const daysInMonth = new Date(year, m + 1, 0).getDate()
  const cells: (Date | null)[] = [
    ...Array.from({ length: firstWeekday }, () => null),
    ...Array.from({ length: daysInMonth }, (_, i) => new Date(year, m, i + 1)),
  ]
  const today = todayISO()

  const days = (value: number | null | undefined) => (value == null ? '—' : formatDays(value))

  async function handleAdd() {
    if (!selectedDate) return
    setSaving(true)
    try {
      await addPublicHoliday(selectedDate, newName)
    } catch (e) {
      toast.error('No se pudo guardar el festivo', { description: errorMessage(e) })
      return
    } finally {
      setSaving(false)
    }
    toast.success('Festivo añadido')
    setNewName('')
    setSelectedDate(null)
    setDialogOpen(false)
    void load()
  }

  async function handleDelete(id: string) {
    try {
      await removePublicHoliday(id)
    } catch (e) {
      toast.error('No se pudo eliminar el festivo', { description: errorMessage(e) })
      return
    }
    toast.success('Festivo eliminado')
    void load()
  }

  const selectedEntries = selectedDate
    ? holidays.filter(
        (holiday) => holiday.holiday_date === selectedDate,
      )
    : []

  const employeeName = (id: string | null) =>
    employees.find((employee) => employee.id === id)?.full_name ?? '—'

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
            <CalendarDays className="size-7 text-primary" />
            Calendario
          </h1>
          <p className="text-muted-foreground">
            {admin
              ? 'Festivos, vacaciones y ausencias del equipo — toca un día para añadir festivos'
              : 'Festivos, tus vacaciones y ausencias — gestiona las solicitudes desde Vacaciones y ausencias'}
          </p>
        </div>
        <Button asChild variant="outline" className="h-11 gap-2">
          <Link to="/vacaciones">
            <CalendarRange className="size-4" />
            Gestionar ausencias
          </Link>
        </Button>
      </div>

      <div className="grid gap-4 sm:grid-cols-3">
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">Tus vacaciones de {year}</p>
            <p className="mt-1 text-3xl font-bold tabular-nums">
              {days(balance?.allowance)}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">Aprobados y pendientes</p>
            <p className="mt-1 text-3xl font-bold text-sky-600 tabular-nums">
              {days(balance && balance.approved + balance.pending)}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">Días disponibles</p>
            <p className="mt-1 text-3xl font-bold text-emerald-600 tabular-nums">
              {days(balance?.remaining)}
            </p>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0 pb-4">
          <CardTitle className="flex items-center gap-2 text-lg">
            <CalendarDays className="size-5 text-primary" />
            {formatMonth(monthStart)}
          </CardTitle>
          <div className="flex gap-2">
            <Button
              variant="outline"
              size="icon"
              aria-label="Mes anterior"
              onClick={() =>
                setMonthStart((p) => new Date(p.getFullYear(), p.getMonth() - 1, 1))
              }
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="outline"
              size="icon"
              aria-label="Mes siguiente"
              onClick={() =>
                setMonthStart((p) => new Date(p.getFullYear(), p.getMonth() + 1, 1))
              }
            >
              <ChevronRight />
            </Button>
          </div>
        </CardHeader>
        <CardContent>
          <div className="mb-4 flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
            {presentTypes.map((meta) => (
              <span key={meta.value} className="flex items-center gap-1.5">
                <span className={cn('size-3 rounded', meta.dot)} />
                {meta.short}
              </span>
            ))}
            {hasFestivo && (
              <span className="flex items-center gap-1.5">
                <span className="size-3 rounded bg-red-100" /> Festivo
              </span>
            )}
            <span className="flex items-center gap-1.5">
              <span className="size-3 rounded border border-dashed border-amber-400 bg-amber-50" />{' '}
              Pendiente de aprobación
            </span>
            <span className="flex items-center gap-1.5">
              <span className="size-3 rounded border border-rose-200 bg-rose-50" />{' '}
              Rechazada
            </span>
            {admin && (
              <span className="flex items-center gap-1.5">
                <span className="size-3 rounded-full bg-slate-400" /> Puntos: equipo
              </span>
            )}
            <span className="flex items-center gap-1.5">
              <span className="size-3 rounded ring-2 ring-primary" /> Hoy
            </span>
          </div>

          <div className="grid grid-cols-7 gap-1">
            {WEEKDAYS.map((d) => (
              <div
                key={d}
                className="pb-2 text-center text-xs font-semibold text-muted-foreground"
              >
                {d}
              </div>
            ))}
            {cells.map((cell, i) => {
              if (!cell) return <div key={`empty-${i}`} />
              const iso = toLocalISO(cell)
              const {
                festivo,
                mineRows,
                approvedMine,
                pendingMine,
                rejectedMine,
                main,
                otherMarks,
              } = marksFor(iso)
              const isToday = iso === today
              const weekend = cell.getDay() === 0 || cell.getDay() === 6
              const mainMeta = main ? absenceMeta(main.type) : null
              const halves = mineRows
                .filter((holiday) => holiday.status !== 'rechazado')
                .map((holiday) => holiday.half_day)
                .filter((half) => half !== 'none')

              return (
                <button
                  key={iso}
                  type="button"
                  disabled={!admin}
                  onClick={() => {
                    setSelectedDate(iso)
                    setNewName('')
                    setDialogOpen(true)
                  }}
                  className={cn(
                    'relative flex aspect-square flex-col items-center justify-center rounded-lg text-sm tabular-nums transition-colors',
                    approvedMine && mainMeta?.color,
                    approvedMine && 'font-semibold shadow-sm',
                    !approvedMine &&
                      pendingMine &&
                      'border border-dashed border-amber-400 bg-amber-50 font-semibold text-amber-700',
                    !approvedMine &&
                      !pendingMine &&
                      rejectedMine &&
                      'border border-rose-200 bg-rose-50 text-rose-600',
                    !main && festivo && 'bg-rose-50 font-medium text-rose-600',
                    !main && !festivo && 'hover:bg-accent',
                    !main && !festivo && weekend && 'text-muted-foreground',
                    isToday && 'ring-2 ring-primary',
                  )}
                >
                  {cell.getDate()}
                  {halves.length > 0 && (
                    <span className="text-[9px] font-semibold tracking-wide">
                      {halves.includes('am') && halves.includes('pm')
                        ? 'AM·PM'
                        : halves[0].toUpperCase()}
                    </span>
                  )}
                  {otherMarks.length > 0 && (
                    <span className="mt-0.5 flex items-center gap-0.5">
                      {otherMarks.slice(0, 3).map((holiday) => (
                        <span
                          key={holiday.id}
                          className={cn(
                            'size-1.5 rounded-full',
                            absenceMeta(holiday.type).dot,
                            holiday.status === 'pendiente' && 'opacity-60',
                          )}
                        />
                      ))}
                      {otherMarks.length > 3 && (
                        <span className="text-[9px] leading-none">
                          +{otherMarks.length - 3}
                        </span>
                      )}
                    </span>
                  )}
                </button>
              )
            })}
          </div>
        </CardContent>
      </Card>

      <Dialog
        open={dialogOpen}
        onOpenChange={(open) => {
          setDialogOpen(open)
          if (!open) setSelectedDate(null)
        }}
      >
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>
              {selectedDate ? formatDate(selectedDate) : ''}
            </DialogTitle>
            <DialogDescription>
              Consulta las ausencias del día y añade o elimina festivos. Las
              vacaciones y permisos se gestionan en «Vacaciones y ausencias».
            </DialogDescription>
          </DialogHeader>

          {selectedEntries.length > 0 && (
            <div className="space-y-2">
              {selectedEntries.map((holiday) => {
                const meta = absenceMeta(holiday.type)
                return (
                  <div
                    key={holiday.id}
                    className="flex items-center justify-between gap-2 rounded-lg bg-muted/50 px-3 py-2"
                  >
                    <div className="min-w-0">
                      <p className="flex flex-wrap items-center gap-2 truncate font-medium">
                        <span
                          className={cn('size-2 rounded-full', meta.dot)}
                        />
                        {holiday.name}
                        <Badge
                          variant="secondary"
                          className={cn(
                            'px-1.5 py-0 text-[10px] font-normal',
                            meta.color,
                          )}
                        >
                          {meta.label}
                        </Badge>
                        {holiday.half_day !== 'none' && (
                          <Badge
                            variant="outline"
                            className="px-1.5 py-0 text-[10px] font-normal"
                          >
                            {holiday.half_day === 'am' ? 'Mañana' : 'Tarde'}
                          </Badge>
                        )}
                        {holiday.type !== 'festivo' &&
                          holiday.status !== 'aprobado' && (
                            <Badge
                              variant="outline"
                              className={cn(
                                'px-1.5 py-0 text-[10px] font-normal',
                                holiday.status === 'pendiente'
                                  ? 'border-amber-300 text-amber-700'
                                  : 'border-rose-300 text-rose-600',
                              )}
                            >
                              {holiday.status === 'pendiente'
                                ? 'Pendiente'
                                : 'Rechazada'}
                            </Badge>
                          )}
                      </p>
                      {holiday.user_id && (
                        <p className="text-xs text-muted-foreground">
                          {employeeName(holiday.user_id)}
                        </p>
                      )}
                    </div>
                    {holiday.type === 'festivo' && (
                      <Button
                        variant="ghost"
                        size="icon"
                        onClick={() => void handleDelete(holiday.id)}
                        aria-label="Eliminar festivo"
                      >
                        <Trash2 className="size-4 text-red-500" />
                      </Button>
                    )}
                  </div>
                )
              })}
            </div>
          )}

          <div className="space-y-2">
            <Label htmlFor="festivo-name">Nombre del festivo (opcional)</Label>
            <Input
              id="festivo-name"
              placeholder="Festivo"
              value={newName}
              onChange={(event) => setNewName(event.target.value)}
              maxLength={60}
            />
          </div>

          <DialogFooter className="gap-2">
            <Button asChild variant="outline">
              <Link to="/vacaciones">Gestionar ausencias</Link>
            </Button>
            <Button onClick={() => void handleAdd()} disabled={saving}>
              <Plus className="size-4" />
              {saving ? 'Guardando…' : 'Añadir festivo'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
