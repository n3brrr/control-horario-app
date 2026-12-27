import { PDFDocument, StandardFonts, rgb, type PDFFont, type PDFPage } from 'pdf-lib'

import type { Company } from '@/lib/bindings/Company'

const PRIMARY = rgb(0.22, 0.35, 0.6)
const LIGHT = rgb(0.95, 0.96, 0.98)
const DARK = rgb(0.15, 0.17, 0.2)
const MUTED = rgb(0.45, 0.48, 0.53)
const WHITE = rgb(1, 1, 1)

const WIDTH = 595.28
const HEIGHT = 841.89
const MARGIN = 48
const INNER = WIDTH - MARGIN * 2
const LINE = 1.35

export interface Column {
  title: string
  width: number
}

interface TextStyle {
  size?: number
  bold?: boolean
  muted?: boolean
}

/** 2026-12-22 -> 22/12/2026 */
export function shortDate(day: string): string {
  return day.split('-').reverse().join('/')
}

/** Documento A4 que se escribe de arriba abajo y pasa de página solo. */
export class PdfSheet {
  private readonly pdf: PDFDocument
  private readonly font: PDFFont
  private readonly bold: PDFFont
  private readonly known: Set<number>
  private page: PDFPage
  private y = HEIGHT - MARGIN

  private constructor(pdf: PDFDocument, font: PDFFont, bold: PDFFont) {
    this.pdf = pdf
    this.font = font
    this.bold = bold
    this.known = new Set(font.getCharacterSet())
    this.page = pdf.addPage([WIDTH, HEIGHT])
  }

  static async create(title: string): Promise<PdfSheet> {
    const pdf = await PDFDocument.create()
    pdf.setTitle(title)
    pdf.setLanguage('es-ES')
    return new PdfSheet(
      pdf,
      await pdf.embedFont(StandardFonts.Helvetica),
      await pdf.embedFont(StandardFonts.HelveticaBold),
    )
  }

  header(title: string, company: Company, detail: string) {
    this.page.drawRectangle({
      x: MARGIN,
      y: this.y - 58,
      width: INNER,
      height: 58,
      color: PRIMARY,
    })
    const draw = (text: string, x: number, y: number, size: number, font: PDFFont) =>
      this.page.drawText(text, { x, y: this.y - y, size, font, color: WHITE })
    const right = this.clean(detail)
    const rightWidth = this.bold.widthOfTextAtSize(right, 11)
    draw(title, MARGIN + 16, 24, 15, this.bold)
    draw(right, WIDTH - MARGIN - 16 - rightWidth, 24, 11, this.bold)
    const owner = `${company.name} · CIF/NIF ${company.tax_id}`
    draw(this.wrap(owner, INNER - 32, 10, this.font)[0], MARGIN + 16, 44, 10, this.font)
    this.y -= 76
  }

  text(value: string, { size = 9, bold = false, muted = false }: TextStyle = {}) {
    const font = bold ? this.bold : this.font
    for (const line of this.wrap(value, INNER, size, font)) {
      this.ensure(size * LINE)
      this.y -= size * LINE
      this.page.drawText(line, {
        x: MARGIN,
        y: this.y,
        size,
        font,
        color: muted ? MUTED : DARK,
      })
    }
  }

  gap(height: number) {
    this.y -= height
  }

  section(title: string) {
    // Un título no se queda solo al final de la página.
    this.ensure(70)
    this.gap(14)
    this.text(title, { size: 12, bold: true })
    this.gap(6)
  }

  boxes(items: [label: string, value: string][]) {
    const width = INNER / items.length
    this.ensure(46)
    items.forEach(([label, value], index) => {
      const x = MARGIN + index * width
      this.page.drawRectangle({ x, y: this.y - 42, width: width - 4, height: 42, color: LIGHT })
      this.page.drawText(label, { x: x + 8, y: this.y - 15, size: 8, font: this.font, color: MUTED })
      this.page.drawText(value, { x: x + 8, y: this.y - 33, size: 12, font: this.bold, color: DARK })
    })
    this.y -= 50
  }

  /** Las celdas largas ocupan varias líneas: en un registro no se recorta nada. */
  table(columns: Column[], rows: string[][], empty: string) {
    if (rows.length === 0) {
      this.text(empty, { muted: true })
      return
    }
    const size = 8
    const total = columns.reduce((sum, column) => sum + column.width, 0)
    const widths = columns.map((column) => (column.width / total) * INNER)
    const starts = widths.map((_, i) => widths.slice(0, i).reduce((sum, w) => sum + w, MARGIN))
    const drawRow = (lines: string[][], font: PDFFont, color: typeof DARK, fill?: typeof DARK) => {
      const height = Math.max(...lines.map((cell) => cell.length)) * size * LINE + 6
      if (fill) {
        this.page.drawRectangle({ x: MARGIN, y: this.y - height, width: INNER, height, color: fill })
      }
      lines.forEach((cell, i) =>
        cell.forEach((line, j) =>
          this.page.drawText(line, {
            x: starts[i] + 3,
            y: this.y - 3 - (j + 1) * size * LINE + 2,
            size,
            font,
            color,
          }),
        ),
      )
      this.y -= height
    }
    const fit = (cells: string[], font: PDFFont) =>
      cells.map((cell, i) => this.wrap(cell, widths[i] - 6, size, font))
    const head = fit(columns.map((column) => column.title), this.bold)

    this.ensure(50)
    drawRow(head, this.bold, WHITE, PRIMARY)
    rows.forEach((row, index) => {
      const lines = fit(row, this.font)
      const height = Math.max(...lines.map((cell) => cell.length)) * size * LINE + 6
      if (this.ensure(height)) drawRow(head, this.bold, WHITE, PRIMARY)
      drawRow(lines, this.font, DARK, index % 2 === 1 ? LIGHT : undefined)
    })
  }

  signatures() {
    this.ensure(100)
    this.y -= 60
    const half = 190
    for (const [label, x] of [
      ['Firma del trabajador', MARGIN],
      ['Firma de la empresa', WIDTH - MARGIN - half],
    ] as const) {
      this.page.drawLine({
        start: { x, y: this.y },
        end: { x: x + half, y: this.y },
        thickness: 0.7,
        color: MUTED,
      })
      this.page.drawText(label, { x, y: this.y - 12, size: 8, font: this.font, color: MUTED })
    }
    this.y -= 30
  }

  async bytes(): Promise<Uint8Array> {
    const pages = this.pdf.getPages()
    pages.forEach((page, index) =>
      page.drawText(`Página ${index + 1} de ${pages.length}`, {
        x: WIDTH - MARGIN - 60,
        y: 24,
        size: 7,
        font: this.font,
        color: MUTED,
      }),
    )
    return this.pdf.save()
  }

  /** Pasa de página si no cabe. Devuelve si lo ha hecho. */
  private ensure(height: number): boolean {
    if (this.y - height >= MARGIN) return false
    this.page = this.pdf.addPage([WIDTH, HEIGHT])
    this.y = HEIGHT - MARGIN
    return true
  }

  /** La letra del PDF solo tiene caracteres occidentales: con otros, pdf-lib fallaría. */
  private clean(value: string): string {
    return Array.from(value.normalize('NFC').replace(/\s+/g, ' '))
      .map((char) => (this.known.has(char.codePointAt(0) ?? 0) ? char : '?'))
      .join('')
  }

  private wrap(value: string, width: number, size: number, font: PDFFont): string[] {
    const fits = (text: string) => font.widthOfTextAtSize(text, size) <= width
    const lines: string[] = []
    let line = ''
    for (const word of this.clean(value).split(' ')) {
      const joined = line ? `${line} ${word}` : word
      if (fits(joined)) {
        line = joined
        continue
      }
      if (line) lines.push(line)
      line = ''
      // Una palabra más ancha que la columna se parte.
      for (const char of word) {
        if (line && !fits(line + char)) {
          lines.push(line)
          line = ''
        }
        line += char
      }
    }
    lines.push(line)
    return lines
  }
}
