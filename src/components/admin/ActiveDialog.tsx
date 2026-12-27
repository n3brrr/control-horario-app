import { useState } from 'react'
import { toast } from 'sonner'

import { errorMessage, setUserActive } from '@/lib/api'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import type { Profile } from '@/lib/bindings/Profile'

/** Confirma una baja o una reactivación. */
export function ActiveDialog({
  user,
  onClose,
  onSaved,
}: {
  user: Profile
  onClose: () => void
  onSaved: () => void
}) {
  const [saving, setSaving] = useState(false)
  const activate = !user.active

  async function save() {
    setSaving(true)
    try {
      const saved = await setUserActive(user.id, activate)
      toast.success(
        activate
          ? `${saved.full_name} vuelve a estar de alta con el número ${String(saved.user_code).padStart(2, '0')}`
          : `${saved.full_name} está de baja`,
      )
      onSaved()
      onClose()
    } catch (error) {
      toast.error(activate ? 'No se pudo reactivar' : 'No se pudo dar de baja', {
        description: errorMessage(error),
      })
      setSaving(false)
    }
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {activate ? '¿Reactivar' : '¿Dar de baja'} a {user.full_name}?
          </DialogTitle>
          <DialogDescription>
            {activate
              ? 'Podrá volver a fichar con su PIN anterior. Si su número ya lo usa otra persona, se le asignará otro.'
              : 'Ya no podrá fichar ni entrar. Sus registros se conservan y puedes reactivarlo cuando quieras.'}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button
            variant={activate ? 'default' : 'destructive'}
            onClick={() => void save()}
            disabled={saving}
          >
            {activate ? 'Reactivar' : 'Dar de baja'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
