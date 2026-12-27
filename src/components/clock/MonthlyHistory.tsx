import { useEffect, useState } from 'react'
import {
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Coffee,
  Pencil,
  Plus,
} from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, myCorrections } from '@/lib/api'
import { useMyEntries } from '@/hooks/use-my-entries'
import {
  formatDate,
  formatMinutes,
  formatMonth,
  formatTime,
  minutesToHm,
  monthBounds,
} from '@/lib/format'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Badge } from '@/components/ui/badge'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { CorrectionRequestDialog } from '@/components/clock/CorrectionRequestDialog'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'
import type { Correction } from '@/lib/bindings/Correction'
import type { RequestStatus } from '@/lib/bindings/RequestStatus'

const correctionStatus: Record<RequestStatus, string> = {
  pendiente: 'Pendiente',
  aprobado: 'Aprobada',
  rechazado: 'Rechazada',
}

export function MonthlyHistory({ refreshKey }: { refreshKey: string }) {
  const [month, setMonth] = useState(() => new Date())
  const { start, end } = monthBounds(month)
  const loaded = useMyEntries(start, end, refreshKey)
  const loading = loaded === null
  /** Qué se está corrigiendo: una jornada, o un día que falta (`entry: null`). */
  const [correcting, setCorrecting] = useState<{ entry: ClockEntry | null } | null>(null)
  const [corrections, setCorrections] = useState<Correction[]>([])
  const [requests, setRequests] = useState(0)

  useEffect(() => {
    myCorrections().then(setCorrections, (error: unknown) =>
      toast.error('No se pudieron leer tus correcciones', { description: errorMessage(error) }),
    )
  }, [requests, refreshKey])
  const entries = (loaded ?? []).toReversed()

  const worked = entries.reduce(
    (acc, e) => acc + (e.total_minutes ?? 0),
    0,
  )
  const breaks = entries.reduce(
    (acc, e) => acc + (e.total_break_minutes ?? 0),
    0,
  )
  const daysWorked = entries.filter((e) => e.status === 'off').length

  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-4">
        <CardTitle className="flex items-center gap-2 text-lg">
          <CalendarDays className="size-5 text-primary" />
          Historial mensual
        </CardTitle>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="icon"
            className="size-10"
            aria-label="Mes anterior"
            onClick={() =>
              setMonth((m) => new Date(m.getFullYear(), m.getMonth() - 1, 1))
            }
          >
            <ChevronLeft />
          </Button>
          <span className="min-w-36 text-center text-sm font-semibold">
            {formatMonth(month)}
          </span>
          <Button
            variant="outline"
            size="icon"
            className="size-10"
            aria-label="Mes siguiente"
            disabled={monthBounds(month).start >= monthBounds(new Date()).start}
            onClick={() =>
              setMonth((m) => new Date(m.getFullYear(), m.getMonth() + 1, 1))
            }
          >
            <ChevronRight />
          </Button>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid grid-cols-3 gap-3">
          <div className="rounded-xl bg-muted/60 p-3 text-center">
            <p className="text-xs text-muted-foreground">Horas trabajadas</p>
            <p className="mt-1 text-xl font-bold text-primary">
              {minutesToHm(worked)} h
            </p>
          </div>
          <div className="rounded-xl bg-muted/60 p-3 text-center">
            <p className="text-xs text-muted-foreground">Pausas</p>
            <p className="mt-1 text-xl font-bold">{minutesToHm(breaks)} h</p>
          </div>
          <div className="rounded-xl bg-muted/60 p-3 text-center">
            <p className="text-xs text-muted-foreground">Días fichados</p>
            <p className="mt-1 text-xl font-bold">{daysWorked}</p>
          </div>
        </div>

        {loading ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            Cargando…
          </p>
        ) : entries.length === 0 ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            No hay fichajes en este mes.
          </p>
        ) : (
          <div className="max-h-105 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Día</TableHead>
                  <TableHead>Entrada</TableHead>
                  <TableHead>Salida</TableHead>
                  <TableHead>Pausas</TableHead>
                  <TableHead className="text-right">Total</TableHead>
                  <TableHead className="w-24" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {entries.map((e) => (
                  <TableRow key={e.id}>
                    <TableCell className="font-medium">
                      <span className="flex items-center gap-2">
                        {formatDate(e.work_date)}
                        {e.status !== 'off' && (
                          <Badge
                            variant="secondary"
                            className="bg-amber-100 px-1.5 py-0 text-[10px] font-normal text-amber-700"
                          >
                            Sin cerrar
                          </Badge>
                        )}
                        {e.edited_at && (
                          <Badge
                            variant="secondary"
                            className="px-1.5 py-0 text-[10px] font-normal"
                            title={e.edit_reason ?? 'Fichaje corregido'}
                          >
                            Editado
                          </Badge>
                        )}
                      </span>
                    </TableCell>
                    <TableCell>{formatTime(e.clock_in)}</TableCell>
                    <TableCell>
                      {e.status === 'off'
                        ? formatTime(e.clock_out)
                        : 'En curso'}
                    </TableCell>
                    <TableCell>
                      <span className="flex items-center gap-1">
                        <Coffee className="size-3.5 text-muted-foreground" />
                        {formatMinutes(e.total_break_minutes)}
                      </span>
                    </TableCell>
                    <TableCell className="text-right font-semibold">
                      {e.status === 'off'
                        ? formatMinutes(e.total_minutes)
                        : '—'}
                    </TableCell>
                    <TableCell className="text-right">
                      <Button
                        variant="ghost"
                        size="sm"
                        className="gap-1.5"
                        aria-label={`Corregir el ${formatDate(e.work_date)}`}
                        onClick={() => setCorrecting({ entry: e })}
                      >
                        <Pencil className="size-3.5" />
                        Corregir
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        )}

        <Button
          variant="outline"
          size="sm"
          className="gap-1.5"
          onClick={() => setCorrecting({ entry: null })}
        >
          <Plus className="size-4" />
          Falta un día
        </Button>

        {corrections.length > 0 && (
          <div>
            <p className="mb-1 text-sm font-semibold">Mis correcciones</p>
            <ul className="divide-y text-sm">
              {corrections.slice(0, 5).map((c) => (
                <li key={c.id} className="flex items-center justify-between gap-3 py-2">
                  <div className="min-w-0">
                    <p>
                      {formatDate(c.work_date)} · {formatTime(c.clock_in)} –{' '}
                      {formatTime(c.clock_out)} · pausa {formatMinutes(c.break_minutes)}
                    </p>
                    <p className="text-xs text-muted-foreground">
                      {c.review_note ? `Respuesta: ${c.review_note}` : c.reason}
                    </p>
                  </div>
                  <Badge variant="secondary">{correctionStatus[c.status]}</Badge>
                </li>
              ))}
            </ul>
          </div>
        )}
      </CardContent>

      <CorrectionRequestDialog
        open={correcting !== null}
        entry={correcting?.entry ?? null}
        onClose={() => setCorrecting(null)}
        onSaved={() => setRequests((n) => n + 1)}
      />
    </Card>
  )
}
