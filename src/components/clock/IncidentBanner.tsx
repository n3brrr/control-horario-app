import { AlertTriangle } from 'lucide-react'

import { formatDate } from '@/lib/format'
import type { OpenIncident } from '@/lib/incidents'
import { Button } from '@/components/ui/button'

/** Aviso de una jornada anterior sin cerrar. */
export function IncidentBanner({
  incident,
  onReview,
}: {
  incident: OpenIncident
  onReview: () => void
}) {
  const { entry, daysOpen } = incident
  return (
    <div
      role="status"
      className="flex flex-wrap items-center gap-2 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900"
    >
      <AlertTriangle className="size-4 shrink-0" />
      <span className="min-w-0 flex-1">
        Tu jornada del {formatDate(entry.work_date)} sigue abierta desde hace{' '}
        {daysOpen === 1 ? '1 día' : `${daysOpen} días`}. Si se te olvidó fichar la
        salida, pide una corrección.
      </span>
      <Button variant="outline" size="sm" onClick={onReview}>
        Solicitar corrección
      </Button>
    </div>
  )
}
