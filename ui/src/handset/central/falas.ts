/**
 * Every phrase the central says, each with its clip (owner 2026-12-12: "only the natural voice"): the fixed ones,
 * each speed limit the app allows, each countdown for each reason, each answer. tools/central/falas.json is this
 * list (falas.test.ts keeps it so), and tools/central/gerar_falas.py records it into public/central/voz.
 */

import { phoneRecordings } from '../phone/lines'
import { allAnswers } from './answers'
import { REASON_TEXT } from './rules'
import { clipOf, type Phrase, phraseText } from './sound'

/** The app's speed limits (CentralApp: 30 to 150, by 5). */
const LIMITS = Array.from({ length: 25 }, (_, i) => 30 + i * 5)
/** The countdowns: the speed's (the app's 15 to 120, by 15) and the stop's and trailer's minute. */
const SECONDS = Array.from({ length: 8 }, (_, i) => 15 + i * 15)

export function allPhrases(): Phrase[] {
  return [
    { key: 'ativada' },
    { key: 'bloqueado' },
    { key: 'desbloqueado' },
    { key: 'cancelado' },
    { key: 'parada_liberada' },
    { key: 'boa_viagem' },
    { key: 'senha_errada' },
    { key: 'panico' },
    ...LIMITS.map((limit): Phrase => ({ key: 'velocidade', limit })),
    ...SECONDS.map((seconds): Phrase => ({ key: 'bloqueio_em', seconds, why: REASON_TEXT.velocidade })),
    { key: 'bloqueio_em', seconds: 60, why: REASON_TEXT.parada },
    { key: 'bloqueio_em', seconds: 60, why: REASON_TEXT.carreta },
    ...allAnswers().map((text): Phrase => ({ key: 'resposta', text })),
  ]
}

/** clip -> words, sorted by clip. */
export function recordings(): Record<string, string> {
  const out: Record<string, string> = {}
  for (const p of allPhrases()) out[clipOf(p)] = phraseText(p)
  Object.assign(out, phoneRecordings())
  return Object.fromEntries(Object.entries(out).sort(([a], [b]) => a.localeCompare(b)))
}
