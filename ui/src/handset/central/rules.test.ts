import { describe, expect, it } from 'vitest'
import {
  checkPassword,
  type CentralConfig,
  type CentralRun,
  DEFAULT_CONFIG,
  IDLE_RUN,
  step,
  type TruckNow,
} from './rules'

const ON: CentralConfig = { ...DEFAULT_CONFIG, enabled: true, tolerance: 10, countdown: 30 }
const truck = (kmh: number, extra: Partial<TruckNow> = {}): TruckNow => ({
  kmh,
  x: 0,
  z: 0,
  trailerConnected: true,
  ...extra,
})

function drive(run: CentralRun, cfg: CentralConfig, t: TruckNow, seconds: number) {
  const said: string[] = []
  let beeps = 0
  for (let i = 0; i < seconds * 4; i++) {
    const r = step(run, cfg, t, 0.25)
    run = r.run
    for (const e of r.effects) {
      if (e.kind === 'say') said.push(e.phrase.key)
      if (e.kind === 'beep') beeps++
    }
  }
  return { run, said, beeps }
}

describe('central rules', () => {
  it('does nothing while off', () => {
    const { run, said, beeps } = drive(IDLE_RUN, DEFAULT_CONFIG, truck(140), 120)
    expect(run.blocked).toBe(false)
    expect(said).toEqual([])
    expect(beeps).toBe(0)
  })

  it('beeps over the limit, warns after the tolerance and blocks after the countdown', () => {
    let r = drive(IDLE_RUN, ON, truck(100), 5)
    expect(r.said).toContain('velocidade')
    expect(r.beeps).toBeGreaterThan(1)
    expect(r.run.countdown).toBeNull()
    r = drive(r.run, ON, truck(100), 6)
    expect(r.said).toContain('bloqueio_em')
    expect(r.run.countdown?.reason).toBe('velocidade')
    r = drive(r.run, ON, truck(100), 31)
    expect(r.run.blocked).toBe(true)
    expect(r.said).toContain('bloqueado')
  })

  it('forgets the speeding back under the limit before the warning', () => {
    let r = drive(IDLE_RUN, ON, truck(100), 5)
    r = drive(r.run, ON, truck(80), 4)
    expect(r.run.over).toBe(0)
    r = drive(r.run, ON, truck(100), 5)
    expect(r.run.countdown).toBeNull()
  })

  it('blocks once warned, even back under the limit', () => {
    let r = drive(IDLE_RUN, ON, truck(100), 12)
    expect(r.run.countdown?.reason).toBe('velocidade')
    r = drive(r.run, ON, truck(80), 10)
    expect(r.run.countdown?.reason).toBe('velocidade')
    expect(r.said).not.toContain('cancelado')
    r = drive(r.run, ON, truck(60), 25)
    expect(r.run.blocked).toBe(true)
    expect(r.run.reason).toBe('velocidade')
  })

  it('warns of a stop not informed, but not at an informed stop or a marked place', () => {
    const cfg = { ...ON, stopRuleOn: true, stopMinutes: 5 }
    let r = drive(IDLE_RUN, cfg, truck(0), 5 * 60 + 1)
    expect(r.run.countdown?.reason).toBe('parada')
    r = drive({ ...IDLE_RUN, stop: 'Refeição' }, cfg, truck(0), 10 * 60)
    expect(r.run.countdown).toBeNull()
    const placed = { ...cfg, places: [{ id: 'a', name: 'Posto', x: 50, z: 0, radius: 150 }] }
    r = drive(IDLE_RUN, placed, truck(0), 10 * 60)
    expect(r.run.countdown).toBeNull()
  })

  it('blocks when moving during an informed stop without requesting return to trip', () => {
    const r = drive({ ...IDLE_RUN, stop: 'Refeição' }, ON, truck(36), 4)
    expect(r.run.blocked).toBe(true)
    expect(r.run.reason).toBe('retorno_viagem')
  })

  it('blocks when coupling a trailer until the driver starts the trip on the central', () => {
    const cfg = { ...ON, tripStartRuleOn: true }
    let r = drive(IDLE_RUN, cfg, truck(0, { trailerConnected: false }), 1)
    expect(r.run.blocked).toBe(false)
    r = drive(r.run, cfg, truck(0, { trailerConnected: true }), 1)
    expect(r.run.blocked).toBe(true)
    expect(r.run.reason).toBe('inicio_viagem')
  })

  it('suppresses only the speed voice warning when speedVoiceOn is false', () => {
    const cfg = { ...ON, speedVoiceOn: false }
    const r = drive(IDLE_RUN, cfg, truck(100), 5)
    expect(r.said).not.toContain('velocidade')
    expect(r.beeps).toBeGreaterThan(1)
  })

  it('warns of the trailer uncoupled outside a stop', () => {
    const cfg = { ...ON, trailerRuleOn: true, tripStartRuleOn: false }
    let r = drive(IDLE_RUN, cfg, truck(0), 1)
    r = drive(r.run, cfg, truck(0, { trailerConnected: false }), 1)
    expect(r.run.countdown?.reason).toBe('carreta')
    r = drive(r.run, cfg, truck(0, { trailerConnected: true }), 1)
    expect(r.run.countdown).toBeNull()
  })

  it('takes the password and the duress password', () => {
    expect(checkPassword(ON, '1234')).toBe('ok')
    expect(checkPassword(ON, '9234')).toBe('duress')
    expect(checkPassword(ON, '0000')).toBe('wrong')
  })
})
