import { useEffect, useRef, useState } from 'react'
import { ArrowLeft, Loader2 } from 'lucide-react'

import { errorMessage, lookupCode } from '@/lib/api'
import { cn } from '@/lib/utils'
import { Keypad } from '@/components/auth/Keypad'
import type { LoginHint } from '@/lib/bindings/LoginHint'

interface CredentialsPadProps {
  /** Si falla, se muestra su mensaje y se vuelve a pedir el PIN. */
  onSubmit: (code: number, pin: string) => Promise<void>
  onBack: () => void
}

/** Código de dos dígitos y PIN, con teclado físico o en pantalla. */
export function CredentialsPad({ onSubmit, onBack }: CredentialsPadProps) {
  const root = useRef<HTMLDivElement>(null)
  const [code, setCode] = useState('')
  const [pin, setPin] = useState('')
  const [person, setPerson] = useState<LoginHint | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<{ message: string; id: number } | null>(null)

  const fail = (reason: unknown) =>
    setError((last) => ({ message: errorMessage(reason), id: (last?.id ?? 0) + 1 }))

  async function lookup(value: string) {
    setBusy(true)
    setError(null)
    try {
      setPerson(await lookupCode(Number(value)))
    } catch (reason) {
      fail(reason)
      setCode('')
    } finally {
      setBusy(false)
    }
  }

  async function submit(value: string) {
    setBusy(true)
    setError(null)
    try {
      await onSubmit(Number(code), value)
    } catch (reason) {
      fail(reason)
    } finally {
      setPin('')
      setBusy(false)
    }
  }

  function digit(value: string) {
    if (busy) return
    if (!person) {
      const next = code + value
      setCode(next)
      if (next.length === 2) void lookup(next)
      return
    }
    const next = pin + value
    setPin(next)
    if (next.length === person.pin_length) void submit(next)
  }

  function backspace() {
    if (busy) return
    if (person) setPin(pin.slice(0, -1))
    else setCode(code.slice(0, -1))
  }

  function back() {
    if (busy) return
    if (!person) {
      onBack()
      return
    }
    setPerson(null)
    setCode('')
    setPin('')
    setError(null)
  }

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.ctrlKey || event.altKey || event.metaKey || event.repeat) return
      // Con un diálogo abierto encima, el teclado es solo del diálogo.
      const dialog = document.querySelector('[role="dialog"]')
      if (dialog && !dialog.contains(root.current)) return
      if (/^\d$/.test(event.key)) digit(event.key)
      else if (event.key === 'Backspace') backspace()
      else if (event.key === 'Escape' && !dialog) back()
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  })

  return (
    <div ref={root}>
      <button
        type="button"
        onClick={back}
        disabled={busy}
        className="mb-2 flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground disabled:opacity-50"
      >
        <ArrowLeft className="size-4" />
        {person ? 'Cambiar de usuario' : 'Volver'}
      </button>

      <div key={error?.id} className={cn(error && 'animate-shake')}>
        <h2 className="text-center text-lg font-semibold">
          {person
            ? `Hola, ${person.full_name.split(' ')[0]}`
            : 'Introduce tu número de usuario'}
        </h2>
        <p className="text-center text-sm text-muted-foreground">
          {person
            ? `Introduce tu PIN de ${person.pin_length} dígitos`
            : 'Son los dos dígitos que te ha dado tu administrador'}
        </p>

        <div
          className={cn(
            'my-4 flex h-16 items-center justify-center gap-3 rounded-2xl border-2 bg-muted/40',
            (person ? pin : code) ? 'border-primary' : 'border-muted',
          )}
        >
          {busy ? (
            <Loader2 className="size-6 animate-spin text-primary" />
          ) : person ? (
            Array.from({ length: person.pin_length }, (_, i) => (
              <span
                key={i}
                className={cn(
                  'size-4 rounded-full transition-all',
                  i < pin.length ? 'scale-110 bg-primary' : 'bg-muted-foreground/30',
                )}
              />
            ))
          ) : (
            <span className="font-mono text-4xl font-bold tracking-[0.4em] tabular-nums">
              {code || <span className="text-muted-foreground/40">••</span>}
            </span>
          )}
        </div>
      </div>

      <p
        role="alert"
        className="mb-2 min-h-5 text-center text-sm font-medium text-destructive"
      >
        {error?.message}
      </p>

      <Keypad onDigit={digit} onBackspace={backspace} disabled={busy} />
    </div>
  )
}
