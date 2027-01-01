// MAXDEV MOBILE — TikTok and in-game phone/iPad notification protocol types.

import type { GameCurrency } from './economy'

/** What the phone's TikTok app asks of TikTok's own site, run by the host under the phone's page
 * (`westplay_host::tiktok::Command`): `show` places it, in the phone's pixels, where the app cuts the page open. */
export type TikTokCommand =
  | { action: 'start' }
  | { action: 'show'; x: number; y: number; width: number; height: number }
  | { action: 'hide' }
  | { action: 'go'; page: TikTokPage }
  | { action: 'back' }
  /** Its videos' volume a step up (1) or down (-1): the phone's side keys. */
  | { action: 'volume'; step: 1 | -1 }
  /** Whether the account's LIVE is watched for the phone's notifications. */
  | { action: 'notifications'; on: boolean }
  /** A made-up follow, to see and hear a notification. */
  | { action: 'testNotification' }


export type TikTokPage = 'forYou' | 'following' | 'explore' | 'live' | 'profile'

/** A notification on the phone: TikTok's (`westplay_host::tiktok::Event`), or the game's and MaxDevMod's
 * (`westplay_host::alerts::Alert`: money in and out, the truck, the job). */
export type PhoneNotification = TikTokNotification | GameNotification

export interface TikTokNotification {
  app: 'tiktok'
  kind: 'follow' | 'gift' | 'share' | 'subscribe'
  /** Who did it, as TikTok shows them. */
  user: string
  /** A gift's name, and how many of it. */
  detail?: string
  count?: number
}

export interface GameNotification {
  /** The app it's of: its icon and name on the banner. */
  app: 'nupay' | 'truck' | 'freight'
  kind: GameNotificationKind
  /** A sum in the game's money (`currency`; an expense negative). */
  amount?: number
  currency?: GameCurrency
  /** A number: the damage's percent, minutes, the fuel's range in km. */
  value?: number
  /** About what: the cargo and where to, the offence, the truck's part. */
  detail?: string
  /** How many of the same, told as one. */
  count?: number
  /** A sum in the pump's own money, cents and all (its sign in `detail`): the fuel owed to the attendant. */
  total?: number
}

export type GameNotificationKind =
  | 'payAttendant'
  | 'delivered'
  | 'cancelled'
  | 'fined'
  | 'toll'
  | 'ferry'
  | 'train'
  | 'fuel'
  | 'shop'
  | 'otherIn'
  | 'otherOut'
  | 'fuelLow'
  | 'damage'
  | 'crash'
  | 'repaired'
  | 'rest'
  | 'restNow'
  | 'jobNew'
  | 'jobDeadline'
  | 'jobLate'
  | 'brakeHot'
  | 'brakeGone'

/** The groups of the game's notifications the phone's Settings turn on and off (`westplay_host::alerts::Group`). */
export const ALERT_GROUPS = ['moneyIn', 'moneyOut', 'fine', 'fuel', 'damage', 'brake', 'rest', 'job'] as const
export type AlertGroup = (typeof ALERT_GROUPS)[number]

