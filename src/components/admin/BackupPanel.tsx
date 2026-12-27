import { useCallback, useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { FolderCog, HardDriveDownload, History, Save } from 'lucide-react'
import { toast } from 'sonner'

import {
  backUpNow,
  backupStatus,
  chooseBackupFolder,
  errorMessage,
  exportEverything,
} from '@/lib/api'
import { formatDateTime } from '@/lib/format'
import { useAuthStore } from '@/stores/auth-store'
import { useExport } from '@/hooks/use-export'
import { BACKUP_CHANGED } from '@/components/admin/BackupWarning'
import { RestoreDialog } from '@/components/admin/RestoreDialog'
import { ExportButton } from '@/components/reports/ExportButton'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import type { BackupStatus } from '@/lib/bindings/BackupStatus'

const REFRESH_MS = 10_000

/** Los avisos no están aquí: `BackupWarning` los enseña en todas las pantallas. */
export function BackupPanel() {
  const navigate = useNavigate()
  const signOut = useAuthStore((s) => s.signOut)
  const { exporting, run } = useExport<'full'>()
  const [status, setStatus] = useState<BackupStatus | null>(null)
  const [busy, setBusy] = useState(false)
  const [restoring, setRestoring] = useState(false)

  const load = useCallback(() => {
    backupStatus().then(setStatus, (error: unknown) =>
      toast.error('No se pudo leer el estado de las copias', {
        id: 'backup-status',
        description: errorMessage(error),
      }),
    )
  }, [])

  useEffect(() => {
    load()
    const timer = setInterval(load, REFRESH_MS)
    return () => clearInterval(timer)
  }, [load])

  async function act(failure: string, task: () => Promise<void>) {
    setBusy(true)
    try {
      await task()
    } catch (error) {
      toast.error(failure, { description: errorMessage(error) })
    } finally {
      setBusy(false)
      load()
      window.dispatchEvent(new Event(BACKUP_CHANGED))
    }
  }

  const copyNow = () =>
    act('No se pudo hacer la copia', async () => {
      const { problems } = await backUpNow()
      if (problems.length === 0) toast.success('Copia hecha en las dos carpetas')
      else toast.warning('Copia incompleta', { description: problems.join(' ') })
    })

  const chooseFolder = () =>
    act('No se pudo usar esa carpeta', async () => {
      const folder = await chooseBackupFolder()
      if (folder) toast.success('Segunda carpeta guardada', { description: folder })
    })

  function restored() {
    void navigate('/', { replace: true })
    // Rust ya ha terminado la sesión. Salir borra los avisos, así que el nuevo va después.
    signOut().catch(() => {})
    toast.success('Copia restaurada', { description: 'Vuelve a identificarte para continuar.' })
  }

  return (
    <div className="space-y-5">
      <Card>
        <CardHeader>
          <CardTitle>Copias de seguridad</CardTitle>
          <CardDescription>
            Cada día se hace una copia en este PC y otra en la segunda carpeta. Se guardan las 30
            últimas y la última de cada mes.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid gap-3 md:grid-cols-2">
            <Folder title="Este PC" path={status?.local_folder} last={status?.last_local} />
            <Folder title="Segunda carpeta" path={status?.second_folder} last={status?.last_second} />
          </div>
          <div className="flex flex-wrap gap-2">
            <Button className="h-11 gap-2" disabled={busy} onClick={() => void copyNow()}>
              <Save className="size-4" />
              Copiar ahora
            </Button>
            <Button
              variant="secondary"
              className="h-11 gap-2"
              disabled={busy}
              onClick={() => void chooseFolder()}
            >
              <FolderCog className="size-4" />
              {status?.second_folder ? 'Cambiar segunda carpeta' : 'Elegir segunda carpeta'}
            </Button>
            <Button
              variant="outline"
              className="h-11 gap-2"
              disabled={busy}
              onClick={() => setRestoring(true)}
            >
              <History className="size-4" />
              Restaurar una copia
            </Button>
          </div>
          <p className="text-sm text-muted-foreground">
            Las copias contienen datos personales. Usa un disco distinto al de este PC y guárdalo en
            un lugar protegido.
          </p>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Copia completa</CardTitle>
          <CardDescription>
            Una carpeta con todos los datos: la base de datos, una hoja CSV por tabla y un manifiesto
            para comprobar que no falta nada.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <ExportButton
            label="Exportar todo"
            icon={HardDriveDownload}
            busy={exporting !== null}
            disabled={exporting !== null}
            onClick={() => void run('full', exportEverything)}
          />
        </CardContent>
      </Card>

      {restoring && <RestoreDialog onClose={() => setRestoring(false)} onRestored={restored} />}
    </div>
  )
}

function Folder({
  title,
  path,
  last,
}: {
  title: string
  path?: string | null
  last?: string | null
}) {
  return (
    <div className="space-y-1 rounded-xl border p-4 text-sm">
      <p className="font-medium">{title}</p>
      <p className="break-all text-muted-foreground">{path ?? 'Sin elegir'}</p>
      <p>Última copia: {formatDateTime(last)}</p>
    </div>
  )
}
