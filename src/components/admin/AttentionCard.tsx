import type { ReactNode } from 'react'
import { BellRing, ChevronRight, Info } from 'lucide-react'
import { Link } from 'react-router-dom'

import { formatDate, formatDateTime, formatMinutes } from '@/lib/format'
import { monthLabel } from '@/lib/months'
import { useAttention } from '@/stores/attention'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import type { LimitWarning } from '@/lib/bindings/LimitWarning'

const plural = (count: number, one: string, many: string) =>
  `${count} ${count === 1 ? one : many}`

function describe({ kind, work_date, minutes, limit_minutes }: LimitWarning): string {
  switch (kind) {
    case 'rest':
      return `${formatMinutes(minutes)} de descanso antes de la jornada del ${formatDate(work_date)} (mínimo ${formatMinutes(limit_minutes)})`
    case 'long_day':
      return `${formatMinutes(minutes)} trabajadas el ${formatDate(work_date)} (máximo ${formatMinutes(limit_minutes)})`
    case 'yearly_overtime':
      return `${formatMinutes(minutes)} extra este año sin compensar (tope ${formatMinutes(limit_minutes)})`
  }
}

export function AttentionCard() {
  const { data, error } = useAttention()
  if (error) {
    return (
      <p role="alert" className="rounded-xl bg-red-50 px-4 py-3 text-sm text-red-900">
        No se pudieron leer los avisos: {error}
      </p>
    )
  }
  if (!data || (data.count === 0 && data.limits.length === 0)) return null

  return (
    <Card className={data.count > 0 ? 'border-amber-300' : undefined}>
      <CardHeader className="pb-2">
        <CardTitle className="flex items-center gap-2 text-lg">
          <BellRing className="size-5 text-amber-500" />
          Requiere atención
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 text-sm">
        {data.count > 0 && (
          <ul className="max-h-72 divide-y overflow-y-auto rounded-xl border">
            {data.corrections > 0 && (
              <Item to="/admin?tab=corrections">
                {plural(data.corrections, 'corrección por revisar', 'correcciones por revisar')}
              </Item>
            )}
            {data.absences > 0 && (
              <Item to="/vacaciones">
                {plural(data.absences, 'ausencia por revisar', 'ausencias por revisar')}
              </Item>
            )}
            {data.overtime > 0 && (
              <Item to="/admin?tab=overtime">
                {plural(
                  data.overtime,
                  'solicitud de horas extra por revisar',
                  'solicitudes de horas extra por revisar',
                )}
              </Item>
            )}
            {data.open_entries.map((entry) => (
              <Item key={entry.entry_id} to="/admin?tab=entries">
                <b>{entry.full_name}</b> tiene sin cerrar la jornada del{' '}
                {formatDate(entry.work_date)}
              </Item>
            ))}
            {data.missing_shifts.map((shift) => (
              <Item key={shift.shift_id} to={`/planificacion?dia=${shift.shift_date}`}>
                <b>{shift.full_name}</b> no ha fichado su turno: {formatDateTime(shift.starts_at)}
              </Item>
            ))}
            {data.disputed_months.map((item) => (
              <Item
                key={`${item.user_id}/${item.month}`}
                to={`/mi-registro?mes=${item.month}&persona=${item.user_id}`}
              >
                <b>{item.full_name}</b> no está conforme con {monthLabel(item.month).toLowerCase()}
              </Item>
            ))}
          </ul>
        )}

        {data.limits.length > 0 && (
          <div className="rounded-xl bg-muted/60 px-4 py-3">
            <p className="flex items-center gap-2 font-medium">
              <Info className="size-4 text-muted-foreground" />
              Límites de jornada
            </p>
            <ul className="mt-2 max-h-40 space-y-1 overflow-y-auto">
              {data.limits.map((limit) => (
                <li key={`${limit.user_id}/${limit.kind}/${limit.work_date}`}>
                  <b>{limit.full_name}</b>: {describe(limit)}
                </li>
              ))}
            </ul>
            <p className="mt-2 text-xs text-muted-foreground">
              Son los límites generales del Estatuto de los Trabajadores. Revisa tu convenio: puede
              fijar otros.
            </p>
          </div>
        )}
      </CardContent>
    </Card>
  )
}

function Item({ to, children }: { to: string; children: ReactNode }) {
  return (
    <li>
      <Link
        to={to}
        className="flex items-center justify-between gap-3 px-4 py-3 outline-none hover:bg-accent focus-visible:bg-accent"
      >
        <span className="min-w-0 break-words">{children}</span>
        <ChevronRight className="size-4 shrink-0 text-muted-foreground" />
      </Link>
    </li>
  )
}
