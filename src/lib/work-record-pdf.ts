import { ACTION_LABELS, SOURCE_LABELS } from '@/lib/clock'
import { formatDateTime, formatTime, minutesToHm } from '@/lib/format'
import { PdfSheet, shortDate } from '@/lib/pdf'
import { exitTime } from '@/lib/pdf-report'
import type { WorkRecord } from '@/lib/bindings/WorkRecord'

export async function workRecordPdf(record: WorkRecord): Promise<Uint8Array> {
  const { content } = record
  const { totals } = content
  const sheet = await PdfSheet.create('Registro de jornada')
  sheet.header('REGISTRO DE JORNADA', content.company, `Año ${content.year}`)
  sheet.text(
    `Empleado: ${content.employee} · Código ${String(content.user_code).padStart(2, '0')}`,
    { size: 11, bold: true },
  )
  sheet.text(`Generado el ${formatDateTime(record.generated_at)}`, { muted: true })
  sheet.gap(12)
  sheet.boxes([
    ['Jornadas terminadas', String(totals.days_worked)],
    ['Horas trabajadas', `${minutesToHm(totals.total_minutes)} h`],
    ['Pausas', `${minutesToHm(totals.break_minutes)} h`],
    ['Horas extra', `${minutesToHm(content.overtime_minutes)} h`],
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
    content.days.map(({ entry }) => [
      shortDate(entry.work_date),
      formatTime(entry.clock_in),
      exitTime(entry),
      minutesToHm(entry.total_break_minutes),
      entry.total_minutes === null ? '—' : minutesToHm(entry.total_minutes),
      entry.edited_at ? `Corregido: ${entry.edit_reason ?? ''}` : '',
    ]),
    'Sin fichajes en el año.',
  )

  sheet.section('Anexo I. Pausas')
  sheet.table(
    [
      { title: 'Jornada', width: 80 },
      { title: 'Inicio', width: 60 },
      { title: 'Fin', width: 60 },
      { title: 'Duración', width: 60 },
    ],
    content.days.flatMap(({ entry, breaks }) =>
      breaks.map((pause) => [
        shortDate(entry.work_date),
        formatTime(pause.started_at),
        pause.ended_at ? formatTime(pause.ended_at) : 'En curso',
        minutesToHm(pause.duration_minutes),
      ]),
    ),
    'Sin pausas registradas.',
  )

  sheet.section('Anexo II. Correcciones aprobadas')
  sheet.table(
    [
      { title: 'Jornada', width: 58 },
      { title: 'Entrada', width: 44 },
      { title: 'Salida', width: 44 },
      { title: 'Pausas', width: 42 },
      { title: 'Motivo', width: 200 },
      { title: 'Aprobada', width: 90 },
    ],
    content.corrections.map((correction) => [
      shortDate(correction.work_date),
      formatTime(correction.clock_in),
      formatTime(correction.clock_out),
      minutesToHm(correction.break_minutes),
      correction.reason,
      formatDateTime(correction.reviewed_at),
    ]),
    'Sin correcciones en el año.',
  )

  sheet.section('Anexo III. Fichajes originales')
  sheet.table(
    [
      { title: 'Jornada', width: 70 },
      { title: 'Fecha y hora', width: 110 },
      { title: 'Acción', width: 90 },
      { title: 'Origen', width: 100 },
      { title: 'Aviso', width: 100 },
    ],
    content.events.map((event) => [
      shortDate(event.work_date),
      formatDateTime(event.occurred_at),
      ACTION_LABELS[event.action],
      SOURCE_LABELS[event.source],
      event.clock_suspect ? 'Hora sospechosa' : '',
    ]),
    'Sin fichajes registrados.',
  )

  sheet.signatures()
  sheet.text(`Huella SHA-256: ${record.fingerprint}`, { size: 7, muted: true })
  sheet.text('Conservación mínima: 4 años (RD 8/2019). Documento generado automáticamente.', {
    size: 7,
    muted: true,
  })
  return sheet.bytes()
}
