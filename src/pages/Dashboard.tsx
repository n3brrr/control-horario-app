import { useState } from 'react'
import {
  CheckCircle2,
  Clock3,
  Coffee,
  Loader2,
  LogIn,
  LogOut,
  Pause,
  Play,
  TimerReset,
} from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage } from '@/lib/api'
import { workedMinutes } from '@/lib/clock'
import {
  formatDate,
  formatMinutes,
  formatTime,
  formatWeekday,
  todayISO,
} from '@/lib/format'
import { openIncident } from '@/lib/incidents'
import { playChime } from '@/lib/sound'
import { cn } from '@/lib/utils'
import { useClock } from '@/hooks/use-clock'
import { useNow } from '@/hooks/use-now'
import { useAuthStore } from '@/stores/auth-store'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { HoursProgress } from '@/components/clock/HoursProgress'
import { IncidentAlert } from '@/components/clock/IncidentAlert'
import { IncidentBanner } from '@/components/clock/IncidentBanner'
import { MonthlyHistory } from '@/components/clock/MonthlyHistory'
import { MonthsBanner } from '@/components/clock/MonthsBanner'
import { NextShiftCard } from '@/components/clock/NextShiftCard'
import { OvertimeCard } from '@/components/clock/OvertimeCard'

function pad(n: number) {
  return String(n).padStart(2, '0')
}

const secondsSince = (iso: string, now: Date) =>
  Math.max(Math.floor((now.getTime() - new Date(iso).getTime()) / 1000), 0)

export default function Dashboard() {
  const profile = useAuthStore((s) => s.profile)
  const signOut = useAuthStore((s) => s.signOut)
  const clock = useClock()
  const now = useNow()
  const [confirmingOut, setConfirmingOut] = useState(false)
  const [flash, setFlash] = useState<string | null>(null)

  const { entry, breaks } = clock.state
  const busy = clock.busy || clock.loading || flash !== null
  const status = entry?.status ?? 'off'
  const activeBreak = breaks.find((b) => !b.ended_at) ?? null
  const incident = openIncident(entry, now)
  // El aviso salta una vez al día por jornada; el PC es compartido, así que no basta la fecha.
  const incidentKey = incident && `incident-${incident.entry.id}-${todayISO()}`
  const [seenIncident, setSeenIncident] = useState<string | null>(null)
  const [reviewing, setReviewing] = useState(false)
  const incidentOpen =
    reviewing ||
    (incidentKey !== null &&
      seenIncident !== incidentKey &&
      sessionStorage.getItem(incidentKey) === null)

  function closeIncident() {
    if (incidentKey) sessionStorage.setItem(incidentKey, '1')
    setSeenIncident(incidentKey)
    setReviewing(false)
  }

  const elapsed = workedMinutes(clock.state, now)

  const workedSeconds = (() => {
    if (!entry) return 0
    // Cerrada, se muestran los minutos guardados: los mismos que en el historial.
    if (entry.total_minutes !== null) return entry.total_minutes * 60
    const paused = breaks.reduce(
      (total, b) =>
        total + (b.ended_at ? b.duration_minutes * 60 : secondsSince(b.started_at, now)),
      0,
    )
    return Math.max(secondsSince(entry.clock_in, now) - paused, 0)
  })()

  const breakSeconds = activeBreak ? secondsSince(activeBreak.started_at, now) : 0

  const toHms = (totalSeconds: number) =>
    `${pad(Math.floor(totalSeconds / 3600))}:${pad(
      Math.floor((totalSeconds % 3600) / 60),
    )}:${pad(totalSeconds % 60)}`

  const isWorking = status === 'working'
  const isPaused = status === 'paused'
  const isDone = entry?.status === 'off'
  const isOff = !entry

  const counterSeconds = isPaused ? breakSeconds : workedSeconds
  const counterLabel = isPaused ? 'Tiempo de descanso' : 'Tiempo trabajado hoy'

  const statusMeta = isWorking
    ? { label: 'Trabajando', dot: 'bg-emerald-500', text: 'text-emerald-600' }
    : isPaused
      ? { label: 'En pausa', dot: 'bg-amber-500', text: 'text-amber-600' }
      : isDone
        ? { label: 'Jornada terminada', dot: 'bg-primary', text: 'text-primary' }
        : { label: 'Sin fichar', dot: 'bg-slate-400', text: 'text-slate-500' }

  async function handleAction() {
    try {
      if (isOff) {
        if (await clock.punch('in')) finishSession('¡Entrada registrada!')
      } else if (isWorking) {
        if (!(await clock.punch('break_start'))) return
        playChime()
        toast.success('Pausa iniciada')
      } else {
        if (!(await clock.punch('break_end'))) return
        playChime()
        toast.success('Jornada reanudada')
      }
    } catch (error) {
      toast.error('No se pudo registrar el fichaje', { description: errorMessage(error) })
    }
  }

  /** El PC es de todos: tras entrar o salir se vuelve al inicio. */
  function finishSession(message: string) {
    playChime()
    setFlash(message)
    window.setTimeout(() => void signOut(), 1500)
  }

  async function handleClockOut() {
    try {
      const done = await clock.punch('out')
      if (!done) return
      setConfirmingOut(false)
      finishSession(`Salida registrada: ${formatMinutes(done.entry?.total_minutes)}`)
    } catch (error) {
      toast.error('No se pudo registrar la salida', { description: errorMessage(error) })
    }
  }

  const mainLabel = isOff ? 'Fichar entrada' : isWorking ? 'Iniciar pausa' : 'Reanudar jornada'
  const MainIcon = isOff ? LogIn : isWorking ? Pause : Play

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="text-2xl font-bold tracking-tight md:text-3xl">
            Hola, {profile?.full_name?.split(' ')[0] ?? 'compañero'}
          </h1>
          <p className="text-muted-foreground">
            {formatWeekday(now)}, {formatTime(now.toISOString())} ·{' '}
            {formatDate(now)}
          </p>
        </div>
        <Badge
          className={cn('gap-2 px-3 py-1.5 text-sm', statusMeta.text)}
          variant="secondary"
        >
          <span className={cn('size-2.5 animate-pulse rounded-full', statusMeta.dot)} />
          {statusMeta.label}
        </Badge>
      </div>

      <MonthsBanner />
      {incident && (
        <>
          <IncidentBanner incident={incident} onReview={() => setReviewing(true)} />
          <IncidentAlert open={incidentOpen} incident={incident} onClose={closeIncident} />
        </>
      )}

      <div className="grid gap-6 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardContent className="flex flex-col items-center gap-6 p-8">
            <p className="font-mono text-6xl font-bold tabular-nums tracking-tight md:text-7xl">
              {toHms(counterSeconds)}
            </p>
            <p
              className={cn(
                '-mt-2 flex items-center gap-2 text-sm font-medium',
                isPaused ? 'text-amber-600' : 'text-muted-foreground',
              )}
            >
              <Clock3 className={cn('size-4', isPaused ? 'text-amber-600' : 'text-primary')} />
              {counterLabel}
            </p>

            {!isDone && (
              <Button
                size="lg"
                onClick={() => void handleAction()}
                disabled={busy}
                className={cn(
                  'h-18 w-full gap-3 rounded-2xl text-xl font-semibold shadow-lg md:w-96',
                  isWorking &&
                    'bg-amber-500 text-white hover:bg-amber-600 disabled:bg-amber-500/60',
                  isPaused &&
                    'bg-emerald-600 text-white hover:bg-emerald-700 disabled:bg-emerald-600/60',
                )}
              >
                {busy ? <Loader2 className="animate-spin" /> : <MainIcon className="size-7" />}
                {mainLabel}
              </Button>
            )}

            {isWorking || isPaused ? (
              confirmingOut ? (
                <div className="flex w-full max-w-md flex-col gap-2 rounded-2xl border border-red-200 bg-red-50 p-4">
                  <p className="text-center font-medium text-red-700">
                    ¿Seguro que quieres fichar la salida ahora?
                  </p>
                  <div className="flex gap-2">
                    <Button
                      className="h-13 flex-1 bg-red-600 hover:bg-red-700"
                      onClick={() => void handleClockOut()}
                      disabled={busy}
                    >
                      <LogOut className="size-5" />
                      Sí, fichar salida
                    </Button>
                    <Button
                      variant="outline"
                      className="h-13 flex-1"
                      onClick={() => setConfirmingOut(false)}
                    >
                      Cancelar
                    </Button>
                  </div>
                </div>
              ) : (
                <Button
                  variant="ghost"
                  size="lg"
                  className="h-13 gap-2 text-red-500 hover:bg-red-50 hover:text-red-600"
                  onClick={() => setConfirmingOut(true)}
                  disabled={busy}
                >
                  <LogOut className="size-5" />
                  Fichar salida
                </Button>
              )
            ) : (
              <div className="flex h-13 items-center gap-2 text-sm text-muted-foreground">
                <CheckCircle2 className="size-5" />
                {isDone
                  ? 'Ya has terminado la jornada de hoy'
                  : 'Tu jornada de hoy aún no ha comenzado'}
              </div>
            )}

            <div className="w-full border-t pt-6">
              <HoursProgress
                workedTodayMinutes={elapsed}
                dailyHours={profile?.daily_hours ?? 8}
                weeklyHours={profile?.weekly_hours ?? 40}
              />
            </div>
          </CardContent>
        </Card>

        <div className="flex flex-col gap-6">
          <Card>
            <CardContent className="space-y-4 p-6">
              <div className="flex items-center justify-between">
                <span className="text-sm text-muted-foreground">Entrada</span>
                <span className="text-xl font-bold tabular-nums">
                  {entry ? formatTime(entry.clock_in) : '—'}
                </span>
              </div>
              <div className="flex items-center justify-between">
                <span className="text-sm text-muted-foreground">Pausas</span>
                <span className="text-xl font-bold tabular-nums">
                  {formatMinutes(entry?.total_break_minutes ?? 0)}
                </span>
              </div>
              <div className="flex items-center justify-between">
                <span className="text-sm text-muted-foreground">
                  {isPaused ? 'En pausa desde' : 'Tiempo trabajado'}
                </span>
                <span
                  className={cn(
                    'text-xl font-bold tabular-nums',
                    isPaused && 'text-amber-600',
                  )}
                >
                  {isPaused && activeBreak
                    ? formatTime(activeBreak.started_at)
                    : formatMinutes(elapsed)}
                </span>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardContent className="p-6">
              <p className="mb-3 flex items-center gap-2 text-sm font-semibold">
                <Coffee className="size-4 text-primary" />
                Pausas de hoy
              </p>
              {breaks.length === 0 ? (
                <p className="py-2 text-sm text-muted-foreground">
                  Aún no hay pausas registradas.
                </p>
              ) : (
                <ul className="space-y-2">
                  {breaks.map((b) => (
                    <li
                      key={b.id}
                      className="flex items-center justify-between rounded-lg bg-muted/50 px-3 py-2 text-sm"
                    >
                      <span className="tabular-nums">
                        {formatTime(b.started_at)}
                        {b.ended_at && ` → ${formatTime(b.ended_at)}`}
                      </span>
                      <span className="flex items-center gap-1 font-semibold tabular-nums">
                        {b.ended_at ? (
                          <TimerReset className="size-4 text-muted-foreground" />
                        ) : (
                          <span className="size-2 animate-pulse rounded-full bg-amber-500" />
                        )}
                        {b.ended_at ? formatMinutes(b.duration_minutes) : 'En curso'}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>

          <NextShiftCard />
          {profile?.overtime_enabled && <OvertimeCard />}
        </div>
      </div>

      <MonthlyHistory refreshKey={status} />
      {flash && (
        <div className="fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 bg-primary/95 backdrop-blur-sm">
          <CheckCircle2 className="size-28 text-primary-foreground" />
          <p className="text-center text-4xl font-bold text-primary-foreground">
            {flash}
          </p>
        </div>
      )}
    </div>
  )
}
