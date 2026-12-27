import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { appStatus, autostartEnabled, errorMessage, setAutostart } from '@/lib/api'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'

/** Ajustes de la app en este PC, que no van en las copias. */
export function DevicePanel() {
  const [enabled, setEnabled] = useState<boolean | null>(null)
  const [version, setVersion] = useState('')

  useEffect(() => {
    Promise.all([autostartEnabled(), appStatus()]).then(
      ([current, status]) => {
        setEnabled(current)
        setVersion(status.version)
      },
      (error: unknown) =>
        toast.error('No se pudieron leer los ajustes', { description: errorMessage(error) }),
    )
  }, [])

  async function change(next: boolean) {
    setEnabled(next)
    try {
      await setAutostart(next)
      toast.success(next ? 'Arranque automático activado' : 'Arranque automático desactivado')
    } catch (error) {
      setEnabled(!next)
      toast.error('No se pudo cambiar el arranque automático', { description: errorMessage(error) })
    }
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Este PC</CardTitle>
        <CardDescription>Versión {version} de Control Horario.</CardDescription>
      </CardHeader>
      <CardContent className="space-y-2">
        <Label className="flex items-center gap-3 text-base">
          <Checkbox
            className="size-5"
            checked={enabled ?? false}
            disabled={enabled === null}
            onCheckedChange={(next) => void change(next === true)}
          />
          Abrir la app al iniciar sesión en el sistema
        </Label>
        <p className="text-sm text-muted-foreground">
          Así queda lista para fichar al encender el PC. Hace falta que el usuario del sistema inicie
          sesión sin pedir contraseña.
        </p>
      </CardContent>
    </Card>
  )
}
