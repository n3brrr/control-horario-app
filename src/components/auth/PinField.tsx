import type { ComponentProps } from 'react'

import { cleanPin } from '@/lib/pin'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'

interface PinFieldProps
  extends Omit<ComponentProps<typeof Input>, 'value' | 'onChange'> {
  id: string
  label: string
  length: number
  value: string
  onChange: (pin: string) => void
}

export function PinField({ id, label, length, value, onChange, ...props }: PinFieldProps) {
  return (
    <div className="space-y-1.5">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type="password"
        inputMode="numeric"
        autoComplete="off"
        className="h-11 text-center text-xl tracking-[0.5em]"
        maxLength={length}
        value={value}
        onChange={(event) => onChange(cleanPin(event.target.value, length))}
        {...props}
      />
    </div>
  )
}
