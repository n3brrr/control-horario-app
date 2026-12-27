import { useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router-dom'
import { toast } from 'sonner'

import { checkRecovery, errorMessage, newRecoveryCode, recoverAdmin } from '@/lib/api'
import { PinField } from '@/components/auth/PinField'
import { RecoveryCode } from '@/components/auth/RecoveryCode'
import { AccessCard, AccessLayout } from '@/components/layout/AccessLayout'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'

const PIN_LENGTH = 6

/**
 * Cambia el PIN de un administrador con el código de recuperación. Como en el primer
 * arranque, el código nuevo se enseña antes de guardar nada.
 */
export default function Recover() {
  const navigate = useNavigate()
  const [code, setCode] = useState('')
  const [recovery, setRecovery] = useState('')
  const [pin, setPin] = useState('')
  const [repeated, setRepeated] = useState('')
  const [nextCode, setNextCode] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const request = { code: Number(code), recoveryCode: recovery, newPin: pin }

  const goHome = () => void navigate('/', { replace: true })

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (!/^\d{1,2}$/.test(code)) {
      setError('Escribe el número de usuario del administrador.')
      return
    }
    if (pin !== repeated) {
      setError('Los dos PIN no coinciden.')
      return
    }
    setBusy(true)
    setError(null)
    try {
      await checkRecovery(request)
      setNextCode(await newRecoveryCode())
    } catch (reason) {
      setError(errorMessage(reason))
    } finally {
      setBusy(false)
    }
  }

  async function finish(next: string) {
    setBusy(true)
    setError(null)
    try {
      await recoverAdmin(request, next)
      toast.success('PIN cambiado')
      goHome()
    } catch (reason) {
      setError(errorMessage(reason))
      setBusy(false)
    }
  }

  const problem = error && (
    <p role="alert" className="text-sm font-medium text-destructive">
      {error}
    </p>
  )

  return (
    <AccessLayout>
      <AccessCard className="max-w-lg">
        {nextCode ? (
          <RecoveryCode
            code={nextCode}
            busy={busy}
            action="Cambiar el PIN"
            onConfirm={() => void finish(nextCode)}
          >
            <p className="rounded-xl bg-muted/60 p-3 text-sm">
              Sustituye al código que acabas de usar, que dejará de servir al
              cambiar el PIN.
            </p>
            {problem}
          </RecoveryCode>
        ) : (
          <form onSubmit={(event) => void submit(event)} className="space-y-4">
            <div>
              <h1 className="text-xl font-bold">Recuperar el acceso</h1>
              <p className="text-sm text-muted-foreground">
                Solo para administradores. A un empleado le cambia el PIN su
                administrador.
              </p>
            </div>
            <div className="grid grid-cols-[7rem_1fr] gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="code">Número</Label>
                <Input
                  id="code"
                  className="h-11 text-center font-mono text-lg"
                  inputMode="numeric"
                  autoFocus
                  maxLength={2}
                  value={code}
                  onChange={(event) => setCode(event.target.value.replace(/\D/g, ''))}
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="recovery">Código de recuperación</Label>
                <Input
                  id="recovery"
                  className="h-11 font-mono uppercase"
                  autoComplete="off"
                  spellCheck={false}
                  value={recovery}
                  onChange={(event) => setRecovery(event.target.value)}
                />
              </div>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <PinField id="pin" label="PIN nuevo de 6 dígitos" length={PIN_LENGTH} value={pin} onChange={setPin} />
              <PinField id="pin-2" label="Repite el PIN" length={PIN_LENGTH} value={repeated} onChange={setRepeated} />
            </div>
            {problem}
            <div className="grid grid-cols-2 gap-3">
              <Button type="button" variant="outline" className="h-12" onClick={goHome}>
                Cancelar
              </Button>
              <Button type="submit" className="h-12" disabled={busy}>
                Continuar
              </Button>
            </div>
          </form>
        )}
      </AccessCard>
    </AccessLayout>
  )
}
