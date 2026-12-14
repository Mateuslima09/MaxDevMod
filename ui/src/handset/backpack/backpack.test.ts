import { describe, expect, it } from 'vitest'
import {
  BACKPACK_MAX_KG,
  DEFAULT_BACKPACK,
  DEFAULT_CABIN,
  DEFAULT_QUICK_SLOTS,
  ITEM_CATALOG,
  addEntry,
  canAddWeight,
  removeEntry,
  sanitizeQuickSlots,
  toggleQuickSlot,
  totalWeight,
} from './items'

describe('Backpack & Cabin Glovebox logic', () => {
  it('contains the documents and the Central keypad, and starts empty', () => {
    expect(Object.keys(ITEM_CATALOG).sort()).toEqual(['cnh', 'crv', 'notaFiscal', 'tecladoCentral'])
    expect(DEFAULT_BACKPACK).toHaveLength(0)
    expect(DEFAULT_CABIN).toHaveLength(0)
    expect(DEFAULT_QUICK_SLOTS).toEqual([null, null, null, null])
  })

  it('computes total weight accurately and enforces backpack capacity', () => {
    const docs = [
      { id: 'cnh' as const, qty: 1 },
      { id: 'notaFiscal' as const, qty: 1 },
    ]
    expect(totalWeight(docs)).toBe(0.3)
    expect(totalWeight(docs)).toBeLessThan(BACKPACK_MAX_KG)
    expect(canAddWeight(docs, 'backpack', 'cnh', 1)).toBe(true)
  })

  it('adds and removes CNH and Nota Fiscal entries cleanly', () => {
    const withCnh = addEntry(DEFAULT_BACKPACK, 'cnh', 1)
    expect(withCnh.find((e) => e.id === 'cnh')?.qty).toBe(1)

    const withInvoice = addEntry(withCnh, 'notaFiscal', 1)
    expect(withInvoice).toHaveLength(2)

    const afterDelivery = removeEntry(withInvoice, 'notaFiscal', 1)
    expect(afterDelivery.map((e) => e.id)).toEqual(['cnh'])
  })

  it('sanitizes and toggles quick slots 1-4 cleanly', () => {
    const owned = [
      { id: 'cnh' as const, qty: 1 },
      { id: 'notaFiscal' as const, qty: 1 },
    ]
    const pinnedCnh = toggleQuickSlot(DEFAULT_QUICK_SLOTS, 'cnh')
    expect(pinnedCnh[0]).toBe('cnh')
    const pinnedBoth = toggleQuickSlot(pinnedCnh, 'notaFiscal')
    expect(pinnedBoth).toContain('notaFiscal')

    // Removing notaFiscal drops it from quick slots.
    const sanitized = sanitizeQuickSlots(pinnedBoth, [{ id: 'cnh', qty: 1 }])
    expect(sanitized).toContain('cnh')
    expect(sanitized).not.toContain('notaFiscal')
    expect(sanitized).toHaveLength(4)

    const unpinned = toggleQuickSlot(sanitized, 'cnh')
    expect(unpinned).not.toContain('cnh')
    expect(owned).toHaveLength(2)
  })
})
