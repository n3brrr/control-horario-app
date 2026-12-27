import { useCallback, useEffect, useMemo, useState } from 'react'
import { CalendarSearch, Loader2, Pencil, RefreshCw } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, listEntries, listUsers } from '@/lib/api'
import { formatDate, formatMinutes, formatTime } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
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
import { EditEntryDialog } from '@/components/admin/EditEntryDialog'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'
import type { Profile } from '@/lib/bindings/Profile'

/** Tope de `list_entries` en Rust. */
const MAX_ENTRIES = 500

const statusBadge = {
  working: { label: 'Trabajando', cls: 'bg-emerald-100 text-emerald-700' },
  paused: { label: 'En pausa', cls: 'bg-amber-100 text-amber-700' },
  off: { label: 'Completado', cls: 'bg-slate-100 text-slate-600' },
} as const

export function EntriesReview() {
  const [profiles, setProfiles] = useState<Profile[]>([])
  const [rows, setRows] = useState<ClockEntry[]>([])
  const [loading, setLoading] = useState(true)
  const [editing, setEditing] = useState<ClockEntry | null>(null)

  const [filters, setFilters] = useState({
    userId: 'all',
    from: '',
    to: '',
  })

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const [users, entries] = await Promise.all([
        listUsers(),
        listEntries({
          userId: filters.userId === 'all' ? undefined : filters.userId,
          from: filters.from || undefined,
          to: filters.to || undefined,
        }),
      ])
      setProfiles(users)
      setRows(entries)
    } catch (e) {
      toast.error('No se pudieron cargar los fichajes', { description: errorMessage(e) })
    } finally {
      setLoading(false)
    }
  }, [filters])

  useEffect(() => {
    void load()
  }, [load])

  const names = useMemo(() => new Map(profiles.map((p) => [p.id, p.full_name])), [profiles])
  const nameOf = (entry: ClockEntry) => names.get(entry.user_id) ?? 'Sin nombre'

  const isFiltered = filters.userId !== 'all' || filters.from !== '' || filters.to !== ''

  const summary = useMemo(() => {
    const done = rows.filter((r) => r.status === 'off')
    return {
      days: done.length,
      hours: done.reduce((a, r) => a + (r.total_minutes ?? 0), 0),
    }
  }, [rows])

  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between space-y-0 pb-4">
        <CardTitle className="flex items-center gap-2 text-lg">
          <CalendarSearch className="size-5 text-primary" />
          Revisión de fichajes
        </CardTitle>
        <Button
          variant="outline"
          className="h-11 gap-2"
          onClick={() => void load()}
          disabled={loading}
        >
          {loading ? (
            <Loader2 className="size-4 animate-spin" />
          ) : (
            <RefreshCw className="size-4" />
          )}
          Refrescar
        </Button>
      </CardHeader>
      <CardContent className="space-y-5">
        <div className="grid gap-4 md:grid-cols-3">
          <div className="grid gap-2">
            <Label>Empleado</Label>
            <Select
              value={filters.userId}
              onValueChange={(v) => setFilters((f) => ({ ...f, userId: v }))}
            >
              <SelectTrigger className="h-11">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="all">Todos</SelectItem>
                {profiles.map((p) => (
                  <SelectItem key={p.id} value={p.id}>
                    {p.active ? p.full_name : `${p.full_name} (de baja)`}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-2">
            <Label>Desde</Label>
            <Input
              type="date"
              className="h-11"
              value={filters.from}
              onChange={(e) => setFilters((f) => ({ ...f, from: e.target.value }))}
            />
          </div>
          <div className="grid gap-2">
            <Label>Hasta</Label>
            <Input
              type="date"
              className="h-11"
              value={filters.to}
              onChange={(e) => setFilters((f) => ({ ...f, to: e.target.value }))}
            />
          </div>
        </div>

        {isFiltered && (
          <div className="flex flex-wrap gap-3 text-sm">
            <Badge variant="secondary" className="px-3 py-1.5">
              {summary.days} jornadas completadas
            </Badge>
            <Badge variant="secondary" className="px-3 py-1.5">
              {formatMinutes(summary.hours)} en total
            </Badge>
          </div>
        )}

        {rows.length === MAX_ENTRIES && (
          <p className="text-sm text-amber-700">
            Se muestran las {MAX_ENTRIES} jornadas más recientes. Usa los filtros para ver el resto.
          </p>
        )}

        {loading ? (
          <p className="py-10 text-center text-sm text-muted-foreground">
            Cargando…
          </p>
        ) : rows.length === 0 ? (
          <p className="py-10 text-center text-sm text-muted-foreground">
            No hay fichajes con los filtros actuales.
          </p>
        ) : (
          <div className="max-h-140 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Fecha</TableHead>
                  <TableHead>Empleado</TableHead>
                  <TableHead>Entrada</TableHead>
                  <TableHead>Salida</TableHead>
                  <TableHead>Pausas</TableHead>
                  <TableHead className="text-right">Total</TableHead>
                  <TableHead>Estado</TableHead>
                  <TableHead className="w-16" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {rows.map((r) => (
                  <TableRow key={r.id}>
                    <TableCell className="whitespace-nowrap">
                      <span className="flex items-center gap-2">
                        {formatDate(r.work_date)}
                        {r.edited_at && (
                          <Badge
                            variant="secondary"
                            className="px-1.5 py-0 text-[10px] font-normal"
                            title={r.edit_reason ?? 'Fichaje corregido'}
                          >
                            Editado
                          </Badge>
                        )}
                      </span>
                    </TableCell>
                    <TableCell className="font-medium">{nameOf(r)}</TableCell>
                    <TableCell className="tabular-nums">
                      {formatTime(r.clock_in)}
                    </TableCell>
                    <TableCell className="tabular-nums">
                      {r.status === 'off' ? formatTime(r.clock_out) : '—'}
                    </TableCell>
                    <TableCell className="tabular-nums">
                      {formatMinutes(r.total_break_minutes)}
                    </TableCell>
                    <TableCell className="text-right font-semibold tabular-nums">
                      {r.status === 'off' ? formatMinutes(r.total_minutes) : '—'}
                    </TableCell>
                    <TableCell>
                      <Badge
                        variant="secondary"
                        className={cn('gap-2 whitespace-nowrap', statusBadge[r.status].cls)}
                      >
                        {statusBadge[r.status].label}
                      </Badge>
                    </TableCell>
                    <TableCell>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="size-10 text-primary"
                        aria-label={`Editar fichaje de ${nameOf(r)}`}
                        onClick={() => setEditing(r)}
                      >
                        <Pencil className="size-4" />
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        )}
      </CardContent>

      <EditEntryDialog
        entry={editing}
        employeeName={editing ? nameOf(editing) : ''}
        onClose={() => setEditing(null)}
        onSaved={() => {
          setEditing(null)
          void load()
        }}
      />
    </Card>
  )
}
