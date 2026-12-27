import { useState } from 'react'
import { Loader2, Save } from 'lucide-react'
import { toast } from 'sonner'

import { errorMessage, updateUser } from '@/lib/api'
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
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { Profile } from '@/lib/bindings/Profile'

interface WorkConfigDialogProps {
  user: Profile
  onClose: () => void
  onSaved: () => void
}

export function WorkConfigDialog({ user, onClose, onSaved }: WorkConfigDialogProps) {
  const [name, setName] = useState(user.full_name)
  const [dailyHours, setDailyHours] = useState(String(user.daily_hours))
  const [weeklyHours, setWeeklyHours] = useState(String(user.weekly_hours))
  const [vacationDays, setVacationDays] = useState(String(user.vacation_days_year))
  const [overtimeEnabled, setOvertimeEnabled] = useState(user.overtime_enabled)
  const [saving, setSaving] = useState(false)

  async function save() {
    // Los límites los comprueba Rust; un campo vacío llega como cero.
    setSaving(true)
    try {
      await updateUser(user.id, {
        full_name: name,
        daily_hours: Number(dailyHours),
        weekly_hours: Number(weeklyHours),
        vacation_days_year: Number(vacationDays),
        flexible_hours: user.flexible_hours,
        overtime_enabled: overtimeEnabled,
      })
      toast.success('Datos actualizados')
      onSaved()
      onClose()
    } catch (error) {
      toast.error('No se pudo guardar', { description: errorMessage(error) })
      setSaving(false)
    }
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Datos y jornada</DialogTitle>
          <DialogDescription>
            Las horas se usan como objetivo en el panel de la persona.
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="space-y-1.5">
            <Label htmlFor="full-name">Nombre y apellidos</Label>
            <Input
              id="full-name"
              autoComplete="off"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="daily-hours">Horas al día</Label>
              <Input
                id="daily-hours"
                type="number"
                min={0.5}
                max={24}
                step={0.5}
                value={dailyHours}
                onChange={(e) => setDailyHours(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="weekly-hours">Horas a la semana</Label>
              <Input
                id="weekly-hours"
                type="number"
                min={1}
                max={60}
                step={0.5}
                value={weeklyHours}
                onChange={(e) => setWeeklyHours(e.target.value)}
              />
            </div>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="vacation-days">Días de vacaciones al año</Label>
            <Input
              id="vacation-days"
              type="number"
              min={0}
              max={60}
              step={0.5}
              value={vacationDays}
              onChange={(e) => setVacationDays(e.target.value)}
            />
          </div>

          <label className="flex items-start gap-3 rounded-xl border p-3">
            <Checkbox
              checked={overtimeEnabled}
              onCheckedChange={(value) => setOvertimeEnabled(value === true)}
            />
            <span className="space-y-0.5">
              <span className="block text-sm font-medium">Horas extra</span>
              <span className="block text-xs text-muted-foreground">
                Permite solicitar y compensar horas fuera de la jornada.
              </span>
            </span>
          </label>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void save()} disabled={saving} className="gap-2">
            {saving ? (
              <Loader2 className="size-4 animate-spin" />
            ) : (
              <Save className="size-4" />
            )}
            Guardar
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
