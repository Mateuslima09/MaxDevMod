import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import {
  type ContainerKind,
  DEFAULT_BACKPACK,
  DEFAULT_CABIN,
  DEFAULT_QUICK_SLOTS,
  ITEM_CATALOG,
  type InventoryEntry,
  type InvoiceSnapshot,
  type ItemId,
  addEntry,
  canAddWeight,
  isSnack,
  mostOf,
  removeEntry,
  sanitizeQuickSlots,
  toggleQuickSlot,
} from './items'

interface BackpackStore {
  backpack: InventoryEntry[]
  cabin: InventoryEntry[]
  quickSlots: (ItemId | null)[]
  equippedId: ItemId | null
  activeInvoice: InvoiceSnapshot | null
  /** Grants a unique document item into the backpack (if not already owned in backpack or cabin). */
  giveItem: (itemId: ItemId) => void
  /** Puts what was bought at the shop into the backpack. */
  addBought: (bought: readonly InventoryEntry[]) => void
  /** Eats or drinks one of `itemId`; whether there was one. */
  consume: (itemId: ItemId, from: ContainerKind) => boolean
  /** Throws `qty` of `itemId` away for good (food, drink, cigarettes: a document stays); whether there was any. */
  discard: (itemId: ItemId, from: ContainerKind, qty: number) => boolean
  /** Removes every copy of `itemId` from both backpack and cabin (e.g. when delivery is signed). */
  removeAllOf: (itemId: ItemId) => void
  /** Stores the collected DANFE snapshot and adds `notaFiscal` to the backpack. */
  collectInvoice: (invoice: InvoiceSnapshot) => void
  /** Clears the collected DANFE snapshot and removes `notaFiscal` from backpack & cabin. */
  clearInvoice: () => void
  transfer: (itemId: ItemId, from: ContainerKind) => { ok: boolean; reason?: 'full' }
  /** Moves an item via mouse drag-and-drop: reorders within the same container or transfers between containers. */
  moveItem: (
    itemId: ItemId,
    from: ContainerKind,
    to: ContainerKind,
    toIndex?: number,
  ) => { ok: boolean; reason?: 'full' }
  /** Pins an item into a specific Quick Access slot (0..3) via drag-and-drop. */
  assignQuickSlot: (slotIndex: number, itemId: ItemId) => void
  toggleQuick: (itemId: ItemId) => void
}

function validEntries(raw: unknown, fallback: InventoryEntry[]): InventoryEntry[] {
  if (!Array.isArray(raw)) return fallback
  const out: InventoryEntry[] = []
  for (const item of raw) {
    if (
      item &&
      typeof item === 'object' &&
      typeof (item as InventoryEntry).id === 'string' &&
      (item as InventoryEntry).id in ITEM_CATALOG &&
      typeof (item as InventoryEntry).qty === 'number' &&
      (item as InventoryEntry).qty > 0
    ) {
      out.push({
        id: (item as InventoryEntry).id,
        qty: Math.min(mostOf((item as InventoryEntry).id), Math.max(1, Math.round((item as InventoryEntry).qty))),
      })
    }
  }
  return out
}

export const useBackpack = create<BackpackStore>()(
  persist(
    (set, get) => ({
      backpack: DEFAULT_BACKPACK,
      cabin: DEFAULT_CABIN,
      quickSlots: DEFAULT_QUICK_SLOTS,
      equippedId: null,
      activeInvoice: null,

      giveItem: (itemId) => {
        const state = get()
        const alreadyOwned = state.backpack.some((e) => e.id === itemId) || state.cabin.some((e) => e.id === itemId)
        if (alreadyOwned) return
        const nextBackpack = addEntry(state.backpack, itemId, 1)
        const nextQuick = state.quickSlots.includes(itemId)
          ? state.quickSlots
          : toggleQuickSlot(state.quickSlots, itemId)
        set({
          backpack: nextBackpack,
          quickSlots: sanitizeQuickSlots(nextQuick, nextBackpack),
        })
      },

      addBought: (bought) => {
        set({ backpack: bought.reduce((bag, { id, qty }) => addEntry(bag, id, qty), get().backpack) })
      },

      consume: (itemId, from) => {
        const state = get()
        if (!isSnack(itemId) || !state[from].some((e) => e.id === itemId)) return false
        const left = removeEntry(state[from], itemId, 1)
        set(
          from === 'cabin'
            ? { cabin: left }
            : { backpack: left, quickSlots: sanitizeQuickSlots(state.quickSlots, left) },
        )
        return true
      },

      discard: (itemId, from, qty) => {
        const state = get()
        if (!isSnack(itemId) || qty < 1 || !state[from].some((e) => e.id === itemId)) return false
        const left = removeEntry(state[from], itemId, qty)
        set(
          from === 'cabin'
            ? { cabin: left }
            : { backpack: left, quickSlots: sanitizeQuickSlots(state.quickSlots, left) },
        )
        return true
      },

      removeAllOf: (itemId) => {
        const state = get()
        const nextBackpack = state.backpack.filter((e) => e.id !== itemId)
        const nextCabin = state.cabin.filter((e) => e.id !== itemId)
        set({
          backpack: nextBackpack,
          cabin: nextCabin,
          quickSlots: sanitizeQuickSlots(state.quickSlots, nextBackpack),
          equippedId: state.equippedId === itemId ? null : state.equippedId,
        })
      },

      collectInvoice: (invoice) => {
        const state = get()
        const alreadyOwned =
          state.backpack.some((e) => e.id === 'notaFiscal') || state.cabin.some((e) => e.id === 'notaFiscal')
        const nextBackpack = alreadyOwned ? state.backpack : addEntry(state.backpack, 'notaFiscal', 1)
        const nextQuick =
          nextBackpack.some((e) => e.id === 'notaFiscal') && !state.quickSlots.includes('notaFiscal')
            ? toggleQuickSlot(state.quickSlots, 'notaFiscal')
            : state.quickSlots
        set({
          activeInvoice: invoice,
          backpack: nextBackpack,
          quickSlots: sanitizeQuickSlots(nextQuick, nextBackpack),
        })
      },

      clearInvoice: () => {
        const state = get()
        const nextBackpack = state.backpack.filter((e) => e.id !== 'notaFiscal')
        const nextCabin = state.cabin.filter((e) => e.id !== 'notaFiscal')
        set({
          activeInvoice: null,
          backpack: nextBackpack,
          cabin: nextCabin,
          quickSlots: sanitizeQuickSlots(state.quickSlots, nextBackpack),
          equippedId: state.equippedId === 'notaFiscal' ? null : state.equippedId,
        })
      },

      transfer: (itemId, from) => {
        const to: ContainerKind = from === 'backpack' ? 'cabin' : 'backpack'
        const state = get()
        const src = from === 'backpack' ? state.backpack : state.cabin
        const dst = to === 'backpack' ? state.backpack : state.cabin
        if (!src.some((e) => e.id === itemId)) return { ok: false }
        if (!canAddWeight(dst, to, itemId, 1)) return { ok: false, reason: 'full' }
        const nextSrc = removeEntry(src, itemId, 1)
        const nextDst = addEntry(dst, itemId, 1)
        const nextBackpack = from === 'backpack' ? nextSrc : nextDst
        const nextCabin = from === 'cabin' ? nextSrc : nextDst
        const stillHasEquipped = state.equippedId !== null && nextBackpack.some((e) => e.id === state.equippedId)
        set({
          backpack: nextBackpack,
          cabin: nextCabin,
          quickSlots: sanitizeQuickSlots(state.quickSlots, nextBackpack),
          equippedId: stillHasEquipped ? state.equippedId : null,
        })
        return { ok: true }
      },

      moveItem: (itemId, from, to, toIndex) => {
        const state = get()
        if (from === to) {
          const list = from === 'backpack' ? [...state.backpack] : [...state.cabin]
          const curIdx = list.findIndex((e) => e.id === itemId)
          if (curIdx === -1) return { ok: false }
          const [moved] = list.splice(curIdx, 1)
          const clamped = toIndex === undefined ? list.length : Math.max(0, Math.min(toIndex, list.length))
          list.splice(clamped, 0, moved)
          set(from === 'backpack' ? { backpack: list } : { cabin: list })
          return { ok: true }
        }
        const src = from === 'backpack' ? state.backpack : state.cabin
        const dst = to === 'backpack' ? state.backpack : state.cabin
        const entry = src.find((e) => e.id === itemId)
        if (!entry) return { ok: false }
        if (!canAddWeight(dst, to, itemId, entry.qty)) return { ok: false, reason: 'full' }
        const nextSrc = src.filter((e) => e.id !== itemId)
        const nextDst = dst.filter((e) => e.id !== itemId)
        const clamped = toIndex === undefined ? nextDst.length : Math.max(0, Math.min(toIndex, nextDst.length))
        // What's there of it already joins it.
        const there = dst.find((e) => e.id === itemId)?.qty ?? 0
        nextDst.splice(clamped, 0, { ...entry, qty: entry.qty + there })
        const nextBackpack = from === 'backpack' ? nextSrc : nextDst
        const nextCabin = from === 'cabin' ? nextSrc : nextDst
        set({
          backpack: nextBackpack,
          cabin: nextCabin,
          quickSlots: sanitizeQuickSlots(state.quickSlots, nextBackpack),
          equippedId:
            state.equippedId !== null && nextBackpack.some((e) => e.id === state.equippedId) ? state.equippedId : null,
        })
        return { ok: true }
      },

      assignQuickSlot: (slotIndex, itemId) => {
        const state = get()
        if (slotIndex < 0 || slotIndex >= state.quickSlots.length) return
        if (!state.backpack.some((e) => e.id === itemId)) return
        const next = state.quickSlots.map((id) => (id === itemId ? null : id))
        next[slotIndex] = itemId
        set({ quickSlots: next })
      },

      toggleQuick: (itemId) => {
        const state = get()
        if (!state.backpack.some((e) => e.id === itemId)) return
        set({ quickSlots: toggleQuickSlot(state.quickSlots, itemId) })
      },
    }),
    {
      name: 'maxdev.backpack',
      version: 2,
      storage: createJSONStorage(() => localStorage),
      migrate: (persistedState: unknown, version: number) => {
        // v1 had test items (flashlight, coffee, etc.) — drop all legacy test items on upgrade to v2.
        if (version < 2) {
          return {
            backpack: [],
            cabin: [],
            quickSlots: [null, null, null, null],
            equippedId: null,
            activeInvoice: null,
          }
        }
        return persistedState as BackpackStore
      },
      partialize: (s) => ({
        backpack: s.backpack,
        cabin: s.cabin,
        quickSlots: s.quickSlots,
        equippedId: s.equippedId,
        activeInvoice: s.activeInvoice,
      }),
      merge: (stored, current) => {
        const s = (stored ?? {}) as Partial<BackpackStore>
        const backpack = validEntries(s.backpack, current.backpack)
        const cabin = validEntries(s.cabin, current.cabin)
        const quickSlots = Array.isArray(s.quickSlots)
          ? sanitizeQuickSlots(s.quickSlots, backpack)
          : sanitizeQuickSlots(current.quickSlots, backpack)
        const equippedId =
          typeof s.equippedId === 'string' && backpack.some((e) => e.id === s.equippedId)
            ? (s.equippedId as ItemId)
            : null
        const activeInvoice = s.activeInvoice && typeof s.activeInvoice === 'object' ? s.activeInvoice : null
        return { ...current, backpack, cabin, quickSlots, equippedId, activeInvoice }
      },
    },
  ),
)
