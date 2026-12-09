/**
 * Synthesised POS card machine sounds (Web Audio API, no audio files to load):
 * keypad beeps, card insertion click, PIN error buzz, approval double-beep, and thermal printer feed.
 */

let posAudio: AudioContext | null = null

function getContext(): AudioContext | null {
  try {
    posAudio ??= new AudioContext()
    if (posAudio.state === 'suspended') void posAudio.resume()
    return posAudio
  } catch {
    return null
  }
}

function beep(
  ctx: AudioContext,
  frequency: number,
  at: number,
  duration: number,
  volume: number,
  type: OscillatorType = 'square',
): void {
  const osc = ctx.createOscillator()
  const gain = ctx.createGain()
  osc.type = type
  osc.frequency.setValueAtTime(frequency, at)
  gain.gain.setValueAtTime(0.0001, at)
  gain.gain.linearRampToValueAtTime(volume, at + 0.005)
  gain.gain.exponentialRampToValueAtTime(0.0001, at + duration)
  osc.connect(gain).connect(ctx.destination)
  osc.start(at)
  osc.stop(at + duration + 0.02)
}

/** Standard short keypad beep when pressing a digit or action key. */
export function playPosKey(): void {
  const ctx = getContext()
  if (!ctx) return
  beep(ctx, 2150, ctx.currentTime + 0.005, 0.048, 0.08, 'triangle')
}

/** Lower beep when pressing Clear / Backspace / Cancel. */
export function playPosClear(): void {
  const ctx = getContext()
  if (!ctx) return
  beep(ctx, 1180, ctx.currentTime + 0.005, 0.07, 0.09, 'triangle')
}

/** Mechanical card insertion click + chip detected tone. */
export function playPosCardInsert(): void {
  const ctx = getContext()
  if (!ctx) return
  const t = ctx.currentTime + 0.01
  beep(ctx, 320, t, 0.035, 0.12, 'sawtooth')
  beep(ctx, 1650, t + 0.09, 0.055, 0.08, 'sine')
  beep(ctx, 2200, t + 0.16, 0.065, 0.08, 'sine')
}

/** Two low error beeps when the 4-digit PIN is wrong. */
export function playPosError(): void {
  const ctx = getContext()
  if (!ctx) return
  const t = ctx.currentTime + 0.01
  beep(ctx, 360, t, 0.13, 0.13, 'sawtooth')
  beep(ctx, 290, t + 0.16, 0.18, 0.13, 'sawtooth')
}

/** Classic card-machine approval chime (two crisp high beeps). */
export function playPosApproved(): void {
  const ctx = getContext()
  if (!ctx) return
  const t = ctx.currentTime + 0.01
  beep(ctx, 1760, t, 0.09, 0.1, 'sine')
  beep(ctx, 2349, t + 0.11, 0.18, 0.11, 'sine')
}

/** Short rhythmic thermal printer sound while the receipt feeds out. */
export function playPosPrint(): void {
  const ctx = getContext()
  if (!ctx) return
  const t = ctx.currentTime + 0.01
  const steps = 11
  for (let i = 0; i < steps; i++) {
    const stepAt = t + i * 0.042
    const freq = 520 + (i % 3) * 140
    beep(ctx, freq, stepAt, 0.026, 0.045, 'sawtooth')
  }
}
