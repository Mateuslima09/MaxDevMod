import { describe, expect, it } from 'vitest'
import { facing, headingOf, radarOnRoute, radarStraightAhead, routeAheadOf } from './ahead'
import { knownRadar, learnedRadars, radarsOf, type Radar, withLimits } from './radars'
import { shortVoiceName } from './sound'
import { keptRadarSettings, RADAR_DEFAULTS, reachFor } from './settings'
import { START, watch, type Seen, type WatchState } from './watch'
import { RADAR_WORDS, roundedMetres } from './words'

const radar = (x: number, z: number, limit = 0): Radar => ({ id: `${x},${z}`, x, z, limit })

describe('radars.json', () => {
  it('makes the cameras close together facing the same way one, the highest limit kept', () => {
    const radars = radarsOf([
      [1850.4, -3642.4, 21, 0],
      [1859.3, -3621.2, 30, 60],
      [3192, -501, 90, 0],
      ['bad'],
      [Number.NaN, 1, 0, 0],
    ])
    expect(radars.map(({ id, limit }) => ({ id, limit }))).toEqual([
      { id: '1850,-3642', limit: 60 },
      { id: '3192,-501', limit: 0 },
    ])
    expect(radars[1].facing).toBeCloseTo(0.25)
    expect(radarsOf(null)).toEqual([])
  })

  it('keeps the two cameras of a road, one for each way, apart', () => {
    // Minas Gerais: a camera each side of the road, 18 m apart, facing west and east.
    const radars = radarsOf([
      [988.8, 1708.5, 87, 0],
      [991.9, 1726.0, 261, 0],
    ])
    expect(radars).toHaveLength(2)
  })

  it('learns a radar where a fine was, unless the map has it already', () => {
    const map = radarsOf([[100, 100, 90, 60]])
    expect(knownRadar(map, 110, 100, 0.25)).toBe(true)
    // The same place, the other way: the map's camera doesn't measure it.
    expect(knownRadar(map, 110, 100, 0.75)).toBe(false)
    expect(
      learnedRadars([
        [5, 6, 0.5],
        [Number.NaN, 1, 0],
      ]),
    ).toEqual([{ id: 'fine 5,6', x: 5, z: 6, limit: 0, facing: 0.5 }])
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

describe("a radar's limit", () => {
  it('keeps the limit seen at a radar the map gives none', () => {
    const radars: Radar[] = [
      { id: 'a', x: 0, z: 0, limit: 0 },
      { id: 'b', x: 9, z: 9, limit: 40 },
    ]
    expect(withLimits(radars, { a: 60, b: 80 }).map((r) => r.limit)).toEqual([60, 40])
    expect(learnedRadars([[1, 2, 0.5, 60]])[0].limit).toBe(60)
  })
})

describe('the side of the road', () => {
  const west = 0.25
  // A road along x; westbound traffic keeps to the north (−z) side, eastbound to the south.
  const westbound: Radar = { id: 'w', x: -300, z: -6, limit: 60, facing: 0.24 }
  const eastbound: Radar = { id: 'e', x: -300, z: 6, limit: 60, facing: 0.74 }

  it("warns of the camera facing the truck's way, not the one across the road", () => {
    const truck = { x: 0, z: -2, heading: west }
    expect(radarStraightAhead([eastbound, westbound], truck, 1000)?.radar.id).toBe('w')
    expect(radarStraightAhead([eastbound], truck, 1000)).toBeNull()
    expect(radarStraightAhead([westbound], { x: -600, z: 2, heading: 0.75 }, 1000)).toBeNull()
  })

  it('on a route, by the way the route passes it', () => {
    const route: [number, number][] = [
      [0, -2],
      [-500, -2],
    ]
    expect(radarOnRoute([eastbound, westbound], route, 1000)?.radar.id).toBe('w')
    expect(radarOnRoute([eastbound], route, 1000)).toBeNull()
    expect(headingOf(0, 0, -1, 0)).toBeCloseTo(west)
    expect(headingOf(0, 0, 0, -1)).toBeCloseTo(0)
  })

  it("warns of a camera of either way when its way isn't known", () => {
    const either: Radar = { id: 'x', x: -300, z: 6, limit: 60 }
    expect(radarStraightAhead([either], { x: 0, z: -2, heading: west }, 1000)?.radar.id).toBe('x')
  })
})
