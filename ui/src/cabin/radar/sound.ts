/**
 * The radar warnings' sound: a chime made with Web Audio (no recording to ship), and the voice. In Portuguese the
 * natural recorded voice (falas.ts, public/radar/voz; owner 2026-12-12: no more Windows' voice); in the other languages
 * Windows' own (the Web Speech API: in WebView2, the voices installed in Windows, offline).
 * Both from the page's own sound, as the reversing sensors' beeps.
 */

import { recordedClip } from './falas'

export type Chime = 'warn' | 'urge' | 'passed'

/** The loudest the chime gets (as the sensors' beeps: reversing/beeper.ts). */
const CHIME_LOUDEST = 0.35

let context: AudioContext | null = null

function audio(): AudioContext | null {
  try {
    context ??= new AudioContext()
    if (context.state === 'suspended') void context.resume()
    return context
  } catch {
    return null
  }
}

/** One soft-edged tone, with a quieter octave over it (a glassy ping). */
function tone(ctx: AudioContext, at: number, frequency: number, length: number, peak: number, type: OscillatorType) {
  const oscillator = ctx.createOscillator()
  const gain = ctx.createGain()
  oscillator.type = type
  oscillator.frequency.setValueAtTime(frequency, at)
  gain.gain.setValueAtTime(0.0001, at)
  gain.gain.exponentialRampToValueAtTime(peak, at + 0.012)
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length)
  oscillator.connect(gain).connect(ctx.destination)
  oscillator.start(at)
  oscillator.stop(at + length + 0.03)
  const octave = ctx.createOscillator()
  const octaveGain = ctx.createGain()
  octave.frequency.setValueAtTime(frequency * 2, at)
  octaveGain.gain.setValueAtTime(0.0001, at)
  octaveGain.gain.exponentialRampToValueAtTime(peak * 0.25, at + 0.008)
  octaveGain.gain.exponentialRampToValueAtTime(0.0001, at + length * 0.5)
  octave.connect(octaveGain).connect(ctx.destination)
  octave.start(at)
  octave.stop(at + length * 0.5 + 0.03)
}

/** The notes of each chime: [frequency Hz, start s, length s]. A warning rises (E6, A6), the urgent one is
 * three quick high pings, a radar passed one low soft note. */
const NOTES: Record<Chime, [number, number, number][]> = {
  warn: [
    [1318.5, 0, 0.32],
    [1760, 0.16, 0.5],
  ],
  urge: [
    [1975.5, 0, 0.12],
    [1975.5, 0.15, 0.12],
    [1975.5, 0.3, 0.2],
  ],
  passed: [[880, 0, 0.35]],
}

/** Plays a chime at `volume` (0 to 1). Returns how long it lasts (ms), 0 if it couldn't play. */
export function playChime(chime: Chime, volume: number): number {
  const ctx = audio()
  if (!ctx || volume <= 0) return 0
  const start = ctx.currentTime + 0.02
  const peak = Math.max(0.0002, CHIME_LOUDEST * volume * (chime === 'passed' ? 0.5 : 1))
  const type: OscillatorType = chime === 'urge' ? 'triangle' : 'sine'
  let end = 0
  for (const [frequency, at, length] of NOTES[chime]) {
    tone(ctx, start + at, frequency, length, peak, type)
    end = Math.max(end, at + length)
  }
  return Math.round(end * 1000)
}

function synthesis(): SpeechSynthesis | null {
  return typeof window !== 'undefined' && 'speechSynthesis' in window ? window.speechSynthesis : null
}

/** The voices Windows has, for `languages` (BCP 47, the first preferred), best first: Microsoft's natural voices
 * (Francisca, Thalita, Antonio), then any of the language's (Maria, Daniel). */
export function voicesFor(languages: readonly string[]): SpeechSynthesisVoice[] {
  const all = synthesis()?.getVoices() ?? []
  const rank = (voice: SpeechSynthesisVoice) => {
    const lang = voice.lang.toLowerCase()
    const which = languages.findIndex(
      (wanted) => lang === wanted.toLowerCase() || lang.startsWith(`${wanted.toLowerCase()}-`),
    )
    if (which < 0) return -1
    const natural = /natural|online|neural/i.test(voice.name) ? 0 : 1
    // Offline first among the natural ones: a voice that needs the internet may not answer in the cab.
    return which * 10 + natural * 2 + (voice.localService ? 0 : 1)
  }
  return all
    .map((voice) => ({ voice, rank: rank(voice) }))
    .filter(({ rank }) => rank >= 0)
    .sort((a, b) => a.rank - b.rank)
    .map(({ voice }) => voice)
}

/** Calls `changed` once Windows' voices are known (they come a moment after the page starts). */
export function onVoices(changed: () => void): () => void {
  const speech = synthesis()
  if (!speech) return () => {}
  speech.addEventListener('voiceschanged', changed)
  return () => speech.removeEventListener('voiceschanged', changed)
}

/**
 * Says `words` in the voice named `named` (or the best for `languages`) at `volume` (0 to 1), after any warning
 * still being said is cut short. Calls `done` once it's said (or couldn't be). Returns false when there's no voice
 * for the language: the chime alone then.
 */
export function say(
  words: string | readonly string[],
  languages: readonly string[],
  named: string,
  volume: number,
  done: () => void,
): boolean {
  const parts = typeof words === 'string' ? [words] : words
  if (languages[0]?.toLowerCase().startsWith('pt')) return playRecorded(parts, volume, done)
  return sayWindows(parts.join(' '), languages, named, volume, done)
}

let playing: HTMLAudioElement | null = null

/** Plays the recorded clips one after another (the warning cut short by a new one). */
function playRecorded(parts: readonly string[], volume: number, done: () => void): boolean {
  const clips = parts.map(recordedClip).filter((clip): clip is string => clip !== null)
  if (clips.length === 0) return false
  playing?.pause()
  let over = false
  const finish = () => {
    if (over) return
    over = true
    done()
  }
  const next = (i: number) => {
    if (over) return
    if (i >= clips.length) return finish()
    try {
      const a = new Audio(`./radar/voz/${clips[i]}.ogg`)
      playing = a
      a.volume = Math.max(0, Math.min(1, volume))
      a.onended = () => next(i + 1)
      a.onerror = () => next(i + 1)
      a.onpause = () => {
        if (!a.ended) finish()
      }
      a.play().catch(() => next(i + 1))
    } catch {
      finish()
    }
  }
  setTimeout(finish, 12000)
  next(0)
  return true
}

function sayWindows(
  words: string,
  languages: readonly string[],
  named: string,
  volume: number,
  done: () => void,
): boolean {
  const speech = synthesis()
  const voices = voicesFor(languages)
  const voice = voices.find((v) => v.name === named) ?? voices[0]
  if (!speech || !voice) return false
  speech.cancel()
  const utterance = new SpeechSynthesisUtterance(words)
  utterance.voice = voice
  utterance.lang = voice.lang
  utterance.volume = Math.max(0, Math.min(1, volume))
  utterance.rate = 1.05
  let over = false
  const finish = () => {
    if (over) return
    over = true
    done()
  }
  utterance.onend = finish
  utterance.onerror = finish
  // A voice that never says it ended (one gone offline): the music comes back anyway.
  setTimeout(finish, 8000)
  speech.speak(utterance)
  return true
}

/** "Microsoft Francisca Online (Natural) - Portuguese (Brazil)" → "Francisca Online (Natural)". */
export function shortVoiceName(name: string): string {
  return name.replace(/^Microsoft\s+/i, '').replace(/\s+-\s+.*$/, '')
}
