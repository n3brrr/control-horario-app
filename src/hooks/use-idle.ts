import { useEffect, useRef } from 'react'

/** Cada cuánto se avisa a Rust, como mucho, de que la persona sigue aquí. */
const RENEW_EVERY_MS = 15_000

interface IdleOptions {
  limitMs: number
  onIdle: () => void
  /** Se llama tras actividad de la persona, para renovar la sesión de Rust. */
  onActive?: () => void
}

/** Llama a `onIdle` tras `limitMs` sin teclado ni ratón, también si el PC se suspendió. */
export function useIdle({ limitMs, onIdle, onActive }: IdleOptions) {
  const handlers = useRef({ onIdle, onActive })
  useEffect(() => {
    handlers.current = { onIdle, onActive }
  })

  useEffect(() => {
    let lastActivity = Date.now()
    let lastRenewal = lastActivity
    let done = false
    const bump = () => {
      lastActivity = Date.now()
    }
    const events = ['pointerdown', 'pointermove', 'wheel', 'keydown'] as const
    for (const name of events) window.addEventListener(name, bump, { passive: true })

    const timer = setInterval(() => {
      const now = Date.now()
      if (done) return
      // Si alguien atrasa la hora, se cuenta desde ese momento.
      if (now < lastActivity) lastActivity = lastRenewal = now
      if (now - lastActivity >= limitMs) {
        done = true
        handlers.current.onIdle()
      } else if (lastActivity > lastRenewal && now - lastRenewal >= RENEW_EVERY_MS) {
        lastRenewal = now
        handlers.current.onActive?.()
      }
    }, 1000)
    return () => {
      for (const name of events) window.removeEventListener(name, bump)
      clearInterval(timer)
    }
  }, [limitMs])
}
