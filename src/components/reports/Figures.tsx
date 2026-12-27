/** Fila de cifras de un informe. */
export function Figures({ items }: { items: [label: string, value: string | number][] }) {
  return (
    <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
      {items.map(([label, value]) => (
        <div key={label} className="rounded-xl bg-muted/60 p-4 text-center">
          <p className="text-xs text-muted-foreground">{label}</p>
          <p className="mt-1 text-2xl font-bold tabular-nums">{value}</p>
        </div>
      ))}
    </div>
  )
}
