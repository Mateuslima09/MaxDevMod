import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import { IS_DEMO } from '../../shared/host'

/**
 * The radar warnings' choices (Settings › Radar, owner 2026-12-02: "opção para desligar, só aviso sem fala, volume
 * do aviso"), kept on this PC. On at first, with the voice.
 */

/** How the warning comes: the voice after a chime, the chime alone, or only on the screen. */
export type RadarMode = 'voice' | 'chime' | 'screen'
export const RADAR_MODES: readonly RadarMode[] = ['voice', 'chime', 'screen']

/** How far before a radar it's warned of: by the speed (some 20 seconds ahead), or a distance (metres). */
export type RadarDistance = 'auto' | 300 | 500 | 800
export const RADAR_DISTANCES: readonly RadarDistance[] = ['auto', 300, 500, 800]

/** The warnings' volume steps (of the loudest the voice can be). */
export const RADAR_VOLUMES = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1]
export const DEFAULT_RADAR_VOLUME = RADAR_VOLUMES.indexOf(0.8)

export interface RadarSettings {
  on: boolean
  mode: RadarMode
  /** One of RADAR_VOLUMES' steps. */
  volume: number
  distance: RadarDistance
  /** Warned only while faster than the radar's limit (quiet when within it). */
  onlyOver: boolean
  /** Warned again, more urgently, nearer the radar while still over its limit. */
  urgeOver: boolean
  /** The music turned down while the voice speaks. */
  duck: boolean
  /** The radars on the map. */
  onMap: boolean
  /** The Windows voice chosen (its name), '' for the best one in the game's language. */
  voice: string
  set(choice: Partial<Omit<RadarSettings, 'set'>>): void
}

type Kept = Omit<RadarSettings, 'set'>

export const RADAR_DEFAULTS: Kept = {
  on: true,
  mode: 'voice',
  volume: DEFAULT_RADAR_VOLUME,
  distance: 'auto',
  onlyOver: false,
  urgeOver: true,
  duck: true,
  onMap: true,
  voice: '',
}

/** The choices kept on the PC, each the default where it isn't one of its kind. */
export function keptRadarSettings(stored: unknown): Kept {
  const kept = (stored ?? {}) as Partial<Record<keyof Kept, unknown>>
  const flag = (value: unknown, otherwise: boolean) => (typeof value === 'boolean' ? value : otherwise)
  return {
    on: flag(kept.on, RADAR_DEFAULTS.on),
    mode: RADAR_MODES.includes(kept.mode as RadarMode) ? (kept.mode as RadarMode) : RADAR_DEFAULTS.mode,
    volume:
      typeof kept.volume === 'number' &&
      Number.isInteger(kept.volume) &&
      kept.volume >= 0 &&
      kept.volume < RADAR_VOLUMES.length
        ? kept.volume
        : RADAR_DEFAULTS.volume,
    distance: RADAR_DISTANCES.includes(kept.distance as RadarDistance)
      ? (kept.distance as RadarDistance)
      : RADAR_DEFAULTS.distance,
    onlyOver: flag(kept.onlyOver, RADAR_DEFAULTS.onlyOver),
    urgeOver: flag(kept.urgeOver, RADAR_DEFAULTS.urgeOver),
    duck: flag(kept.duck, RADAR_DEFAULTS.duck),
    onMap: flag(kept.onMap, RADAR_DEFAULTS.onMap),
    voice: typeof kept.voice === 'string' ? kept.voice : RADAR_DEFAULTS.voice,
  }
}

const STORAGE_KEY = IS_DEMO ? 'maxdevmod.radar.demo' : 'maxdevmod.radar'

export const useRadarSettings = create<RadarSettings>()(
  persist(
    (set) => ({
      ...RADAR_DEFAULTS,
      set: (choice) => set(choice),
    }),
    {
      name: STORAGE_KEY,
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => keptRadarSettings(state),
      merge: (stored, current) => ({ ...current, ...keptRadarSettings(stored) }),
    },
  ),
)

/** How far before a radar it's warned of (metres), at `speed` (m/s): about 20 seconds ahead by the speed, never
 * nearer than 250 m nor further than 1 km. */
export function reachFor(distance: RadarDistance, speed: number): number {
  if (distance !== 'auto') return distance
  return Math.max(250, Math.min(1000, Math.abs(speed) * 20))
}
