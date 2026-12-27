import { useState, type ReactNode } from 'react'
import { KeyRound, Loader2 } from 'lucide-react'

import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'

interface RecoveryCodeProps {
  code: string
  busy?: boolean
  action: string
  onConfirm: () => void
  children?: ReactNode
}

/** Muestra el código de recuperación y no deja seguir sin confirmar que se ha guardado. */
export function RecoveryCode({ code, busy, action, onConfirm, children }: RecoveryCodeProps) {
  const [saved, setSaved] = useState(false)
  return (
    <div className="space-y-4">
      <div className="space-y-1">
        <h1 className="flex items-center gap-2 text-xl font-bold">
          <KeyRound className="size-5 text-primary" />
          Tu código de recuperación
        </h1>
        <p className="text-sm text-muted-foreground">
          Es la única forma de entrar si olvidas el PIN. Escríbelo en papel y
          guárdalo fuera de este PC: no se volverá a mostrar.
        </p>
      </div>
      <p className="rounded-2xl border-2 border-primary bg-primary/5 px-2 py-4 text-center font-mono text-xl font-bold whitespace-nowrap select-text">
        {code}
      </p>
      {children}
      <label className="flex items-start gap-3 rounded-xl border p-3 text-sm">
        <Checkbox checked={saved} onCheckedChange={(value) => setSaved(value === true)} />
        He guardado el código de recuperación
      </label>
      <Button className="h-12 w-full gap-2" disabled={!saved || busy} onClick={onConfirm}>
        {busy && <Loader2 className="size-4 animate-spin" />}
        {action}
      </Button>
    </div>
  )
}
