import { Delete } from 'lucide-react'
import { cn } from '@/lib/utils'

interface KeypadProps {
  onDigit: (digit: string) => void
  onBackspace: () => void
  disabled?: boolean
}

const KEY =
  'flex h-14 items-center justify-center rounded-2xl transition-all select-none hover:bg-accent active:scale-95 disabled:pointer-events-none disabled:opacity-50'

export function Keypad({ onDigit, onBackspace, disabled }: KeypadProps) {
  return (
    <div className="grid grid-cols-3 gap-2.5">
      {['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].map((digit) => (
        <button
          key={digit}
          type="button"
          disabled={disabled}
          onClick={() => onDigit(digit)}
          className={cn(
            KEY,
            'bg-secondary text-2xl font-semibold text-secondary-foreground shadow-sm',
            digit === '0' && 'col-start-2',
          )}
        >
          {digit}
        </button>
      ))}
      <button
        type="button"
        aria-label="Borrar"
        disabled={disabled}
        onClick={onBackspace}
        className={cn(KEY, 'bg-muted text-muted-foreground')}
      >
        <Delete className="size-7" />
      </button>
    </div>
  )
}
