/**
 * The Central de rastreamento's rules (owner 2026-12-11, docs/central/PLANO.md), pure (no React, no timers) so each
 * is tested (rules.test.ts): one step a moment with the truck as the telemetry has it, what changed and what to say.
 *
 * - Speed: over the limit, the beep; still over after the tolerance, the warning with a countdown, and the block at
 *   its end. Back under the limit for a few seconds before the warning, the beeps stop; once warned, the countdown
 *   goes on to the block whatever the speed (owner 2026-12-12: "he was warned, it doesn't go back").
 * - Stops (off by default): stopped too long outside an informed stop (a macro on the keypad) or a marked place,
 *   the warning, then the block.
 * - Trailer (off by default): the trailer uncoupled outside an informed stop or a marked place, the same.
 * - The block holds till the driver's password on the keypad (the duress password frees it too, and the central is
 *   told: the log keeps it).
 */

import type { Phrase } from './sound'

export interface StopPlace {
  id: string
  name: string
  x: number
  z: number
  /** Metres. */
  radius: number
}

export interface CentralConfig {
  enabled: boolean
  password: string
  duress: string
  speedOn: boolean
  /** km/h. */
  speedLimit: number
  beepOn: boolean
  /** Seconds over the limit before the countdown. */
  tolerance: number
  /** Seconds of the countdown, before the block. */
  countdown: number
  stopRuleOn: boolean
  /** Minutes stopped outside an informed stop before the warning. */
  stopMinutes: number
  trailerRuleOn: boolean
  /** Lock truck when coupling a trailer until the driver starts the trip on the Central. */
  tripStartRuleOn: boolean
  voiceOn: boolean
  /** Voice warning when exceeding the speed limit (independent of the main central voice). */
  speedVoiceOn: boolean
  /** 0..1. */
  volume: number
  places: StopPlace[]
}

export const DEFAULT_CONFIG: CentralConfig = {
  enabled: false,
  password: '1234',
  duress: '9234',
  speedOn: true,
  speedLimit: 90,
  beepOn: true,
  tolerance: 30,
  countdown: 30,
  stopRuleOn: false,
  stopMinutes: 5,
  trailerRuleOn: false,
  tripStartRuleOn: true,
  voiceOn: true,
  speedVoiceOn: true,
  volume: 0.8,
  places: [],
}

export type Reason = 'velocidade' | 'parada' | 'carreta' | 'inicio_viagem' | 'retorno_viagem' | 'manual' | 'panico'

export const REASON_TEXT: Record<Reason, string> = {
  velocidade: 'excesso de velocidade',
  parada: 'parada não informada',
  carreta: 'carreta desengatada sem aviso',
  inicio_viagem: 'aguardando início de viagem na central',
  retorno_viagem: 'movimento em parada sem reiniciar viagem',
  manual: 'bloqueio pela central',
  panico: 'alerta de pânico',
}

/** What the central keeps between steps. */
export interface CentralRun {
  blocked: boolean
  reason: Reason | null
  /** The informed stop (a macro's name), none on the road. */
  stop: string | null
  countdown: { reason: Reason; left: number } | null
  over: number
  under: number
  still: number
  moving: number
  /** Metres moved while in an informed stop without requesting return to trip. */
  stopDist: number
  sinceBeep: number
  sinceSpeedWarn: number
  wasCoupled: boolean | null
}

export const IDLE_RUN: CentralRun = {
  blocked: false,
  reason: null,
  stop: null,
  countdown: null,
  over: 0,
  under: 0,
  still: 0,
  moving: 0,
  stopDist: 0,
  sinceBeep: 99,
  sinceSpeedWarn: 99,
  wasCoupled: null,
}

/** The truck now, as the rules read it. */
export interface TruckNow {
  kmh: number
  x: number
  z: number
  trailerConnected: boolean
}

export type Effect = { kind: 'beep'; urgent: boolean } | { kind: 'say'; phrase: Phrase } | { kind: 'log'; text: string }

export function atPlace(places: readonly StopPlace[], x: number, z: number): StopPlace | null {
  return places.find((p) => Math.hypot(p.x - x, p.z - z) <= p.radius) ?? null
}

const UNDER_TO_CLEAR = 3
/** Metres moved during an informed stop before blocking for not requesting return to trip. */
const STOP_MOVE_METERS = 25

/** One step of `dt` seconds (the game running, not paused). */
export function step(
  run: CentralRun,
  cfg: CentralConfig,
  t: TruckNow,
  dt: number,
): { run: CentralRun; effects: Effect[] } {
  const fx: Effect[] = []
  const r: CentralRun = { ...run, sinceBeep: run.sinceBeep + dt, sinceSpeedWarn: run.sinceSpeedWarn + dt }
  if (!cfg.enabled) return { run: { ...IDLE_RUN, blocked: run.blocked, reason: run.reason }, effects: fx }
  const place = atPlace(cfg.places, t.x, t.z)

  // Speed.
  const over = cfg.speedOn && t.kmh > cfg.speedLimit && !r.blocked
  if (over) {
    if (r.over === 0 && r.sinceSpeedWarn > 20) {
      if (cfg.speedVoiceOn) {
        fx.push({ kind: 'say', phrase: { key: 'velocidade', limit: cfg.speedLimit } })
      }
      fx.push({ kind: 'log', text: `Excesso de velocidade: ${Math.round(t.kmh)} km/h (limite ${cfg.speedLimit})` })
      r.sinceSpeedWarn = 0
    }
    r.over += dt
    r.under = 0
    const every = Math.max(0.45, 1.6 - r.over / 25)
    if (cfg.beepOn && r.sinceBeep >= every) {
      fx.push({ kind: 'beep', urgent: r.over > cfg.tolerance / 2 })
      r.sinceBeep = 0
    }
    if (r.over >= cfg.tolerance && !r.countdown) {
      r.countdown = { reason: 'velocidade', left: cfg.countdown }
      fx.push({ kind: 'say', phrase: { key: 'bloqueio_em', seconds: cfg.countdown, why: REASON_TEXT.velocidade } })
      fx.push({ kind: 'log', text: `Aviso de bloqueio em ${cfg.countdown}s: excesso de velocidade` })
    }
  } else if (r.over > 0) {
    r.under += dt
    if (r.under >= UNDER_TO_CLEAR) {
      // The beeps stop; a countdown already told goes on (the driver was warned).
      r.over = 0
      r.under = 0
    }
  }

  // Stops: moving more than a few metres during an informed stop without requesting return to trip blocks the truck.
  if (r.stop && !r.blocked) {
    if (t.kmh > 3) {
      r.stopDist += (t.kmh / 3.6) * dt
      if (r.stopDist >= STOP_MOVE_METERS) {
        fx.push(...block(r, 'retorno_viagem'))
        fx.push({ kind: 'log', text: `Movimento em parada (${r.stop}) sem solicitar retorno da viagem` })
      }
    }
  }
  if (t.kmh > 10) {
    r.moving += dt
    r.still = 0
    if (r.countdown?.reason === 'parada') {
      r.countdown = null
      fx.push({ kind: 'log', text: 'Caminhão em movimento: aviso de parada cancelado' })
    }
  } else {
    r.moving = 0
    if (t.kmh < 2) r.still += dt
  }
  if (cfg.stopRuleOn && !r.blocked && !r.stop && !place && !r.countdown && r.still >= cfg.stopMinutes * 60) {
    r.countdown = { reason: 'parada', left: 60 }
    fx.push({ kind: 'say', phrase: { key: 'bloqueio_em', seconds: 60, why: REASON_TEXT.parada } })
    fx.push({ kind: 'log', text: 'Parada não informada: aviso de bloqueio em 60s' })
  }
  if (r.countdown?.reason === 'parada' && (r.stop || place)) {
    r.countdown = null
    fx.push({ kind: 'log', text: 'Parada informada: aviso cancelado' })
  }

  // Trailer coupled: block until the driver starts the trip on the Central (INÍCIO VIAGEM).
  if (r.wasCoupled === false && t.trailerConnected && cfg.tripStartRuleOn && !r.blocked) {
    fx.push(...block(r, 'inicio_viagem'))
    fx.push({ kind: 'log', text: 'Carreta engatada: inicie a viagem na central para liberar o caminhão' })
  }
  // Trailer uncoupled outside a stop or planned place.
  if (r.wasCoupled === true && !t.trailerConnected && cfg.trailerRuleOn && !r.blocked && !r.stop && !place) {
    if (!r.countdown) {
      r.countdown = { reason: 'carreta', left: 60 }
      fx.push({ kind: 'say', phrase: { key: 'bloqueio_em', seconds: 60, why: REASON_TEXT.carreta } })
      fx.push({ kind: 'log', text: 'Carreta desengatada fora de parada: aviso de bloqueio em 60s' })
    }
  }
  if (r.countdown?.reason === 'carreta' && (t.trailerConnected || r.stop || place)) {
    r.countdown = null
    fx.push({ kind: 'log', text: 'Carreta: aviso cancelado' })
  }
  r.wasCoupled = t.trailerConnected

  // The countdown.
  if (r.countdown) {
    const before = r.countdown.left
    const left = before - dt
    if (before > 10 && left <= 10) fx.push({ kind: 'beep', urgent: true })
    if (left <= 0) {
      fx.push(...block(r, r.countdown.reason))
    } else {
      r.countdown = { ...r.countdown, left }
    }
  }
  return { run: r, effects: fx }
}

/** Blocks the truck now (`r` changed in place). */
export function block(r: CentralRun, reason: Reason): Effect[] {
  r.blocked = true
  r.reason = reason
  r.countdown = null
  r.over = 0
  r.under = 0
  return [
    { kind: 'say', phrase: { key: 'bloqueado' } },
    { kind: 'log', text: `BLOQUEIO: ${REASON_TEXT[reason]} (corte de combustível)` },
  ]
}

export type UnlockResult = 'ok' | 'duress' | 'wrong'

export function checkPassword(cfg: CentralConfig, code: string): UnlockResult {
  if (code === cfg.password) return 'ok'
  if (code === cfg.duress && cfg.duress !== '') return 'duress'
  return 'wrong'
}
