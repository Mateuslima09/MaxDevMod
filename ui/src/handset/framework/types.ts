import type { AppId } from '../icons'
import type { Prefs } from '../prefs'

/** Logical domain categories for MAXDEV MOBILE applications. */
export type MobileAppCategory = 'navigation' | 'media' | 'vehicle' | 'economy' | 'life' | 'social' | 'system'

/** Chrome / header layout mode rendered by the handset shell around an app. */
export type MobileAppChrome =
  /** Standard iOS navigation bar + large title. */
  | 'standard'
  /** Compact bar hosting a scaled in-cabin screen (Maps, YT Music, Spotify). */
  | 'compact'
  /** Standard iOS back bar, while the app renders its own internal header (Nupay, Garage). */
  | 'ownHeader'
  /** Full custom chrome / native web layer underneath (TikTok, YouTube). */
  | 'customChrome'

/** Declarative manifest for any application registered in MAXDEV MOBILE. */
export interface MobileAppManifest {
  readonly id: AppId
  readonly category: MobileAppCategory
  readonly chrome: MobileAppChrome
  readonly supportsIpad: boolean
  readonly supportsRemote: boolean
  /** Optional 3.0 target app family this app evolves into (documentation & roadmap link). */
  readonly maxdev30Family?: 'MAX GPS' | 'MAX Music' | 'MAX Bank' | 'MAX Jobs' | 'MAX Social' | 'MAX Chat'
}

/** Shared context passed to mobile app renderers and future pluggable 3.0 apps. */
export interface MobileAppContext {
  readonly language: 'pt' | 'en'
  readonly prefs: Prefs
  readonly remote: boolean
  readonly isIpad: boolean
  readonly open: (app: AppId) => void
  readonly home: () => void
  readonly onReplayTutorial: () => void
}
