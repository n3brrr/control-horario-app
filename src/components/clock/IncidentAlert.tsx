import { useState } from 'react'
import { AlertTriangle, Pencil } from 'lucide-react'

import { formatDate, formatTime } from '@/lib/format'
import type { OpenIncident } from '@/lib/incidents'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { CorrectionRequestDialog } from '@/components/clock/CorrectionRequestDialog'

interface IncidentAlertProps {
  open: boolean
  incident: OpenIncident
  onClose: () => void
}

/** Pregunta por una jornada anterior sin cerrar y deja pedir la corrección. */
export function IncidentAlert({ open, incident, onClose }: IncidentAlertProps) {
  const { entry, daysOpen } = incident
  const [correcting, setCorrecting] = useState(false)

  return (
    <>
      <Dialog open={open && !correcting} onOpenChange={(value) => !value && onClose()}>
        <DialogContent className="sm:max-w-lg">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <AlertTriangle className="size-5 text-amber-500" />
              Tienes una jornada sin cerrar
            </DialogTitle>
            <DialogDescription>
              Pide una corrección con la hora de salida para que el registro de jornada quede
              completo. Tu administrador la revisará.
            </DialogDescription>
          </DialogHeader>

          <div className="rounded-xl border border-amber-200 bg-amber-50/60 p-3">
            <p className="font-medium">{formatDate(entry.work_date)}</p>
            <p className="text-xs text-muted-foreground">
              {entry.status === 'paused' ? 'Pausa sin cerrar' : 'Sin salida'} · entrada{' '}
              {formatTime(entry.clock_in)} ·{' '}
              {daysOpen === 1 ? 'hace 1 día' : `hace ${daysOpen} días`}
            </p>
          </div>

          <DialogFooter className="gap-2">
            <Button variant="outline" onClick={onClose}>
              Más tarde
            </Button>
            <Button className="gap-1.5" onClick={() => setCorrecting(true)}>
              <Pencil className="size-4" />
              Solicitar corrección
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <CorrectionRequestDialog
        open={correcting}
        entry={entry}
        onClose={() => {
          setCorrecting(false)
          onClose()
        }}
        onSaved={() => {}}
      />
    </>
  )
}
