import type { ReactNode } from 'react'
import { AlertTriangle, CheckCircle2, Coffee, LogIn, LogOut, Play } from 'lucide-react'

import { useNow } from '@/hooks/use-now'
import { workedMinutes } from '@/lib/clock'
import { formatDate, formatMinutes, formatTime } from '@/lib/format'
import { openIncident } from '@/lib/incidents'
import { AccessCard } from '@/components/layout/AccessLayout'
import { Button } from '@/components/ui/button'
import type { Action } from '@/lib/bindings/Action'
import type { ClockState } from '@/lib/bindings/ClockState'

interface KioskActionProps {
  name: string
  clock: ClockState
  busy: boolean
  onPunch: (action: Action) => void
  onCancel: () => void
}

const BUTTONS: Record<Action, { label: string; icon: ReactNode }> = {
  in: { label: 'Fichar entrada', icon: <LogIn className="size-5" /> },
  break_start: { label: 'Iniciar pausa', icon: <Coffee className="size-5" /> },
  break_end: { label: 'Reanudar jornada', icon: <Play className="size-5" /> },
  out: { label: 'Fichar salida', icon: <LogOut className="size-5" /> },
}

/** Solo las acciones que Rust aceptaría en este momento. */
function validActions({ entry }: ClockState): Action[] {
  if (!entry) return ['in']
  if (entry.status === 'working') return ['break_start', 'out']
  if (entry.status === 'paused') return ['break_end', 'out']
  return []
}

export function KioskAction({ name, clock, busy, onPunch, onCancel }: KioskActionProps) {
  const now = useNow()
  const { entry } = clock
  const actions = validActions(clock)
  const incident = openIncident(entry, now)
  const status = !entry
    ? 'Sin fichar'
    : { working: 'Trabajando', paused: 'En pausa', off: 'Jornada terminada' }[entry.status]

  return (
    <AccessCard className="max-w-md">
      <div className="text-center">
        <h1 className="text-2xl font-bold">{name}</h1>
        <p className="mt-2 inline-flex rounded-full bg-muted px-3 py-1 text-xs font-semibold text-muted-foreground">
          {status}
        </p>
      </div>

      <div className="my-5 grid grid-cols-2 gap-3 text-center">
        <Figure label="Entrada" value={formatTime(entry?.clock_in)} />
        <Figure label="Trabajado" value={formatMinutes(workedMinutes(clock, now))} />
      </div>

      {incident && (
        <p className="mb-4 flex items-start gap-2 rounded-xl bg-amber-50 p-3 text-sm text-amber-900">
          <AlertTriangle className="mt-0.5 size-4 shrink-0" />
          Esta jornada empezó el {formatDate(incident.entry.work_date)}. Si se te olvidó
          fichar la salida, avisa a tu administrador.
        </p>
      )}

      {actions.length === 0 ? (
        <p className="flex items-center justify-center gap-2 rounded-xl bg-emerald-50 p-4 text-sm font-medium text-emerald-800">
          <CheckCircle2 className="size-5" />
          Ya has terminado la jornada de hoy
        </p>
      ) : (
        <div className="flex flex-col gap-3">
          {actions.map((action, index) => (
            <Button
              key={action}
              size="lg"
              autoFocus={index === 0}
              variant={index === 0 ? 'default' : 'outline'}
              className="h-14 gap-2 text-base"
              disabled={busy}
              onClick={() => onPunch(action)}
            >
              {BUTTONS[action].icon}
              {BUTTONS[action].label}
            </Button>
          ))}
        </div>
      )}

      <Button
        variant="ghost"
        onClick={onCancel}
        disabled={busy}
        className="mx-auto mt-4 flex text-muted-foreground"
      >
        {actions.length === 0 ? 'Volver al inicio' : 'No soy yo · Cambiar de usuario'}
      </Button>
    </AccessCard>
  )
}

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-2xl bg-muted/60 p-3">
      <p className="text-xs text-muted-foreground">{label}</p>
      <p className="mt-1 font-mono text-xl font-semibold">{value}</p>
    </div>
  )
}
