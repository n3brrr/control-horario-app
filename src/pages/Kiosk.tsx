import { useCallback, useEffect, useRef, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { Clock3, LogOut, UserRound } from 'lucide-react'
import { toast } from 'sonner'

import {
  ApiError,
  clockState,
  errorMessage,
  login,
  logout,
  myMonthsToReview,
  punch,
} from '@/lib/api'
import { useIdle } from '@/hooks/use-idle'
import { useNow } from '@/hooks/use-now'
import { formatLongDate, formatTime } from '@/lib/format'
import { useCloseDialog } from '@/stores/close-dialog'
import { CredentialsPad } from '@/components/auth/CredentialsPad'
import { KioskAction } from '@/components/kiosk/KioskAction'
import { KioskSuccess } from '@/components/kiosk/KioskSuccess'
import { AccessCard, AccessLayout } from '@/components/layout/AccessLayout'
import type { Action } from '@/lib/bindings/Action'
import type { ClockState } from '@/lib/bindings/ClockState'

type Step =
  | { name: 'home' }
  | { name: 'credentials' }
  | { name: 'action'; person: string; clock: ClockState; months: string[] }
  | {
      name: 'success'
      person: string
      clock: ClockState
      action: Action
      months: string[]
    }

const HOME: Step = { name: 'home' }

function endSession() {
  logout().catch((error: unknown) =>
    toast.error('No se pudo cerrar la sesión', { description: errorMessage(error) }),
  )
}

export default function Kiosk() {
  const [step, setStep] = useState<Step>(HOME)
  const [busy, setBusy] = useState(false)
  const sending = useRef(false)

  const reset = useCallback(() => {
    // Los datos desaparecen de la pantalla sin esperar a la respuesta.
    setStep(HOME)
    endSession()
  }, [])

  // Al llegar aquí nunca queda una sesión abierta.
  useEffect(endSession, [])

  async function identify(code: number, pin: string) {
    const { profile } = await login(code, pin, 'kiosk')
    const [clock, months] = await Promise.all([
      clockState(),
      // Es solo un aviso: si falla, se ficha igual.
      myMonthsToReview().catch(() => []),
    ])
    setStep({ name: 'action', person: profile.full_name, clock, months })
  }

  async function handlePunch(person: string, months: string[], action: Action) {
    if (sending.current) return
    sending.current = true
    setBusy(true)
    try {
      const clock = await punch(action)
      setStep({ name: 'success', person, clock, action, months })
      endSession()
    } catch (error) {
      toast.error('No se pudo registrar el fichaje', { description: errorMessage(error) })
      if (error instanceof ApiError && error.code === 'unauthenticated') setStep(HOME)
    } finally {
      sending.current = false
      setBusy(false)
    }
  }

  return (
    <AccessLayout footer={step.name === 'home' && <CloseButton />}>
      {step.name === 'home' && <Home onPunch={() => setStep({ name: 'credentials' })} />}
      {(step.name === 'credentials' || step.name === 'action') && (
        <IdleReset key={step.name} onIdle={reset} />
      )}
      {step.name === 'credentials' && (
        <AccessCard>
          <CredentialsPad onSubmit={identify} onBack={reset} />
        </AccessCard>
      )}
      {step.name === 'action' && (
        <KioskAction
          name={step.person}
          clock={step.clock}
          busy={busy}
          onPunch={(action) => void handlePunch(step.person, step.months, action)}
          onCancel={reset}
        />
      )}
      {step.name === 'success' && (
        <KioskSuccess
          name={step.person}
          action={step.action}
          clock={step.clock}
          months={step.months}
          onDone={reset}
        />
      )}
    </AccessLayout>
  )
}

function IdleReset({ onIdle }: { onIdle: () => void }) {
  useIdle({ limitMs: 60_000, onIdle })
  return null
}

function Home({ onPunch }: { onPunch: () => void }) {
  const navigate = useNavigate()
  // Sin segundos: repintar cada segundo gastaba más procesador en reposo que todo lo demás.
  const now = useNow('minute')
  return (
    <div className="flex flex-col items-center gap-10">
      <div className="text-center">
        <p className="font-mono text-8xl font-bold tracking-tight tabular-nums">
          {formatTime(now.toISOString())}
        </p>
        <p className="mt-3 text-xl text-white/75 first-letter:uppercase">
          {formatLongDate(now)}
        </p>
      </div>
      <div className="grid w-full max-w-2xl grid-cols-2 gap-6">
        <button
          type="button"
          autoFocus
          onClick={onPunch}
          className="flex flex-col items-center gap-3 rounded-3xl bg-white px-10 py-8 text-slate-900 shadow-2xl transition-transform outline-none focus-visible:ring-4 focus-visible:ring-blue-400 active:scale-[0.98]"
        >
          <Clock3 className="size-12 text-primary" />
          <span className="text-2xl font-bold">Fichar</span>
          <span className="text-sm text-slate-500">Entrada, pausa y salida</span>
        </button>
        <button
          type="button"
          onClick={() => navigate('/login')}
          className="flex flex-col items-center gap-3 rounded-3xl bg-white/10 px-10 py-8 shadow-2xl transition-transform outline-none focus-visible:ring-4 focus-visible:ring-blue-400 active:scale-[0.98]"
        >
          <UserRound className="size-12" />
          <span className="text-2xl font-bold">Mi espacio</span>
          <span className="text-sm text-white/70">Tus horas y administración</span>
        </button>
      </div>
    </div>
  )
}

function CloseButton() {
  const show = useCloseDialog((s) => s.show)
  return (
    <button
      type="button"
      onClick={show}
      className="flex items-center gap-1.5 text-xs text-white/50 hover:text-white"
    >
      <LogOut className="size-3.5" />
      Cerrar la aplicación
    </button>
  )
}
