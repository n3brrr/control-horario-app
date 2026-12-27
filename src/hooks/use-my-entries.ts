import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { errorMessage, myEntries } from '@/lib/api'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'

/**
 * Jornadas propias entre dos fechas, de la más antigua a la más reciente, o `null`
 * mientras se cargan. Cambiar `refreshKey` las vuelve a leer.
 */
export function useMyEntries(from: string, to: string, refreshKey?: string) {
  const key = `${from}|${to}`
  const [loaded, setLoaded] = useState<{ key: string; entries: ClockEntry[] } | null>(null)

  useEffect(() => {
    let current = true
    myEntries(from, to).then(
      (entries) => current && setLoaded({ key: `${from}|${to}`, entries }),
      (error: unknown) =>
        current &&
        toast.error('No se pudieron leer tus fichajes', { description: errorMessage(error) }),
    )
    return () => {
      current = false
    }
  }, [from, to, refreshKey])

  return loaded?.key === key ? loaded.entries : null
}
