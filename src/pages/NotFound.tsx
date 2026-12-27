import { Link } from 'react-router-dom'
import { ArrowLeft, FileQuestion } from 'lucide-react'
import { Button } from '@/components/ui/button'

export default function NotFound() {
  return (
    <div className="flex min-h-dvh flex-col items-center justify-center gap-4 bg-background p-6 text-center">
      <FileQuestion className="size-16 text-muted-foreground" />
      <h1 className="text-2xl font-semibold">Página no encontrada</h1>
      <p className="text-muted-foreground">
        La página que buscas no existe o no tienes acceso a ella.
      </p>
      <Button asChild className="gap-2">
        <Link to="/">
          <ArrowLeft className="size-4" />
          Volver al inicio
        </Link>
      </Button>
    </div>
  )
}
