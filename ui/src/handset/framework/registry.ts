import type { AppId } from '../icons'
import type { MobileAppCategory, MobileAppManifest } from './types'

/**
 * MAXDEV MOBILE — Declarative Application Registry.
 *
 * Centralizes metadata, chrome rules, and home-screen placement for all 23 current apps so adding
 * MAXDEV MOD 3.0 apps (MAX Social, MAX Chat, MAX GPS, MAX Bank, MAX Music, MAX Jobs) does not require
 * scattering hardcoded conditionals across `HandsetApp.tsx` and `Home.tsx`.
 */
export const MOBILE_APPS: Record<AppId, MobileAppManifest> = {
  maps: {
    id: 'maps',
    category: 'navigation',
    chrome: 'compact',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX GPS',
  },
  music: {
    id: 'music',
    category: 'media',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Music',
  },
  youtubeMusic: {
    id: 'youtubeMusic',
    category: 'media',
    chrome: 'compact',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Music',
  },
  spotify: {
    id: 'spotify',
    category: 'media',
    chrome: 'compact',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Music',
  },
  youtube: {
    id: 'youtube',
    category: 'media',
    chrome: 'customChrome',
    supportsIpad: true,
    supportsRemote: true,
  },
  tiktok: {
    id: 'tiktok',
    category: 'social',
    chrome: 'customChrome',
    supportsIpad: true,
    supportsRemote: false,
    maxdev30Family: 'MAX Social',
  },
  nupay: {
    id: 'nupay',
    category: 'economy',
    chrome: 'ownHeader',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Bank',
  },
  jobMarket: {
    id: 'jobMarket',
    category: 'economy',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Jobs',
  },
  garage: {
    id: 'garage',
    category: 'economy',
    chrome: 'ownHeader',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Jobs',
  },
  freight: {
    id: 'freight',
    category: 'economy',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
    maxdev30Family: 'MAX Jobs',
  },
  character: {
    id: 'character',
    category: 'life',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  truck: {
    id: 'truck',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  commands: {
    id: 'commands',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  services: {
    id: 'services',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  suspension: {
    id: 'suspension',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  camera: {
    id: 'camera',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  floatScreen: {
    id: 'floatScreen',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  airHose: {
    id: 'airHose',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  radioPx: {
    id: 'radioPx',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  brakes: {
    id: 'brakes',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  gears: {
    id: 'gears',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  needs: {
    id: 'needs',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  fuel: {
    id: 'fuel',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  hotel: {
    id: 'hotel',
    category: 'life',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  lights: {
    id: 'lights',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
  photoCamera: {
    id: 'photoCamera',
    category: 'life',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: false,
  },
  gallery: {
    id: 'gallery',
    category: 'life',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: false,
  },
  cnh: {
    id: 'cnh',
    category: 'life',
    chrome: 'ownHeader',
    supportsIpad: true,
    supportsRemote: true,
  },
  central: {
    id: 'central',
    category: 'vehicle',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: false,
  },
  phone: {
    id: 'phone',
    category: 'life',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: false,
  },
  settings: {
    id: 'settings',
    category: 'system',
    chrome: 'standard',
    supportsIpad: true,
    supportsRemote: true,
  },
}

/** Default iPhone home-screen layout (dock + 3 pages), preserving exact v2.5.3 order. */
export const IPHONE_DOCK: readonly AppId[] = ['maps', 'music', 'youtubeMusic', 'spotify']
export const IPHONE_PAGE_ONE: readonly AppId[] = ['freight', 'truck', 'commands', 'settings']
export const IPHONE_PAGE_TWO: readonly AppId[] = [
  'jobMarket',
  'garage',
  'youtube',
  'nupay',
  'services',
  'character',
  'tiktok',
  'suspension',
]
export const IPHONE_PAGE_THREE: readonly AppId[] = [
  'camera',
  'floatScreen',
  'airHose',
  'radioPx',
  'brakes',
  'gears',
  'needs',
  'fuel',
  'hotel',
  'lights',
  'photoCamera',
  'gallery',
  'cnh',
  'central',
  'phone',
]

/** Default iPadOS home-screen layout (dock + 2 pages), preserving exact v2.5.3 order. */
export const IPAD_DOCK: readonly AppId[] = ['maps', 'youtube', 'youtubeMusic', 'spotify', 'jobMarket', 'settings']
export const IPAD_PAGE_ONE: readonly AppId[] = [
  'jobMarket',
  'garage',
  'youtube',
  'tiktok',
  'nupay',
  'freight',
  'truck',
  'commands',
  'services',
  'needs',
  'fuel',
  'hotel',
  'settings',
]
export const IPAD_PAGE_TWO: readonly AppId[] = [
  'character',
  'music',
  'suspension',
  'camera',
  'floatScreen',
  'airHose',
  'radioPx',
  'brakes',
  'gears',
  'lights',
  'photoCamera',
  'gallery',
  'cnh',
  'central',
  'phone',
]

export function getAppManifest(id: AppId): MobileAppManifest {
  return MOBILE_APPS[id]
}

export function isCompactApp(id: AppId | null): boolean {
  return id !== null && MOBILE_APPS[id].chrome === 'compact'
}

export function hasOwnHeader(id: AppId): boolean {
  const chrome = MOBILE_APPS[id].chrome
  return chrome === 'ownHeader' || chrome === 'customChrome'
}

export function hasCustomChrome(id: AppId | null, remote: boolean): boolean {
  if (id === null) return false
  if (id === 'tiktok') return !remote
  return MOBILE_APPS[id].chrome === 'customChrome'
}

export function listAppsByCategory(category: MobileAppCategory): MobileAppManifest[] {
  return Object.values(MOBILE_APPS).filter((manifest) => manifest.category === category)
}
