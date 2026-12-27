import type { Role } from '@/lib/bindings/Role'

export function pinLengthForRole(role: Role): 4 | 6 {
  return role === 'admin' ? 6 : 4
}

/** Deja solo dígitos, hasta la longitud indicada. */
export function cleanPin(text: string, length: number): string {
  return text.replace(/\D/g, '').slice(0, length)
}
