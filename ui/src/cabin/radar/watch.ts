import type { Ahead } from './ahead'

/**
 * When to warn of a radar, as a radar app on a phone does: once as it comes within reach ("Radar de 60 km/h à
 * frente"), again close to it if the truck is still over its limit (owner's choice: Settings › Radar), and a
 * quiet word as it's passed. Each radar once on a pass: one just passed isn't warned of again for a while (a
 * route that comes back the same road, a truck waiting at lights past it).
 */

export type RadarEvent =
  | { kind: 'warn'; id: string; limit: number; distance: number; over: boolean }
  | { kind: 'urge'; id: string; limit: number; distance: number }
  | { kind: 'passed'; id: string }
  /** Gone without being passed (another road taken): the screen's warning goes. */
  | { kind: 'gone'; id: string }

export interface WatchState {
  /** The radar being warned of (or waited for, within reach but the truck within its limit). */
  target: string | null
  warned: boolean
  urged: boolean
  /** How far it last was (metres). */
  last: number
  /** Radars just passed, and when (ms). */
  passed: Record<string, number>
}

export const START: WatchState = { target: null, warned: false, urged: false, last: Infinity, passed: {} }

export interface Seen {
  ahead: Ahead | null
  /** km/h. */
  speed: number
  /** The radar's limit (its own, or the road's), km/h; 0 not known. */
  limit: number
  /** Metres: how far before a radar it's warned of. */
  reach: number
  onlyOver: boolean
  urgeOver: boolean
  now: number
}

/** How near a radar the second warning comes (metres). */
export const URGE_WITHIN = 250
/** A radar that went out of sight nearer than this (metres) was passed. */
const PASSED_WITHIN = 120
/** How long a radar passed isn't warned of again (ms). */
const QUIET_AFTER_MS = 120_000
/** Over its limit: faster than it by more than this (km/h; the speedometer's rounding). */
const TOLERANCE = 1

export function isOver(speed: number, limit: number): boolean {
  return limit > 0 && speed > limit + TOLERANCE
}

/** The next state, and what to say. */
export function watch(state: WatchState, seen: Seen): { state: WatchState; events: RadarEvent[] } {
  const events: RadarEvent[] = []
  const passed = Object.fromEntries(Object.entries(state.passed).filter(([, at]) => seen.now - at < QUIET_AFTER_MS))
  const ahead = seen.ahead && !(seen.ahead.radar.id in passed) ? seen.ahead : null
  let next: WatchState = { ...state, passed }

  if (state.target && ahead?.radar.id !== state.target) {
    // The one being warned of is out of sight: passed (it was near), or another road taken.
    if (state.warned && state.last <= PASSED_WITHIN) {
      events.push({ kind: 'passed', id: state.target })
      next.passed = { ...passed, [state.target]: seen.now }
    } else if (state.warned) {
      events.push({ kind: 'gone', id: state.target })
    }
    next = { ...next, target: null, warned: false, urged: false, last: Infinity }
  }
  if (!ahead) return { state: next, events }

  const id = ahead.radar.id
  if (next.target !== id) next = { ...next, target: id, warned: false, urged: false }
  next.last = ahead.distance
  const over = isOver(seen.speed, seen.limit)
  if (!next.warned && ahead.distance <= seen.reach && (!seen.onlyOver || over)) {
    events.push({ kind: 'warn', id, limit: seen.limit, distance: ahead.distance, over })
    next.warned = true
    // Close already and over: the warning says to slow down; no second one.
    next.urged = over && ahead.distance <= URGE_WITHIN
  } else if (next.warned && !next.urged && seen.urgeOver && over && ahead.distance <= URGE_WITHIN) {
    events.push({ kind: 'urge', id, limit: seen.limit, distance: ahead.distance })
    next.urged = true
  }
  return { state: next, events }
}
