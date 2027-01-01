import { describe, expect, it, vi } from 'vitest'

vi.hoisted(() => {
  // The backpack is kept in the browser's storage, which there's none of here.
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} })
})

import {
  BACKPACK_MAX_KG,
  DEFAULT_BACKPACK,
  DEFAULT_CABIN,
  DEFAULT_QUICK_SLOTS,
  ITEM_CATALOG,
  addEntry,
  type ItemId,
  canAddWeight,
  isSnack,
  removeEntry,
  sanitizeQuickSlots,
  toggleQuickSlot,
  totalWeight,
} from './items'
import { roomLeft } from './room'
import { useBackpack } from './store'

describe('Backpack & Cabin Glovebox logic', () => {
  it('contains the documents and the Central keypad, and starts empty', () => {
    expect((Object.keys(ITEM_CATALOG) as ItemId[]).filter((id) => !isSnack(id)).sort()).toEqual([
      'cnh',
      'crv',
      'notaFiscal',
      'tecladoCentral',
    ])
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

  it('says how much more it takes, never less than nothing', () => {
    expect(roomLeft([])).toBe(BACKPACK_MAX_KG * 1000)
    expect(roomLeft([{ id: 'agua', qty: 3 }])).toBe(BACKPACK_MAX_KG * 1000 - 1500)
    expect(roomLeft([{ id: 'agua', qty: 40 }])).toBe(0)
    expect(canAddWeight([{ id: 'agua', qty: 12 }], 'backpack', 'chocolate', 1)).toBe(false)
  })

  it('adds and removes CNH and Nota Fiscal entries cleanly', () => {
    const withCnh = addEntry(DEFAULT_BACKPACK, 'cnh', 1)
    expect(withCnh.find((e) => e.id === 'cnh')?.qty).toBe(1)

    const withInvoice = addEntry(withCnh, 'notaFiscal', 1)
    expect(withInvoice).toHaveLength(2)

    const afterDelivery = removeEntry(withInvoice, 'notaFiscal', 1)
    expect(afterDelivery.map((e) => e.id)).toEqual(['cnh'])
  })

  it('throws away what is asked, never a document', () => {
    useBackpack.setState({
      backpack: [
        { id: 'agua', qty: 3 },
        { id: 'cnh', qty: 1 },
      ],
      cabin: [{ id: 'agua', qty: 2 }],
      quickSlots: ['agua', 'cnh', null, null],
    })
    const { discard } = useBackpack.getState()
    expect(discard('agua', 'backpack', 1)).toBe(true)
    expect(useBackpack.getState().backpack[0]).toEqual({ id: 'agua', qty: 2 })
    expect(discard('agua', 'backpack', 2)).toBe(true)
    expect(discard('agua', 'backpack', 1)).toBe(false)
    expect(discard('cnh', 'backpack', 1)).toBe(false)
    expect(useBackpack.getState().backpack).toEqual([{ id: 'cnh', qty: 1 }])
    expect(useBackpack.getState().quickSlots).toEqual([null, 'cnh', null, null])
    expect(discard('agua', 'cabin', 2)).toBe(true)
    expect(useBackpack.getState().cabin).toEqual([])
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
