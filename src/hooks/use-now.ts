import { useEffect, useState } from 'react'

/** Hora actual. Solo vuelve a dibujar al cambiar de segundo o, con `minute`, de minuto. */
export function useNow(step: 'second' | 'minute' = 'second'): Date {
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    const length = step === 'minute' ? 60_000 : 1000
    const unit = (date: Date) => Math.floor(date.getTime() / length)
    const timer = setInterval(() => {
      const next = new Date()
      setNow((shown) => (unit(shown) === unit(next) ? shown : next))
    }, 1000)
    return () => clearInterval(timer)
  }, [step])
  return now
}
