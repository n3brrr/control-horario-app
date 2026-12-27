import { useEffect } from 'react'
import { listen } from '@tauri-apps/api/event'
import { Lock } from 'lucide-react'

import { closeApp } from '@/lib/api'
import { useIdle } from '@/hooks/use-idle'
import { useCloseDialog } from '@/stores/close-dialog'
import { CredentialsPad } from '@/components/auth/CredentialsPad'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'

/** Pide el PIN de un administrador para cerrar, también con Alt+F4. */
export function CloseAppDialog() {
  const { open, show, hide } = useCloseDialog()

  useEffect(() => {
    const listening = listen('close-requested', show)
    return () => void listening.then((stop) => stop())
  }, [show])

  return (
    <Dialog open={open} onOpenChange={(next) => !next && hide()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Lock className="size-4" />
            Cerrar la aplicación
          </DialogTitle>
          <DialogDescription>
            Hace falta el número y el PIN de un administrador.
          </DialogDescription>
        </DialogHeader>
        <IdleClose onIdle={hide} />
        <CredentialsPad onSubmit={async (code, pin) => void (await closeApp(code, pin))} onBack={hide} />
      </DialogContent>
    </Dialog>
  )
}

function IdleClose({ onIdle }: { onIdle: () => void }) {
  useIdle({ limitMs: 60_000, onIdle })
  return null
}
