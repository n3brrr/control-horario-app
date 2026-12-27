import { formatDateTime, formatTime, minutesToHm } from '@/lib/format'
import { MONTH_STATE, REVIEW_LABELS, monthLabel } from '@/lib/months'
import { PdfSheet, shortDate } from '@/lib/pdf'
import { exitTime } from '@/lib/pdf-report'
import type { MonthSummary } from '@/lib/bindings/MonthSummary'

export async function monthPdf(summary: MonthSummary): Promise<Uint8Array> {
  const { totals } = summary
  const sheet = await PdfSheet.create('Resumen mensual de jornada')
  sheet.header('RESUMEN MENSUAL DE JORNADA', summary.company, monthLabel(summary.month))
  sheet.text(
    `Empleado: ${summary.employee} · Código ${String(summary.user_code).padStart(2, '0')}`,
    { size: 11, bold: true },
  )
  sheet.text(`Generado el ${formatDateTime(summary.generated_at)}`, { muted: true })
  sheet.gap(12)
  sheet.boxes([
    ['Jornadas terminadas', String(totals.days_worked)],
    ['Horas trabajadas', `${minutesToHm(totals.total_minutes)} h`],
    ['Pausas', `${minutesToHm(totals.break_minutes)} h`],
    ['Horas extra', `${minutesToHm(summary.extra_minutes)} h`],
    ['Compensadas', `${minutesToHm(summary.compensated_minutes)} h`],
  ])

  sheet.section('Detalle diario')
  sheet.table(
    [
      { title: 'Fecha', width: 58 },
      { title: 'Entrada', width: 44 },
      { title: 'Salida', width: 70 },
      { title: 'Pausas', width: 42 },
      { title: 'Total', width: 42 },
      { title: 'Observaciones', width: 220 },
    ],
    summary.days.map((day) => [
      shortDate(day.work_date),
      formatTime(day.clock_in),
      exitTime(day),
      minutesToHm(day.break_minutes),
      day.total_minutes === null ? '—' : minutesToHm(day.total_minutes),
      day.edit_reason ? `Corregido: ${day.edit_reason}` : '',
    ]),
    'Sin fichajes en el mes.',
  )

  sheet.section(`Revisión del empleado: ${MONTH_STATE[summary.state].label}`)
  sheet.table(
    [
      { title: 'Fecha', width: 100 },
      { title: 'Persona', width: 110 },
      { title: 'Revisión', width: 90 },
      { title: 'Comentario', width: 200 },
    ],
    summary.reviews.map((review) => [
      formatDateTime(review.created_at),
      review.author,
      review.current
        ? REVIEW_LABELS[review.kind]
        : `${REVIEW_LABELS[review.kind]} (resumen anterior)`,
      review.comment ?? '',
    ]),
    'Sin revisar en la aplicación.',
  )

  sheet.signatures()
  sheet.text(`Huella SHA-256: ${summary.fingerprint}`, { size: 7, muted: true })
  sheet.text(
    'La revisión se registra con el código y el PIN de cada persona. No es una firma electrónica cualificada.',
    { size: 7, muted: true },
  )
  return sheet.bytes()
}
