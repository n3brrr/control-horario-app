import { Loader2, type LucideIcon } from 'lucide-react'

import { Button } from '@/components/ui/button'

export function ExportButton({
  label,
  icon: Icon,
  busy,
  disabled,
  primary,
  onClick,
}: {
  label: string
  icon: LucideIcon
  busy: boolean
  disabled: boolean
  primary?: boolean
  onClick: () => void
}) {
  return (
    <Button
      variant={primary ? 'default' : 'secondary'}
      className="h-11 gap-2 px-5"
      onClick={onClick}
      disabled={disabled}
    >
      {busy ? <Loader2 className="size-4 animate-spin" /> : <Icon className="size-4" />}
      {label}
    </Button>
  )
}
