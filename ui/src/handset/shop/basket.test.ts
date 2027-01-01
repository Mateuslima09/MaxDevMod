import { describe, expect, it, vi } from 'vitest'
import { ITEM_CATALOG, addEntry, isSnack } from '../backpack/items'
import {
  MOST_OF_ONE,
  SHELVES,
  basketEntries,
  basketTotal,
  basketWords,
  changeBasket,
  fitsBackpack,
  mostOf,
  takenBasket,
} from './basket'

describe("the shop's basket", () => {
  it('sells every snack of the catalog once, at a whole price', () => {
    const sold = SHELVES.flatMap((shelf) => shelf.items)
    const snacks = Object.values(ITEM_CATALOG).filter((item) => isSnack(item.id))
    expect(sold.map((item) => item.id).sort()).toEqual(snacks.map((item) => item.id).sort())
    for (const { price } of sold) expect(Number.isInteger(price) && price > 0).toBe(true)
    for (const { top, rail } of SHELVES) expect(top).toBeLessThan(rail)
  })

  it('counts, adds up and says what it holds', () => {
    let basket = changeBasket(changeBasket(changeBasket({}, 'cafe', 1), 'cafe', 1), 'coxinha', 1)
    expect(basketTotal(basket)).toBe(18)
    expect(basketWords(basket, 'pt')).toBe('2x Café, 1x Coxinha')
    basket = changeBasket(basket, 'coxinha', -1)
    expect(basketEntries({ cigarro: 2 })).toEqual([{ id: 'cigarro', qty: 40 }])
    expect(basketWords({ cigarro: 2 }, 'pt')).toBe('2x Cigarro')
    expect(basketEntries(basket)).toEqual([{ id: 'cafe', qty: 2 }])
    expect(changeBasket(basket, 'agua', -1).agua).toBe(0)
    for (let i = 0; i < 20; i++) basket = changeBasket(basket, 'agua', 1)
    expect(basket.agua).toBe(MOST_OF_ONE)
  })

  it('only takes what fits in the backpack', () => {
    const heavy = addEntry([], 'agua', 11)
    expect(fitsBackpack(heavy, { agua: 1 })).toBe(true)
    expect(fitsBackpack(heavy, { agua: 2 })).toBe(false)
  })
})

describe("what's bought, in the backpack", () => {
  it('piles up, is had one at a time, and joins what the cabin has', async () => {
    const kept = new Map<string, string>()
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => void kept.set(key, value),
      removeItem: (key: string) => void kept.delete(key),
    })
    const { useBackpack } = await import('../backpack/store')
    useBackpack.setState({ backpack: [], cabin: [] })
    const { addBought, consume, moveItem } = useBackpack.getState()
    addBought([{ id: 'cafe', qty: 2 }])
    addBought([{ id: 'cafe', qty: 1 }])
    expect(useBackpack.getState().backpack).toEqual([{ id: 'cafe', qty: 3 }])
    // Kept as many the next time the page loads.
    await useBackpack.persist.rehydrate()
    expect(useBackpack.getState().backpack).toEqual([{ id: 'cafe', qty: 3 }])
    expect(consume('cafe', 'backpack')).toBe(true)
    useBackpack.setState({ cabin: [{ id: 'cafe', qty: 4 }] })
    expect(moveItem('cafe', 'backpack', 'cabin').ok).toBe(true)
    expect(useBackpack.getState().cabin).toEqual([{ id: 'cafe', qty: 6 }])
    expect(useBackpack.getState().backpack).toEqual([])
    expect(consume('cafe', 'backpack')).toBe(false)
    expect(consume('cnh', 'cabin')).toBe(false)
    vi.unstubAllGlobals()
  })

  it('takes what was carried from the shelves to the till, and nothing else', () => {
    expect(takenBasket(null)).toEqual({})
    expect(takenBasket({ agua: 2, coxinha: 1, cnh: 3, suco: 0, batata: 40 })).toEqual({
      agua: 2,
      coxinha: 1,
      batata: 10,
    })
  })

  it('sells no more than the store still has', () => {
    expect(mostOf(null, 'agua')).toBe(MOST_OF_ONE)
    expect(mostOf({ agua: 3, suco: 25 }, 'agua')).toBe(3)
    expect(mostOf({ agua: 3, suco: 25 }, 'suco')).toBe(MOST_OF_ONE)
    expect(mostOf({ agua: 0 }, 'agua')).toBe(0)
  })
})
