import { useState, type FormEvent } from 'react'
import { UserPlus } from 'lucide-react'
import { toast } from 'sonner'

import { createUser, errorMessage } from '@/lib/api'
import { cleanPin, pinLengthForRole } from '@/lib/pin'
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
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import type { Role } from '@/lib/bindings/Role'

export function NewUserDialog({
  onClose,
  onSaved,
}: {
  onClose: () => void
  onSaved: () => void
}) {
  const [name, setName] = useState('')
  const [role, setRole] = useState<Role>('employee')
  const [pin, setPin] = useState('')
  const [saving, setSaving] = useState(false)
  const length = pinLengthForRole(role)

  function changeRole(next: Role) {
    setRole(next)
    setPin(cleanPin(pin, pinLengthForRole(next)))
  }

  async function save(event: FormEvent) {
    event.preventDefault()
    setSaving(true)
    try {
      const user = await createUser({ full_name: name, role, pin })
      toast.success(`${user.full_name} ya puede fichar`, {
        description: `Su número de usuario es el ${String(user.user_code).padStart(2, '0')}.`,
        duration: 10_000,
      })
      onSaved()
      onClose()
    } catch (error) {
      toast.error('No se pudo dar de alta', { description: errorMessage(error) })
      setSaving(false)
    }
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <form onSubmit={(event) => void save(event)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <UserPlus className="size-5 text-primary" />
              Dar de alta
            </DialogTitle>
            <DialogDescription>
              La app le asigna un número de usuario de dos cifras.
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-1.5">
            <Label htmlFor="new-name">Nombre y apellidos</Label>
            <Input
              id="new-name"
              className="h-11"
              autoComplete="off"
              autoFocus
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="new-role">Rol</Label>
            <Select value={role} onValueChange={(value) => changeRole(value as Role)}>
              <SelectTrigger id="new-role" className="h-11 w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="employee">Empleado</SelectItem>
                <SelectItem value="admin">Administrador</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <PinField
            id="new-pin"
            label={`PIN de ${length} dígitos`}
            length={length}
            value={pin}
            onChange={setPin}
          />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose} disabled={saving}>
              Cancelar
            </Button>
            <Button
              type="submit"
              disabled={saving || !name.trim() || pin.length !== length}
            >
              Dar de alta
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
