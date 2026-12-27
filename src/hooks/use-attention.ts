import { useEffect } from 'react'
import { useLocation } from 'react-router-dom'

import { useAttention } from '@/stores/attention'

const REFRESH_MS = 30_000

/** Lee los avisos al cambiar de pantalla y cada 30 s, solo para un administrador. */
export function useAttentionRefresh(admin: boolean) {
  const { key } = useLocation()
  useEffect(() => {
    if (!admin) return
    const { refresh } = useAttention.getState()
    void refresh()
    const timer = setInterval(() => void refresh(), REFRESH_MS)
    return () => clearInterval(timer)
  }, [admin, key])

  // El PC es compartido: al salir no queda nada en memoria.
  useEffect(() => () => useAttention.getState().clear(), [])
}
