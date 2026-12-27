import { useCallback, useEffect, useState, type ReactNode } from 'react'

import { appStatus, isDesktop } from '@/lib/api'
import type { AppStatus } from '@/lib/bindings/AppStatus'
import Setup from '@/pages/Setup'
import StartupError from '@/pages/StartupError'

/** No muestra la app hasta que la base de datos responde y existe un administrador. */
export function StartupGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<AppStatus | null>(null)
  const [error, setError] = useState<Error | null>(
    isDesktop ? null : new Error('Esta versión solo funciona como app de escritorio.'),
  )

  const load = useCallback(() => {
    appStatus().then(
      (loaded) => {
        setStatus(loaded)
        setError(null)
      },
      (e: unknown) => setError(e instanceof Error ? e : new Error(String(e))),
    )
  }, [])

  useEffect(() => {
    if (isDesktop) load()
  }, [load])

  if (error) return <StartupError error={error} onRestored={load} />
  if (!status) return null
  if (status.needs_setup) return <Setup onDone={load} />

  return (
    <>
      {children}
      <p className="pointer-events-none fixed right-2 bottom-1 z-50 text-xs text-muted-foreground">
        Versión {status.version} · datos locales · esquema {status.schema_version}
      </p>
    </>
  )
}
