import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import { CENTRAL_NUMBER } from './lines'

/**
 * The Phone app's own (owner 2026-12-12: "an app to call, as a real phone's: the keys, the contacts, its settings"):
 * the contacts the player added, the recent calls and its settings, kept as the central's are. The call itself is in
 * call.ts.
 */

export interface Contact {
  id: string
  name: string
  number: string
}

export interface Recent {
  at: number
  number: string
  /** How long it lasted (s); 0: not answered. */
  seconds: number
}

export type PhoneVolume = 'baixo' | 'medio' | 'alto'
export const PHONE_VOLUMES: Record<PhoneVolume, number> = { baixo: 0.45, medio: 0.75, alto: 1 }

export const CENTRAL_CONTACT: Contact = { id: 'central', name: 'Central MAXDEV', number: CENTRAL_NUMBER }

interface PhoneStore {
  contacts: Contact[]
  recents: Recent[]
  volume: PhoneVolume
  keyTones: boolean
  addContact: (name: string, number: string) => void
  removeContact: (id: string) => void
  addRecent: (r: Recent) => void
  clearRecents: () => void
  set: (s: Partial<Pick<PhoneStore, 'volume' | 'keyTones'>>) => void
}

export const usePhone = create<PhoneStore>()(
  persist(
    (set, get) => ({
      contacts: [],
      recents: [],
      volume: 'medio',
      keyTones: true,
      addContact: (name, number) =>
        set({ contacts: [...get().contacts, { id: `c${Date.now().toString(36)}`, name, number }] }),
      removeContact: (id) => set({ contacts: get().contacts.filter((c) => c.id !== id) }),
      addRecent: (r) => set({ recents: [r, ...get().recents].slice(0, 30) }),
      clearRecents: () => set({ recents: [] }),
      set: (s) => set(s),
    }),
    { name: 'maxdev.phone', version: 1, storage: createJSONStorage(() => localStorage) },
  ),
)

/** Only the digits (and * #) of a number. */
export function digitsOf(number: string): string {
  return number.replace(/[^0-9*#]/g, '')
}

/** The contact with this number, if any (the central always). */
export function contactFor(number: string): Contact | null {
  const d = digitsOf(number)
  if (!d) return null
  return [CENTRAL_CONTACT, ...usePhone.getState().contacts].find((c) => digitsOf(c.number) === d) ?? null
}

/** A number as it's shown: 0800 772 0190, (11) 98765-4321. */
export function shownNumber(number: string): string {
  const d = digitsOf(number)
  if (/^0800\d{7}$/.test(d)) return `${d.slice(0, 4)} ${d.slice(4, 7)} ${d.slice(7)}`
  if (/^\d{11}$/.test(d)) return `(${d.slice(0, 2)}) ${d.slice(2, 7)}-${d.slice(7)}`
  if (/^\d{10}$/.test(d)) return `(${d.slice(0, 2)}) ${d.slice(2, 6)}-${d.slice(6)}`
  return d
}
