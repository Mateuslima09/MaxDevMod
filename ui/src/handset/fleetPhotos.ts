import type { FleetGarage, FleetTrailer, FleetTruck } from '../shared/host'

function normalize(input: string): string {
  return input
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
}

function hasAny(text: string, words: readonly string[]): boolean {
  return words.some((w) => text.includes(w))
}

export interface FleetVisual {
  photo: string
  badge: string
  accent: string
  /** The picture to show should `photo` not load (the plugin's photo, out of reach of a phone on the network). */
  fallback?: string
  /** Whether `photo` is the player's own vehicle (given in the phone's Fotos or the garage's "Trocar foto"). */
  own?: boolean
  /** The brand as the game names it, drawn large over the stock picture (owner 2026-12-06: "default images of
   * several brands, so it's never a black screen"). */
  brand?: string
  /** The player's own picture for the brand, tried before the stock one: `Documentos\MaxDevModotos\marcas   * <brand>.jpg` ([`brandSlug`]), served by the app; on a phone on the network it isn't there, and the stock shows. */
  brandImage?: string
  /** A truck without a photo: drawn in its brand's colour (`BrandTruckArt`), a cab-over or a long nose. */
  art?: 'cabover' | 'bonnet'
  /** The brand's logo (`/fleet/logos/<logo>-light.png` and `-dark.png`, by the phone's look), shown before the
   * drawn truck (owner 2026-12-06: "instead of a truck, put the logo"). */
  logo?: string
}

/** The drawn truck in [`photoCandidates`]: no file, the page draws it. */
export const DRAWN_TRUCK = 'drawn:truck'
/** The brand's logo in [`photoCandidates`]: the page shows it as the phone's look is ([`logoImage`]). */
export const BRAND_LOGO = 'drawn:logo'

/** The logos there are (`ui/public/fleet/logos/`), and the words that name each in a truck's brand or model. */
const LOGOS: readonly [string, readonly string[]][] = [
  ['scania', ['scania']],
  ['volvo', ['volvo']],
  ['mercedes-benz', ['mercedes', 'actros', 'axor', 'atego']],
  ['daf', ['daf']],
  ['iveco', ['iveco']],
  ['man', ['man']],
  ['volkswagen', ['volkswagen', 'vw', 'constellation', 'meteor']],
  ['ford', ['ford', 'cargo']],
  ['freightliner', ['freightliner']],
  ['kenworth', ['kenworth']],
  ['peterbilt', ['peterbilt']],
  ['mack', ['mack']],
]

/**
 * Mod trucks with a made-up brand (owner 2026-12-06: "Pisc Fh23", "Tcd S 2016"): their brand known by the model's
 * or the engine's name, as each maker names them (FH and D13 Volvo's, DC16 and 143H Scania's, MX11 DAF's…).
 */
const BY_MODEL: readonly [string, RegExp][] = [
  ['scania', /\b(dc\s?\d{2}|1[1-4][123]\s?[hme]?\d*|r\s?\d{3}|t\s?1\d\d|streamline)\b/],
  ['volvo', /\b(f[hm]x?\s?\d{0,2}|nh\s?12|vn[lr]\s?\d*|[a-z]*d1[1-7][a-z]?|globetrotter)\b/],
  ['daf', /\b(x[fg]\s?\d*|cf\s?\d*|mx-?\s?1[13]|paccar)\b/],
  ['mercedes-benz', /\b(actros|axor|atego|arocs|om\s?\d{3}[a-z]*|ls\s?1\d{3}|lp\s?\d{3,4})\b/],
  ['man', /\b(tg[xsa]|d\s?2[06]\d*|d\s?38\d*)\b/],
  ['iveco', /\b(stralis|s-?way|hi-?way|cursor\s?\d*|eurocargo|tector)\b/],
  ['volkswagen', /\b(constellation|meteor|delivery|titan)\b/],
  ['ford', /\b(ecotorq|cargo\s?\d*|f-?max)\b/],
  ['freightliner', /\b(cascadia|columbia|coronado|argosy)\b/],
  ['kenworth', /\b(w9\d\d[a-z]*|t[268]\d0[a-z]*)\b/],
  ['peterbilt', /\b(3[5-8]9|5[67]9)\b/],
  ['mack', /\b(anthem|pinnacle|granite|superliner)\b/],
]

/** The logo of a truck's brand (its file's name), if there is one: by the brand's name (whole words, so "MAN"
 * isn't found in "Romano"), else by its model's or its engine's ([`BY_MODEL`]). */
export function brandLogo(brand: string, model = '', engine = ''): string | undefined {
  const words = (text: string) => normalize(text).split(/[^a-z0-9]+/)
  const named = (text: string) => LOGOS.find(([, names]) => names.some((n) => words(text).includes(n)))?.[0]
  const text = normalize(`${model} ${engine}`)
  return named(brand) ?? named(model) ?? BY_MODEL.find(([, pattern]) => pattern.test(text))?.[0]
}

export function logoImage(logo: string, look: 'light' | 'dark'): string {
  return `/fleet/logos/${logo}-${look}.png`
}

/** A brand's file name in `fotos\marcas\` (without `.jpg`): `Mercedes-Benz` → `mercedes-benz`, `Kögel` → `kogel`. */
export function brandSlug(brand: string): string {
  return normalize(brand)
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
}

/** The brand's art over the stock picture: its name, and the player's own picture for it if they put one. */
function withBrand(visual: FleetVisual, brand: string | undefined): FleetVisual {
  const name = (brand ?? '').trim()
  const slug = brandSlug(name)
  return slug ? { ...visual, brand: name, brandImage: `https://westplay.fotos/marcas/${slug}.jpg` } : visual
}

/** The player's photo of the vehicle in place of the stock picture, when it has one. */
function withOwnPhoto(visual: FleetVisual, photo: string | undefined): FleetVisual {
  return photo ? { ...visual, photo, fallback: visual.photo, own: true } : { ...visual, own: false }
}

/** The pictures to try for a vehicle, in order: its own photo, the player's picture of its brand, the stock one. */
export function photoCandidates(visual: FleetVisual): string[] {
  const stock = visual.logo ? BRAND_LOGO : visual.art ? DRAWN_TRUCK : visual.own ? visual.fallback : visual.photo
  return [visual.own ? visual.photo : undefined, visual.brandImage, stock].filter(
    (src, i, all): src is string => Boolean(src) && all.indexOf(src) === i,
  )
}

const AMERICAN_BRANDS = [
  'kenworth',
  'peterbilt',
  'freightliner',
  'western star',
  'westernstar',
  'international',
  'mack',
  'volvo vnl',
  'volvo vnr',
]

/** Brand accent color for trucks so every card & details hero has a distinct manufacturer identity. */
function brandAccent(brand: string): string {
  const b = normalize(brand)
  if (b.includes('scania')) return '#0a84ff'
  if (b.includes('volvo')) return '#2563eb'
  if (b.includes('daf')) return '#e53935'
  if (b.includes('mercedes') || b.includes('actros')) return '#94a3b8'
  if (b.includes('man')) return '#d97706'
  if (b.includes('iveco')) return '#0284c7'
  if (b.includes('renault')) return '#eab308'
  if (b.includes('kenworth') || b.includes('peterbilt')) return '#dc2626'
  if (b.includes('freightliner') || b.includes('western')) return '#6366f1'
  if (b.includes('mack') || b.includes('international')) return '#f59e0b'
  if (b.includes('ford') || b.includes('vw') || b.includes('volkswagen')) return '#0ea5e9'
  return '#e53935'
}

/** Maps any owned truck (ETS2, ATS, or BR/EU mods) to a themed vehicle photo + brand accent. */
export function fleetTruckVisual(
  truck: Pick<FleetTruck, 'brand' | 'model' | 'chassis' | 'photo'> & Partial<Pick<FleetTruck, 'engine'>>,
): FleetVisual {
  return withOwnPhoto(withBrand(stockTruckVisual(truck), truck.brand), truck.photo)
}

function stockTruckVisual(
  truck: Pick<FleetTruck, 'brand' | 'model' | 'chassis'> & Partial<Pick<FleetTruck, 'engine'>>,
): FleetVisual {
  const text = normalize(`${truck.brand} ${truck.model}`)
  const isAmerican = hasAny(text, AMERICAN_BRANDS)
  const photo = isAmerican ? '/fleet/truck_american.jpg' : '/fleet/truck_euro.jpg'
  const badge = (truck.brand || 'Truck').toUpperCase()
  // A long nose: the American brands, and the Brazilian "bicudo" Scanias (112/113/142/143 H, the T series).
  const bicudo = /scania/.test(text) && /\b(t ?1\d\d|11[123]|14[123]|bicud|torpedo)/.test(text)
  return {
    photo,
    badge,
    accent: brandAccent(`${truck.brand} ${truck.model}`),
    art: isAmerican || bicudo ? 'bonnet' : 'cabover',
    logo: brandLogo(truck.brand, truck.model, truck.engine),
  }
}

/**
 * Maps any owned trailer (graneleiro, carga seca, carrega-tudo, tanque, baú frigorífico, sider, etc.)
 * to a dedicated photorealistic semi-trailer photo under `ui/public/fleet/trailer_*.jpg`.
 */
export function fleetTrailerVisual(
  trailer: Pick<FleetTrailer, 'brand' | 'model' | 'body' | 'bodyType' | 'chainType' | 'photo'>,
  language: 'en' | 'pt',
): FleetVisual {
  return withOwnPhoto(withBrand(stockTrailerVisual(trailer, language), trailer.brand), trailer.photo)
}

function stockTrailerVisual(
  trailer: Pick<FleetTrailer, 'brand' | 'model' | 'body' | 'bodyType' | 'chainType'>,
  language: 'en' | 'pt',
): FleetVisual {
  const pt = language === 'pt'
  const text = normalize(`${trailer.brand} ${trailer.model} ${trailer.body} ${trailer.bodyType} ${trailer.chainType}`)

  if (hasAny(text, ['tanque', 'tank', 'silo', 'cistern', 'fuel', 'combust', 'foodtank', 'chem'])) {
    return { photo: '/fleet/trailer_tanque.jpg', badge: pt ? 'TANQUE' : 'TANKER', accent: '#f59e0b' }
  }
  if (hasAny(text, ['granel', 'grain', 'hopper', 'bulk', 'caçamba', 'cacamba', 'dumper', 'tipper', 'bascul', 'carga seca', 'manos', 'noma'])) {
    return { photo: '/fleet/trailer_graneleiro.jpg', badge: pt ? 'GRANELEIRO' : 'BULK', accent: '#d97706' }
  }
  if (hasAny(text, ['carrega', 'prancha', 'lowbed', 'lowloader', 'lowboy', 'heavy', 'machin', 'flatbed', 'facchini', 'log', 'timber', 'steel', 'cegonha'])) {
    return { photo: '/fleet/trailer_prancha.jpg', badge: pt ? 'PRANCHA' : 'LOWBED', accent: '#eab308' }
  }
  if (hasAny(text, ['frig', 'reefer', 'refriger', 'insul', 'termic', 'baú', 'bau', 'cold', 'dry', 'sider', 'curtain', 'box', 'container', 'gooseneck'])) {
    return { photo: '/fleet/trailer_bau.jpg', badge: pt ? 'BAÚ / SIDER' : 'BOX / REEFER', accent: '#38bdf8' }
  }
  return { photo: '/fleet/trailer_graneleiro.jpg', badge: pt ? 'CARRETA' : 'TRAILER', accent: '#3b82f6' }
}

/** Maps an owned garage to the flagship garage photo and tier accent. */
export function fleetGarageVisual(garage: Pick<FleetGarage, 'tier' | 'slots'>, language: 'en' | 'pt'): FleetVisual {
  const pt = language === 'pt'
  const badge =
    garage.tier === 'large'
      ? pt
        ? 'GARAGEM GRANDE'
        : 'LARGE GARAGE'
      : garage.tier === 'small'
        ? pt
          ? 'GARAGEM MÉDIA'
          : 'SMALL GARAGE'
        : pt
          ? 'GARAGEM INICIAL'
          : 'TINY GARAGE'
  const accent = garage.tier === 'large' ? '#30d158' : garage.tier === 'small' ? '#0a84ff' : '#f59e0b'
  return {
    photo: '/fleet/garage_hq.jpg',
    badge,
    accent,
  }
}
