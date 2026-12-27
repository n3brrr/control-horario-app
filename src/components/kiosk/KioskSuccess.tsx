import { useEffect, useState } from 'react'
import { CheckCircle2, Clock3 } from 'lucide-react'

import { workedMinutes } from '@/lib/clock'
import { formatMinutes, formatTime } from '@/lib/format'
import { monthList } from '@/lib/months'
import { AccessCard } from '@/components/layout/AccessLayout'
import { Button } from '@/components/ui/button'
import type { Action } from '@/lib/bindings/Action'
import type { ClockState } from '@/lib/bindings/ClockState'

const SECONDS = 8

const LABEL: Record<Action, string> = {
  in: 'Entrada registrada',
  break_start: 'Pausa iniciada',
  break_end: 'Jornada reanudada',
  out: 'Salida registrada',
}

/** Hora que guardó Rust para este fichaje. */
function punchedAt(action: Action, { entry, breaks }: ClockState) {
  const lastBreak = breaks.at(-1)
  switch (action) {
    case 'in':
      return entry?.clock_in
    case 'break_start':
      return lastBreak?.started_at
    case 'break_end':
      return lastBreak?.ended_at
    case 'out':
      return entry?.clock_out
  }
}

interface KioskSuccessProps {
  name: string
  action: Action
  clock: ClockState
  /** Meses propios por revisar. */
  months: string[]
  onDone: () => void
}

export function KioskSuccess({ name, action, clock, months, onDone }: KioskSuccessProps) {
  const [shownAt] = useState(() => new Date())
  const [secondsLeft, setSecondsLeft] = useState(SECONDS)

  useEffect(() => {
    const tick = setInterval(() => setSecondsLeft((s) => Math.max(s - 1, 0)), 1000)
    const done = setTimeout(onDone, SECONDS * 1000)
    return () => {
      clearInterval(tick)
      clearTimeout(done)
    }
  }, [onDone])

  return (
    <AccessCard className="max-w-md text-center">
      <div className="mx-auto flex size-16 items-center justify-center rounded-full bg-emerald-100 text-emerald-600">
        <CheckCircle2 className="size-9" />
      </div>
      <h1 className="mt-4 text-2xl font-bold">{LABEL[action]}</h1>
      <p className="mt-1 text-sm text-muted-foreground">
        {name.split(' ')[0]} · {formatTime(punchedAt(action, clock))}
      </p>

      <div className="my-6 flex items-center justify-center gap-2 rounded-2xl bg-muted/60 p-4">
        <Clock3 className="size-5 text-muted-foreground" />
        <span className="font-mono text-xl font-semibold">
          {formatMinutes(workedMinutes(clock, shownAt))}
        </span>
        <span className="text-sm text-muted-foreground">trabajados</span>
      </div>

      {months.length > 0 && (
        <p className="mb-4 rounded-xl bg-sky-50 p-3 text-sm text-sky-900">
          Tienes por revisar las horas de {monthList(months)}. Entra en «Mi espacio» cuando
          puedas.
        </p>
      )}

      <Button size="lg" autoFocus className="h-14 w-full text-base" onClick={onDone}>
        Terminar
      </Button>
      <p className="mt-4 text-xs text-muted-foreground">
        Vuelve al inicio en {secondsLeft} s
      </p>
    </AccessCard>
  )
}
