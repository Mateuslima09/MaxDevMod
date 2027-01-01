import { BACKPACK_MAX_KG, ITEM_CATALOG, type InventoryEntry, type SnackId, totalWeight } from '../backpack/items'

/**
 * What the shop sells and for how much, in the game's money (whole: the game's bank keeps no cents), shelf by shelf
 * and left to right as in the shelves' picture (tools/conveniencia/loja.py): `top` and `rail` say where in it, from
 * 0 to 1, a shelf's things begin and its price rail is.
 */
export const SHELVES: { top: number; rail: number; items: { id: SnackId; price: number }[] }[] = [
  {
    top: 0.03,
    rail: 0.3037,
    items: [
      { id: 'agua', price: 4 },
      { id: 'refrigerante', price: 7 },
      { id: 'suco', price: 9 },
      { id: 'energetico', price: 12 },
      { id: 'cervejaLata', price: 8 },
      { id: 'cervejaGarrafa', price: 11 },
    ],
  },
  {
    top: 0.39,
    rail: 0.6053,
    items: [
      { id: 'cafe', price: 5 },
      { id: 'coxinha', price: 8 },
      { id: 'paoDeQueijo', price: 6 },
      { id: 'sanduiche', price: 14 },
    ],
  },
  {
    top: 0.68,
    rail: 0.9511,
    items: [
      { id: 'batata', price: 10 },
      { id: 'chocolate', price: 7 },
      { id: 'cigarro', price: 12 },
    ],
  },
]

export type Basket = Partial<Record<SnackId, number>>

const PRICES = new Map(SHELVES.flatMap((shelf) => shelf.items.map((item) => [item.id, item.price] as const)))

/** How many come in what's sold, if not one: a pack's cigarettes. */
const COMES_IN: Basket = { cigarro: 20 }

/** The most of one thing in the basket. */
export const MOST_OF_ONE = 10

export function basketEntries(basket: Basket): InventoryEntry[] {
  return [...PRICES.keys()].flatMap((id) => (basket[id] ? [{ id, qty: basket[id] * (COMES_IN[id] ?? 1) }] : []))
}

export function basketTotal(basket: Basket): number {
  return [...PRICES].reduce((sum, [id, price]) => sum + price * (basket[id] ?? 0), 0)
}

/** What the plugin says was taken off the shelves, as a basket: only what's sold here. */
export function takenBasket(taken: Record<string, number> | null): Basket {
  const basket: Basket = {}
  for (const id of PRICES.keys()) {
    const count = Math.trunc(Number(taken?.[id] ?? 0))
    if (count > 0) basket[id] = Math.min(MOST_OF_ONE, count)
  }
  return basket
}

/** How many of a thing can be taken: what the store still has, no more than [`MOST_OF_ONE`]. */
export function mostOf(stock: Record<string, number> | null, id: SnackId): number {
  return Math.min(MOST_OF_ONE, stock?.[id] ?? MOST_OF_ONE)
}

export function changeBasket(basket: Basket, id: SnackId, by: 1 | -1): Basket {
  return { ...basket, [id]: Math.min(MOST_OF_ONE, Math.max(0, (basket[id] ?? 0) + by)) }
}

/** Whether the basket fits in the backpack with what's in it. */
export function fitsBackpack(backpack: readonly InventoryEntry[], basket: Basket): boolean {
  return Math.round((totalWeight(backpack) + totalWeight(basketEntries(basket))) * 10) / 10 <= BACKPACK_MAX_KG
}

/** The basket in words, for Nupay's history: "2x Café, 1x Coxinha". */
export function basketWords(basket: Basket, language: 'pt' | 'en'): string {
  return [...PRICES.keys()]
    .filter((id) => basket[id])
    .map((id) => `${basket[id]}x ${ITEM_CATALOG[id].shortName[language]}`)
    .join(', ')
}
