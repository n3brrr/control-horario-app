import { useEffect, useState } from 'react'
import { BookOpenCheck, FileSpreadsheet, FileText, Loader2 } from 'lucide-react'
import { toast } from 'sonner'

import {
  errorMessage,
  exportMyWorkRecord,
  exportWorkRecord,
  listUsers,
  loadWorkRecord,
  myWorkRecord,
  savePdf,
} from '@/lib/api'
import { formatDate, formatMinutes, formatTime, minutesToHm, todayISO } from '@/lib/format'
import { useExport } from '@/hooks/use-export'
import { isAdmin, useAuthStore } from '@/stores/auth-store'
import { ExportButton } from '@/components/reports/ExportButton'
import { Figures } from '@/components/reports/Figures'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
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
import type { WorkRecord } from '@/lib/bindings/WorkRecord'

export function WorkRecordPanel() {
  const profile = useAuthStore((s) => s.profile)
  const admin = isAdmin(profile?.role)

  const [people, setPeople] = useState<Profile[]>([])
  const [userId, setUserId] = useState(profile?.id ?? '')
  const [year, setYear] = useState(() => Number(todayISO().slice(0, 4)))
  const [loaded, setLoaded] = useState<{ key: string; record: WorkRecord } | null>(null)
  const [error, setError] = useState<{ key: string; message: string } | null>(null)
  const { exporting, run } = useExport<'pdf' | 'xlsx'>()

  useEffect(() => {
    if (!admin) return
    listUsers().then(setPeople, (reason: unknown) =>
      toast.error('No se pudo leer la plantilla', { description: errorMessage(reason) }),
    )
  }, [admin])

  const key = `${userId}/${year}`
  useEffect(() => {
    let current = true
    const request = admin ? loadWorkRecord(userId, year) : myWorkRecord(year)
    request.then(
      (record) => current && setLoaded({ key, record }),
      (reason: unknown) => current && setError({ key, message: errorMessage(reason) }),
    )
    return () => {
      current = false
    }
  }, [admin, userId, year, key])

  const record = loaded?.key === key ? loaded.record : null
  const content = record?.content
  const years = loaded?.record.years ?? [year]
  const disabled = record === null || exporting !== null

  function choosePerson(id: string) {
    setUserId(id)
    // El año elegido puede no existir para otra persona.
    setYear(Number(todayISO().slice(0, 4)))
  }

  const savePdfRecord = (data: WorkRecord) =>
    run('pdf', async () => {
      const { workRecordPdf } = await import('@/lib/work-record-pdf')
      const name = `registro-jornada-${data.content.year}-${data.content.employee}.pdf`
      return savePdf(await workRecordPdf(data), name)
    })

  return (
    <div className="space-y-6">
      <Card>
        <CardContent className="flex flex-wrap items-end gap-4 p-6">
          {admin && (
            <div className="grid min-w-60 flex-1 gap-2">
              <Label htmlFor="record-person">Empleado</Label>
              <Select value={userId} onValueChange={choosePerson}>
                <SelectTrigger id="record-person" className="h-11">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {people.map((person) => (
                    <SelectItem key={person.id} value={person.id}>
                      {person.active ? person.full_name : `${person.full_name} (de baja)`}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}

          <div className="grid gap-2">
            <Label htmlFor="record-year">Año</Label>
            <Select value={String(year)} onValueChange={(value) => setYear(Number(value))}>
              <SelectTrigger id="record-year" className="h-11 w-32">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {years.map((value) => (
                  <SelectItem key={value} value={String(value)}>
                    {value}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>

          <ExportButton
            label="PDF para firmar"
            icon={FileText}
            primary
            busy={exporting === 'pdf'}
            disabled={disabled}
            onClick={() => record && void savePdfRecord(record)}
          />
          <ExportButton
            label="Excel"
            icon={FileSpreadsheet}
            busy={exporting === 'xlsx'}
            disabled={disabled}
            onClick={() =>
              void run('xlsx', () =>
                admin ? exportWorkRecord(userId, year) : exportMyWorkRecord(year),
              )
            }
          />
        </CardContent>
      </Card>

      {!content ? (
        error?.key === key ? (
          <p role="alert" className="py-12 text-center text-sm font-medium text-destructive">
            {error.message}
          </p>
        ) : (
          <Loader2 className="mx-auto my-16 size-8 animate-spin text-primary" />
        )
      ) : (
        <>
          <Figures
            items={[
              ['Jornadas terminadas', content.totals.days_worked],
              ['Horas trabajadas', `${minutesToHm(content.totals.total_minutes)} h`],
              ['Pausas', `${minutesToHm(content.totals.break_minutes)} h`],
              ['Horas extra', `${minutesToHm(content.overtime_minutes)} h`],
            ]}
          />

          <Card>
            <CardHeader className="pb-4">
              <CardTitle className="flex items-center gap-2 text-lg">
                <BookOpenCheck className="size-5 text-primary" />
                {content.employee} · {content.year}
              </CardTitle>
            </CardHeader>
            <CardContent>
              {content.days.length === 0 ? (
                <p className="py-6 text-center text-sm text-muted-foreground">
                  No hay fichajes en este año.
                </p>
              ) : (
                <div className="max-h-120 overflow-y-auto rounded-xl border">
                  <Table>
                    <TableHeader>
                      <TableRow>
                        <TableHead>Fecha</TableHead>
                        <TableHead>Entrada</TableHead>
                        <TableHead>Salida</TableHead>
                        <TableHead>Pausas</TableHead>
                        <TableHead>Total</TableHead>
                        <TableHead>Estado</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {content.days.map(({ entry }) => (
                        <TableRow key={entry.id} className="tabular-nums">
                          <TableCell className="font-medium">
                            <span className="flex items-center gap-2">
                              {formatDate(entry.work_date)}
                              {entry.edited_at && (
                                <Badge
                                  variant="secondary"
                                  className="px-1.5 py-0 text-[10px] font-normal"
                                  title={entry.edit_reason ?? undefined}
                                >
                                  Corregido
                                </Badge>
                              )}
                            </span>
                          </TableCell>
                          <TableCell>{formatTime(entry.clock_in)}</TableCell>
                          <TableCell>{formatTime(entry.clock_out)}</TableCell>
                          <TableCell>{formatMinutes(entry.total_break_minutes)}</TableCell>
                          <TableCell className="font-semibold">
                            {formatMinutes(entry.total_minutes)}
                          </TableCell>
                          <TableCell className="text-xs text-muted-foreground">
                            {entry.status === 'off' ? 'Terminada' : 'Sin cerrar'}
                          </TableCell>
                        </TableRow>
                      ))}
                    </TableBody>
                  </Table>
                </div>
              )}
            </CardContent>
          </Card>
        </>
      )}
    </div>
  )
}
