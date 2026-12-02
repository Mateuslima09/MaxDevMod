import type { Point } from '../maps/route'
import { type Radar, wayApart } from './radars'

/**
 * The radar ahead of the truck, and how far (metres along the way it'll drive): on the game's GPS route when
 * there is one (a radar beside the route still to drive, by how far along it), otherwise straight ahead (a radar
 * in a narrow wedge before the truck, by how far in a straight line: a road ahead bends little over a few hundred
 * metres). Radars behind, or off to one side (another road), aren't; nor one that measures the other way (the
 * camera on the far side of the road, facing the oncoming traffic: radars.ts).
 */

export interface Truck {
  x: number
  z: number
  /** Turns (0..1), 0 north, as the game says it. */
  heading: number
}

export interface Ahead {
  radar: Radar
  /** Metres. */
  distance: number
}

/** How far off the route a radar beside it may be (metres): a camera on a gantry or past the hard shoulder,
 * on the far carriageway of a motorway. */
export const OFF_ROUTE = 40
/** Off the straight way ahead (metres sideways), the least: a radar on the far side of a wide road. */
const SIDEWAYS = 30
/** And growing with the distance (the wedge's half width per metre ahead: about 12°), for a road that bends. */
const WIDENING = 0.21

/** How far from a radar's way the truck's may be and the radar measure it (turns: 70°, a road that bends). */
const MEASURED_WITHIN = 70 / 360

/** Whether a radar measures traffic going `way` (turns): one facing either way does. */
export function measures(radar: Radar, way: number): boolean {
  return radar.facing === undefined || wayApart(radar.facing, way) <= MEASURED_WITHIN
}

/** The heading (turns) of going from (ax, az) to (bx, bz): `facing`'s inverse. */
export function headingOf(ax: number, az: number, bx: number, bz: number): number {
  const turn = Math.atan2(-(bx - ax), -(bz - az)) / (2 * Math.PI)
  return ((turn % 1) + 1) % 1
}

/** The way the truck faces on the ground (x east, z south). */
export function facing(heading: number): Point {
  const turn = heading * 2 * Math.PI
  return [-Math.sin(turn), -Math.cos(turn)]
}

/** The nearest radar straight ahead, within `reach` metres. */
export function radarStraightAhead(radars: readonly Radar[], truck: Truck, reach: number): Ahead | null {
  const [fx, fz] = facing(truck.heading)
  let best: Ahead | null = null
  for (const radar of radars) {
    if (!measures(radar, truck.heading)) continue
    const dx = radar.x - truck.x
    const dz = radar.z - truck.z
    const forward = dx * fx + dz * fz
    if (forward <= 0 || forward > reach) continue
    const side = Math.abs(dx * fz - dz * fx)
    if (side > Math.max(SIDEWAYS, forward * WIDENING)) continue
    const distance = Math.hypot(dx, dz)
    if (!best || distance < best.distance) best = { radar, distance }
  }
  return best
}

/** The nearest radar beside `route` (the way still to drive, from the truck: its points in order), within
 * `reach` metres along it. */
export function radarOnRoute(radars: readonly Radar[], route: readonly Point[], reach: number): Ahead | null {
  if (route.length < 2) return null
  const [sx, sz] = route[0]
  let best: Ahead | null = null
  for (const radar of radars) {
    // Far off in a straight line is far along the route too.
    if (Math.hypot(radar.x - sx, radar.z - sz) > reach + OFF_ROUTE) continue
    let along = 0
    for (let i = 1; i < route.length && along <= reach; i++) {
      const [ax, az] = route[i - 1]
      const [bx, bz] = route[i]
      const length = Math.hypot(bx - ax, bz - az)
      if (length > 0) {
        const t = Math.max(
          0,
          Math.min(1, ((radar.x - ax) * (bx - ax) + (radar.z - az) * (bz - az)) / (length * length)),
        )
        const off = Math.hypot(ax + (bx - ax) * t - radar.x, az + (bz - az) * t - radar.z)
        // Its first pass along the route (a route coming back along the same road passes it twice).
        if (off <= OFF_ROUTE && (t < 1 || i === route.length - 1)) {
          // The route passes it the other way here: the camera across the road (a later pass may be this way).
          if (!measures(radar, headingOf(ax, az, bx, bz))) {
            along += length
            continue
          }
          const distance = along + length * t
          // Right where the truck is (t 0 on the first piece): under it, or just behind; not ahead.
          if (distance > 1 && distance <= reach && (!best || distance < best.distance)) best = { radar, distance }
          break
        }
      }
      along += length
    }
  }
  return best
}

/** The route's points still to drive, from the truck, as far as `reach` metres along it (and a piece more). */
export function routeAheadOf(
  spans: readonly (readonly Point[])[],
  span: number,
  index: number,
  at: Point,
  reach: number,
): Point[] {
  const points: Point[] = [at]
  let along = 0
  let [px, pz] = at
  const first = spans[span] ?? []
  const rest = [first.slice(index + 1), ...spans.slice(span + 1).map((s) => s.slice(1))]
  for (const part of rest) {
    for (const point of part) {
      along += Math.hypot(point[0] - px, point[1] - pz)
      points.push(point)
      ;[px, pz] = point
      if (along > reach + OFF_ROUTE) return points
    }
  }
  return points
}
