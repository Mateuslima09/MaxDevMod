import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import type { MusicPlayer } from './musicWithGame'

let useCabin: typeof import('../state/store').useCabin
let useCharacterSwitches: typeof import('../state/store').useCharacterSwitches
let pauseMusicWithGame: typeof import('./musicWithGame').pauseMusicWithGame

beforeAll(async () => {
  const loc = { origin: 'http://localhost', search: '' }
  vi.stubGlobal('location', loc)
  vi.stubGlobal('window', { location: loc })
  const store = await import('../state/store')
  const mod = await import('./musicWithGame')
  useCabin = store.useCabin
  useCharacterSwitches = store.useCharacterSwitches
  pauseMusicWithGame = mod.pauseMusicWithGame
})

function fakePlayer(independent = false) {
  const listeners = new Set<(started: boolean) => void>()
  let playing = false
  let pauses = 0
  const player: MusicPlayer = {
    name: `test-${Math.random()}`,
    playingHere: () => playing,
    pauseHere: () => {
      playing = false
      pauses += 1
    },
    resumeHere: () => {
      playing = true
    },
    volume: () => 1,
    sendVolume: () => {},
    setVolume: () => {},
    subscribe: (cb) => {
      listeners.add(cb)
      return () => listeners.delete(cb)
    },
    independentOfTruckPower: () => independent,
  }
  const start = () => {
    playing = true
    for (const cb of listeners) cb(true)
  }
  return { player, start, pauses: () => pauses, playing: () => playing }
}

describe('pauseMusicWithGame', () => {
  afterEach(() => {
    useCharacterSwitches.setState({ audioOutput: 'cabin' })
    useCabin.setState((s) => ({ power: { ...s.power, observed: false, phase: 'on' } }))
  })

  it('pauses playback on the cab screen when the truck electrics are off', () => {
    useCharacterSwitches.setState({ audioOutput: 'cabin' })
    useCabin.setState((s) => ({ power: { ...s.power, observed: true, phase: 'off' } }))
    const { player, start, pauses, playing } = fakePlayer(false)
    const stop = pauseMusicWithGame(player)
    start()
    expect(pauses()).toBe(1)
    expect(playing()).toBe(false)
    stop()
  })

  it('keeps playing on the phone/iPad even when the truck electrics are off', () => {
    useCharacterSwitches.setState({ audioOutput: 'cabin' })
    useCabin.setState((s) => ({ power: { ...s.power, observed: true, phase: 'off' } }))
    const { player, start, pauses, playing } = fakePlayer(true)
    const stop = pauseMusicWithGame(player)
    start()
    expect(pauses()).toBe(0)
    expect(playing()).toBe(true)
    stop()
  })
})
