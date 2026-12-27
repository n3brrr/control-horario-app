import { NavLink, Outlet, useNavigate } from 'react-router-dom'
import {
  BarChart3,
  BookOpenCheck,
  CalendarCheck,
  CalendarClock,
  CalendarDays,
  CalendarRange,
  Clock3,
  FileText,
  LayoutDashboard,
  LogOut,
  ShieldCheck,
  UserRound,
} from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage } from '@/lib/api'
import { useAttentionRefresh } from '@/hooks/use-attention'
import { useIdle } from '@/hooks/use-idle'
import { BackupWarning } from '@/components/admin/BackupWarning'
import { Button } from '@/components/ui/button'
import { useAttention } from '@/stores/attention'
import { useAuthStore, isAdmin } from '@/stores/auth-store'
import { cn } from '@/lib/utils'

const baseNavItems = [
  { to: '/dashboard', label: 'Mi jornada', icon: LayoutDashboard },
  { to: '/mi-planificacion', label: 'Mi planificación', icon: CalendarCheck },
  { to: '/calendario', label: 'Calendario', icon: CalendarDays },
  { to: '/vacaciones', label: 'Vacaciones y ausencias', icon: CalendarRange },
  { to: '/estadisticas', label: 'Estadísticas', icon: BarChart3 },
  { to: '/mi-registro', label: 'Registro de jornada', icon: BookOpenCheck },
  { to: '/perfil', label: 'Perfil', icon: UserRound },
]

const adminNavItems = [
  { to: '/planificacion', label: 'Planificación', icon: CalendarClock },
  { to: '/informes', label: 'Informes', icon: FileText },
  { to: '/admin', label: 'Administración', icon: ShieldCheck },
]

export function AppShell() {
  const profile = useAuthStore((s) => s.profile)
  const signOut = useAuthStore((s) => s.signOut)
  const refreshProfile = useAuthStore((s) => s.refreshProfile)
  const navigate = useNavigate()

  const admin = isAdmin(profile?.role)
  useAttentionRefresh(admin)
  const waiting = useAttention((s) => s.data?.count ?? 0)
  const items = admin ? [...baseNavItems, ...adminNavItems] : baseNavItems

  function handleSignOut() {
    void navigate('/', { replace: true })
    signOut().catch((error: unknown) =>
      toast.error('No se pudo cerrar la sesión', { description: errorMessage(error) }),
    )
  }

  // Si la sesión ya había terminado en Rust, `refreshProfile` falla y vuelve al inicio.
  useIdle({
    limitMs: 5 * 60_000,
    onIdle: handleSignOut,
    onActive: () => void refreshProfile().catch(() => {}),
  })

  const initials = (profile?.full_name ?? '?')
    .split(' ')
    .map((w) => w[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()

  return (
    <div className="flex min-h-dvh bg-background">
      <aside className="fixed inset-y-0 left-0 z-40 flex w-20 flex-col border-r bg-card md:w-64">
        <div className="flex h-20 items-center justify-center gap-2 border-b md:justify-start md:px-6">
          <div className="flex size-11 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-foreground">
            <Clock3 className="size-6" />
          </div>
          <span className="hidden text-lg font-semibold tracking-tight md:block">
            Control Horario
          </span>
        </div>

        <nav className="flex-1 space-y-1 overflow-y-auto p-3">
          {items.map(({ to, label, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              className={({ isActive }) =>
                cn(
                  'flex h-11 items-center justify-center gap-3 rounded-xl px-3 text-sm font-medium transition-colors md:justify-start',
                  isActive
                    ? 'bg-primary text-primary-foreground shadow-sm'
                    : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                )
              }
            >
              <Icon className="size-6 shrink-0" />
              <span className="hidden truncate md:block">{label}</span>
              {to === '/admin' && waiting > 0 && (
                <span
                  className="rounded-full bg-amber-400 px-1.5 text-xs font-bold text-amber-950 tabular-nums md:ml-auto"
                  title={waiting === 1 ? '1 asunto por atender' : `${waiting} asuntos por atender`}
                >
                  {waiting}
                </span>
              )}
            </NavLink>
          ))}
        </nav>

        <div className="border-t p-3">
          <div className="mb-3 flex items-center justify-center gap-3 md:justify-start md:px-2">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-full bg-secondary text-sm font-semibold">
              {initials}
            </div>
            <div className="hidden min-w-0 md:block">
              <p className="truncate text-sm font-medium">{profile?.full_name || 'Usuario'}</p>
              <p className="truncate text-xs text-muted-foreground">
                {admin ? 'Administrador' : 'Empleado'}
                {profile?.user_code != null &&
                  ` · Número ${String(profile.user_code).padStart(2, '0')}`}
              </p>
            </div>
          </div>
          <Button
            variant="outline"
            className="h-12 w-full gap-2"
            onClick={handleSignOut}
          >
            <LogOut className="size-5" />
            <span className="hidden md:block">Cerrar sesión</span>
          </Button>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col pl-20 md:pl-64">
        <header className="sticky top-0 z-30 flex h-16 items-center justify-between border-b bg-card/80 px-4 backdrop-blur md:px-8">
          <div className="flex items-center gap-2 text-muted-foreground">
            <UserRound className="size-5" />
            <span className="text-sm font-medium">
              {admin ? 'Panel de administración' : 'Panel de empleado'}
            </span>
          </div>
          <div className="flex items-center gap-3">
            <span
              className={cn(
                'inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-semibold',
                admin ? 'bg-primary/10 text-primary' : 'bg-secondary text-secondary-foreground',
              )}
            >
              {admin ? 'ADMIN' : 'EMPLEADO'}
            </span>
          </div>
        </header>
        {admin && <BackupWarning />}

        <div className="flex-1 p-4 md:p-8">
          <Outlet />
        </div>
      </main>
    </div>
  )
}
