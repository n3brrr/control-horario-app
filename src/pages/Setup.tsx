import { useState, type FormEvent } from 'react'

import { chooseBackupFolder, errorMessage, newRecoveryCode, setupFirstAdmin } from '@/lib/api'
import { RestoreDialog } from '@/components/admin/RestoreDialog'
import { PinField } from '@/components/auth/PinField'
import { RecoveryCode } from '@/components/auth/RecoveryCode'
import { ExitButton } from '@/components/layout/ExitButton'
import { AccessCard, AccessLayout } from '@/components/layout/AccessLayout'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'

const PIN_LENGTH = 6

/**
 * Primer arranque. Nada se guarda hasta el último botón, así que cerrar la app a
 * mitad obliga a empezar de nuevo, sin dejar un código de recuperación perdido.
 */
export default function Setup({ onDone }: { onDone: () => void }) {
  const [company, setCompany] = useState('')
  const [taxId, setTaxId] = useState('')
  const [name, setName] = useState('')
  const [pin, setPin] = useState('')
  const [repeated, setRepeated] = useState('')
  const [folder, setFolder] = useState<string | null>(null)
  const [restoring, setRestoring] = useState(false)
  const [recoveryCode, setRecoveryCode] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  async function next(event: FormEvent) {
    event.preventDefault()
    if (!company.trim() || !taxId.trim() || !name.trim()) {
      setError('Rellena el nombre de la empresa, el CIF y tu nombre.')
      return
    }
    if (pin.length !== PIN_LENGTH) {
      setError(`El PIN debe tener ${PIN_LENGTH} dígitos.`)
      return
    }
    if (pin !== repeated) {
      setError('Los dos PIN no coinciden.')
      return
    }
    setError(null)
    try {
      setRecoveryCode(await newRecoveryCode())
    } catch (reason) {
      setError(errorMessage(reason))
    }
  }

  async function pickFolder() {
    setError(null)
    try {
      setFolder((await chooseBackupFolder()) ?? folder)
    } catch (reason) {
      setError(errorMessage(reason))
    }
  }

  async function finish(code: string) {
    setBusy(true)
    try {
      await setupFirstAdmin({
        company_name: company,
        company_tax_id: taxId,
        full_name: name,
        pin,
        recovery_code: code,
      })
      onDone()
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
    <AccessLayout footer={<ExitButton className="text-white/50 hover:text-white" />}>
      <AccessCard className="max-w-lg">
        {recoveryCode ? (
          <RecoveryCode
            code={recoveryCode}
            busy={busy}
            action="Terminar la configuración"
            onConfirm={() => void finish(recoveryCode)}
          >
            <p className="rounded-xl bg-muted/60 p-3 text-center text-sm">
              Tu número de usuario es el{' '}
              <span className="font-mono text-lg font-bold">01</span>. Lo
              necesitarás junto con tu PIN.
            </p>
            {problem}
          </RecoveryCode>
        ) : (
          <form onSubmit={(event) => void next(event)} className="space-y-4">
            <div>
              <h1 className="text-xl font-bold">Primer arranque</h1>
              <p className="text-sm text-muted-foreground">
                Datos de la empresa y de la persona que administrará la app.
              </p>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Field id="company" label="Empresa" value={company} onChange={setCompany} autoFocus />
              <Field id="tax-id" label="CIF o NIF" value={taxId} onChange={setTaxId} />
            </div>
            <Field id="name" label="Tu nombre y apellidos" value={name} onChange={setName} />
            <div className="grid grid-cols-2 gap-3">
              <PinField id="pin" label="PIN de 6 dígitos" length={PIN_LENGTH} value={pin} onChange={setPin} />
              <PinField id="pin-2" label="Repite el PIN" length={PIN_LENGTH} value={repeated} onChange={setRepeated} />
            </div>
            {problem}
            <Button type="submit" className="h-12 w-full">
              Continuar
            </Button>
            <div className="space-y-2 border-t pt-4 text-sm">
              <p className="break-words text-muted-foreground">
                {folder
                  ? `Las copias se guardarán también en ${folder}`
                  : 'Elige una carpeta en otro disco para guardar allí una segunda copia diaria. También puedes hacerlo después.'}
              </p>
              <div className="grid grid-cols-2 gap-3">
                <Button type="button" variant="outline" className="h-11" onClick={() => void pickFolder()}>
                  {folder ? 'Cambiar carpeta' : 'Carpeta de copias'}
                </Button>
                <Button type="button" variant="outline" className="h-11" onClick={() => setRestoring(true)}>
                  Restaurar una copia
                </Button>
              </div>
            </div>
          </form>
        )}
        {restoring && (
          <RestoreDialog onClose={() => setRestoring(false)} onRestored={onDone} />
        )}
      </AccessCard>
    </AccessLayout>
  )
}

function Field({
  id,
  label,
  value,
  onChange,
  autoFocus,
}: {
  id: string
  label: string
  value: string
  onChange: (value: string) => void
  autoFocus?: boolean
}) {
  return (
    <div className="space-y-1.5">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        className="h-11"
        autoComplete="off"
        autoFocus={autoFocus}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  )
}
