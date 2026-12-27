import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chosenVolume } from '../apps/fade'
import type { MusicPlayer } from '../apps/musicWithGame'
import { DUCKED, duckMusic } from './duck'

/** A player whose page says the volume it's at, a moment after each change (YouTube Music, Apple Music). */
function player(name: string, chosen: number, late = 300) {
  const state = { heard: chosen, known: chosen as number | null }
  const said = () => {
    const at = state.heard
    setTimeout(() => {
      state.known = chosenVolume(name, at, state.known)
    }, late)
  }
  const it: MusicPlayer = {
    name,
    playingHere: () => true,
    pauseHere: () => {},
    resumeHere: () => {},
    volume: () => state.known,
    sendVolume: (share) => {
      state.heard = share
      said()
    },
    setVolume: () => {},
    subscribe: () => () => {},
  }
  return { it, state, said }
}

describe('the music under a warning', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('comes back to where it was, however many warnings there are', () => {
    const { it: music, state, said } = player('many', 0.8)
    for (let i = 0; i < 12; i++) {
      const back = duckMusic([music])
      vi.advanceTimersByTime(1500)
      said()
      vi.advanceTimersByTime(1500)
      expect(state.heard).toBeCloseTo(0.8 * DUCKED)
      back()
      // The next one right after, or a while later.
      vi.advanceTimersByTime(i % 2 ? 800 : 10_000)
      expect(state.heard).toBeCloseTo(0.8)
      expect(state.known).toBeCloseTo(0.8)
    }
  })

  it('stays down while a warning cuts another short, then comes back', () => {
    const { it: music, state } = player('two', 0.6)
    const first = duckMusic([music])
    vi.advanceTimersByTime(1000)
    const second = duckMusic([music])
    first()
    vi.advanceTimersByTime(1000)
    expect(state.heard).toBeCloseTo(0.6 * DUCKED)
    second()
    vi.advanceTimersByTime(1000)
    expect(state.heard).toBeCloseTo(0.6)
  })

  it('a volume chosen in the page itself is taken, no warning being said', () => {
    const { it: music, state, said } = player('own', 0.6)
    duckMusic([music])()
    vi.advanceTimersByTime(5000)
    state.heard = 0.3
    said()
    vi.advanceTimersByTime(500)
    expect(state.known).toBeCloseTo(0.3)
  })
})
