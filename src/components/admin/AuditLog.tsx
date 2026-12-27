import { useCallback, useEffect, useState } from 'react'
import {
  ChevronLeft,
  ChevronRight,
  History,
  Loader2,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react'
import { toast } from 'sonner'

import { auditPage, errorMessage, listUsers, verifyRecords } from '@/lib/api'
import { describeAudit } from '@/lib/audit'
import { formatDateTime } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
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
import type { AuditPage } from '@/lib/bindings/AuditPage'
import type { ChainReport } from '@/lib/bindings/ChainReport'

const ACTIONS: Record<string, { label: string; cls: string }> = {
  INSERT: { label: 'Creado', cls: 'bg-emerald-100 text-emerald-700' },
  UPDATE: { label: 'Modificado', cls: 'bg-amber-100 text-amber-700' },
  DELETE: { label: 'Eliminado', cls: 'bg-red-100 text-red-700' },
  EVENT: { label: 'Suceso', cls: 'bg-sky-100 text-sky-700' },
}

function VerifyResult({ report }: { report: ChainReport }) {
  const { punch_events: punches, audit_logs: audit } = report
  const problems = [
    punches.first_invalid !== null && `el fichaje n.º ${punches.first_invalid}`,
    audit.first_invalid !== null && `el cambio n.º ${audit.first_invalid}`,
  ].filter(Boolean)
  const correct = problems.length === 0
  const Icon = correct ? ShieldCheck : ShieldAlert
  return (
    <p
      role="status"
      className={cn(
        'flex items-center gap-2 rounded-xl border px-4 py-3 text-sm',
        correct
          ? 'border-emerald-200 bg-emerald-50 text-emerald-900'
          : 'border-red-200 bg-red-50 text-red-900',
      )}
    >
      <Icon className="size-5 shrink-0" />
      {correct
        ? `Registro correcto: ${punches.rows} fichajes y ${audit.rows} cambios comprobados.`
        : `El registro ha sido alterado a partir de ${problems.join(' y de ')}.`}
    </p>
  )
}

export function AuditLog() {
  const [page, setPage] = useState(0)
  const [data, setData] = useState<AuditPage | null>(null)
  const [names, setNames] = useState(new Map<string, string>())
  const [loading, setLoading] = useState(true)
  const [report, setReport] = useState<ChainReport | null>(null)
  const [verifying, setVerifying] = useState(false)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const [next, users] = await Promise.all([auditPage(page), listUsers()])
      setData(next)
      setNames(new Map(users.map((user) => [user.id, user.full_name])))
    } catch (e) {
      toast.error('No se pudo cargar la auditoría', { description: errorMessage(e) })
    } finally {
      setLoading(false)
    }
  }, [page])

  useEffect(() => {
    void load()
  }, [load])

  async function verify() {
    setVerifying(true)
    setReport(null)
    try {
      setReport(await verifyRecords())
    } catch (e) {
      toast.error('No se pudo verificar el registro', { description: errorMessage(e) })
    } finally {
      setVerifying(false)
    }
  }

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 space-y-0 pb-4">
        <CardTitle className="flex items-center gap-2 text-lg">
          <History className="size-5 text-primary" />
          Auditoría de cambios
        </CardTitle>
        <div className="flex gap-2">
          <Button className="h-10 gap-2" onClick={() => void verify()} disabled={verifying}>
            {verifying ? (
              <Loader2 className="size-4 animate-spin" />
            ) : (
              <ShieldCheck className="size-4" />
            )}
            Verificar registro
          </Button>
          <Button
            variant="outline"
            className="h-10 gap-2"
            onClick={() => void load()}
            disabled={loading}
          >
            <RefreshCw className={cn('size-4', loading && 'animate-spin')} />
            Refrescar
          </Button>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        {report && <VerifyResult report={report} />}

        {data === null ? (
          <p className="py-10 text-center text-sm text-muted-foreground">Cargando…</p>
        ) : (
          <>
            <div className="max-h-140 overflow-y-auto rounded-xl border">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Cuándo</TableHead>
                    <TableHead>Quién</TableHead>
                    <TableHead>Qué</TableHead>
                    <TableHead>Valor anterior y nuevo</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {data.entries.map((entry) => {
                    const action = ACTIONS[entry.action]
                    const view = describeAudit(entry)
                    return (
                      <TableRow key={entry.seq} className="align-top">
                        <TableCell className="whitespace-nowrap">
                          {formatDateTime(entry.created_at)}
                          <p className="text-xs text-muted-foreground">n.º {entry.seq}</p>
                        </TableCell>
                        <TableCell>{entry.actor_name ?? 'Aplicación'}</TableCell>
                        <TableCell>
                          <Badge variant="secondary" className={action?.cls}>
                            {action?.label ?? entry.action}
                          </Badge>
                          <p className="mt-1">{view.subject}</p>
                          {view.userId !== null && (
                            <p className="text-xs text-muted-foreground">
                              {names.get(view.userId)}
                            </p>
                          )}
                        </TableCell>
                        <TableCell className="whitespace-normal">
                          <ul className="space-y-0.5 text-xs">
                            {view.changes.map((change) => (
                              <li key={change.label}>
                                <span className="text-muted-foreground">{change.label}: </span>
                                {change.before !== null && (
                                  <span className={cn(change.after !== null && 'line-through')}>
                                    {change.before}
                                  </span>
                                )}
                                {change.before !== null && change.after !== null && ' → '}
                                {change.after !== null && (
                                  <span className="font-medium">{change.after}</span>
                                )}
                              </li>
                            ))}
                          </ul>
                        </TableCell>
                      </TableRow>
                    )
                  })}
                </TableBody>
              </Table>
            </div>

            <div className="flex items-center justify-between text-sm text-muted-foreground">
              <span>{data.total} cambios</span>
              <div className="flex items-center gap-2">
                <Button
                  variant="outline"
                  size="icon"
                  aria-label="Página anterior"
                  disabled={page === 0 || loading}
                  onClick={() => setPage(page - 1)}
                >
                  <ChevronLeft />
                </Button>
                Página {page + 1} de {Math.max(data.pages, 1)}
                <Button
                  variant="outline"
                  size="icon"
                  aria-label="Página siguiente"
                  disabled={page + 1 >= data.pages || loading}
                  onClick={() => setPage(page + 1)}
                >
                  <ChevronRight />
                </Button>
              </div>
            </div>
          </>
        )}
      </CardContent>
    </Card>
  )
}
