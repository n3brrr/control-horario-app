import { useCallback, useEffect, useState } from 'react'
import { Check, Clock, Loader2, RefreshCw, TrendingUp, X } from 'lucide-react'
import { toast } from 'sonner'

import {
  errorMessage,
  listUsers,
  pendingOvertime,
  registerOvertime,
  reviewOvertime,
  weeklyExcess,
} from '@/lib/api'
import { formatDate, formatMinutes, todayISO } from '@/lib/format'
import { Badge } from '@/components/ui/badge'
import { useAttention } from '@/stores/attention'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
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
import type { Decision } from '@/lib/bindings/Decision'
import type { PendingOvertime } from '@/lib/bindings/PendingOvertime'
import type { Profile } from '@/lib/bindings/Profile'
import type { WeeklyExcess } from '@/lib/bindings/WeeklyExcess'

export function OvertimeReview() {
  const [pending, setPending] = useState<PendingOvertime[]>([])
  const [profiles, setProfiles] = useState<Profile[]>([])
  const [excess, setExcess] = useState<WeeklyExcess[]>([])
  const [loading, setLoading] = useState(true)

  const [compOpen, setCompOpen] = useState(false)
  const [compUser, setCompUser] = useState('')
  const [compDate, setCompDate] = useState(todayISO())
  const [compMinutes, setCompMinutes] = useState('30')
  const [compNote, setCompNote] = useState('')
  const [compSaving, setCompSaving] = useState(false)

  const [excessRow, setExcessRow] = useState<WeeklyExcess | null>(null)
  const [excessSaving, setExcessSaving] = useState(false)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const [requests, users, weeks] = await Promise.all([
        pendingOvertime(),
        listUsers(),
        weeklyExcess(),
      ])
      setPending(requests)
      setProfiles(users)
      setExcess(weeks)
    } catch (e) {
      toast.error('No se pudieron cargar las horas extra', {
        description: errorMessage(e),
      })
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void load()
  }, [load])

  async function decide(id: string, status: Decision) {
    try {
      await reviewOvertime(id, status)
      toast.success(status === 'aprobado' ? 'Horas aprobadas' : 'Horas rechazadas')
      void useAttention.getState().refresh()
      await load()
    } catch (e) {
      toast.error('No se pudo revisar la solicitud', {
        description: errorMessage(e),
      })
    }
  }

  async function saveCompensation() {
    const minutes = Number(compMinutes)
    if (!compUser) {
      toast.error('Selecciona un empleado')
      return
    }
    if (!Number.isInteger(minutes) || minutes <= 0) {
      toast.error('La duración debe ser un número entero de minutos, mayor que cero')
      return
    }

    setCompSaving(true)
    try {
      await registerOvertime(compUser, 'compensacion', {
        work_date: compDate,
        minutes,
        note: compNote,
      })
      toast.success('Compensación registrada')
      setCompOpen(false)
      setCompNote('')
      await load()
    } catch (e) {
      toast.error('No se pudo registrar la compensación', {
        description: errorMessage(e),
      })
    } finally {
      setCompSaving(false)
    }
  }

  async function saveExcess() {
    if (!excessRow) return
    setExcessSaving(true)
    try {
      await registerOvertime(excessRow.user_id, 'extra', {
        work_date: excessRow.week_start,
        minutes: excessRow.excess_minutes,
        note: `Exceso de la semana del ${formatDate(excessRow.week_start)}`,
      })
      toast.success('Exceso registrado como hora extra')
      setExcessRow(null)
      await load()
    } catch (e) {
      toast.error('No se pudo registrar el exceso', {
        description: errorMessage(e),
      })
    } finally {
      setExcessSaving(false)
    }
  }

  return (
    <div className="space-y-6">
      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0 pb-4">
          <CardTitle className="flex items-center gap-2 text-lg">
            <Clock className="size-5 text-primary" />
            Solicitudes pendientes
            {pending.length > 0 && (
              <Badge variant="secondary">{pending.length}</Badge>
            )}
          </CardTitle>
          <div className="flex gap-2">
            <Button
              variant="outline"
              className="h-10 gap-2"
              onClick={() => setCompOpen(true)}
            >
              Compensación
            </Button>
            <Button
              variant="outline"
              className="h-10 gap-2"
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
          </div>
        </CardHeader>
        <CardContent>
          {loading ? (
            <p className="py-8 text-center text-sm text-muted-foreground">
              Cargando…
            </p>
          ) : pending.length === 0 ? (
            <p className="py-8 text-center text-sm text-muted-foreground">
              No hay solicitudes pendientes.
            </p>
          ) : (
            <div className="rounded-xl border">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Empleado</TableHead>
                    <TableHead>Fecha</TableHead>
                    <TableHead>Duración</TableHead>
                    <TableHead>Motivo</TableHead>
                    <TableHead className="text-right">Acciones</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {pending.map(({ record, full_name }) => (
                    <TableRow key={record.id}>
                      <TableCell className="font-medium">{full_name}</TableCell>
                      <TableCell>{formatDate(record.work_date)}</TableCell>
                      <TableCell>{formatMinutes(record.minutes)}</TableCell>
                      <TableCell className="max-w-56 whitespace-normal text-xs">
                        {record.note ?? '—'}
                      </TableCell>
                      <TableCell>
                        <div className="flex justify-end gap-1">
                          <Button
                            variant="outline"
                            size="sm"
                            className="h-9 gap-1.5 text-emerald-700"
                            onClick={() => void decide(record.id, 'aprobado')}
                          >
                            <Check className="size-4" />
                            Aprobar
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-9 gap-1.5 text-destructive"
                            onClick={() => void decide(record.id, 'rechazado')}
                          >
                            <X className="size-4" />
                            Rechazar
                          </Button>
                        </div>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-4">
          <CardTitle className="flex items-center gap-2 text-lg">
            <TrendingUp className="size-5 text-primary" />
            Excesos semanales sin registrar
          </CardTitle>
        </CardHeader>
        <CardContent>
          {excess.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted-foreground">
              No hay semanas por encima de la jornada configurada.
            </p>
          ) : (
            <div className="rounded-xl border">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Empleado</TableHead>
                    <TableHead>Semana</TableHead>
                    <TableHead>Trabajado</TableHead>
                    <TableHead>Objetivo</TableHead>
                    <TableHead>Exceso</TableHead>
                    <TableHead className="text-right">Acciones</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {excess.map((row) => (
                    <TableRow key={`${row.user_id}-${row.week_start}`}>
                      <TableCell className="font-medium">{row.full_name}</TableCell>
                      <TableCell>{formatDate(row.week_start)}</TableCell>
                      <TableCell>{formatMinutes(row.worked_minutes)}</TableCell>
                      <TableCell>{formatMinutes(row.target_minutes)}</TableCell>
                      <TableCell className="font-semibold text-amber-700">
                        {formatMinutes(row.excess_minutes)}
                      </TableCell>
                      <TableCell className="text-right">
                        <Button
                          variant="outline"
                          size="sm"
                          className="h-9"
                          onClick={() => setExcessRow(row)}
                        >
                          Registrar como extra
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

      <Dialog open={compOpen} onOpenChange={setCompOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Registrar compensación</DialogTitle>
            <DialogDescription>
              Descuenta horas del saldo de extra del empleado.
            </DialogDescription>
          </DialogHeader>

          <div className="grid gap-4">
            <div className="space-y-1.5">
              <Label>Empleado</Label>
              <Select value={compUser} onValueChange={setCompUser}>
                <SelectTrigger>
                  <SelectValue placeholder="Selecciona un empleado" />
                </SelectTrigger>
                <SelectContent>
                  {profiles.map((profile) => (
                    <SelectItem key={profile.id} value={profile.id}>
                      {profile.active ? profile.full_name : `${profile.full_name} (de baja)`}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="comp-date">Fecha</Label>
                <Input
                  id="comp-date"
                  type="date"
                  value={compDate}
                  onChange={(e) => setCompDate(e.target.value)}
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="comp-minutes">Minutos</Label>
                <Input
                  id="comp-minutes"
                  type="number"
                  min={1}
                  step={5}
                  value={compMinutes}
                  onChange={(e) => setCompMinutes(e.target.value)}
                />
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="comp-note">Motivo (opcional)</Label>
              <Textarea
                id="comp-note"
                rows={2}
                value={compNote}
                onChange={(e) => setCompNote(e.target.value)}
              />
            </div>
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setCompOpen(false)} disabled={compSaving}>
              Cancelar
            </Button>
            <Button onClick={() => void saveCompensation()} disabled={compSaving}>
              {compSaving && <Loader2 className="size-4 animate-spin" />}
              Registrar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={excessRow !== null} onOpenChange={(open) => !open && setExcessRow(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Registrar exceso como hora extra</DialogTitle>
            <DialogDescription>
              {excessRow
                ? `${excessRow.full_name} · semana del ${formatDate(excessRow.week_start)}`
                : ''}
            </DialogDescription>
          </DialogHeader>

          <p className="text-sm">
            Se registrarán{' '}
            <span className="font-semibold">
              {excessRow ? formatMinutes(excessRow.excess_minutes) : '—'}
            </span>{' '}
            como horas extra aprobadas.
          </p>

          <DialogFooter>
            <Button variant="outline" onClick={() => setExcessRow(null)} disabled={excessSaving}>
              Cancelar
            </Button>
            <Button onClick={() => void saveExcess()} disabled={excessSaving}>
              {excessSaving && <Loader2 className="size-4 animate-spin" />}
              Registrar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
