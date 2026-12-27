import { create } from 'zustand'

interface CloseDialogState {
  open: boolean
  show: () => void
  hide: () => void
}

export const useCloseDialog = create<CloseDialogState>((set) => ({
  open: false,
  show: () => set({ open: true }),
  hide: () => set({ open: false }),
}))
