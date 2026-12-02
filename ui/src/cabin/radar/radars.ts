import { loadMapData, onMapChange } from '../maps/mapData'

/**
 * The map's speed cameras (crates/mapdata radars.rs: `radars.json` beside the tiles, each `[x, z, facing, limit]`):
 * the game's x and z (metres), the way its sign faces (degrees) and the limit its name gives (km/h, 0 none).
 *
 * The game often puts a camera on each side of a road (one for each way, or each carriageway of a motorway) and
 * which way each one measures can't be told from the map (its sign's model may face either way). So cameras
 * close together are one here: a radar is warned of whichever way the truck passes it.
 */
export interface Radar {
  /** Its own name, the same each time the map loads (for a radar warned of not to be warned of again). */
  id: string
  x: number
  z: number
  /** km/h, 0 when the map doesn't say (the road's limit is taken then). */
  limit: number
}

/** Cameras nearer than this are one (metres): both sides of a road, both carriageways of a motorway. */
export const SAME_RADAR = 60

/** The radars of a `radars.json`, the cameras close together made one (the first's place, the highest limit). */
export function radarsOf(rows: unknown): Radar[] {
  if (!Array.isArray(rows)) return []
  const radars: Radar[] = []
  for (const row of rows) {
    if (!Array.isArray(row)) continue
    const [x, z, , limit] = row as unknown[]
    if (typeof x !== 'number' || typeof z !== 'number' || !Number.isFinite(x) || !Number.isFinite(z)) continue
    const kmh = typeof limit === 'number' && limit > 0 ? limit : 0
    const same = radars.find((radar) => Math.hypot(radar.x - x, radar.z - z) < SAME_RADAR)
    if (same) {
      same.limit = Math.max(same.limit, kmh)
      continue
    }
    radars.push({ id: `${Math.round(x)},${Math.round(z)}`, x, z, limit: kmh })
  }
  return radars
}

let current: Radar[] = []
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

async function reload(): Promise<void> {
  const map = await loadMapData()
  const url = map?.radars ?? null
  if (url === loadedFrom) return
  loadedFrom = url
  if (!url) {
    setRadars([])
    return
  }
  try {
    const response = await fetch(url)
    if (loadedFrom !== url) return
    setRadars(response.ok ? radarsOf(await response.json()) : [])
  } catch {
    if (loadedFrom === url) setRadars([])
  }
}

/** Keeps the radars of the map shown, from now. Returns the function that stops it. */
export function followMapRadars(): () => void {
  void reload()
  return onMapChange(() => void reload())
}
