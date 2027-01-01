import { describe, expect, it } from 'vitest'
import { hoursOf, keyName, LEVEL_CUSTOM, toneOf, withHours } from './levels'

const custom = { hunger: 20, thirst: 10, sleep: 30, bathroom: 6, stress: 9 }

describe('the needs', () => {
  it('shows the preset hours, or the player’s own', () => {
    expect(hoursOf({ level: 2, custom })).toEqual({ hunger: 12, thirst: 8, sleep: 16, bathroom: 9, stress: 10 })
    expect(hoursOf({ level: LEVEL_CUSTOM, custom })).toEqual(custom)
  })

  it('makes it Personalizado when a slider moves, the others as the preset had them', () => {
    expect(withHours({ level: 3, custom }, { sleep: 20 })).toEqual({
      level: LEVEL_CUSTOM,
      custom: { hunger: 7, thirst: 5, sleep: 20, bathroom: 6, stress: 6 },
    })
  })

  it('colours the rings as the game does', () => {
    expect([100, 31, 30, 16, 15, 0].map(toneOf)).toEqual(['ok', 'ok', 'low', 'low', 'critical', 'critical'])
  })

  it('names the keys it knows', () => {
    expect(keyName(0x38, 0xa4, true)).toBe('Alt + 8')
    expect(keyName(0x77, null, true)).toBe('F8')
    expect(keyName(0xba, null, true)).toBeNull()
  })
})
