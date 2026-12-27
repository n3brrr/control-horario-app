import { Link, useNavigate } from 'react-router-dom'

import { useIdle } from '@/hooks/use-idle'
import { useAuthStore } from '@/stores/auth-store'
import { CredentialsPad } from '@/components/auth/CredentialsPad'
import { AccessCard, AccessLayout } from '@/components/layout/AccessLayout'

/** Acceso a «Mi espacio» y a la administración. */
export default function Login() {
  const navigate = useNavigate()
  const signIn = useAuthStore((s) => s.signIn)
  const goHome = () => void navigate('/', { replace: true })
  useIdle({ limitMs: 60_000, onIdle: goHome })

  async function submit(code: number, pin: string) {
    await signIn(code, pin)
    void navigate('/dashboard', { replace: true })
  }

  return (
    <AccessLayout
      footer={
        <Link to="/recuperar" className="text-xs text-white/50 hover:text-white">
          He olvidado el PIN de administrador
        </Link>
      }
    >
      <AccessCard>
        <CredentialsPad onSubmit={submit} onBack={goHome} />
      </AccessCard>
    </AccessLayout>
  )
}
