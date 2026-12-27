import { Check, Clock3, Loader2, X } from 'lucide-react'

import {
  absenceMeta,
  formatDays,
  type AbsenceGroup,
} from '@/lib/absences'
import { formatDate } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'

function rangeLabel(group: AbsenceGroup): string {
  return group.startDate === group.endDate
    ? formatDate(group.startDate)
    : `${formatDate(group.startDate)} – ${formatDate(group.endDate)}`
}

interface PendingAbsencesProps {
  groups: AbsenceGroup[]
  nameFor: (userId: string) => string
  busyGroupId: string | null
  onReview: (
    group: AbsenceGroup,
    status: 'aprobado' | 'rechazado',
  ) => void
}

export function PendingAbsences({
  groups,
  nameFor,
  busyGroupId,
  onReview,
}: PendingAbsencesProps) {
  if (groups.length === 0) return null

  return (
    <Card className="border-amber-200 bg-amber-50/50">
      <CardHeader className="pb-3">
        <CardTitle className="flex items-center gap-2 text-base">
          <Clock3 className="size-5 text-amber-600" />
          Solicitudes pendientes
          <Badge className="bg-amber-100 text-amber-800">{groups.length}</Badge>
        </CardTitle>
      </CardHeader>
      <CardContent className="max-h-96 space-y-2 overflow-y-auto">
        {groups.map((group) => {
          const meta = absenceMeta(group.type)
          const busy = busyGroupId === group.groupId
          return (
            <div
              key={group.groupId}
              className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-background/80 px-3 py-2"
            >
              <div className="min-w-0 flex-1">
                <p className="truncate font-medium">{nameFor(group.userId)}</p>
                <p className="mt-0.5 flex flex-wrap items-center gap-1.5 text-sm text-muted-foreground">
                  <span className={cn('size-2 rounded-full', meta.dot)} />
                  {meta.label} · {rangeLabel(group)} ·{' '}
                  {formatDays(group.days)} {group.days === 1 ? 'día' : 'días'}
                </p>
                {group.note && (
                  <p className="truncate text-xs text-muted-foreground">
                    “{group.note}”
                  </p>
                )}
              </div>
              <div className="flex shrink-0 gap-2">
                <Button
                  size="sm"
                  className="h-9 gap-1.5 bg-emerald-600 hover:bg-emerald-700"
                  onClick={() => onReview(group, 'aprobado')}
                  disabled={busy}
                >
                  {busy ? (
                    <Loader2 className="size-4 animate-spin" />
                  ) : (
                    <Check className="size-4" />
                  )}
                  Aprobar
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  className="h-9 gap-1.5 text-red-600 hover:bg-red-50 hover:text-red-700"
                  onClick={() => onReview(group, 'rechazado')}
                  disabled={busy}
                >
                  <X className="size-4" />
                  Rechazar
                </Button>
              </div>
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}
