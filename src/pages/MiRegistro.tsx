import { MonthPanel } from '@/components/reports/MonthPanel'
import { WorkRecordPanel } from '@/components/reports/WorkRecordPanel'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'

export default function MiRegistro() {
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight md:text-3xl">
          Registro de jornada
        </h1>
        <p className="text-muted-foreground">
          Revisa cada mes tus horas y guarda el registro anual, con pausas,
          correcciones y fichajes originales.
        </p>
      </div>

      <Tabs defaultValue="month">
        <TabsList>
          <TabsTrigger value="month" className="px-4">
            Mes
          </TabsTrigger>
          <TabsTrigger value="year" className="px-4">
            Año
          </TabsTrigger>
        </TabsList>
        <TabsContent value="month" className="mt-5">
          <MonthPanel />
        </TabsContent>
        <TabsContent value="year" className="mt-5">
          <WorkRecordPanel />
        </TabsContent>
      </Tabs>
    </div>
  )
}
