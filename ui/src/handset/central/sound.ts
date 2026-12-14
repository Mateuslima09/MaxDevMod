/**
 * The Central's sounds (owner 2026-12-11): the speed beep, the central's chime and its voice. All offline.
 *
 * The voice: every phrase is recorded (owner 2026-12-12: "only the natural voice, not Windows'"), in
 * public/central/voz/<clip>.ogg, made offline with Piper and the CC0 voice pt_BR-cadu-medium (falas.ts lists them,
 * tools/central/gerar_falas.py records them). A clip missing: the chime alone, the text on the keypad's screen.
 */

import { clipName } from '../../shared/clip'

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

function tone(freq: number, at: number, ms: number, gain: number, type: OscillatorType = 'square') {
  const ctx = context()
  if (!ctx) return
  const o = ctx.createOscillator()
  const g = ctx.createGain()
  o.type = type
  o.frequency.value = freq
  const t = ctx.currentTime + at
  g.gain.setValueAtTime(0, t)
  g.gain.linearRampToValueAtTime(gain, t + 0.008)
  g.gain.setValueAtTime(gain, t + ms / 1000 - 0.01)
  g.gain.linearRampToValueAtTime(0, t + ms / 1000)
  o.connect(g).connect(ctx.destination)
  o.start(t)
  o.stop(t + ms / 1000 + 0.02)
}

/** The tracker's beep: short, high, as a real keypad's buzzer. `urgent` doubles it. */
export function beep(volume: number, urgent = false) {
  const v = 0.05 * volume
  tone(2300, 0, 90, v)
  if (urgent) tone(2300, 0.15, 90, v)
}

/** A key's click on the keypad. */
export function click(volume: number) {
  tone(1800, 0, 25, 0.03 * volume)
}

/** The central's chime before it speaks: two soft notes. */
export function chime(volume: number) {
  tone(880, 0, 160, 0.08 * volume, 'sine')
  tone(1320, 0.18, 220, 0.08 * volume, 'sine')
}

/** The phrases the central says, each with its key (the clip's name). */
export type Phrase =
  | { key: 'velocidade'; limit: number }
  | { key: 'bloqueio_em'; seconds: number; why: string }
  | { key: 'bloqueado' }
  | { key: 'desbloqueado' }
  | { key: 'cancelado' }
  | { key: 'parada_liberada' }
  | { key: 'boa_viagem' }
  | { key: 'senha_errada' }
  | { key: 'panico' }
  | { key: 'ativada' }
  /** The central's answer to a macro (its own words: the computer's voice). */
  | { key: 'resposta'; text: string }

export function phraseText(p: Phrase): string {
  switch (p.key) {
    case 'velocidade':
      return `Central informa: velocidade acima de ${numberWords(p.limit)} quilômetros por hora. Reduza a velocidade.`
    case 'bloqueio_em':
      return `Central informa: ${p.why}. Caminhão será bloqueado em ${secondsText(p.seconds)}.`
    case 'bloqueado':
      return 'Central informa: caminhão bloqueado. Pare em local seguro.'
    case 'desbloqueado':
      return 'Central informa: caminhão desbloqueado. Boa viagem.'
    case 'cancelado':
      return 'Central informa: bloqueio cancelado.'
    case 'parada_liberada':
      return 'Central informa: parada liberada.'
    case 'boa_viagem':
      return 'Central informa: viagem iniciada. Boa viagem.'
    case 'senha_errada':
      return 'Senha incorreta.'
    case 'panico':
      return 'Central informa: alerta de pânico recebido.'
    case 'ativada':
      return 'Central de rastreamento ativada.'
    case 'resposta':
      return `Central informa: ${p.text}.`
  }
}

function secondsText(s: number): string {
  if (s >= 60 && s % 60 === 0) return s === 60 ? 'um minuto' : `${numberWords(s / 60)} minutos`
  return `${numberWords(s)} segundos`
}

const UNITS = ['zero', 'um', 'dois', 'três', 'quatro', 'cinco', 'seis', 'sete', 'oito', 'nove']
const TEENS = ['dez', 'onze', 'doze', 'treze', 'quatorze', 'quinze', 'dezesseis', 'dezessete', 'dezoito', 'dezenove']
const TENS = ['', '', 'vinte', 'trinta', 'quarenta', 'cinquenta', 'sessenta', 'setenta', 'oitenta', 'noventa']

/** A number (0 to 199) in words, as the voice says it. */
export function numberWords(n: number): string {
  if (n >= 200 || n < 0 || !Number.isInteger(n)) return String(n)
  if (n === 100) return 'cem'
  if (n > 100) return `cento e ${numberWords(n - 100)}`
  if (n < 10) return UNITS[n]
  if (n < 20) return TEENS[n - 10]
  const tens = TENS[Math.floor(n / 10)]
  return n % 10 ? `${tens} e ${UNITS[n % 10]}` : tens
}

/** The clip's file for a phrase (its words for the ones that vary). */
export function clipOf(p: Phrase): string {
  if (p.key === 'velocidade') return `velocidade_${p.limit}`
  if (p.key === 'bloqueio_em') return `bloqueio_${clipName(p.why)}_${p.seconds}`
  if (p.key === 'resposta') return `resposta_${clipName(p.text)}`
  return p.key
}

/** Says a phrase after the chime (`voice` off: the chime alone). */
export function say(p: Phrase, volume: number, voice: boolean) {
  chime(volume)
  if (!voice) return
  const clip = clipOf(p)
  window.setTimeout(() => {
    try {
      const a = new Audio(`./central/voz/${clip}.ogg`)
      a.volume = Math.min(1, volume)
      // A clip missing: the chime and the screen tell it.
      a.play().catch(() => {})
    } catch {
      // no audio here
    }
  }, 480)
}
