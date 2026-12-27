import { create } from 'zustand'

import { attention, errorMessage } from '@/lib/api'
import type { Attention } from '@/lib/bindings/Attention'

interface AttentionState {
  data: Attention | null
  error: string | null
  refresh: () => Promise<void>
  clear: () => void
}

/** Lo que espera al administrador: lo enseñan el menú y Administración › Estado. */
export const useAttention = create<AttentionState>((set) => ({
  data: null,
  error: null,
  refresh: async () => {
    try {
      set({ data: await attention(), error: null })
    } catch (error) {
      set({ data: null, error: errorMessage(error) })
    }
  },
  clear: () => set({ data: null, error: null }),
}))
