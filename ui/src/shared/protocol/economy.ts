// MAXDEV MOBILE / GAME INTEGRATION — Wallet, Bank (Nupay), Fleet/Garage, Fuel Billing, and Job Market protocol types.

/** The currency a game counts its money in (crates/host wallet.rs): ATS's dollars, ETS2's euros. */
export type GameCurrency = 'USD' | 'EUR'

/** One sum in or out of the player's account (crates/host wallet.rs `Entry`; an expense negative): what for, about
 * what, and when (the PC's time, ms; the game's, minutes, when known). */
export interface WalletLoan {
  index?: number
  amount: number
  originalAmount: number
  paidAmount?: number
  interestRate: number
  duration: number
  durationWeeks?: number
  dailyPayment: number
  dailyPrincipal?: number
  daysTotal?: number
  daysPaid?: number
  daysRemaining?: number
  totalRepayment?: number
  canRepay?: boolean
}

export interface WalletLoanOffer {
  index: number
  amount: number
  interestRate: number
  durationWeeks: number
  durationDays: number
  dailyPayment: number
  totalRepayment: number
  canTake: boolean
}

export interface PendingLoan {
  amount: number
  days: number
  rate: number
}

export interface WalletEntry {
  at: number
  gameTime: number | null
  kind: 'delivered' | 'cancelled' | 'fined' | 'toll' | 'ferry' | 'train' | 'fuel' | 'loan' | 'loanRepay' | 'shop' | 'other'
  amount: number
  detail: string
}

export type BankAnswer =
  | 'ok'
  | 'unsupported'
  | 'multiplayer'
  | 'locked'
  | 'limitExceeded'
  | 'insufficientFunds'
  | 'invalidIndex'
  | 'notReady'
  | 'failed'
  | 'noAnswer'

export type FleetAnswer =
  | 'ok'
  | 'unsupported'
  | 'multiplayer'
  | 'onJob'
  | 'alreadyActive'
  | 'insufficientFunds'
  | 'alreadyMax'
  | 'notFound'
  | 'notReady'
  | 'failed'
  | 'noAnswer'

export interface FleetGarage {
  garagePtr: string
  cityId: string
  city: string
  tier: 'tiny' | 'small' | 'large'
  slots: number
  usedTrucks: number
  usedDrivers: number
  trailersCount: number
  productivity: number
  upgradeCost?: number
  nextSlots?: number
  canUpgrade: boolean
  /** Per-bay state: 0 = empty, 1 = AI/parked truck, 2 = player truck. */
  slotStates: number[]
}

/** A photo in the phone's Fotos: its own (`galeria/…`, its Câmera's) or the game's screenshot (`capturas/…`). */
export interface GalleryPhoto {
  id: string
  url: string
  /** When it was taken, in seconds since 1970. */
  at: number
}

export interface FleetTruck {
  truckPtr: string
  brand: string
  model: string
  engine: string
  chassis: string
  plate: string
  plateCountry: string
  garageCityId: string
  garageCity: string
  odometerKm: number
  wearPct: number
  slotIndex: number
  isPlayer: boolean
  hasAiDriver: boolean
  /** The plugin's own photo of it (fleet_photo.rs), once it has been seen from outside in the game. */
  photo?: string
}

export interface FleetTrailer {
  trailerPtr: string
  brand: string
  model: string
  body: string
  bodyType: string
  chainType: string
  plate: string
  plateCountry: string
  garageCityId: string
  garageCity: string
  volume: number
  grossWeight: number
  axles: number
  wearPct: number
  isAttached: boolean
  /** The plugin's own photo of it (fleet_photo.rs), once it has been seen from outside in the game. */
  photo?: string
}

export interface FleetSnapshot {
  gameTime: number
  balance: number
  onJob: boolean
  hasTruck: boolean
  hasAttachedTrailer: boolean
  garages: FleetGarage[]
  trucks: FleetTruck[]
  trailers: FleetTrailer[]
}

/** The fuel filled by hand at a pump (`westplay_shared::FuelBill`): how much (litres, or gallons), its price and
 * total in the money the pump showed (`sign`). */
export interface FuelBill {
  id: number
  gallons: boolean
  amount: number
  price: number
  total: number
  sign: string
}

/** The player's job (`westplay_shared::JobInfo`): names localized by the game. */
export interface JobInfo {
  /** There is a job. */
  active: boolean
  /** The cargo is on: delivering it (otherwise on the way to pick it up). */
  cargoLoaded: boolean
  /** A special transport (no companies). */
  special: boolean
  cargo: string
  /** kg. */
  cargoMass: number
  sourceCity: string
  sourceCompany: string
  destinationCity: string
  destinationCompany: string
  /** When the delivery window ends: minutes since day 0, 00:00 (as `Telemetry.gameTime`). */
  deliveryTime: number
  plannedDistanceKm: number
  income: number
}


export type JobMarketMode = 'freight' | 'cargo' | 'quick'

export type JobMarketAnswer =
  | 'ok'
  | 'unsupported'
  | 'multiplayer'
  | 'onJob'
  | 'noTruck'
  | 'noTrailer'
  | 'offerExpired'
  | 'notReady'
  | 'failed'
  | 'noAnswer'

export interface JobMarketOffer {
  mode: JobMarketMode
  companyPtr: string
  offerPtr: string
  originCompanyId: string
  originCompany: string
  originCityId: string
  originCity: string
  destCompanyId: string
  destCompany: string
  destCityId: string
  destCity: string
  cargoId: string
  cargoName: string
  cargoIcon?: string
  distanceKm: number
  ferryTime: number
  ferryPrice: number
  urgency: number
  expiresInMin: number
  unitsCount?: number
  massKg: number
  reward: number
  fragile: boolean
  fragilityPct?: number
  valuable: boolean
  adrClass: number
  overweight: boolean
  oversize: boolean
  companyTruck?: string
  trailerDef?: string
  distFromPlayerKm?: number
}

export interface JobMarketSnapshot {
  gameTime: number
  onJob: boolean
  hasOwnTruck: boolean
  hasOwnTrailer: boolean
  trailerAttached: boolean
  quickSupported: boolean
  offers: JobMarketOffer[]
}

