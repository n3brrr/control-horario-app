import { useEffect, useState } from 'react'
import { AlertTriangle } from 'lucide-react'

import { backupStatus, errorMessage } from '@/lib/api'

const REFRESH_MS = 10_000
/** `BackupPanel` lo lanza tras un cambio, para no esperar a la siguiente lectura. */
export const BACKUP_CHANGED = 'backup-changed'

/** Aviso para el administrador, en todas sus pantallas, hasta que las copias vuelvan a ir bien. */
export function BackupWarning() {
  const [problems, setProblems] = useState<string[]>([])

  useEffect(() => {
    const load = () =>
      void backupStatus().then(
        (status) => setProblems(status.problems),
        (error: unknown) => setProblems([errorMessage(error)]),
      )
    load()
    const timer = setInterval(load, REFRESH_MS)
    window.addEventListener(BACKUP_CHANGED, load)
    return () => {
      clearInterval(timer)
      window.removeEventListener(BACKUP_CHANGED, load)
    }
  }, [])

  if (problems.length === 0) return null
  return (
    <div
      role="alert"
      className="flex gap-3 border-b border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950 md:px-8"
    >
      <AlertTriangle className="mt-0.5 size-4 shrink-0 text-amber-600" />
      <div className="min-w-0">
        {problems.map((problem) => (
          <p key={problem} className="break-words">
            {problem}
          </p>
        ))}
        <p className="text-amber-800">Se resuelve en Administración › Copias.</p>
      </div>
    </div>
  )
}
