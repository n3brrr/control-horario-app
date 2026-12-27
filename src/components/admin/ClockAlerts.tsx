import { AlertTriangle } from 'lucide-react'

import { ACTION_LABELS } from '@/lib/clock'
import { formatDateTime } from '@/lib/format'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import type { ClockAlert } from '@/lib/bindings/ClockAlert'

/** Fichajes guardados con el reloj del PC atrasado. */
export function ClockAlerts({ alerts }: { alerts: ClockAlert[] }) {
  if (alerts.length === 0) return null
  return (
    <Card className="border-amber-300">
      <CardHeader className="pb-2">
        <CardTitle className="flex items-center gap-2 text-lg">
          <AlertTriangle className="size-5 text-amber-500" />
          Fichajes con hora sospechosa
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-3">
        <p className="text-sm text-muted-foreground">
          Se guardaron con una hora anterior a la del fichaje previo. Comprueba la
          fecha y la hora del PC.
        </p>
        <ul className="max-h-40 space-y-1 overflow-y-auto text-sm">
          {alerts.map((alert) => (
            <li key={alert.client_id} className="flex justify-between gap-4">
              <span className="truncate">
                <span className="font-mono">{String(alert.user_code).padStart(2, '0')}</span>{' '}
                {alert.full_name} · {ACTION_LABELS[alert.action]}
              </span>
              <span className="shrink-0 tabular-nums">{formatDateTime(alert.occurred_at)}</span>
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  )
}
