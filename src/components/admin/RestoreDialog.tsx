import { useEffect, useState, type FormEvent } from 'react'
import { AlertTriangle, FolderOpen } from 'lucide-react'

import { chooseBackup, errorMessage, listBackups, restoreBackup } from '@/lib/api'
import { ACTION_LABELS } from '@/lib/clock'
import { formatDate, formatDateTime } from '@/lib/format'
import { PinField } from '@/components/auth/PinField'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { BackupPreview } from '@/lib/bindings/BackupPreview'

const PIN_LENGTH = 6

/** El nombre de una copia lleva su fecha y, si se guardó antes de restaurar, también la hora. */
function describe(name: string): string {
  const [, day, h, m] = /(\d{4}-\d\d-\d\d)(?:-(\d\d)(\d\d)\d\d\.db)?/.exec(name) ?? []
  if (!day) return name
  return name.startsWith('antes-de-restaurar')
    ? `${formatDate(day)}, ${h}:${m} · guardada antes de restaurar`
    : formatDate(day)
}

/** Elegir una copia, ver qué se perdería y confirmar con el PIN de un administrador. */
export function RestoreDialog({
  onClose,
  onRestored,
}: {
  onClose: () => void
  onRestored: () => void
}) {
  const [copies, setCopies] = useState<string[] | null>(null)
  const [preview, setPreview] = useState<BackupPreview | null>(null)
  const [code, setCode] = useState('')
  const [pin, setPin] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    listBackups().then(setCopies, (reason: unknown) => {
      setCopies([])
      setError(errorMessage(reason))
    })
  }, [])

  async function run(task: () => Promise<void>) {
    setBusy(true)
    setError(null)
    try {
      await task()
    } catch (reason) {
      setError(errorMessage(reason))
    } finally {
      setBusy(false)
    }
  }

  const choose = (name?: string) =>
    run(async () => {
      const chosen = await chooseBackup(name)
      if (chosen) setPreview(chosen)
    })

  function confirm(event: FormEvent) {
    event.preventDefault()
    if (!/^\d{1,2}$/.test(code) || pin.length !== PIN_LENGTH) {
      setError('Escribe el número y el PIN de 6 dígitos de un administrador.')
      return
    }
    void run(async () => {
      try {
        await restoreBackup(Number(code), pin)
      } catch (reason) {
        setPin('')
        throw reason
      }
      onRestored()
    })
  }

  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Restaurar una copia</DialogTitle>
          <DialogDescription>
            {preview
              ? 'Los datos actuales se sustituyen por los de la copia.'
              : 'Elige la copia. Todavía no se cambia nada.'}
          </DialogDescription>
        </DialogHeader>

        {preview ? (
          <form onSubmit={confirm} className="space-y-4">
            <Contents preview={preview} />
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="restore-code">Número de administrador</Label>
                <Input
                  id="restore-code"
                  className="h-11"
                  inputMode="numeric"
                  autoComplete="off"
                  autoFocus
                  maxLength={2}
                  value={code}
                  onChange={(event) => setCode(event.target.value.replace(/\D/g, ''))}
                />
              </div>
              <PinField id="restore-pin" label="PIN" length={PIN_LENGTH} value={pin} onChange={setPin} />
            </div>
            <Problem text={error} />
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={busy}
                onClick={() => {
                  setPreview(null)
                  setError(null)
                }}
              >
                Elegir otra
              </Button>
              <Button type="submit" variant="destructive" disabled={busy}>
                {busy ? 'Restaurando…' : 'Restaurar'}
              </Button>
            </div>
          </form>
        ) : (
          <div className="space-y-4">
            {copies !== null && copies.length === 0 && (
              <p className="text-sm text-muted-foreground">
                No hay copias en este PC. Búscala en la segunda carpeta.
              </p>
            )}
            {copies !== null && copies.length > 0 && (
              <ul className="max-h-64 space-y-1 overflow-y-auto">
                {copies.map((name) => (
                  <li key={name}>
                    <Button
                      variant="ghost"
                      className="h-10 w-full justify-start"
                      disabled={busy}
                      onClick={() => void choose(name)}
                    >
                      {describe(name)}
                    </Button>
                  </li>
                ))}
              </ul>
            )}
            <Problem text={error} />
            <Button
              variant="outline"
              className="h-11 w-full gap-2"
              disabled={busy}
              onClick={() => void choose()}
            >
              <FolderOpen className="size-4" />
              {busy ? 'Comprobando…' : 'Buscar en otra carpeta'}
            </Button>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

function Problem({ text }: { text: string | null }) {
  return (
    text && (
      <p role="alert" className="text-sm font-medium text-destructive">
        {text}
      </p>
    )
  )
}

function Contents({ preview }: { preview: BackupPreview }) {
  const { losses } = preview
  return (
    <div className="space-y-3 text-sm">
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 rounded-xl bg-muted/60 p-3">
        <dt className="text-muted-foreground">Copia del</dt>
        <dd className="font-medium">
          {preview.created_at ? formatDateTime(preview.created_at) : 'Fecha desconocida'}
        </dd>
        <dt className="text-muted-foreground">Empresa</dt>
        <dd className="break-words">{preview.company || '—'}</dd>
        <dt className="text-muted-foreground">Contiene</dt>
        <dd>
          {preview.employees} personas de alta y {preview.punches} fichajes
        </dd>
        <dt className="text-muted-foreground">Último fichaje</dt>
        <dd>{formatDateTime(preview.last_punch_at)}</dd>
      </dl>

      {preview.altered && (
        <Warning>
          El registro de esta copia fue modificado fuera de la app. Se puede restaurar, pero la
          verificación seguirá indicándolo.
        </Warning>
      )}
      {losses === null && (
        <p>
          No se puede comparar con los datos actuales. Los fichajes posteriores a la copia no
          estarán.
        </p>
      )}
      {losses && losses.punches === 0 && losses.changes === 0 && (
        <p>La copia contiene todo lo que hay ahora. No se pierde nada.</p>
      )}
      {losses && (losses.punches > 0 || losses.changes > 0) && (
        <Warning>
          <span className="font-medium">
            Se perderá lo que no está en la copia. Fichajes: {losses.punches}. Otros cambios:{' '}
            {losses.changes}.
          </span>
          <ul className="mt-2 max-h-32 space-y-1 overflow-y-auto">
            {losses.latest.map((punch) => (
              <li key={`${punch.user_code}-${punch.occurred_at}-${punch.action}`}>
                {punch.full_name} · {ACTION_LABELS[punch.action]} ·{' '}
                {formatDateTime(punch.occurred_at)}
              </li>
            ))}
          </ul>
          {losses.punches > losses.latest.length && (
            <p>Se muestran los {losses.latest.length} más recientes.</p>
          )}
        </Warning>
      )}
      {losses && <p>Antes de restaurar se guarda una copia de los datos actuales en este PC.</p>}
    </div>
  )
}

function Warning({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex gap-2 rounded-xl border border-amber-300 bg-amber-50 p-3 text-amber-950">
      <AlertTriangle className="mt-0.5 size-4 shrink-0 text-amber-600" />
      <div className="min-w-0">{children}</div>
    </div>
  )
}
