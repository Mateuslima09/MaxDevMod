/** The shop's and the snacks' sounds, synthesised (no files to load). */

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

function tone(ctx: AudioContext, from: number, to: number, at: number, length: number, volume: number): void {
  const osc = ctx.createOscillator()
  const gain = ctx.createGain()
  osc.type = 'sine'
  osc.frequency.setValueAtTime(from, at)
  osc.frequency.exponentialRampToValueAtTime(to, at + length)
  gain.gain.setValueAtTime(0.0001, at)
  gain.gain.linearRampToValueAtTime(volume, at + 0.008)
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length)
  osc.connect(gain).connect(ctx.destination)
  osc.start(at)
  osc.stop(at + length + 0.02)
}

function crunch(ctx: AudioContext, at: number): void {
  const length = 0.09
  const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * length), ctx.sampleRate)
  const data = buffer.getChannelData(0)
  for (let i = 0; i < data.length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / data.length) ** 2
  const source = ctx.createBufferSource()
  const filter = ctx.createBiquadFilter()
  const gain = ctx.createGain()
  source.buffer = buffer
  filter.type = 'bandpass'
  filter.frequency.value = 1700
  gain.gain.value = 0.22
  source.connect(filter).connect(gain).connect(ctx.destination)
  source.start(at)
}

/** The bell over the door, going in. */
export function playDoorBell(): void {
  const ctx = context()
  if (!ctx) return
  const t = ctx.currentTime + 0.02
  tone(ctx, 1319, 1316, t, 0.7, 0.09)
  tone(ctx, 1047, 1045, t + 0.22, 0.9, 0.09)
}

export function playSip(): void {
  const ctx = context()
  if (!ctx) return
  for (const at of [0.02, 0.24, 0.46]) tone(ctx, 210, 420, ctx.currentTime + at, 0.12, 0.12)
}

export function playBite(): void {
  const ctx = context()
  if (!ctx) return
  for (const at of [0.02, 0.26, 0.48]) crunch(ctx, ctx.currentTime + at)
}
