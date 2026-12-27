import { fade, holdDown, levelOf } from '../apps/fade'
import type { MusicPlayer } from '../apps/musicWithGame'

/**
 * The music turned down while a warning is said, as a car's navigation does, and back up after: each cab player
 * playing (YouTube, Spotify, Apple Music, YouTube Music) faded by its own volume, the player's chosen volume left as
 * it was (apps/fade.ts: one fade at a time for each player, a later one taking over).
 */

/** How low the music goes (of its volume), and how fast it goes down and comes back (ms). */
export const DUCKED = 0.25
const DOWN_MS = 250
const UP_MS = 700

/** How many warnings each player is turned down for now: one cutting another short keeps it down. */
const under = new Map<string, number>()

/** Turns the music playing down. Returns the function that brings it back. */
export function duckMusic(players: readonly MusicPlayer[]): () => void {
  const ducked = players.filter((player) => player.playingHere() && (player.volume() ?? 0) > 0)
  for (const player of ducked) {
    const warnings = under.get(player.name) ?? 0
    under.set(player.name, warnings + 1)
    if (warnings > 0) continue
    const volume = player.volume() ?? 0
    fade(player.name, player.sendVolume, levelOf(player.name) ?? volume, volume * DUCKED, DOWN_MS, () =>
      holdDown(player.name),
    )
  }
  let back = false
  return () => {
    if (back) return
    back = true
    for (const player of ducked) {
      const warnings = (under.get(player.name) ?? 1) - 1
      under.set(player.name, warnings)
      if (warnings > 0) continue
      // The player's own volume now (changed meanwhile by its keybind: that one).
      const volume = player.volume() ?? 0
      fade(player.name, player.sendVolume, levelOf(player.name) ?? volume * DUCKED, volume, UP_MS)
    }
  }
}
