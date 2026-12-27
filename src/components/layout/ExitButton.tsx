import { LogOut } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, requestClose } from '@/lib/api'
import { cn } from '@/lib/utils'

/** Cierra la app cuando aún no hay un PIN que pedir. A pantalla completa no se ve otro botón. */
export function ExitButton({ className }: { className?: string }) {
  return (
    <button
      type="button"
      onClick={() =>
        void requestClose().catch((error: unknown) =>
          toast.error('No se pudo cerrar la aplicación', { description: errorMessage(error) }),
        )
      }
      className={cn('flex items-center gap-1.5 text-xs', className)}
    >
      <LogOut className="size-3.5" />
      Cerrar la aplicación
    </button>
  )
}
