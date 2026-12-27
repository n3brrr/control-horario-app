import { Users } from 'lucide-react'

import { formatMinutes } from '@/lib/format'
import { MonthStateBadge } from '@/components/reports/MonthStateBadge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { MonthOverview } from '@/lib/bindings/MonthOverview'

/** Cómo va la revisión del mes en toda la plantilla. */
export function MonthTeam({
  people,
  selected,
  onSelect,
}: {
  people: MonthOverview[]
  selected: string
  onSelect: (userId: string) => void
}) {
  const reviewed = people.filter(({ state }) =>
    ['agreed', 'disputed', 'answered'].includes(state),
  ).length

  return (
    <Card>
      <CardHeader className="pb-4">
        <CardTitle className="flex flex-wrap items-center gap-2 text-lg">
          <Users className="size-5 text-primary" />
          Plantilla
          <span className="text-sm font-normal text-muted-foreground">
            {reviewed} de {people.length} han revisado este mes
          </span>
        </CardTitle>
      </CardHeader>
      <CardContent>
        {people.length === 0 ? (
          <p className="py-6 text-center text-sm text-muted-foreground">
            Nadie tiene jornadas en este mes.
          </p>
        ) : (
          <div className="max-h-96 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Empleado</TableHead>
                  <TableHead>Horas</TableHead>
                  <TableHead>Revisión</TableHead>
                  <TableHead>Comentario</TableHead>
                  <TableHead />
                </TableRow>
              </TableHeader>
              <TableBody>
                {people.map((person) => (
                  <TableRow
                    key={person.user_id}
                    data-state={person.user_id === selected ? 'selected' : undefined}
                  >
                    <TableCell className="font-medium">
                      {person.full_name}
                      {!person.active && (
                        <span className="ml-1 font-normal text-muted-foreground">(de baja)</span>
                      )}
                    </TableCell>
                    <TableCell className="tabular-nums">
                      {formatMinutes(person.total_minutes)}
                    </TableCell>
                    <TableCell>
                      <MonthStateBadge state={person.state} />
                    </TableCell>
                    <TableCell className="max-w-72 text-xs whitespace-normal">
                      {person.comment ?? person.blocked_by ?? ''}
                    </TableCell>
                    <TableCell className="text-right">
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-9"
                        aria-label={`Ver el mes de ${person.full_name}`}
                        onClick={() => onSelect(person.user_id)}
                      >
                        Ver
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
