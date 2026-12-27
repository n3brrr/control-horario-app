import { useState, type FormEvent } from 'react'
import { KeyRound } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, setUserPin, setUserRole } from '@/lib/api'
import { pinLengthForRole } from '@/lib/pin'
import { PinField } from '@/components/auth/PinField'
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
import type { Role } from '@/lib/bindings/Role'

interface SetPinDialogProps {
  user: Profile
  /** Si cambia el rol, cambia la longitud del PIN y hace falta uno nuevo. */
  role: Role
  onClose: () => void
  onSaved: () => void
}

export function SetPinDialog({ user, role, onClose, onSaved }: SetPinDialogProps) {
  const [pin, setPin] = useState('')
  const [saving, setSaving] = useState(false)
  const length = pinLengthForRole(role)
  const roleChange = role !== user.role
  const roleName = role === 'admin' ? 'administrador' : 'empleado'

  async function save(event: FormEvent) {
    event.preventDefault()
    setSaving(true)
    try {
      if (roleChange) await setUserRole(user.id, role, pin)
      else await setUserPin(user.id, pin)
      toast.success(roleChange ? 'Rol y PIN actualizados' : 'PIN actualizado')
      onSaved()
      onClose()
    } catch (error) {
      toast.error('No se pudo guardar', { description: errorMessage(error) })
      setSaving(false)
    }
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <form onSubmit={(event) => void save(event)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <KeyRound className="size-5 text-primary" />
              {roleChange ? `Cambiar a ${roleName}` : 'Establecer PIN'}
            </DialogTitle>
            <DialogDescription>
              {user.full_name}.{' '}
              {roleChange && `Como ${roleName}, su PIN pasa a tener ${length} dígitos.`}
            </DialogDescription>
          </DialogHeader>
          <PinField
            id="user-pin"
            label={`PIN nuevo de ${length} dígitos`}
            length={length}
            value={pin}
            onChange={setPin}
            autoFocus
          />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose} disabled={saving}>
              Cancelar
            </Button>
            <Button type="submit" disabled={saving || pin.length !== length}>
              Guardar
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
