import { create } from 'zustand'
import { toast } from 'sonner'

import { login, logout, mySession, setSessionLostHandler } from '@/lib/api'
import type { Profile } from '@/lib/bindings/Profile'
import type { Role } from '@/lib/bindings/Role'

interface AuthState {
  /** Persona identificada en «Mi espacio». La sesión de verdad vive en Rust. */
  profile: Profile | null
  signIn: (code: number, pin: string) => Promise<Profile>
  signOut: () => Promise<void>
  refreshProfile: () => Promise<void>
}

export const useAuthStore = create<AuthState>((set) => ({
  profile: null,

  signIn: async (code, pin) => {
    const { profile } = await login(code, pin, 'app')
    set({ profile })
    return profile
  },

  signOut: async () => {
    // Primero se vacía la pantalla: los datos no deben esperar a la respuesta.
    set({ profile: null })
    toast.dismiss()
    await logout()
  },

  refreshProfile: async () => {
    const { profile } = await mySession()
    // Si mientras tanto se cerró la sesión, no se vuelve a mostrar a la persona.
    set((state) => (state.profile?.id === profile.id ? { profile } : state))
  },
}))

setSessionLostHandler(() => useAuthStore.setState({ profile: null }))

export function isAdmin(role: Role | undefined): boolean {
  return role === 'admin'
}
