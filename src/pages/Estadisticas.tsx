import { useMemo, useState } from 'react'
import {
  ArcElement,
  BarElement,
  CategoryScale,
  Chart as ChartJS,
  Legend,
  LinearScale,
  Tooltip,
  type ChartData,
  type ChartOptions,
} from 'chart.js'
import { Bar, Doughnut } from 'react-chartjs-2'
import {
  BarChart3,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Coffee,
  Gauge,
  Timer,
} from 'lucide-react'
import { useMyEntries } from '@/hooks/use-my-entries'
import { formatMinutes, formatMonth, minutesToHm, monthBounds } from '@/lib/format'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'

ChartJS.register(
  ArcElement,
  BarElement,
  CategoryScale,
  LinearScale,
  Tooltip,
  Legend,
)

const PRIMARY = '#2f6df6'
const AMBER = '#f59e0b'
const MUTED = '#94a3b8'

const dayLabel = new Intl.DateTimeFormat('es-ES', {
  day: '2-digit',
  month: 'short',
})

export default function Estadisticas() {
  const [month, setMonth] = useState(() => new Date())
  const { start, end } = monthBounds(month)
  const loaded = useMyEntries(start, end)
  const loading = loaded === null
  const entries = useMemo(() => loaded ?? [], [loaded])

  const done = useMemo(
    () => entries.filter((e) => e.status === 'off' && e.total_minutes != null),
    [entries],
  )

  const worked = done.reduce((a, e) => a + (e.total_minutes ?? 0), 0)
  const breaks = entries.reduce((a, e) => a + (e.total_break_minutes ?? 0), 0)
  const daysWorked = done.length
  const dailyAverage = daysWorked > 0 ? worked / daysWorked : 0

  const daily = useMemo(() => {
    const byDate = new Map<string, number>()
    for (const e of done) {
      byDate.set(e.work_date, (byDate.get(e.work_date) ?? 0) + (e.total_minutes ?? 0))
    }
    return [...byDate.entries()].sort((a, b) => a[0].localeCompare(b[0]))
  }, [done])

  const barLabels = daily.map(([date]) =>
    dayLabel.format(new Date(`${date}T00:00:00`)),
  )
  const barHours = daily.map(([, minutes]) =>
    Math.round((minutes / 60) * 10) / 10,
  )

  const barData: ChartData<'bar'> = {
    labels: barLabels,
    datasets: [
      {
        label: 'Horas',
        data: barHours,
        backgroundColor: PRIMARY,
        borderRadius: 6,
        maxBarThickness: 32,
      },
    ],
  }

  const barOptions: ChartOptions<'bar'> = {
    responsive: true,
    maintainAspectRatio: false,
    plugins: {
      legend: { display: false },
      tooltip: {
        callbacks: {
          label: (ctx) =>
            ` ${formatMinutes(Math.round((ctx.parsed.y ?? 0) * 60))}`,
        },
      },
    },
    scales: {
      x: {
        grid: { display: false },
        ticks: { color: MUTED },
      },
      y: {
        beginAtZero: true,
        ticks: {
          color: MUTED,
          callback: (value) => `${value} h`,
        },
        grid: { color: 'rgba(148, 163, 184, 0.2)' },
      },
    },
  }

  const doughnutData: ChartData<'doughnut'> = {
    labels: ['Trabajo', 'Pausas'],
    datasets: [
      {
        data: [worked, breaks],
        backgroundColor: [PRIMARY, AMBER],
        borderWidth: 0,
      },
    ],
  }

  const doughnutOptions: ChartOptions<'doughnut'> = {
    responsive: true,
    maintainAspectRatio: false,
    cutout: '68%',
    plugins: {
      legend: {
        position: 'bottom',
        labels: { color: MUTED, usePointStyle: true, boxWidth: 8 },
      },
      tooltip: {
        callbacks: {
          label: (ctx) =>
            ` ${ctx.label}: ${formatMinutes(ctx.parsed)}`,
        },
      },
    },
  }

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight md:text-3xl">
            <BarChart3 className="size-7 text-primary" />
            Mis estadísticas
          </h1>
          <p className="text-muted-foreground">
            Resumen de tu actividad del mes
          </p>
        </div>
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
      </div>

      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <Card>
          <CardContent className="flex items-center gap-4 p-5">
            <div className="flex size-12 items-center justify-center rounded-xl bg-primary/10 text-primary">
              <Timer className="size-6" />
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Horas trabajadas</p>
              <p className="text-xl font-bold">{minutesToHm(worked)} h</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-4 p-5">
            <div className="flex size-12 items-center justify-center rounded-xl bg-emerald-500/10 text-emerald-600">
              <CalendarDays className="size-6" />
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Días fichados</p>
              <p className="text-xl font-bold">{daysWorked}</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-4 p-5">
            <div className="flex size-12 items-center justify-center rounded-xl bg-amber-500/10 text-amber-600">
              <Gauge className="size-6" />
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Media diaria</p>
              <p className="text-xl font-bold">{minutesToHm(dailyAverage)} h</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-4 p-5">
            <div className="flex size-12 items-center justify-center rounded-xl bg-slate-500/10 text-slate-600">
              <Coffee className="size-6" />
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Pausas totales</p>
              <p className="text-xl font-bold">{minutesToHm(breaks)} h</p>
            </div>
          </CardContent>
        </Card>
      </div>

      {loading ? (
        <p className="py-16 text-center text-sm text-muted-foreground">
          Cargando…
        </p>
      ) : done.length === 0 ? (
        <Card>
          <CardContent className="py-16 text-center text-sm text-muted-foreground">
            No hay fichajes completados en este mes.
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-6 lg:grid-cols-3">
          <Card className="lg:col-span-2">
            <CardHeader className="pb-2">
              <CardTitle className="flex items-center gap-2 text-lg">
                <BarChart3 className="size-5 text-primary" />
                Horas por día
              </CardTitle>
            </CardHeader>
            <CardContent>
              <div className="h-72">
                <Bar data={barData} options={barOptions} />
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-2">
              <CardTitle className="flex items-center gap-2 text-lg">
                <Timer className="size-5 text-primary" />
                Trabajo vs pausas
              </CardTitle>
            </CardHeader>
            <CardContent>
              <div className="h-72">
                <Doughnut data={doughnutData} options={doughnutOptions} />
              </div>
            </CardContent>
          </Card>
        </div>
      )}
    </div>
  )
}
