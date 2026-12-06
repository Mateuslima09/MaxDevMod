import type { YouTubeChannel, YouTubePlaylist, YouTubeVideo } from '../../shared/host'
import type { Question } from '../../cabin/apps/youtube/youtube'

/**
 * The YouTube app's plain logic (no React): which question a page asks YouTube, how "more" adds to a list, the
 * light thumbnail for a card, how far a video was watched. Kept apart so it's tested on its own (logic.test.ts).
 */

export type Tab = 'home' | 'subscriptions' | 'upNext' | 'history'

export type BrowseView =
  | { kind: 'tabs' }
  | { kind: 'search'; query: string }
  | { kind: 'channel'; channel: Pick<YouTubeChannel, 'channel' | 'name'> & Partial<YouTubeChannel> }
  | { kind: 'playlist'; playlist: Pick<YouTubePlaylist, 'playlist' | 'title'> & Partial<YouTubePlaylist> }

/** The question for a page's videos (`more`: YouTube's token for the next of them); `null`: the page has none to ask
 * (History and Up next are kept here, and Home and Subscriptions need an account). */
export function questionFor(view: BrowseView, tab: Tab, signedIn: boolean, more?: string): Question | null {
  const extra = more ? { more } : {}
  if (view.kind === 'search') return { action: 'search', query: view.query, ...extra }
  if (view.kind === 'channel') return { action: 'channel', channel: view.channel.channel, ...extra }
  if (view.kind === 'playlist') return { action: 'playlist', playlist: view.playlist.playlist, ...extra }
  if (tab === 'history' || tab === 'upNext' || !signedIn) return null
  return { action: 'feed', which: tab === 'subscriptions' ? 'subscriptions' : 'home', ...extra }
}

/** `added` after `prev`, without the videos `prev` already has (YouTube repeats some across pages). */
export function mergeVideos(prev: readonly YouTubeVideo[], added: readonly YouTubeVideo[]): YouTubeVideo[] {
  const seen = new Set(prev.map((v) => v.video))
  const fresh = added.filter((v) => {
    if (seen.has(v.video)) return false
    seen.add(v.video)
    return true
  })
  return fresh.length ? [...prev, ...fresh] : (prev as YouTubeVideo[])
}

/**
 * The thumbnail a card shows: YouTube's 320×180 one (about 10 KB) in place of the large one the answers carry
 * (up to 720 wide, about 65 KB: measured 2026-12-06), which the phone in the game (340 px wide) and the iPad
 * (560 px, two cards a row) shrink anyway. On the player's own phone (`sharp`: a screen of 2-3x pixels) the
 * 480-wide one. Pictures not YouTube's own video thumbnails stay as they are.
 */
export function lightThumb(url: string | null | undefined, sharp = false): string | null {
  if (!url) return null
  const match = /^https:\/\/i\d?\.ytimg\.com\/(vi|vi_webp)\/([\w-]{6,})\/[\w]+\.(jpg|webp)(\?.*)?$/.exec(url)
  if (!match) return url
  return `https://i.ytimg.com/vi/${match[2]}/${sharp ? 'hqdefault' : 'mqdefault'}.jpg`
}

/** How far a video was watched, 0-1 (0: not known, or barely begun). */
export function watchedFraction(time: number, duration: number): number {
  if (!(duration > 0) || !(time > 5)) return 0
  return Math.min(1, time / duration)
}

/** The qualities as one string (so a component re-renders only when they change, not with every report). */
export function qualitiesKey(qualities: readonly { quality: string; label: string }[] | undefined): string {
  return (qualities ?? []).map((q) => `${q.quality}\u0001${q.label}`).join('\u0002')
}

export function qualitiesFromKey(key: string): { quality: string; label: string }[] {
  if (!key) return []
  return key.split('\u0002').map((part) => {
    const [quality, label] = part.split('\u0001')
    return { quality, label: label ?? '' }
  })
}
