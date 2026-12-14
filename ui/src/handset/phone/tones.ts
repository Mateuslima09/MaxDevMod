/**
 * The phone's sounds, made with Web Audio (nothing recorded): the keys' DTMF tones, the Brazilian ringback (425 Hz,
 * 1 s on, 4 s off), the busy tone, the hang-up click. And the line's recorded voice, one clip after another.
 */

let audio: AudioContext | null = null

function context(): AudioContext | null {
  try {
    audio ??= new AudioContext()
    if (audio.state === 'suspended') void audio.resume()
    return audio
  } catch {
    return null
  }
}

function tones(freqs: number[], at: number, ms: number, gain: number) {
  const ctx = context()
  if (!ctx || gain <= 0) return
  const t = ctx.currentTime + at
  const g = ctx.createGain()
  g.gain.setValueAtTime(0, t)
  g.gain.linearRampToValueAtTime(gain, t + 0.01)
  g.gain.setValueAtTime(gain, t + ms / 1000 - 0.015)
  g.gain.linearRampToValueAtTime(0, t + ms / 1000)
  g.connect(ctx.destination)
  for (const f of freqs) {
    const o = ctx.createOscillator()
    o.type = 'sine'
    o.frequency.value = f
    o.connect(g)
    o.start(t)
    o.stop(t + ms / 1000 + 0.02)
  }
}

const DTMF: Record<string, [number, number]> = {
  '1': [697, 1209],
  '2': [697, 1336],
  '3': [697, 1477],
  '4': [770, 1209],
  '5': [770, 1336],
  '6': [770, 1477],
  '7': [852, 1209],
  '8': [852, 1336],
  '9': [852, 1477],
  '*': [941, 1209],
  '0': [941, 1336],
  '#': [941, 1477],
}

/** A key's tone, as a real phone's. */
export function dtmf(key: string, volume: number) {
  const pair = DTMF[key]
  if (pair) tones(pair, 0, 140, 0.08 * volume)
}

/** One ring of the ringback (1 s of 425 Hz). */
export function ringOnce(volume: number) {
  tones([425], 0, 1000, 0.07 * volume)
}

/** The busy tone: three short beeps. */
export function busy(volume: number) {
  for (let i = 0; i < 3; i++) tones([425], i * 0.5, 250, 0.07 * volume)
}

/** The call answered or ended: a short click. */
export function lineClick(volume: number) {
  tones([1400], 0, 30, 0.04 * volume)
}

let playing: HTMLAudioElement | null = null
let token = 0

/** Stops what the line is saying. */
export function hush() {
  token++
  playing?.pause()
  playing = null
}

/** Says the line's clips (public/central/voz/<clip>.ogg) one after another, then calls `done` (not when hushed). */
export function speak(clips: readonly string[], volume: number, done: () => void) {
  hush()
  const mine = token
  const next = (i: number) => {
    if (mine !== token) return
    if (i >= clips.length) return done()
    try {
      const a = new Audio(`./central/voz/${clips[i]}.ogg`)
      playing = a
      a.volume = Math.max(0, Math.min(1, volume))
      a.onended = () => next(i + 1)
      a.onerror = () => next(i + 1)
      a.play().catch(() => next(i + 1))
    } catch {
      done()
    }
  }
  next(0)
}
