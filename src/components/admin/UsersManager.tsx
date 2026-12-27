import { useCallback, useEffect, useState } from 'react'
import { KeyRound, Settings2, UserPlus, Users } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, listUsers } from '@/lib/api'
import { formatDate } from '@/lib/format'
import { cn } from '@/lib/utils'
import { useAuthStore } from '@/stores/auth-store'
import { ActiveDialog } from '@/components/admin/ActiveDialog'
import { NewUserDialog } from '@/components/admin/NewUserDialog'
import { SetPinDialog } from '@/components/admin/SetPinDialog'
import { WorkConfigDialog } from '@/components/admin/WorkConfigDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { Profile } from '@/lib/bindings/Profile'
import type { Role } from '@/lib/bindings/Role'

type Editing =
  | { what: 'new' }
  | { what: 'pin'; user: Profile; role: Role }
  | { what: 'config' | 'active'; user: Profile }

export function UsersManager() {
  const refreshProfile = useAuthStore((s) => s.refreshProfile)
  const [users, setUsers] = useState<Profile[]>([])
  const [editing, setEditing] = useState<Editing | null>(null)

  const load = useCallback(() => {
    listUsers().then(setUsers, (error: unknown) =>
      toast.error('No se pudo leer la lista de usuarios', {
        description: errorMessage(error),
      }),
    )
  }, [])

  useEffect(load, [load])

  function onSaved() {
    // El cambio puede ser sobre uno mismo.
    refreshProfile().then(load, () => {})
  }

  const dialog = { onClose: () => setEditing(null), onSaved }

  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-4">
        <CardTitle className="flex items-center gap-2 text-lg">
          <Users className="size-5 text-primary" />
          Usuarios
        </CardTitle>
        <Button className="h-11 gap-2" onClick={() => setEditing({ what: 'new' })}>
          <UserPlus className="size-4" />
          Dar de alta
        </Button>
      </CardHeader>
      <CardContent>
        <div className="max-h-[60dvh] overflow-y-auto rounded-xl border">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Número</TableHead>
                <TableHead>Nombre</TableHead>
                <TableHead>Rol</TableHead>
                <TableHead>Alta</TableHead>
                <TableHead className="text-right">Acciones</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {users.map((user) => (
                <TableRow key={user.id} className={cn(!user.active && 'opacity-60')}>
                  <TableCell>
                    <Badge variant="secondary" className="px-3 py-1.5 font-mono text-sm">
                      {String(user.user_code).padStart(2, '0')}
                    </Badge>
                  </TableCell>
                  <TableCell className="font-medium">
                    {user.full_name}
                    {!user.active && (
                      <Badge variant="outline" className="ml-2">
                        De baja
                      </Badge>
                    )}
                  </TableCell>
                  <TableCell>
                    <Select
                      value={user.role}
                      onValueChange={(role) =>
                        setEditing({ what: 'pin', user, role: role as Role })
                      }
                      disabled={!user.active}
                    >
                      <SelectTrigger className="h-10 w-40" aria-label={`Rol de ${user.full_name}`}>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent
                        onCloseAutoFocus={(event) => {
                          // El foco es para el PIN del diálogo que se acaba de abrir.
                          if (editing) event.preventDefault()
                        }}
                      >
                        <SelectItem value="employee">Empleado</SelectItem>
                        <SelectItem value="admin">Administrador</SelectItem>
                      </SelectContent>
                    </Select>
                  </TableCell>
                  <TableCell className="text-muted-foreground">
                    {formatDate(user.created_at)}
                  </TableCell>
                  <TableCell>
                    <div className="flex justify-end gap-2">
                      {user.active && (
                        <>
                          <Button
                            variant="outline"
                            className="h-10 gap-2"
                            onClick={() => setEditing({ what: 'pin', user, role: user.role })}
                          >
                            <KeyRound className="size-4" />
                            PIN
                          </Button>
                          <Button
                            variant="outline"
                            className="h-10 gap-2"
                            onClick={() => setEditing({ what: 'config', user })}
                          >
                            <Settings2 className="size-4" />
                            Datos
                          </Button>
                        </>
                      )}
                      <Button
                        variant="outline"
                        className="h-10"
                        onClick={() => setEditing({ what: 'active', user })}
                      >
                        {user.active ? 'Dar de baja' : 'Reactivar'}
                      </Button>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </CardContent>

      {editing?.what === 'new' && <NewUserDialog {...dialog} />}
      {editing?.what === 'pin' && (
        <SetPinDialog user={editing.user} role={editing.role} {...dialog} />
      )}
      {editing?.what === 'config' && <WorkConfigDialog user={editing.user} {...dialog} />}
      {editing?.what === 'active' && <ActiveDialog user={editing.user} {...dialog} />}
    </Card>
  )
}
