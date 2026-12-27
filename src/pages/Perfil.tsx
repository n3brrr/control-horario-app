import { useState } from 'react'
import { CalendarClock, Hash, KeyRound, ShieldCheck, UserRound } from 'lucide-react'
import { toast } from 'sonner'

import { changeOwnPin, errorMessage } from '@/lib/api'
import { pinLengthForRole } from '@/lib/pin'
import { useAuthStore, isAdmin } from '@/stores/auth-store'
import { formatDate } from '@/lib/format'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { PinField } from '@/components/auth/PinField'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'

function Row({
  icon: Icon,
  label,
  value,
}: {
  icon: typeof UserRound
  label: string
  value: string
}) {
  return (
    <div className="flex items-center gap-4 py-3">
      <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-muted text-muted-foreground">
        <Icon className="size-5" />
      </div>
      <div className="min-w-0">
        <p className="text-xs text-muted-foreground">{label}</p>
        <p className="truncate font-medium">{value}</p>
      </div>
    </div>
  )
}

export default function Perfil() {
  const profile = useAuthStore((s) => s.profile)
  const admin = isAdmin(profile?.role)
  const pinLength = pinLengthForRole(profile?.role ?? 'employee')

  const [pinDialog, setPinDialog] = useState(false)
  const [current, setCurrent] = useState('')
  const [pin, setPin] = useState('')
  const [busy, setBusy] = useState(false)

  const fullName = profile?.full_name?.trim() || 'Usuario sin nombre'
  const initials = fullName
    .split(' ')
    .map((w) => w[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()

  function closeDialog() {
    setPinDialog(false)
    setCurrent('')
    setPin('')
  }

  async function handleChangePin() {
    setBusy(true)
    try {
      await changeOwnPin(current, pin)
      toast.success('PIN actualizado')
      closeDialog()
    } catch (error) {
      toast.error('No se pudo cambiar el PIN', { description: errorMessage(error) })
      setCurrent('')
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
      <div>
        <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
          <UserRound className="size-7 text-primary" />
          Mi perfil
        </h1>
        <p className="text-muted-foreground">
          Tus datos de la cuenta
        </p>
      </div>

      <Card>
        <CardContent className="flex flex-col items-center gap-4 px-6 py-10">
          <div className="flex size-24 items-center justify-center rounded-full bg-primary text-3xl font-bold text-primary-foreground">
            {initials}
          </div>
          <div className="text-center">
            <h2 className="text-2xl font-bold tracking-tight">{fullName}</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              {admin ? 'Administrador' : 'Empleado'}
              {profile?.user_code != null &&
                ` · Número ${String(profile.user_code).padStart(2, '0')}`}
            </p>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardContent className="divide-y px-6">
          <Row icon={UserRound} label="Nombre y apellidos" value={fullName} />
          <Row
            icon={Hash}
            label="Número de usuario"
            value={
              profile?.user_code != null
                ? String(profile.user_code).padStart(2, '0')
                : '—'
            }
          />
          <Row
            icon={ShieldCheck}
            label="Rol"
            value={admin ? 'Administrador' : 'Empleado'}
          />
          <Row
            icon={CalendarClock}
            label="Miembro desde"
            value={profile?.created_at ? formatDate(profile.created_at) : '—'}
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-lg">
            <KeyRound className="size-5 text-primary" />
            Seguridad
          </CardTitle>
        </CardHeader>
        <CardContent className="flex items-center justify-between px-6">
          <div>
            <p className="font-medium">PIN de acceso</p>
            <p className="text-sm text-muted-foreground">
              {pinLength} dígitos · se te pedirá al fichar
            </p>
          </div>
          <Button variant="outline" className="h-11 gap-2" onClick={() => setPinDialog(true)}>
            <KeyRound className="size-4" />
            Cambiar PIN
          </Button>
        </CardContent>
      </Card>

      <Dialog
        open={pinDialog}
        onOpenChange={(open) => (open ? setPinDialog(true) : closeDialog())}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Cambiar mi PIN</DialogTitle>
            <DialogDescription>
              Tu PIN tiene {pinLength} dígitos. Hace falta el actual para cambiarlo.
            </DialogDescription>
          </DialogHeader>
          <PinField
            id="current-pin"
            label="PIN actual"
            length={pinLength}
            value={current}
            onChange={setCurrent}
            autoFocus
          />
          <PinField
            id="new-pin"
            label="PIN nuevo"
            length={pinLength}
            value={pin}
            onChange={setPin}
          />
          <DialogFooter>
            <Button
              variant="outline"
              onClick={closeDialog}
              disabled={busy}
            >
              Cancelar
            </Button>
            <Button
              onClick={() => void handleChangePin()}
              disabled={busy || current.length < pinLength || pin.length < pinLength}
            >
              {busy ? 'Guardando…' : 'Guardar PIN'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
