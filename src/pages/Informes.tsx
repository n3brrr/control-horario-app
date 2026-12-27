import { useEffect, useState } from 'react'
import { FileSpreadsheet, FileText, Loader2, Table2 } from 'lucide-react'
import { toast } from 'sonner'

import {
  errorMessage,
  exportReport,
  listUsers,
  loadReport,
  savePdf,
  type ReportFilter,
} from '@/lib/api'
import { formatDate, formatMinutes, minutesToHm, monthBounds, todayISO } from '@/lib/format'
import { useExport } from '@/hooks/use-export'
import { ExportButton } from '@/components/reports/ExportButton'
import { Figures } from '@/components/reports/Figures'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { Profile } from '@/lib/bindings/Profile'
import type { Report } from '@/lib/bindings/Report'

const ALL = 'all'

export default function Informes() {
  const [people, setPeople] = useState<Profile[]>([])
  const [filter, setFilter] = useState<ReportFilter>(() => {
    const { start, end } = monthBounds(new Date(`${todayISO()}T00:00:00`))
    return { from: start, to: end }
  })
  // El informe guarda con qué filtro se pidió: nunca se exporta uno distinto del que se ve.
  const [loaded, setLoaded] = useState<{ filter: ReportFilter; report: Report } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const { exporting, run } = useExport<'pdf' | 'xlsx' | 'csv'>()

  useEffect(() => {
    listUsers().then(setPeople, (reason: unknown) =>
      toast.error('No se pudo leer la plantilla', { description: errorMessage(reason) }),
    )
  }, [])

  useEffect(() => {
    let current = true
    if (!filter.from || !filter.to) return
    loadReport(filter).then(
      (report) => {
        if (!current) return
        setLoaded({ filter, report })
        setError(null)
      },
      (reason: unknown) => {
        if (current) setError(errorMessage(reason))
      },
    )
    return () => {
      current = false
    }
  }, [filter])

  const incomplete = !filter.from || !filter.to
  const problem = incomplete ? 'Indica las dos fechas.' : error
  const report = !problem && loaded?.filter === filter ? loaded.report : null
  const disabled = report === null || exporting !== null

  const savePdfReport = (data: Report) =>
    run('pdf', async () => {
      const { reportPdf } = await import('@/lib/pdf-report')
      return savePdf(await reportPdf(data), `fichajes_${data.from}_${data.to}.pdf`)
    })

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight md:text-3xl">Informes</h1>
        <p className="text-muted-foreground">
          Fichajes de un periodo, para revisar, firmar o llevar a una hoja de cálculo.
        </p>
      </div>

      <Card>
        <CardContent className="space-y-5 p-6">
          <div className="grid gap-4 md:grid-cols-3">
            <div className="grid gap-2">
              <Label htmlFor="report-person">Empleado</Label>
              <Select
                value={filter.userId ?? ALL}
                onValueChange={(value) =>
                  setFilter((f) => ({ ...f, userId: value === ALL ? undefined : value }))
                }
              >
                <SelectTrigger id="report-person" className="h-11">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={ALL}>Toda la plantilla</SelectItem>
                  {people.map((person) => (
                    <SelectItem key={person.id} value={person.id}>
                      {person.active ? person.full_name : `${person.full_name} (de baja)`}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="report-from">Desde</Label>
              <Input
                id="report-from"
                type="date"
                className="h-11"
                value={filter.from}
                onChange={(e) => setFilter((f) => ({ ...f, from: e.target.value }))}
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="report-to">Hasta</Label>
              <Input
                id="report-to"
                type="date"
                className="h-11"
                value={filter.to}
                onChange={(e) => setFilter((f) => ({ ...f, to: e.target.value }))}
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-3">
            <ExportButton
              label="PDF para firmar"
              icon={FileText}
              primary
              busy={exporting === 'pdf'}
              disabled={disabled}
              onClick={() => report && void savePdfReport(report)}
            />
            <ExportButton
              label="Excel"
              icon={FileSpreadsheet}
              busy={exporting === 'xlsx'}
              disabled={disabled}
              onClick={() => void run('xlsx', () => exportReport(filter, 'xlsx'))}
            />
            <ExportButton
              label="CSV"
              icon={Table2}
              busy={exporting === 'csv'}
              disabled={disabled}
              onClick={() => void run('csv', () => exportReport(filter, 'csv'))}
            />
          </div>

          {problem && (
            <p role="alert" className="text-sm font-medium text-destructive">
              {problem}
            </p>
          )}
          {!problem && !report && <Loader2 className="mx-auto size-6 animate-spin text-primary" />}
          {report && (
            <Figures
              items={[
                ['Jornadas terminadas', report.totals.days_worked],
                ['Horas trabajadas', `${minutesToHm(report.totals.total_minutes)} h`],
                ['Pausas', `${minutesToHm(report.totals.break_minutes)} h`],
                ['Jornadas sin cerrar', report.totals.open_days],
              ]}
            />
          )}
        </CardContent>
      </Card>

      {report && (
        <Card>
          <CardHeader className="pb-4">
            <CardTitle className="text-lg">
              {report.employee ?? 'Toda la plantilla'} · {formatDate(report.from)} –{' '}
              {formatDate(report.to)}
            </CardTitle>
          </CardHeader>
          <CardContent>
            {report.by_employee.length === 0 ? (
              <p className="py-6 text-center text-sm text-muted-foreground">
                No hay fichajes en este periodo.
              </p>
            ) : (
              <div className="max-h-120 overflow-y-auto rounded-xl border">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Empleado</TableHead>
                      <TableHead className="text-right">Jornadas</TableHead>
                      <TableHead className="text-right">Pausas</TableHead>
                      <TableHead className="text-right">Total</TableHead>
                      <TableHead className="text-right">Sin cerrar</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {report.by_employee.map(({ user_id, user_code, full_name, totals }) => (
                      <TableRow key={user_id} className="tabular-nums">
                        <TableCell className="font-medium">
                          <span className="mr-2 font-mono text-muted-foreground">
                            {String(user_code).padStart(2, '0')}
                          </span>
                          {full_name}
                        </TableCell>
                        <TableCell className="text-right">{totals.days_worked}</TableCell>
                        <TableCell className="text-right">
                          {formatMinutes(totals.break_minutes)}
                        </TableCell>
                        <TableCell className="text-right font-semibold">
                          {formatMinutes(totals.total_minutes)}
                        </TableCell>
                        <TableCell className="text-right">{totals.open_days}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  )
}
