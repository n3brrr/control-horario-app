import { useSearchParams } from 'react-router-dom'
import {
  Clock3,
  DatabaseBackup,
  FilePen,
  Hourglass,
  History,
  LayoutDashboard,
  Monitor,
  Users,
} from 'lucide-react'

import { AuditLog } from '@/components/admin/AuditLog'
import { BackupPanel } from '@/components/admin/BackupPanel'
import { CorrectionsReview } from '@/components/admin/CorrectionsReview'
import { DevicePanel } from '@/components/admin/DevicePanel'
import { EntriesReview } from '@/components/admin/EntriesReview'
import { OvertimeReview } from '@/components/admin/OvertimeReview'
import { TeamStatus } from '@/components/admin/TeamStatus'
import { UsersManager } from '@/components/admin/UsersManager'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'

export default function Admin() {
  // En la dirección, para que un aviso pueda llevar a su pestaña.
  const [params, setParams] = useSearchParams()
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight md:text-3xl">Administración</h1>
        <p className="text-muted-foreground">Estado de la plantilla, revisión de fichajes, usuarios y copias.</p>
      </div>

      <Tabs
        value={params.get('tab') ?? 'status'}
        onValueChange={(tab) => setParams({ tab }, { replace: true })}
        className="w-full"
      >
        <TabsList>
          <TabsTrigger value="status" className="gap-2 px-4">
            <LayoutDashboard className="size-4" />
            Estado
          </TabsTrigger>
          <TabsTrigger value="users" className="gap-2 px-4">
            <Users className="size-4" />
            Usuarios
          </TabsTrigger>
          <TabsTrigger value="entries" className="gap-2 px-4">
            <Clock3 className="size-4" />
            Fichajes
          </TabsTrigger>
          <TabsTrigger value="corrections" className="gap-2 px-4">
            <FilePen className="size-4" />
            Correcciones
          </TabsTrigger>
          <TabsTrigger value="overtime" className="gap-2 px-4">
            <Hourglass className="size-4" />
            Horas extra
          </TabsTrigger>
          <TabsTrigger value="audit" className="gap-2 px-4">
            <History className="size-4" />
            Auditoría
          </TabsTrigger>
          <TabsTrigger value="backups" className="gap-2 px-4">
            <DatabaseBackup className="size-4" />
            Copias
          </TabsTrigger>
          <TabsTrigger value="device" className="gap-2 px-4">
            <Monitor className="size-4" />
            Este PC
          </TabsTrigger>
        </TabsList>

        <TabsContent value="status" className="mt-5">
          <TeamStatus />
        </TabsContent>
        <TabsContent value="users" className="mt-5">
          <UsersManager />
        </TabsContent>
        <TabsContent value="entries" className="mt-5">
          <EntriesReview />
        </TabsContent>
        <TabsContent value="corrections" className="mt-5">
          <CorrectionsReview />
        </TabsContent>
        <TabsContent value="overtime" className="mt-5">
          <OvertimeReview />
        </TabsContent>
        <TabsContent value="audit" className="mt-5">
          <AuditLog />
        </TabsContent>
        <TabsContent value="backups" className="mt-5">
          <BackupPanel />
        </TabsContent>
        <TabsContent value="device" className="mt-5">
          <DevicePanel />
        </TabsContent>
      </Tabs>
    </div>
  )
}
