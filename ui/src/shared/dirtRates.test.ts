import { describe, expect, it } from 'vitest'
import { LEVEL_CUSTOM, PRESETS, REALISTIC, factor, mudAfterText, paceText, ratesAt, withStep } from './dirtRates'

describe('dirt rates', () => {
  it('shows the preset chosen, or Personalizado\'s own', () => {
    const custom = { ...REALISTIC, mud: 9, mudAfterMin: 30 }
    expect(ratesAt(1, custom)).toEqual(PRESETS[1])
    expect(ratesAt(LEVEL_CUSTOM, custom)).toBe(custom)
    expect(ratesAt(0, custom)).toEqual(REALISTIC)
  })

  it('a slider moved keeps the others and stays in range', () => {
    const moved = withStep(PRESETS[3], 'earthDry', 40)
    expect(moved.earthDry).toBe(18)
    expect(moved.mud).toBe(PRESETS[3].mud)
    expect(withStep(REALISTIC, 'mudAfterMin', -5).mudAfterMin).toBe(0)
    expect(withStep(REALISTIC, 'asphaltWet', -2.6).asphaltWet).toBe(-3)
  })

  it('the presets keep the old levels\' pace (0.12, 0.65, 3.0 against 0.28)', () => {
    expect(0.28 * factor(PRESETS[1].earthDry)).toBeCloseTo(0.12, 1)
    expect(0.28 * factor(PRESETS[3].earthDry)).toBeCloseTo(0.65, 1)
    expect(0.28 * factor(PRESETS[4].earthDry) / 3).toBeCloseTo(1, 1)
  })

  it('says the pace and the minutes plainly', () => {
    expect(paceText(0, true)).toBe('×1 · Realista')
    expect(paceText(5, true)).toBe('×2,0')
    expect(paceText(-10, false)).toBe('×0.3')
    expect(mudAfterText(0, true)).toBe('Seca quando a chuva para')
    expect(mudAfterText(90, true)).toBe('1 h 30 min no relógio do jogo')
    expect(mudAfterText(45, true)).toBe('45 min no relógio do jogo')
  })
})
