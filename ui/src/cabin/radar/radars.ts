import { loadMapData, onMapChange } from '../maps/mapData'

/**
 * The map's speed cameras (crates/mapdata radars.rs: `radars.json` beside the tiles, each `[x, z, facing, limit]`):
 * the game's x and z (metres), the way its sign faces (degrees) and the limit its name gives (km/h, 0 none).
 *
 * The game often puts a camera on each side of a road, one for each way (or each carriageway of a motorway): its
 * sign faces the way of the traffic it measures, on that traffic's right (owner 2026-12-02: "pega o radar do lado
 * que realmente faz sentido, não pegar dos dois lados"). So cameras close together are one only when they face the
 * same way; the truck is warned of the one facing its way (ahead.ts).
 *
 * And the radars the map doesn't show (a map mod's camera that isn't one of the game's camera models): where the
 * game fined the player for speeding at a camera, the cab keeps the place (`learnRadarHere`), warned of from then.
 */
export interface Radar {
  /** Its own name, the same each time the map loads (for a radar warned of not to be warned of again). */
  id: string
  x: number
  z: number
  /** km/h, 0 when the map doesn't say (the road's limit is taken then). */
  limit: number
  /** The way of the traffic it measures (turns, 0..1, 0 north, as the truck's heading); none: either way. */
  facing?: number
}

/** How far apart two ways may be and be the same way (turns: 45°). */
const SAME_WAY = 0.125

/** How far apart two ways are (turns, 0..0.5). */
export function wayApart(a: number, b: number): number {
  const d = (((a - b) % 1) + 1) % 1
  return Math.min(d, 1 - d)
}

function sameWay(a: number | undefined, b: number | undefined): boolean {
  return a === undefined || b === undefined || wayApart(a, b) <= SAME_WAY
}

/** Cameras facing the same way nearer than this are one (metres): a gantry's, a pair on one carriageway. */
export const SAME_RADAR = 60

/** The radars of a `radars.json`, the cameras close together facing the same way made one (the first's place,
 * the highest limit). */
export function radarsOf(rows: unknown): Radar[] {
  if (!Array.isArray(rows)) return []
  const radars: Radar[] = []
  for (const row of rows) {
    if (!Array.isArray(row)) continue
    const [x, z, degrees, limit] = row as unknown[]
    if (typeof x !== 'number' || typeof z !== 'number' || !Number.isFinite(x) || !Number.isFinite(z)) continue
    const kmh = typeof limit === 'number' && limit > 0 ? limit : 0
    const facing = typeof degrees === 'number' && Number.isFinite(degrees) ? (((degrees / 360) % 1) + 1) % 1 : undefined
    const same = radars.find(
      (radar) => Math.hypot(radar.x - x, radar.z - z) < SAME_RADAR && sameWay(radar.facing, facing),
    )
    if (same) {
      same.limit = Math.max(same.limit, kmh)
      continue
    }
    radars.push({ id: `${Math.round(x)},${Math.round(z)}`, x, z, limit: kmh, facing })
  }
  return radars
}

let current: Radar[] = []
let fromMap: Radar[] = []
let loadedFrom: string | null = null
const listeners = new Set<(radars: readonly Radar[]) => void>()

/** The radars of the map shown now (none until it has loaded, or for a map built before they were read). */
export function currentRadars(): readonly Radar[] {
  return current
}

/** Calls `listener` with the radars whenever another map's come. Returns the function that stops it. */
export function onRadars(listener: (radars: readonly Radar[]) => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** Shows `radars` as the map's (a preview's own, or a test's). */
export function setRadars(radars: Radar[]): void {
  current = radars
  listeners.forEach((listener) => listener(current))
}

/** Where the radars learned from the game's fines are kept, by map (its folder's name). */
const LEARNED_KEY = 'maxdevmod.radar.learned'
/** At most this many a map (the oldest go). */
const MOST_LEARNED = 500

type Learned = Record<string, number[][]>

function readLearned(): Learned {
  try {
    const kept = JSON.parse(localStorage.getItem(LEARNED_KEY) ?? '{}') as unknown
    return kept && typeof kept === 'object' && !Array.isArray(kept) ? (kept as Learned) : {}
  } catch {
    return {}
  }
}

/** The map's folder in a radars.json's address (`…/<folder>/tiles-…/radars.json`). */
function mapOf(url: string | null): string | null {
  const parts = url?.split('/') ?? []
  return parts.length >= 3 ? decodeURIComponent(parts[parts.length - 3]) : null
}

/** A map's learned radars (`[x, z, facing turns, limit km/h]` each; the limit 0 or missing: not known). */
export function learnedRadars(rows: readonly (readonly number[])[]): Radar[] {
  return rows
    .filter((row) => row.length >= 3 && row.every(Number.isFinite))
    .map(([x, z, facing, limit]) => ({
      id: `fine ${Math.round(x)},${Math.round(z)}`,
      x,
      z,
      limit: limit > 0 ? limit : 0,
      facing,
    }))
}

/** The limits seen at radars whose own the map doesn't give (owner 2026-12-02: a 60 camera warned of as 80, the
 * road's limit where the truck was then): the game's limit as the truck passed it, by map and radar. */
const LIMITS_KEY = 'maxdevmod.radar.limits'

function readLimits(): Record<string, Record<string, number>> {
  try {
    const kept = JSON.parse(localStorage.getItem(LIMITS_KEY) ?? '{}') as unknown
    return kept && typeof kept === 'object' && !Array.isArray(kept)
      ? (kept as Record<string, Record<string, number>>)
      : {}
  } catch {
    return {}
  }
}

/** `radars` with the limits seen at them where they have none of their own. */
export function withLimits(radars: readonly Radar[], seen: Record<string, number>): Radar[] {
  return radars.map((radar) => (radar.limit > 0 || !(seen[radar.id] > 0) ? radar : { ...radar, limit: seen[radar.id] }))
}

function show(map: string | null): void {
  const learned = map ? learnedRadars(readLearned()[map] ?? []) : []
  setRadars(withLimits([...fromMap, ...learned], map ? (readLimits()[map] ?? {}) : {}))
}

/** The game's limit (km/h) as the truck passed radar `id`: its limit from now, if it has none of its own. */
export function rememberRadarLimit(id: string, limit: number): void {
  const map = mapOf(loadedFrom)
  const radar = current.find((r) => r.id === id)
  if (!map || !radar || !(limit > 0) || radar.limit === limit) return
  if (fromMap.some((r) => r.id === id && r.limit > 0)) return
  const limits = readLimits()
  limits[map] = { ...(limits[map] ?? {}), [id]: limit }
  try {
    localStorage.setItem(LIMITS_KEY, JSON.stringify(limits))
  } catch {
    // Full or off: kept this drive only.
  }
  show(map)
}

/** Whether `radars` has one at (x, z) facing `facing` already (a fine there isn't a radar the map lacks). */
export function knownRadar(radars: readonly Radar[], x: number, z: number, facing: number): boolean {
  return radars.some((radar) => Math.hypot(radar.x - x, radar.z - z) < SAME_RADAR && sameWay(radar.facing, facing))
}

/** The game fined the player for speeding at a camera, the truck at (x, z) heading `heading` (turns), the
 * game's limit there `limit` (km/h, 0 not known): a radar there from now, if the map doesn't have it (if it does,
 * its limit is that). The truck is just past the camera by then. Whether it's a new one (the cab says so). */
export function learnRadarHere(x: number, z: number, heading: number, limit: number): boolean {
  const map = mapOf(loadedFrom)
  if (!map) return false
  const known = current.find(
    (radar) => Math.hypot(radar.x - x, radar.z - z) < SAME_RADAR && sameWay(radar.facing, heading),
  )
  if (known) {
    rememberRadarLimit(known.id, limit)
    return false
  }
  const learned = readLearned()
  const rows = [
    ...(learned[map] ?? []),
    [Math.round(x * 10) / 10, Math.round(z * 10) / 10, heading, limit > 0 ? limit : 0],
  ]
  learned[map] = rows.slice(-MOST_LEARNED)
  try {
    localStorage.setItem(LEARNED_KEY, JSON.stringify(learned))
  } catch {
    // Full or off: it's warned of this drive only.
  }
  show(map)
  return true
}

async function reload(): Promise<void> {
  const map = await loadMapData()
  const url = map?.radars ?? null
  if (url === loadedFrom) return
  loadedFrom = url
  if (!url) {
    fromMap = []
    setRadars([])
    return
  }
  try {
    const response = await fetch(url)
    if (loadedFrom !== url) return
    fromMap = response.ok ? radarsOf(await response.json()) : []
  } catch {
    if (loadedFrom !== url) return
    fromMap = []
  }
  show(mapOf(url))
}

/** Keeps the radars of the map shown, from now. Returns the function that stops it. */
export function followMapRadars(): () => void {
  void reload()
  return onMapChange(() => void reload())
}
