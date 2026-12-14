/**
 * MaxDevMod Backpack & Cabin Glovebox item catalog and pure inventory logic.
 * Kept pure (no React) so every rule is unit-tested in `backpack.test.ts`.
 * Currently holds only real gameplay documents: CNH Digital and Nota Fiscal (DANFE).
 */

export type ItemCategory = 'docs' | 'device'

export type ItemId = 'cnh' | 'crv' | 'notaFiscal' | 'tecladoCentral'

export interface ItemDef {
  id: ItemId
  category: ItemCategory
  weightKg: number
  /** Documents open in a dedicated full-screen viewer when "Ver" is pressed. */
  viewable: boolean
  /** Important documents like CNH & active DANFE cannot be manually discarded from the backpack. */
  undroppable?: boolean
  name: { pt: string; en: string }
  shortName: { pt: string; en: string }
  description: { pt: string; en: string }
}

export interface InventoryEntry {
  id: ItemId
  qty: number
}

export type ContainerKind = 'backpack' | 'cabin'

/** Persisted snapshot of the active Nota Fiscal (DANFE) collected from the pickup NPC. */
export interface InvoiceSnapshot {
  rawNum: string
  nfeNum: string
  accessKey: string
  issued: string
  shipperName: string
  shipperCity: string
  recipientName: string
  recipientCity: string
  cargoName: string
  weightText: string
  distText: string
  moneyText: string
  vehicleText: string
  driverSignature: string | null
  collectedAt: number
}

export const BACKPACK_MAX_KG = 20
export const CABIN_MAX_KG = 50
export const QUICK_SLOT_COUNT = 4

export const ITEM_CATALOG: Record<ItemId, ItemDef> = {
  cnh: {
    id: 'cnh',
    category: 'docs',
    weightKg: 0.1,
    viewable: true,
    undroppable: true,
    name: { pt: 'CNH — Carteira de Habilitação', en: "CNH — Driver's License" },
    shortName: { pt: 'CNH', en: 'CNH' },
    description: {
      pt: 'Carteira Nacional de Habilitação oficial emitida após aprovação na prova do app CNH Digital.',
      en: 'Official Brazilian driver license issued after passing the CNH Digital exam.',
    },
  },
  crv: {
    id: 'crv',
    category: 'docs',
    weightKg: 0.1,
    viewable: true,
    undroppable: true,
    name: { pt: 'CRV / CRLV-e do Caminhão', en: 'Truck CRV / Registration' },
    shortName: { pt: 'CRV', en: 'CRV' },
    description: {
      pt: 'Certificado de Registro e Licenciamento do caminhão gerado no app CNH Digital.',
      en: 'Official truck registration certificate issued in the CNH Digital app.',
    },
  },
  notaFiscal: {
    id: 'notaFiscal',
    category: 'docs',
    weightKg: 0.2,
    viewable: true,
    undroppable: true,
    name: { pt: 'Nota Fiscal (DANFE)', en: 'Freight Invoice (DANFE)' },
    shortName: { pt: 'Nota Fiscal', en: 'Invoice' },
    description: {
      pt: 'DANFE da carga atual entregue na coleta. Some automaticamente ao assinar e concluir a entrega.',
      en: 'Current cargo DANFE collected at pickup. Automatically removed upon delivery signature.',
    },
  },
  tecladoCentral: {
    id: 'tecladoCentral',
    category: 'device',
    weightKg: 0.4,
    viewable: true,
    undroppable: true,
    name: { pt: 'Teclado da Central', en: 'Tracker Keypad' },
    shortName: { pt: 'Teclado', en: 'Keypad' },
    description: {
      pt: 'Teclado do rastreador: macros de viagem e parada, mensagens e a senha para desbloquear o caminhão.',
      en: "The tracker's keypad: trip and stop macros, messages and the password that unblocks the truck.",
    },
  },
}

/** Backpack & Cabin start empty: CNH enters on exam approval; Nota Fiscal enters on pickup and leaves on delivery. */
export const DEFAULT_BACKPACK: InventoryEntry[] = []
export const DEFAULT_CABIN: InventoryEntry[] = []
export const DEFAULT_QUICK_SLOTS: (ItemId | null)[] = [null, null, null, null]

export function totalWeight(entries: readonly InventoryEntry[]): number {
  const sum = entries.reduce((acc, e) => acc + (ITEM_CATALOG[e.id]?.weightKg ?? 0) * e.qty, 0)
  return Math.round(sum * 10) / 10
}

export function capacityOf(container: ContainerKind): number {
  return container === 'backpack' ? BACKPACK_MAX_KG : CABIN_MAX_KG
}

export function canAddWeight(entries: readonly InventoryEntry[], container: ContainerKind, itemId: ItemId, qty = 1): boolean {
  const added = (ITEM_CATALOG[itemId]?.weightKg ?? 0) * qty
  return Math.round((totalWeight(entries) + added) * 10) / 10 <= capacityOf(container)
}

export function addEntry(entries: readonly InventoryEntry[], itemId: ItemId, qty = 1): InventoryEntry[] {
  const idx = entries.findIndex((e) => e.id === itemId)
  if (idx === -1) return [...entries, { id: itemId, qty }]
  return entries.map((e, i) => (i === idx ? { ...e, qty: e.qty + qty } : e))
}

export function removeEntry(entries: readonly InventoryEntry[], itemId: ItemId, qty = 1): InventoryEntry[] {
  const out: InventoryEntry[] = []
  for (const e of entries) {
    if (e.id !== itemId) {
      out.push(e)
    } else if (e.qty > qty) {
      out.push({ ...e, qty: e.qty - qty })
    }
  }
  return out
}

export function sanitizeQuickSlots(
  quickSlots: readonly (ItemId | null)[],
  backpack: readonly InventoryEntry[],
): (ItemId | null)[] {
  const owned = new Set(backpack.map((e) => e.id))
  const seen = new Set<ItemId>()
  const next: (ItemId | null)[] = Array.from({ length: QUICK_SLOT_COUNT }, (_, i) => {
    const id = quickSlots[i] ?? null
    if (!id || !owned.has(id) || seen.has(id)) return null
    seen.add(id)
    return id
  })
  return next
}

export function toggleQuickSlot(
  quickSlots: readonly (ItemId | null)[],
  itemId: ItemId,
): (ItemId | null)[] {
  const existing = quickSlots.indexOf(itemId)
  const copy = [...quickSlots]
  while (copy.length < QUICK_SLOT_COUNT) copy.push(null)
  if (existing !== -1) {
    copy[existing] = null
    return copy
  }
  const empty = copy.indexOf(null)
  if (empty !== -1) {
    copy[empty] = itemId
    return copy
  }
  copy[QUICK_SLOT_COUNT - 1] = itemId
  return copy
}
