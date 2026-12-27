import { useCallback, useEffect, useState } from 'react'
import { Loader2, RefreshCw, UserRound } from 'lucide-react'
import { toast } from 'sonner'

import { clockAlerts, errorMessage, teamStatus } from '@/lib/api'
import { workedMinutes } from '@/lib/clock'
import { formatDate, formatMinutes, formatTime, todayISO } from '@/lib/format'
import { cn } from '@/lib/utils'
import { AttentionCard } from '@/components/admin/AttentionCard'
import { ClockAlerts } from '@/components/admin/ClockAlerts'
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
import type { ClockAlert } from '@/lib/bindings/ClockAlert'
import type { TeamMember } from '@/lib/bindings/TeamMember'

const REFRESH_MS = 15_000

const statusMeta = {
  working: { label: 'Trabajando', cls: 'bg-emerald-500' },
  paused: { label: 'En pausa', cls: 'bg-amber-500' },
  off: { label: 'Terminada', cls: 'bg-primary' },
  none: { label: 'Sin fichar', cls: 'bg-slate-400' },
} as const

function statusOf({ clock }: TeamMember) {
  return clock.entry?.status ?? 'none'
}

export function TeamStatus() {
  const [data, setData] = useState<{ team: TeamMember[]; alerts: ClockAlert[]; at: Date }>()
  const [loading, setLoading] = useState(false)

  const load = useCallback(async () => {
    try {
      const [team, alerts] = await Promise.all([teamStatus(), clockAlerts()])
      setData({ team, alerts, at: new Date() })
    } catch (error) {
      toast.error('No se pudo leer el estado de la plantilla', {
        id: 'team-status',
        description: errorMessage(error),
      })
    }
  }, [])

  // Solo mientras se ve. Rust no cuenta estas lecturas como actividad de la persona.
  useEffect(() => {
    const refresh = () => {
      if (document.visibilityState === 'visible') void load()
    }
    refresh()
    const timer = setInterval(refresh, REFRESH_MS)
    document.addEventListener('visibilitychange', refresh)
    return () => {
      clearInterval(timer)
      document.removeEventListener('visibilitychange', refresh)
    }
  }, [load])

  async function refreshNow() {
    setLoading(true)
    await load()
    setLoading(false)
  }

  if (!data) return null
  const count = (...states: string[]) =>
    data.team.filter((member) => states.includes(statusOf(member))).length

  return (
    <div className="space-y-6">
      <AttentionCard />
      <ClockAlerts alerts={data.alerts} />
      <div className="grid grid-cols-3 gap-4">
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">Trabajando</p>
            <p className="mt-1 text-3xl font-bold text-emerald-600 tabular-nums">
              {count('working')}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">En pausa</p>
            <p className="mt-1 text-3xl font-bold text-amber-600 tabular-nums">
              {count('paused')}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-5">
            <p className="text-sm text-muted-foreground">Fuera</p>
            <p className="mt-1 text-3xl font-bold text-slate-500 tabular-nums">
              {count('none', 'off')}
            </p>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-4">
          <CardTitle className="flex items-center gap-2 text-lg">
            <UserRound className="size-5 text-primary" />
            Estado de la plantilla hoy
          </CardTitle>
          <Button
            variant="outline"
            className="h-11 gap-2"
            onClick={() => void refreshNow()}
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
        <CardContent>
          <div className="max-h-120 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Empleado</TableHead>
                  <TableHead>Estado</TableHead>
                  <TableHead>Entrada</TableHead>
                  <TableHead className="text-right">Trabajado</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.team.map((member) => {
                  const { profile, clock } = member
                  const meta = statusMeta[statusOf(member)]
                  return (
                    <TableRow key={profile.id}>
                      <TableCell className="font-medium">
                        <span className="mr-2 font-mono text-muted-foreground">
                          {String(profile.user_code).padStart(2, '0')}
                        </span>
                        {profile.full_name}
                      </TableCell>
                      <TableCell>
                        <Badge variant="secondary" className="gap-2">
                          <span className={cn('size-2.5 rounded-full', meta.cls)} />
                          {meta.label}
                        </Badge>
                      </TableCell>
                      <TableCell className="tabular-nums">
                        {formatTime(clock.entry?.clock_in)}
                        {clock.entry && clock.entry.work_date < todayISO() && (
                          <span className="ml-2 text-amber-700">
                            {formatDate(clock.entry.work_date)}
                          </span>
                        )}
                      </TableCell>
                      <TableCell className="text-right font-semibold tabular-nums">
                        {clock.entry ? formatMinutes(workedMinutes(clock, data.at)) : '—'}
                      </TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
