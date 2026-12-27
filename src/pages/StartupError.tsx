import { useState } from 'react'
import { DatabaseZap, History } from 'lucide-react'

import { ApiError } from '@/lib/api'
import { RestoreDialog } from '@/components/admin/RestoreDialog'
import { ExitButton } from '@/components/layout/ExitButton'
import { Button } from '@/components/ui/button'

const TITLES: Partial<Record<ApiError['code'], string>> = {
  database_corrupt: 'Los datos están dañados',
  database_missing: 'Falta el archivo de datos',
  database_unavailable: 'No se pueden abrir los datos',
  schema_too_new: 'Esta versión de la app es antigua',
}

/** Con un disco sin permisos o una app antigua, los datos siguen ahí: no hay que sustituirlos. */
const RESTORABLE: ApiError['code'][] = ['database_corrupt', 'database_missing']

export default function StartupError({
  error,
  onRestored,
}: {
  error: Error
  onRestored: () => void
}) {
  const [restoring, setRestoring] = useState(false)
  const restorable = error instanceof ApiError && RESTORABLE.includes(error.code)
  const title =
    (error instanceof ApiError && TITLES[error.code]) ||
    'La aplicación no ha podido arrancar'

  return (
    <main
      role="alert"
      className="flex min-h-svh flex-col items-center justify-center gap-4 p-8 text-center"
    >
      <DatabaseZap className="size-14 text-destructive" aria-hidden />
      <h1 className="text-3xl font-semibold">{title}</h1>
      <p className="max-w-xl text-lg text-muted-foreground">{error.message}</p>
      <p className="max-w-xl text-base">
        Avisa a la persona responsable. No borres ni muevas ningún archivo:
        puede hacer falta para recuperar los registros.
      </p>
      {restorable && (
        <>
          <p className="max-w-xl text-base">
            Un administrador puede recuperar los datos desde una copia de seguridad.
          </p>
          <Button className="h-12 gap-2 px-6" onClick={() => setRestoring(true)}>
            <History className="size-5" />
            Restaurar una copia
          </Button>
        </>
      )}
      <ExitButton className="text-muted-foreground hover:text-foreground" />
      {restoring && (
        <RestoreDialog onClose={() => setRestoring(false)} onRestored={onRestored} />
      )}
    </main>
  )
}
