import type { ReactNode } from 'react'
import { Clock3 } from 'lucide-react'

import { useNow } from '@/hooks/use-now'
import { formatTime } from '@/lib/format'
import { cn } from '@/lib/utils'

/** Fondo y cabecera de las pantallas sin sesión. */
export function AccessLayout({
  children,
  footer,
}: {
  children: ReactNode
  footer?: ReactNode
}) {
  const now = useNow('minute')
  return (
    <div className="flex min-h-dvh flex-col bg-gradient-to-br from-slate-950 via-slate-900 to-blue-950 text-white">
      <header className="flex items-center justify-between px-8 py-4">
        <div className="flex items-center gap-3">
          <div className="flex size-11 items-center justify-center rounded-2xl bg-white/10">
            <Clock3 className="size-6" />
          </div>
          <span className="text-xl font-bold tracking-tight">Control Horario</span>
        </div>
        <p className="font-mono text-2xl font-semibold tabular-nums">
          {formatTime(now.toISOString())}
        </p>
      </header>
      <main className="flex flex-1 items-center justify-center px-6">{children}</main>
      <footer className="flex min-h-12 justify-center p-3">{footer}</footer>
    </div>
  )
}

/** Tarjeta blanca centrada. */
export function AccessCard({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return (
    <div
      className={cn(
        'w-full max-w-sm rounded-3xl bg-card p-6 text-card-foreground shadow-2xl',
        className,
      )}
    >
      {children}
    </div>
  )
}
