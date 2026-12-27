import { formatDateTime, formatTime, minutesToHm, toMadridISO } from '@/lib/format'
import { PdfSheet, shortDate } from '@/lib/pdf'
import type { ClockEntry } from '@/lib/bindings/ClockEntry'
import type { Report } from '@/lib/bindings/Report'

/** Hora de salida, con su fecha si es de otro día. */
export function exitTime(entry: Pick<ClockEntry, 'clock_out' | 'work_date'>): string {
  if (!entry.clock_out) return 'Sin cerrar'
  const day = toMadridISO(new Date(entry.clock_out))
  const time = formatTime(entry.clock_out)
  return day === entry.work_date ? time : `${time} (${shortDate(day).slice(0, 5)})`
}

export async function reportPdf(report: Report): Promise<Uint8Array> {
  const { totals } = report
  const sheet = await PdfSheet.create('Informe de fichajes')
  sheet.header('INFORME DE FICHAJES', report.company, `${shortDate(report.from)} – ${shortDate(report.to)}`)
  sheet.text(`Empleado: ${report.employee ?? 'Toda la plantilla'}`, { size: 11, bold: true })
  sheet.text(`Generado el ${formatDateTime(report.generated_at)}`, { muted: true })
  sheet.gap(12)
  sheet.boxes([
    ['Jornadas terminadas', String(totals.days_worked)],
    ['Horas trabajadas', `${minutesToHm(totals.total_minutes)} h`],
    ['Pausas', `${minutesToHm(totals.break_minutes)} h`],
    ['Jornadas sin cerrar', String(totals.open_days)],
  ])

  if (report.employee === null) {
    sheet.section('Totales por empleado')
    sheet.table(
      [
        { title: 'Código', width: 40 },
        { title: 'Empleado', width: 200 },
        { title: 'Jornadas', width: 55 },
        { title: 'Pausas', width: 55 },
        { title: 'Total', width: 55 },
        { title: 'Sin cerrar', width: 55 },
      ],
      report.by_employee.map((person) => [
        String(person.user_code).padStart(2, '0'),
        person.full_name,
        String(person.totals.days_worked),
        minutesToHm(person.totals.break_minutes),
        minutesToHm(person.totals.total_minutes),
        String(person.totals.open_days),
      ]),
      'Sin fichajes en el periodo.',
    )
  }

  sheet.section('Detalle')
  sheet.table(
    [
      { title: 'Código', width: 38 },
      { title: 'Empleado', width: 140 },
      { title: 'Fecha', width: 56 },
      { title: 'Entrada', width: 42 },
      { title: 'Salida', width: 68 },
      { title: 'Pausas', width: 40 },
      { title: 'Total', width: 40 },
      { title: 'Corregido', width: 50 },
    ],
    report.rows.map(({ entry, full_name, user_code }) => [
      String(user_code).padStart(2, '0'),
      full_name,
      shortDate(entry.work_date),
      formatTime(entry.clock_in),
      exitTime(entry),
      minutesToHm(entry.total_break_minutes),
      entry.total_minutes === null ? '—' : minutesToHm(entry.total_minutes),
      entry.edited_at ? 'Sí' : '',
    ]),
    'Sin fichajes en el periodo.',
  )
  sheet.signatures()
  return sheet.bytes()
}
