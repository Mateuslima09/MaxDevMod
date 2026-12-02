import { describe, expect, it } from 'vitest'
import { facing, radarOnRoute, radarStraightAhead, routeAheadOf } from './ahead'
import { radarsOf, type Radar } from './radars'
import { shortVoiceName } from './sound'
import { keptRadarSettings, RADAR_DEFAULTS, reachFor } from './settings'
import { START, watch, type Seen, type WatchState } from './watch'
import { RADAR_WORDS, roundedMetres } from './words'

const radar = (x: number, z: number, limit = 0): Radar => ({ id: `${x},${z}`, x, z, limit })

describe('radars.json', () => {
  it('makes the cameras on both sides of a road one, the highest limit kept', () => {
    const radars = radarsOf([
      [1850.4, -3642.4, 21, 0],
      [1859.3, -3621.2, 200, 60],
      [3192, -501, 90, 0],
      ['bad'],
      [Number.NaN, 1, 0, 0],
    ])
    expect(radars).toEqual([
      { id: '1850,-3642', x: 1850.4, z: -3642.4, limit: 60 },
      { id: '3192,-501', x: 3192, z: -501, limit: 0 },
    ])
    expect(radarsOf(null)).toEqual([])
  })
})

describe('the radar ahead', () => {
  it('faces north at heading 0 and west at a quarter turn, as the game turns', () => {
    const [nx, nz] = facing(0)
    expect(nx).toBeCloseTo(0)
    expect(nz).toBeCloseTo(-1)
    const [wx, wz] = facing(0.25)
    expect(wx).toBeCloseTo(-1)
    expect(wz).toBeCloseTo(0)
  })

  it('finds the nearest straight ahead, not behind nor on another road beside', () => {
    const truck = { x: 0, z: 0, heading: 0 }
    const radars = [radar(0, 300), radar(5, -400), radar(200, -350), radar(10, -700)]
    expect(radarStraightAhead(radars, truck, 1000)?.radar.id).toBe('5,-400')
    expect(radarStraightAhead(radars, truck, 300)).toBeNull()
    // Heading south, the one behind is ahead.
    expect(radarStraightAhead(radars, { ...truck, heading: 0.5 }, 1000)?.radar.id).toBe('0,300')
  })

  it('goes along a route that bends, by its distance along it', () => {
    // East 400 m, then north 400 m: a radar on the northern leg, far off the straight way ahead.
    const route: [number, number][] = [
      [0, 0],
      [400, 0],
      [400, -400],
    ]
    const found = radarOnRoute([radar(405, -300), radar(100, 200)], route, 1000)
    expect(found?.radar.id).toBe('405,-300')
    expect(found?.distance).toBeCloseTo(700, 0)
    expect(radarOnRoute([radar(405, -300)], route, 600)).toBeNull()
    expect(radarStraightAhead([radar(405, -300)], { x: 0, z: 0, heading: 0.75 }, 1000)).toBeNull()
  })

  it('takes the route still to drive from where the truck is on it', () => {
    const spans: [number, number][][] = [
      [
        [0, 0],
        [100, 0],
        [200, 0],
      ],
      [
        [200, 0],
        [300, 0],
      ],
    ]
    expect(routeAheadOf(spans, 0, 0, [50, 0], 1000)).toEqual([
      [50, 0],
      [100, 0],
      [200, 0],
      [300, 0],
    ])
    expect(routeAheadOf(spans, 0, 0, [50, 0], 10).length).toBeLessThan(4)
  })
})

describe('when to warn', () => {
  const seen = (distance: number | null, speed: number, extra: Partial<Seen> = {}): Seen => ({
    ahead: distance === null ? null : { radar: radar(1, 1, 60), distance },
    speed,
    limit: 60,
    reach: 500,
    onlyOver: false,
    urgeOver: true,
    now: 0,
    ...extra,
  })
  const run = (steps: Seen[]) => {
    let state: WatchState = START
    const said: string[] = []
    for (const step of steps) {
      const result = watch(state, step)
      state = result.state
      said.push(...result.events.map((e) => e.kind + (e.kind === 'warn' && e.over ? ' over' : '')))
    }
    return said
  }

  it('warns once within reach, says nothing more within the limit, and marks it passed', () => {
    expect(run([seen(900, 55), seen(480, 55), seen(300, 55), seen(100, 55), seen(30, 55), seen(null, 55)])).toEqual([
      'warn',
      'passed',
    ])
  })

  it('urges near the radar while still over the limit', () => {
    expect(run([seen(480, 70), seen(300, 70), seen(200, 70), seen(100, 70), seen(null, 70)])).toEqual([
      'warn over',
      'urge',
      'passed',
    ])
  })

  it('only over the limit: quiet within it, warned once the truck speeds up', () => {
    const only = { onlyOver: true }
    expect(run([seen(480, 55, only), seen(350, 55, only), seen(300, 72, only), seen(200, 72, only)])).toEqual([
      'warn over',
      'urge',
    ])
  })

  it('a radar left behind on another road is gone, not passed; one passed is quiet a while', () => {
    expect(run([seen(400, 50), seen(null, 50)])).toEqual(['warn', 'gone'])
    const again = run([seen(400, 50), seen(50, 50), seen(null, 50, { now: 1000 }), seen(400, 50, { now: 5000 })])
    expect(again).toEqual(['warn', 'passed'])
  })
})

describe('the choices', () => {
  it('keeps what was chosen and the default for anything else', () => {
    expect(keptRadarSettings(undefined)).toEqual(RADAR_DEFAULTS)
    expect(keptRadarSettings({ on: false, mode: 'chime', volume: 3, distance: 800, voice: 'Maria' })).toMatchObject({
      on: false,
      mode: 'chime',
      volume: 3,
      distance: 800,
      voice: 'Maria',
    })
    expect(keptRadarSettings({ mode: 'loud', volume: 99, distance: 123 })).toMatchObject({
      mode: RADAR_DEFAULTS.mode,
      volume: RADAR_DEFAULTS.volume,
      distance: 'auto',
    })
  })

  it('warns some 20 seconds ahead by the speed', () => {
    expect(reachFor('auto', 25)).toBe(500)
    expect(reachFor('auto', 5)).toBe(250)
    expect(reachFor('auto', 80)).toBe(1000)
    expect(reachFor(300, 25)).toBe(300)
  })
})

describe('what is said and shown', () => {
  it('says the limit in Portuguese as the owner asked', () => {
    expect(RADAR_WORDS.pt.sayWarn(60)).toBe('Radar de 60 quilômetros por hora à frente.')
    expect(RADAR_WORDS.pt.sayWarn(0)).toBe('Radar à frente.')
  })

  it('counts metres down by fifties, then tens', () => {
    expect(roundedMetres(487)).toBe(500)
    expect(roundedMetres(312)).toBe(300)
    expect(roundedMetres(184)).toBe(180)
    expect(roundedMetres(-3)).toBe(0)
  })

  it('names a Windows voice briefly', () => {
    expect(shortVoiceName('Microsoft Francisca Online (Natural) - Portuguese (Brazil)')).toBe(
      'Francisca Online (Natural)',
    )
    expect(shortVoiceName('Microsoft Maria - Portuguese(Brazil)')).toBe('Maria')
  })
})
