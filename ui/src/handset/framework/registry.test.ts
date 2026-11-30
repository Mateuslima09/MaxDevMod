import { describe, expect, it } from 'vitest'
import {
  IPAD_DOCK,
  IPAD_PAGE_ONE,
  IPAD_PAGE_TWO,
  IPHONE_DOCK,
  IPHONE_PAGE_ONE,
  IPHONE_PAGE_THREE,
  IPHONE_PAGE_TWO,
  MOBILE_APPS,
  getAppManifest,
  hasCustomChrome,
  hasOwnHeader,
  isCompactApp,
  listAppsByCategory,
} from './registry'

describe('MAXDEV MOBILE AppRegistry', () => {
  it('registers all 21 current handset apps with valid manifests', () => {
    const ids = Object.keys(MOBILE_APPS)
    expect(ids).toHaveLength(21)
    for (const id of ids) {
      const manifest = getAppManifest(id as keyof typeof MOBILE_APPS)
      expect(manifest.id).toBe(id)
    }
  })

  it('covers every app placed on iPhone and iPad docks and pages', () => {
    const iphoneAll = [...IPHONE_DOCK, ...IPHONE_PAGE_ONE, ...IPHONE_PAGE_TWO, ...IPHONE_PAGE_THREE]
    const ipadAll = [...IPAD_DOCK, ...IPAD_PAGE_ONE, ...IPAD_PAGE_TWO]
    for (const id of [...iphoneAll, ...ipadAll]) {
      expect(MOBILE_APPS[id]).toBeDefined()
    }
    expect(new Set(iphoneAll).size).toBe(21)
  })

  it('preserves exact chrome rules for compact, own-header, and custom-chrome apps', () => {
    expect(isCompactApp('maps')).toBe(true)
    expect(isCompactApp('youtubeMusic')).toBe(true)
    expect(isCompactApp('spotify')).toBe(true)
    expect(isCompactApp('nupay')).toBe(false)
    expect(isCompactApp(null)).toBe(false)

    expect(hasOwnHeader('nupay')).toBe(true)
    expect(hasOwnHeader('garage')).toBe(true)
    expect(hasOwnHeader('settings')).toBe(false)

    expect(hasCustomChrome('youtube', false)).toBe(true)
    expect(hasCustomChrome('youtube', true)).toBe(true)
    expect(hasCustomChrome('tiktok', false)).toBe(true)
    expect(hasCustomChrome('tiktok', true)).toBe(false)
    expect(hasCustomChrome('settings', false)).toBe(false)
  })

  it('filters apps cleanly by domain category', () => {
    const economyIds = listAppsByCategory('economy').map((a) => a.id)
    expect(economyIds).toEqual(expect.arrayContaining(['nupay', 'jobMarket', 'garage', 'freight']))
  })
})
