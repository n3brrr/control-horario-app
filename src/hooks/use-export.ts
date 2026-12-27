import { useState } from 'react'
import { toast } from 'sonner'

import { errorMessage } from '@/lib/api'

/** Lanza una exportación cada vez y avisa de dónde ha quedado el archivo. */
export function useExport<Kind extends string>() {
  const [exporting, setExporting] = useState<Kind | null>(null)

  /** `task` devuelve la ruta guardada, o `null` si la persona ha cancelado. */
  async function run(kind: Kind, task: () => Promise<string | null>) {
    setExporting(kind)
    try {
      const path = await task()
      if (path !== null) toast.success('Archivo guardado', { description: path })
    } catch (error) {
      toast.error('No se pudo exportar', { description: errorMessage(error) })
    } finally {
      setExporting(null)
    }
  }

  return { exporting, run }
}
