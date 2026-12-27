import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'

import { clockState, errorMessage, punch } from '@/lib/api'
import { EMPTY_CLOCK } from '@/lib/clock'
import type { Action } from '@/lib/bindings/Action'

/**
 * Tras fichar, los botones esperan: «Iniciar pausa» se convierte en «Reanudar» en el
 * mismo sitio, y un doble clic ficharía las dos cosas.
 */
const PAUSE_AFTER_PUNCH_MS = 1000

/** Jornada abierta, sea del día que sea, o la de hoy, y cómo fichar en ella. */
export function useClock() {
  const [state, setState] = useState(EMPTY_CLOCK)
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  // Se comprueba antes de volver a pintar: una doble pulsación ficha una sola vez.
  const sending = useRef(false)

  useEffect(() => {
    clockState()
      .then(setState)
      .catch((error: unknown) =>
        toast.error('No se pudo leer tu jornada', { description: errorMessage(error) }),
      )
      .finally(() => setLoading(false))
  }, [])

  const run = useCallback(async (action: Action) => {
    if (sending.current) return null
    sending.current = true
    setBusy(true)
    const release = () => {
      sending.current = false
      setBusy(false)
    }
    try {
      const next = await punch(action)
      setState(next)
      setTimeout(release, PAUSE_AFTER_PUNCH_MS)
      return next
    } catch (error) {
      release()
      throw error
    }
  }, [])

  return { state, loading, busy, punch: run }
}
