import { describe, expect, it } from 'vitest'
import { arrange, defaultLayout, isDefault, move, PAGE_ROOM } from './homeLayout'

describe('home screen layout', () => {
  it('starts as designed and places every app once', () => {
    for (const device of ['phone', 'ipad'] as const) {
      const layout = arrange(null, device)
      expect(isDefault(layout, device)).toBe(true)
      const all = [...layout.dock, ...layout.pages.flat()]
      expect(new Set(all).size).toBe(all.length)
      layout.pages.forEach((page, p) => expect(page.length).toBeLessThanOrEqual(PAGE_ROOM[device][p]))
    }
  })

  it('drops unknown apps and repeats, and adds new apps where there is room', () => {
    const saved = { pages: [['garage', 'garage', 'nope'], [], []], dock: ['maps'] } as never
    const layout = arrange(saved, 'phone')
    const all = [...layout.dock, ...layout.pages.flat()]
    expect(all.filter((id) => id === 'garage')).toHaveLength(1)
    expect(all).not.toContain('nope')
    expect(new Set(all).size).toBe(Object.keys(defaultLayout('phone').pages.flat().concat(defaultLayout('phone').dock)).length)
    expect(layout.pages[0][0]).toBe('garage')
  })

  it('moves an app lower on its page, and to another page with room', () => {
    const start = arrange(null, 'phone')
    const first = start.pages[2][0]
    const lower = move(start, first, { where: 'page', page: 2, index: 5 }, 'phone')
    expect(lower.pages[2].indexOf(first)).toBe(5)
    expect(lower.pages[2]).toHaveLength(start.pages[2].length)
    const toThird = move(start, 'freight', { where: 'page', page: 2, index: 99 }, 'phone')
    expect(toThird.pages[2].at(-1)).toBe('freight')
    expect(toThird.pages[0]).not.toContain('freight')
  })

  it('trades places when the page or the dock is full', () => {
    const start = arrange(null, 'phone')
    // The first page holds 4 and has 4: the garage takes the truck's place, the truck goes where the garage was.
    const traded = move(start, 'garage', { where: 'page', page: 0, index: 1 }, 'phone')
    expect(traded.pages[0][1]).toBe('garage')
    expect(traded.pages[1]).toContain(start.pages[0][1])
    const docked = move(start, 'garage', { where: 'dock', index: 0 }, 'phone')
    expect(docked.dock[0]).toBe('garage')
    expect(docked.dock).toHaveLength(4)
    expect(docked.pages[1]).toContain('maps')
  })
})
