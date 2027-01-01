/**
 * MaxDevMod Backpack & Cabin Glovebox item catalog and pure inventory logic.
 * Kept pure (no React) so every rule is unit-tested in `backpack.test.ts`.
 * Holds the gameplay documents (CNH, CRV, Nota Fiscal), the Central's keypad, and the shop's food and drink.
 */

export type ItemCategory = 'docs' | 'device' | 'food' | 'drink' | 'smoke'

/** What the fuel station's shop sells (owner 2026-12-28): eaten or drunk from the backpack, several of each. */
export type SnackId =
  | 'cafe'
  | 'agua'
  | 'refrigerante'
  | 'suco'
  | 'energetico'
  | 'coxinha'
  | 'paoDeQueijo'
  | 'sanduiche'
  | 'batata'
  | 'chocolate'
  | 'cigarro'
  | 'cervejaLata'
  | 'cervejaGarrafa'

export type ItemId = 'cnh' | 'crv' | 'notaFiscal' | 'tecladoCentral' | SnackId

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

/** (Owner 2026-12-30: with 20 kg one bought without end; the glovebox takes the rest.) */
export const BACKPACK_MAX_KG = 6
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
  cafe: {
    id: 'cafe',
    category: 'drink',
    weightKg: 0.2,
    viewable: false,
    name: { pt: 'Café passado', en: 'Filter coffee' },
    shortName: { pt: 'Café', en: 'Coffee' },
    description: { pt: 'Copo de café quentinho, passado na hora.', en: 'A hot cup of freshly brewed coffee.' },
  },
  agua: {
    id: 'agua',
    category: 'drink',
    weightKg: 0.5,
    viewable: false,
    name: { pt: 'Água mineral 500 ml', en: 'Still water 500 ml' },
    shortName: { pt: 'Água', en: 'Water' },
    description: { pt: 'Garrafinha de água gelada.', en: 'A chilled bottle of water.' },
  },
  refrigerante: {
    id: 'refrigerante',
    category: 'drink',
    weightKg: 0.4,
    viewable: false,
    name: { pt: 'Refrigerante de guaraná', en: 'Guarana soda' },
    shortName: { pt: 'Guaraná', en: 'Soda' },
    description: { pt: 'Lata de guaraná bem gelada.', en: 'An ice-cold can of guarana soda.' },
  },
  suco: {
    id: 'suco',
    category: 'drink',
    weightKg: 0.3,
    viewable: false,
    name: { pt: 'Suco de laranja', en: 'Orange juice' },
    shortName: { pt: 'Suco', en: 'Juice' },
    description: { pt: 'Suco de laranja natural.', en: 'Fresh orange juice.' },
  },
  energetico: {
    id: 'energetico',
    category: 'drink',
    weightKg: 0.3,
    viewable: false,
    name: { pt: 'Energético', en: 'Energy drink' },
    shortName: { pt: 'Energético', en: 'Energy' },
    description: { pt: 'Para as viagens longas da madrugada.', en: 'For the long night hauls.' },
  },
  cervejaLata: {
    id: 'cervejaLata',
    category: 'drink',
    weightKg: 0.4,
    viewable: false,
    name: { pt: 'Cerveja em lata 350 ml', en: 'Canned beer 350 ml' },
    shortName: { pt: 'Cerveja lata', en: 'Beer can' },
    description: { pt: 'Lata bem gelada. Beber muito deixa bêbado.', en: 'An ice-cold can. Too many get you drunk.' },
  },
  cervejaGarrafa: {
    id: 'cervejaGarrafa',
    category: 'drink',
    weightKg: 0.6,
    viewable: false,
    name: { pt: 'Cerveja em garrafa de vidro', en: 'Bottled beer' },
    shortName: { pt: 'Cerveja garrafa', en: 'Beer bottle' },
    description: {
      pt: 'Garrafa de vidro gelada. Beber muito deixa bêbado.',
      en: 'A chilled glass bottle. Too many get you drunk.',
    },
  },
  coxinha: {
    id: 'coxinha',
    category: 'food',
    weightKg: 0.2,
    viewable: false,
    name: { pt: 'Coxinha de frango', en: 'Chicken croquette' },
    shortName: { pt: 'Coxinha', en: 'Croquette' },
    description: { pt: 'Coxinha frita na hora, crocante.', en: 'A crispy, freshly fried chicken croquette.' },
  },
  paoDeQueijo: {
    id: 'paoDeQueijo',
    category: 'food',
    weightKg: 0.1,
    viewable: false,
    name: { pt: 'Pão de queijo', en: 'Cheese bread' },
    shortName: { pt: 'Pão de queijo', en: 'Cheese bread' },
    description: { pt: 'Quentinho, saído do forno.', en: 'Warm, straight from the oven.' },
  },
  sanduiche: {
    id: 'sanduiche',
    category: 'food',
    weightKg: 0.3,
    viewable: false,
    name: { pt: 'Misto-quente', en: 'Ham and cheese toastie' },
    shortName: { pt: 'Misto', en: 'Toastie' },
    description: { pt: 'Pão na chapa com presunto e queijo.', en: 'Grilled bread with ham and cheese.' },
  },
  batata: {
    id: 'batata',
    category: 'food',
    weightKg: 0.1,
    viewable: false,
    name: { pt: 'Batata frita de pacote', en: 'Potato crisps' },
    shortName: { pt: 'Batata', en: 'Crisps' },
    description: { pt: 'Pacote de batata para beliscar na estrada.', en: 'A bag of crisps to nibble on the road.' },
  },
  chocolate: {
    id: 'chocolate',
    category: 'food',
    weightKg: 0.1,
    viewable: false,
    name: { pt: 'Barra de chocolate', en: 'Chocolate bar' },
    shortName: { pt: 'Chocolate', en: 'Chocolate' },
    description: { pt: 'Chocolate ao leite. Tira um pouco do estresse.', en: 'Milk chocolate. Takes some stress off.' },
  },
  cigarro: {
    id: 'cigarro',
    category: 'smoke',
    weightKg: 0.005,
    viewable: false,
    name: { pt: 'Cigarro', en: 'Cigarette' },
    shortName: { pt: 'Cigarro', en: 'Cigarette' },
    description: {
      pt: 'Tira bastante do estresse. O maço vem com 20.',
      en: 'Takes a lot of stress off. A pack has 20.',
    },
  },
}

/** Whether it's eaten, drunk or smoked: several of it may be carried, documents are one of each. */
export function isSnack(id: ItemId): id is SnackId {
  const category = ITEM_CATALOG[id]?.category
  return category === 'food' || category === 'drink' || category === 'smoke'
}

/** The most of one item a container holds. */
export function mostOf(id: ItemId): number {
  return ITEM_CATALOG[id]?.category === 'smoke' ? 200 : isSnack(id) ? 99 : 1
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

export function canAddWeight(
  entries: readonly InventoryEntry[],
  container: ContainerKind,
  itemId: ItemId,
  qty = 1,
): boolean {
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

export function toggleQuickSlot(quickSlots: readonly (ItemId | null)[], itemId: ItemId): (ItemId | null)[] {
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
