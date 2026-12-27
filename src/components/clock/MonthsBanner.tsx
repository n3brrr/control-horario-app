import { useEffect, useState } from 'react'
import { ClipboardCheck } from 'lucide-react'
import { useNavigate } from 'react-router-dom'
import { toast } from 'sonner'

import { errorMessage, myMonthsToReview } from '@/lib/api'
import { monthList } from '@/lib/months'
import { Button } from '@/components/ui/button'

/** Meses propios terminados que faltan por revisar. */
export function MonthsBanner() {
  const navigate = useNavigate()
  const [months, setMonths] = useState<string[]>([])

  useEffect(() => {
    myMonthsToReview().then(setMonths, (error: unknown) =>
      toast.error('No se pudo saber si tienes meses por revisar', {
        description: errorMessage(error),
      }),
    )
  }, [])

  if (months.length === 0) return null
  return (
    <div
      role="status"
      className="flex flex-wrap items-center gap-2 rounded-xl border border-sky-200 bg-sky-50 px-4 py-3 text-sm text-sky-900"
    >
      <ClipboardCheck className="size-4 shrink-0" />
      <span className="min-w-0 flex-1">
        Tienes por revisar las horas de {monthList(months)}.
      </span>
      <Button
        variant="outline"
        size="sm"
        onClick={() => void navigate(`/mi-registro?mes=${months[0]}`)}
      >
        Revisar
      </Button>
    </div>
  )
}
