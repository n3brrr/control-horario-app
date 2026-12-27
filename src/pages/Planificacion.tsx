import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useSearchParams } from 'react-router-dom'
import {
  CalendarClock,
  ChevronLeft,
  ChevronRight,
  Copy,
  Loader2,
  Send,
} from 'lucide-react'
import { toast } from 'sonner'

import { copyWeek, errorMessage, listShifts, listUsers, publishWeek } from '@/lib/api'
import { addDaysISO, formatDate, startOfWeekISO } from '@/lib/format'
import { currentWeek, weekDates } from '@/lib/shifts'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { WeekGrid } from '@/components/shifts/WeekGrid'
import { ShiftDialog } from '@/components/shifts/ShiftDialog'
import { ShiftAdherence } from '@/components/shifts/ShiftAdherence'
import type { Profile } from '@/lib/bindings/Profile'
import type { Shift } from '@/lib/bindings/Shift'

export default function Planificacion() {
  // Un aviso puede traer aquí el día de su turno.
  const [params] = useSearchParams()
  const [weekStart, setWeekStart] = useState(() => {
    const day = params.get('dia')
    return day && /^\d{4}-\d\d-\d\d$/.test(day) ? startOfWeekISO(day) : currentWeek()
  })
  const [shifts, setShifts] = useState<Shift[]>([])
  const [employees, setEmployees] = useState<Profile[]>([])
  const [loading, setLoading] = useState(true)
  const [showDrafts, setShowDrafts] = useState(true)
  const [copying, setCopying] = useState(false)
  const [publishing, setPublishing] = useState(false)
  const [confirmPublish, setConfirmPublish] = useState(false)

  const [dialogOpen, setDialogOpen] = useState(false)
  const [editing, setEditing] = useState<Shift | null>(null)
  const [defaultDate, setDefaultDate] = useState<string | undefined>()
  const [defaultUserId, setDefaultUserId] = useState<string | undefined>()

  const days = useMemo(() => weekDates(weekStart), [weekStart])
  const draftCount = shifts.filter((shift) => shift.status === 'draft').length
  const isCurrentWeek = weekStart === currentWeek()

  // Al pasar semanas deprisa, solo cuenta la última respuesta.
  const lastLoad = useRef(0)

  const load = useCallback(
    async (silent = false) => {
      const current = ++lastLoad.current
      if (!silent) setLoading(true)
      try {
        const rows = await listShifts(weekStart, addDaysISO(weekStart, 6))
        if (current === lastLoad.current) setShifts(rows)
      } catch (e) {
        toast.error('No se pudieron cargar los turnos', {
          description: errorMessage(e),
        })
      } finally {
        if (current === lastLoad.current) setLoading(false)
      }
    },
    [weekStart],
  )

  useEffect(() => {
    void load()
  }, [load])

  useEffect(() => {
    listUsers().then(setEmployees, (e: unknown) =>
      toast.error('No se pudo cargar la plantilla', { description: errorMessage(e) }),
    )
  }, [])

  // Quien está de baja solo aparece si tiene turnos esa semana.
  const visibleEmployees = useMemo(
    () =>
      employees.filter(
        (employee) => employee.active || shifts.some((shift) => shift.user_id === employee.id),
      ),
    [employees, shifts],
  )

  function changeWeek(daysOffset: number) {
    setWeekStart((current) => addDaysISO(current, daysOffset))
  }

  function openNew(employeeId: string, date: string) {
    setEditing(null)
    setDefaultDate(date)
    setDefaultUserId(employeeId)
    setDialogOpen(true)
  }

  function openEdit(shift: Shift) {
    setEditing(shift)
    setDefaultDate(undefined)
    setDefaultUserId(undefined)
    setDialogOpen(true)
  }

  async function handleCopy() {
    setCopying(true)
    try {
      const { created, skipped } = await copyWeek(weekStart)
      if (created + skipped === 0) {
        toast.info('La semana anterior no tiene turnos que copiar')
        return
      }
      const description =
        skipped > 0
          ? `${skipped === 1 ? '1 se omitió' : `${skipped} se omitieron`}: se solapan con turnos ya existentes o son de alguien de baja.`
          : undefined
      if (created === 0) {
        toast.info('No se copió ningún turno', { description })
      } else {
        toast.success(
          created === 1
            ? '1 turno copiado como borrador'
            : `${created} turnos copiados como borrador`,
          { description },
        )
      }
    } catch (e) {
      toast.error('No se pudo copiar la semana', {
        description: errorMessage(e),
      })
    } finally {
      setCopying(false)
      await load(true)
    }
  }

  async function handlePublish() {
    setPublishing(true)
    try {
      const count = await publishWeek(weekStart)
      if (count === 0) {
        toast.info('No había borradores que publicar')
      } else {
        toast.success(
          count === 1 ? '1 turno publicado' : `${count} turnos publicados`,
        )
      }
      setConfirmPublish(false)
      await load(true)
    } catch (e) {
      toast.error('No se pudo publicar la semana', {
        description: errorMessage(e),
      })
    } finally {
      setPublishing(false)
    }
  }

  return (
    <div className="mx-auto flex w-full max-w-7xl flex-col gap-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
            <CalendarClock className="size-6 text-primary" />
            Planificación
          </h1>
          <p className="text-muted-foreground">
            Cuadrante semanal: crea borradores, ajusta la plantilla y publica
            los turnos.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="icon"
            onClick={() => changeWeek(-7)}
            aria-label="Semana anterior"
          >
            <ChevronLeft />
          </Button>
          <div className="min-w-[220px] text-center">
            <p className="text-sm font-semibold">
              {formatDate(days[0])} — {formatDate(days[6])}
            </p>
            <button
              type="button"
              onClick={() => setWeekStart(currentWeek())}
              disabled={isCurrentWeek}
              className="text-xs text-primary hover:underline disabled:text-muted-foreground disabled:no-underline"
            >
              Semana actual
            </button>
          </div>
          <Button
            variant="outline"
            size="icon"
            onClick={() => changeWeek(7)}
            aria-label="Semana siguiente"
          >
            <ChevronRight />
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <label className="flex items-center gap-2 text-sm">
          <Checkbox
            checked={showDrafts}
            onCheckedChange={(checked) => setShowDrafts(checked === true)}
          />
          Mostrar borradores
        </label>

        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onClick={() => void handleCopy()}
            disabled={copying || loading}
          >
            {copying ? (
              <Loader2 className="animate-spin" />
            ) : (
              <Copy className="size-4" />
            )}
            Copiar semana anterior
          </Button>
          <Button
            onClick={() => setConfirmPublish(true)}
            disabled={publishing || draftCount === 0}
          >
            <Send className="size-4" />
            Publicar semana{draftCount > 0 ? ` (${draftCount})` : ''}
          </Button>
        </div>
      </div>

      <Tabs defaultValue="cuadrante" className="gap-4">
        <TabsList>
          <TabsTrigger value="cuadrante">Cuadrante</TabsTrigger>
          <TabsTrigger value="adherencia">Planificado vs real</TabsTrigger>
        </TabsList>

        <TabsContent value="cuadrante" className="space-y-4">
          {loading ? (
            <div className="flex h-56 items-center justify-center rounded-xl border bg-card">
              <Loader2 className="size-6 animate-spin text-primary" />
            </div>
          ) : (
            <WeekGrid
              days={days}
              employees={visibleEmployees}
              shifts={shifts}
              showDrafts={showDrafts}
              onAdd={openNew}
              onEdit={openEdit}
            />
          )}

          <p className="text-xs text-muted-foreground">
            {shifts.length === 1
              ? '1 turno en la semana'
              : `${shifts.length} turnos en la semana`}{' '}
            · Los empleados solo ven los turnos publicados.
          </p>
        </TabsContent>

        <TabsContent value="adherencia">
          <ShiftAdherence
            weekStart={weekStart}
            shifts={shifts}
            employees={employees}
          />
        </TabsContent>
      </Tabs>

      <ShiftDialog
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        employees={visibleEmployees}
        shift={editing}
        defaultDate={defaultDate}
        defaultUserId={defaultUserId}
        onSaved={() => load(true)}
      />

      <Dialog open={confirmPublish} onOpenChange={setConfirmPublish}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Publicar la semana</DialogTitle>
            <DialogDescription>
              {draftCount === 1
                ? 'Se publicará 1 turno en borrador. Los empleados podrán verlo en «Mi planificación».'
                : `Se publicarán ${draftCount} turnos en borrador. Los empleados podrán verlos en «Mi planificación».`}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => setConfirmPublish(false)}
              disabled={publishing}
            >
              Cancelar
            </Button>
            <Button onClick={() => void handlePublish()} disabled={publishing}>
              {publishing && <Loader2 className="animate-spin" />}
              Publicar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
