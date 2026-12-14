/**
 * The radar's Portuguese warnings, recorded with the natural voice (owner 2026-12-12: "the radar's too"), in
 * public/radar/voz/<clip>.ogg. Every limit the game shows: each 5 km/h from 10 to 150 (ETS2) and each 5 mph turned to
 * km/h (ATS). tools/central/falas_radar.json is this list (falas.test.ts keeps it so); tools/central/gerar_falas.bat
 * records it. Other languages: Windows' voice, as before (no free recorded voice for them yet).
 */

import { clipName } from '../../shared/clip'
import { RADAR_WORDS } from './words'

const PT = RADAR_WORDS.pt

/** The limits recorded, in km/h. */
export const RECORDED_LIMITS: ReadonlySet<number> = new Set([
  ...Array.from({ length: 29 }, (_, i) => 10 + i * 5),
  ...Array.from({ length: 17 }, (_, i) => Math.round((5 + i * 5) * 1.609344)),
])

/** The limit the Portuguese voice says: one recorded, else none ("Radar à frente."). */
export function spokenLimit(limit: number): number {
  return RECORDED_LIMITS.has(limit) ? limit : 0
}

/** clip -> words, sorted by clip. */
export function radarRecordings(): Record<string, string> {
  const words = [PT.saySaved, PT.sayOver, PT.sayWarn(0), PT.sayUrge(0)]
  for (const limit of [...RECORDED_LIMITS].sort((a, b) => a - b)) words.push(PT.sayWarn(limit), PT.sayUrge(limit))
  const out: Record<string, string> = {}
  for (const w of words) out[clipName(w)] = w
  return Object.fromEntries(Object.entries(out).sort(([a], [b]) => a.localeCompare(b)))
}

let recorded: ReadonlySet<string> | null = null

/** The recorded clip for Portuguese words, or null. */
export function recordedClip(words: string): string | null {
  recorded ??= new Set(Object.keys(radarRecordings()))
  const clip = clipName(words)
  return recorded.has(clip) ? clip : null
}
