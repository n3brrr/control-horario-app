import { Navigate, Outlet } from 'react-router-dom'

import { useAuthStore, isAdmin } from '@/stores/auth-store'

/** Solo decide qué se pinta: los permisos de verdad los comprueba Rust. */
export function ProtectedRoute({ requireAdmin = false }: { requireAdmin?: boolean }) {
  const profile = useAuthStore((s) => s.profile)

  if (!profile) return <Navigate to="/" replace />
  if (requireAdmin && !isAdmin(profile.role)) return <Navigate to="/dashboard" replace />
  return <Outlet />
}
