/**
 * The driver's needs (owner 2026-12-28): the levels as crates/host/src/needs.rs has them, and how their numbers read.
 */
import type { NeedsHours, NeedsSettings } from '../../shared/host'

export const LEVEL_TEST = 4
export const LEVEL_CUSTOM = 5

const PRESETS: Record<number, NeedsHours> = {
  1: { hunger: 24, thirst: 16, sleep: 28, bathroom: 14, stress: 20 },
  2: { hunger: 12, thirst: 8, sleep: 16, bathroom: 9, stress: 10 },
  3: { hunger: 7, thirst: 5, sleep: 11, bathroom: 6, stress: 6 },
}

/** The hours of the game each lasts at the level chosen (the test level goes by minutes of the real clock: none). */
export function hoursOf(needs: Pick<NeedsSettings, 'level' | 'custom'>): NeedsHours {
  return PRESETS[needs.level] ?? needs.custom
}

/** One of the hours moved: the player's own level, the others as they were. */
export function withHours(
  needs: Pick<NeedsSettings, 'level' | 'custom'>,
  change: Partial<NeedsHours>,
): Partial<NeedsSettings> {
  return { level: LEVEL_CUSTOM, custom: { ...hoursOf(needs), ...change } }
}

export type Tone = 'ok' | 'low' | 'critical'

/** The ring's colour, as in the game (`westplay_shared::needs`). */
export function toneOf(level: number): Tone {
  return level <= 15 ? 'critical' : level <= 30 ? 'low' : 'ok'
}

const HELD: Record<number, string> = {
  0x10: 'Shift',
  0x11: 'Ctrl',
  0x12: 'Alt',
  0xa0: 'Shift',
  0xa1: 'Shift',
  0xa2: 'Ctrl',
  0xa3: 'Ctrl',
  0xa4: 'Alt',
  0xa5: 'Alt',
}

/** A key's name (with the one held for it, if any), for the ones named the same everywhere; none for the others. */
export function keyName(key: number, held: number | null, pt: boolean): string | null {
  const name =
    (key >= 0x30 && key <= 0x39) || (key >= 0x41 && key <= 0x5a)
      ? String.fromCharCode(key)
      : key >= 0x70 && key <= 0x87
        ? `F${key - 0x6f}`
        : key >= 0x60 && key <= 0x69
          ? `Num ${key - 0x60}`
          : null
  if (!name) return null
  return held === null ? name : `${HELD[held] ?? (pt ? 'Tecla da tela' : 'Screen key')} + ${name}`
}
