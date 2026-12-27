import type { ComponentType } from 'react'
import { RouterProvider, createBrowserRouter } from 'react-router-dom'
import { Toaster } from 'sonner'

import { CloseAppDialog } from '@/components/kiosk/CloseAppDialog'
import { AppShell } from '@/components/layout/AppShell'
import { ProtectedRoute } from '@/components/layout/ProtectedRoute'
import { StartupGate } from '@/components/layout/StartupGate'
import Kiosk from '@/pages/Kiosk'
import Login from '@/pages/Login'
import NotFound from '@/pages/NotFound'

/** Carga una pantalla la primera vez que se abre. Mientras, se sigue viendo la anterior. */
const page = (load: () => Promise<{ default: ComponentType }>) => async () => ({
  Component: (await load()).default,
})

const router = createBrowserRouter([
  { path: '/', element: <Kiosk /> },
  { path: '/login', element: <Login /> },
  { path: '/recuperar', lazy: page(() => import('@/pages/Recover')) },
  {
    element: <ProtectedRoute />,
    children: [
      {
        element: <AppShell />,
        children: [
          { path: 'dashboard', lazy: page(() => import('@/pages/Dashboard')) },
          { path: 'mi-planificacion', lazy: page(() => import('@/pages/MiPlanificacion')) },
          { path: 'calendario', lazy: page(() => import('@/pages/Calendario')) },
          { path: 'vacaciones', lazy: page(() => import('@/pages/Vacaciones')) },
          { path: 'estadisticas', lazy: page(() => import('@/pages/Estadisticas')) },
          { path: 'mi-registro', lazy: page(() => import('@/pages/MiRegistro')) },
          { path: 'perfil', lazy: page(() => import('@/pages/Perfil')) },
          {
            element: <ProtectedRoute requireAdmin />,
            children: [
              { path: 'planificacion', lazy: page(() => import('@/pages/Planificacion')) },
              { path: 'informes', lazy: page(() => import('@/pages/Informes')) },
              { path: 'admin', lazy: page(() => import('@/pages/Admin')) },
            ],
          },
        ],
      },
    ],
  },
  { path: '*', element: <NotFound /> },
])

export default function App() {
  return (
    <>
      <StartupGate>
        <RouterProvider router={router} />
        <CloseAppDialog />
      </StartupGate>
      <Toaster position="top-center" richColors />
    </>
  )
}
