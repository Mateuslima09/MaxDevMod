// MAXDEV MOBILE / MEDIA — Equalizer, Spotify, Apple Music, YouTube Music, YouTube, and Lyrics protocol types.

/** Messages from the cabin page to the host. */
/** The players' tone controls, as a car stereo's: bass, mid and treble, in dB each (`EQUALIZER_MOST` either way;
 * the host's `speakers::Equalizer`). */
export interface Equalizer {
  bass: number
  mid: number
  treble: number
}

export const EQUALIZER_BANDS = ['bass', 'mid', 'treble'] as const satisfies readonly (keyof Equalizer)[]

/** How far each band goes, dB (the host's `Equalizer::MOST`). */
export const EQUALIZER_MOST = 6

export const FLAT: Equalizer = { bass: 0, mid: 0, treble: 0 }

/** The tone as the host may send it: each band a whole number of dB within the range (anything else flat). */
export function toEqualizer(value: unknown): Equalizer {
  const told = (value ?? {}) as Partial<Record<keyof Equalizer, unknown>>
  const band = (db: unknown) =>
    typeof db === 'number' && Number.isFinite(db)
      ? Math.max(-EQUALIZER_MOST, Math.min(EQUALIZER_MOST, Math.round(db)))
      : 0
  return { bass: band(told.bass), mid: band(told.mid), treble: band(told.treble) }
}


/** What the Spotify app asks of Spotify's web player (`westplay_host::spotify::Command`), run hidden by the
 * host: its sign-in, a question (answered with `spotifyAnswer` and the same `id`), and the player's controls
 * (`play` with a context plays it, from `track`; without, it plays on). */
export type SpotifyCommand =
  /** Run (hidden), saying whether it's signed in (the Spotify app opened). */
  | { action: 'start' }
  | { action: 'signIn' }
  | { action: 'signUp' }
  | { action: 'signOut' }
  | { action: 'ask'; id: number; question: SpotifyQuestion }
  | { action: 'play'; context?: string; track?: string }
  | { action: 'pause' }
  | { action: 'next' }
  | { action: 'previous' }
  | { action: 'seek'; seconds: number }
  /** The playing device's volume (Spotify's own), 0 to 100. */
  | { action: 'volume'; percent: number }
  /** The cab's fade, in the page's own player: its volume times `level` (0 to 1; 1, as Spotify has it). */
  | { action: 'fade'; level: number }
  | { action: 'shuffle'; on: boolean }
  | { action: 'repeat'; mode: SpotifyRepeat }
  /** Into Liked Songs or Your Library (`on`), or out of it. */
  | { action: 'save'; uri: string; on: boolean }

export type SpotifyRepeat = 'off' | 'all' | 'one'

/** What a row, a card or a shortcut shows: under its name, a card shows its description (or who it's by), a
 * row what it is and who it's by ("Playlist • Spotify", built in the cab's language). A song as a card (Home's
 * Trending songs) plays from its album (`context`). */
export interface SpotifyItem {
  uri: string
  kind: 'playlist' | 'album' | 'artist' | 'show' | 'liked' | 'track'
  name: string
  /** The playlist's owner, the album's artists, the podcast's publisher, the song's artists ("" for an
   * artist). */
  by: string
  description: string
  /** Liked Songs' count (its row says it in place of an owner). */
  songs?: number
  image: string | null
  /** The cover's own colour (Spotify extracts one for every image): pages and the player are washed in it. */
  color: string
  pinned?: boolean
  downloaded?: boolean
  /** In Your Library (Spotify says, signed in). */
  saved?: boolean
  /** A song's album. */
  context?: string
}

export interface SpotifyArtistName {
  uri: string
  name: string
}

export interface SpotifyTrack {
  uri: string
  name: string
  artists: SpotifyArtistName[]
  album: { uri: string; name: string }
  image: string | null
  color: string
  /** Seconds. */
  duration: number
  explicit: boolean
  /** In Liked Songs (Spotify says, signed in). */
  saved?: boolean
}

/** A playlist's or album's page. */
export interface SpotifyCollection {
  item: SpotifyItem
  description: string
  /** "Spotify", or the album's artist; and an album's year. */
  owner: string
  year: number | null
  tracks: SpotifyTrack[]
  /** Where its songs go on, while there are more than these: asked as the question's `more`. */
  more?: string
}

export interface SpotifyArtist {
  item: SpotifyItem
  listeners: number
  verified: boolean
  popular: SpotifyTrack[]
  releases: SpotifyItem[]
}

/** Home: Spotify's chips (each a facet of Home, its own words), its shortcuts, and its shelves. */
export interface SpotifyHome {
  chips: { id: string; label: string }[]
  shortcuts: SpotifyItem[]
  /** Its shelves; `recent`: Spotify's Recently played. */
  sections: { title: string; items: SpotifyItem[]; recent?: boolean }[]
}

export interface SpotifyCategory {
  name: string
  color: string
  /** A cover leaning in its corner, as Spotify's tiles have. */
  cover: SpotifyItem | null
}

export interface SpotifyResults {
  top: SpotifyItem | null
  /** The top result when it's a song. */
  topTrack: SpotifyTrack | null
  tracks: SpotifyTrack[]
  artists: SpotifyItem[]
  playlists: SpotifyItem[]
  albums: SpotifyItem[]
}

/** What the Spotify app asks Spotify: Home (a facet of it, `''` for all; the player's own signed in,
 * Spotify's public one otherwise), Your Library, Browse all, a search, a playlist's or album's page, an
 * artist's. */
export type SpotifyQuestion =
  | { ask: 'home'; facet: string; signedIn: boolean }
  | { ask: 'lyrics'; uri: string }
  | { ask: 'library' }
  | { ask: 'browse' }
  | { ask: 'search'; query: string }
  | { ask: 'collection'; uri: string; more?: string }
  | { ask: 'artist'; uri: string }

/** Each question's answer, by the question. */
export interface SpotifyAnswers {
  home: SpotifyHome
  library: SpotifyItem[]
  browse: SpotifyCategory[]
  search: SpotifyResults
  collection: SpotifyCollection
  artist: SpotifyArtist
  lyrics: Lyrics
}

/** What Spotify plays: the song, where it plays from, how far (seconds, as the host said it), the options,
 * and the songs to come. */
export interface SpotifyPlayback {
  track: SpotifyTrack | null
  context: { uri: string; name: string; kind: SpotifyItem['kind'] } | null
  playing: boolean
  position: number
  duration: number
  shuffle: boolean
  repeat: SpotifyRepeat
  /** The playing device's volume, 0 to 1 (`null`: none Spotify can set). */
  volume: number | null
  /** Playing on WestPlay's own device, not another of the account's (a phone); missing: taken as here. */
  here?: boolean
  next: SpotifyTrack[]
}

/** What the Music app asks of Apple Music's web player (`westplay_host::apple_music::Command`), run hidden by
 * the host: its sign-in (MusicKit's own window, on the PC), a question (answered with `appleMusicAnswer` and
 * the same `id`), and the player's controls. Ids are Apple Music's type and its own id: `albums:1440…`. */
export type AppleMusicCommand =
  /** Run (hidden), saying whether it's signed in (the Music app opened). */
  | { action: 'start' }
  | { action: 'signIn' }
  | { action: 'signOut' }
  | { action: 'ask'; id: number; question: AppleMusicQuestion }
  /** An album, playlist, station, artist or song (`id`), or a list of songs (`songs`), from `index`; with
   * neither, play on. */
  | { action: 'play'; id?: string; songs?: string[]; index?: number; shuffle?: boolean }
  | { action: 'pause' }
  | { action: 'next' }
  | { action: 'previous' }
  | { action: 'seek'; seconds: number }
  | { action: 'volume'; percent: number }
  | { action: 'shuffle'; on: boolean }
  | { action: 'repeat'; mode: AppleMusicRepeat }
  /** A song of the queue, `offset` songs on. */
  | { action: 'jump'; offset: number }
  | { action: 'favorite'; id: string; on: boolean }
  | { action: 'add'; id: string }

export type AppleMusicRepeat = 'off' | 'all' | 'one'
export type AppleMusicShelf = 'recent' | 'playlists' | 'artists' | 'albums' | 'songs'

/** A card or row: what it is, its name, who it's by (an album's artist, a playlist's curator, a station's
 * tagline), Apple's editors' note, its cover (and a wide picture, Apple's editors' own) and the cover's
 * colour. */
export interface AppleMusicItem {
  id: string
  /** A folder: of the Library's playlists. */
  kind: 'album' | 'playlist' | 'artist' | 'station' | 'song' | 'curator' | 'folder'
  name: string
  by: string
  note: string
  image: string | null
  wide: string | null
  color: string
  explicit: boolean
  /** A live station (Apple Music 1…). */
  live: boolean
  /** A big card's label ("UPDATED PLAYLIST"). */
  label?: string
  /** A favourite (the Library's lists say). */
  favorite?: boolean
}

export interface AppleMusicTrack {
  id: string
  name: string
  artist: string
  album: string
  albumId: string | null
  artistId: string | null
  image: string | null
  color: string
  /** Seconds. */
  duration: number
  explicit: boolean
  /** Its number on its album. */
  number: number | null
  /** A favourite (Apple Music says, signed in, for the song playing). */
  favorite?: boolean
}

export interface AppleMusicSection {
  title: string
  /** Big cards with the editors' pictures, a shelf of covers, what was played lately, or songs. */
  style: 'hero' | 'shelf' | 'recent' | 'songs'
  items: AppleMusicItem[]
  songs: AppleMusicTrack[]
}

/** Home, New, Radio or a category's page. */
export interface AppleMusicPage {
  sections: AppleMusicSection[]
}

export interface AppleMusicCollection {
  item: AppleMusicItem
  description: string
  genre: string
  year: number | null
  tracks: AppleMusicTrack[]
}

export interface AppleMusicArtist {
  item: AppleMusicItem
  top: AppleMusicTrack[]
  sections: AppleMusicSection[]
}

export interface AppleMusicResults {
  top: AppleMusicItem[]
  songs: AppleMusicTrack[]
  artists: AppleMusicItem[]
  albums: AppleMusicItem[]
  playlists: AppleMusicItem[]
  stations: AppleMusicItem[]
}

export interface AppleMusicLibrary {
  items: AppleMusicItem[]
  songs: AppleMusicTrack[]
  /** The sorts the list has (Apple Music's own, named in the cab's language; a playlist's unnamed: the cab
   * names them), and the one it's in. */
  sorts: { id: string; label: string }[]
  sort: string | null
}

/** What the Music app asks Apple Music: Home (signed in), New, Radio, Search's categories, a category's page,
 * a search, an album's or playlist's page, an artist's, a list of the Library. */
export type AppleMusicQuestion =
  | { ask: 'home' }
  | { ask: 'new' }
  | { ask: 'radio' }
  | { ask: 'browse' }
  | { ask: 'curator'; id: string }
  | { ask: 'search'; query: string }
  | { ask: 'collection'; id: string }
  | { ask: 'artist'; id: string }
  | { ask: 'library'; shelf: AppleMusicShelf; sort?: string; folder?: string; language?: 'en' | 'pt' | 'tr' }
  | { ask: 'lyrics'; id: string }

export interface AppleMusicAnswers {
  home: AppleMusicPage
  new: AppleMusicPage
  radio: AppleMusicPage
  browse: AppleMusicItem[]
  curator: AppleMusicPage
  search: AppleMusicResults
  collection: AppleMusicCollection
  artist: AppleMusicArtist
  library: AppleMusicLibrary
  lyrics: Lyrics
}

/** A song's words, as Apple Music and Spotify answer them (`westplay_host::lyrics::Lyrics`): line by line with
 * when each is sung (`synced`; seconds, `end` 0: until the next), where a stanza starts, where they're from
 * (Spotify's provider, Apple Music's songwriters), Spotify's colours for them, and whether they're written
 * right to left. No lines: no words for the song. */
export interface Lyrics {
  synced: boolean
  lines: { start: number; end: number; text: string; stanza?: boolean }[]
  provider?: string
  writers?: string[]
  colors?: { background: string; text: string; highlight: string }
  rtl?: boolean
}

/** What Apple Music plays: the song, where from (as the app asked for it), how far (seconds), whether it's
 * the song's 90-second preview (signed out, or no subscription), the options, the volume and what's next. */
export interface AppleMusicPlayback {
  track: AppleMusicTrack | null
  context: { id: string; name: string; kind: AppleMusicItem['kind'] } | null
  playing: boolean
  /** Playing as asked, its sound not come yet (loading, waiting for its stream, seeking): its time still. */
  loading?: boolean
  position: number
  duration: number
  preview: boolean
  shuffle: boolean
  repeat: AppleMusicRepeat
  /** The page's player's volume, 0 to 1. */
  volume: number | null
  next: AppleMusicTrack[]
}

/** What the YouTube Music app asks of YouTube Music's web player (`westplay_host::youtube_music::Command`), run
 * hidden by the host: its sign-in (Google's, YouTube's own: they share it), a question (answered with
 * `youtubeMusicAnswer` and the same `id`), the language it answers in, and the player's controls (`play` with
 * `watch` plays it; without, it plays on). */
export type YouTubeMusicCommand =
  | { action: 'start' }
  | { action: 'signIn' }
  | { action: 'signOut' }
  | { action: 'ask'; id: number; question: YouTubeMusicQuestion }
  | { action: 'language'; code: 'en' | 'pt' | 'tr' }
  | { action: 'play'; watch?: YouTubeMusicWatch }
  | { action: 'pause' }
  | { action: 'next' }
  | { action: 'previous' }
  | { action: 'seek'; seconds: number }
  | { action: 'volume'; percent: number }
  | { action: 'shuffle'; on: boolean }
  | { action: 'repeat'; mode: YouTubeMusicRepeat }
  /** The queue's song at `index` (its place in the whole queue). */
  | { action: 'jump'; index: number }
  | { action: 'like'; video: string; like: YouTubeMusicRating }
  /** A song into the queue: right after the one playing (`next`), or at its end. */
  | { action: 'queue'; video: string; next: boolean }
  /** An album or playlist (its playlist id) saved to the Library, or taken out. */
  | { action: 'save'; playlist: string; on: boolean }
  /** The Song/Video switch: the music video's picture (`true`), or the song. */
  | { action: 'video'; on: boolean }
  /** The music video's picture placed at this rectangle of the frame (pixels), under the page; or none. */
  | { action: 'show'; x: number; y: number; width: number; height: number }
  | { action: 'hide' }

export type YouTubeMusicRepeat = 'off' | 'all' | 'one'
export type YouTubeMusicRating = 'like' | 'dislike' | 'none'
export type YouTubeMusicShelf = 'playlists' | 'songs' | 'albums' | 'artists' | 'subscriptions' | 'history'
export type YouTubeMusicKind =
  'song' | 'video' | 'episode' | 'album' | 'playlist' | 'artist' | 'channel' | 'podcast' | 'mood'

/** Playing something: a song (`video`), from a list (`playlist`, at `index`), with YouTube's own `params` (a
 * radio, a shuffle), as YouTube Music's answers give them. */
export interface YouTubeMusicWatch {
  video?: string
  playlist?: string
  params?: string
  index?: number
}

/** A page of YouTube Music's: its id, and its params (a mood's, a chart's). */
export interface YouTubeMusicBrowse {
  id: string
  params?: string
}

/** A card or a row: what it is, its title and YouTube Music's own line under it, its picture, its page,
 * playing it, a song's id, artist and album pages and length, a mood's colour, its place (a number). */
export interface YouTubeMusicItem {
  kind: YouTubeMusicKind
  title: string
  subtitle: string
  image?: string
  browse?: YouTubeMusicBrowse
  play?: YouTubeMusicWatch
  video?: string
  artist?: YouTubeMusicBrowse
  album?: YouTubeMusicBrowse
  duration?: string
  explicit?: boolean
  color?: string
  rank?: string
}

/** Square covers side by side; songs in columns of four (Quick picks); songs one under another; mood
 * buttons, all of them or in rows side by side; words. */
export type YouTubeMusicStyle = 'shelf' | 'columns' | 'songs' | 'moods' | 'moodRows' | 'about'

export interface YouTubeMusicSection {
  title: string
  strapline?: string
  style: YouTubeMusicStyle
  items: YouTubeMusicItem[]
  text?: string
  more?: YouTubeMusicBrowse
}

export interface YouTubeMusicChip {
  label: string
  params?: string
  selected?: boolean
}

/** Home, Explore, a page, a song's Related, the Library's: its choices, shelves and the token for more. */
export interface YouTubeMusicPage {
  title?: string
  /** The picture YouTube Music shows behind its top (Home's, as its mood is). */
  background?: string
  chips: YouTubeMusicChip[]
  sections: YouTubeMusicSection[]
  more?: string
}

export interface YouTubeMusicCollection {
  kind: 'album' | 'playlist'
  title: string
  subtitle: string
  second: string
  by: string
  byPage?: YouTubeMusicBrowse
  image?: string
  description: string
  play?: YouTubeMusicWatch
  shuffle?: YouTubeMusicWatch
  radio?: YouTubeMusicWatch
  playlist?: string
  saved?: boolean
  tracks: YouTubeMusicItem[]
  sections: YouTubeMusicSection[]
  more?: string
}

export interface YouTubeMusicArtist {
  name: string
  description: string
  image?: string
  subscribers: string
  shuffle?: YouTubeMusicWatch
  radio?: YouTubeMusicWatch
  sections: YouTubeMusicSection[]
}

export interface YouTubeMusicResults {
  top?: YouTubeMusicItem
  topSongs: YouTubeMusicItem[]
  chips: YouTubeMusicChip[]
  items: YouTubeMusicItem[]
  more?: string
}

export interface YouTubeMusicSuggestions {
  texts: string[]
  items: YouTubeMusicItem[]
}

export interface YouTubeMusicLyrics {
  text: string
  source: string
}

export type YouTubeMusicQuestion =
  | { ask: 'home'; chip?: string; more?: string }
  | { ask: 'explore' }
  | { ask: 'browse'; page: YouTubeMusicBrowse }
  | { ask: 'search'; query: string; filter?: string; more?: string }
  | { ask: 'suggest'; query: string }
  | { ask: 'collection'; id: string; more?: string }
  | { ask: 'artist'; id: string }
  | { ask: 'library'; shelf: YouTubeMusicShelf }
  | { ask: 'lyrics'; video: string }
  | { ask: 'related'; video: string }

export interface YouTubeMusicAnswers {
  home: YouTubeMusicPage
  explore: YouTubeMusicPage
  browse: YouTubeMusicPage
  search: YouTubeMusicResults
  suggest: YouTubeMusicSuggestions
  collection: YouTubeMusicCollection
  artist: YouTubeMusicArtist
  library: YouTubeMusicPage
  lyrics: YouTubeMusicLyrics
  related: YouTubeMusicPage
}

/** The song playing: its id, title, artists (and their page), album (and its page), cover, length, kind, like,
 * and whether it has a music video to show. */
export interface YouTubeMusicTrack {
  video: string
  title: string
  artists: string
  artist?: YouTubeMusicBrowse
  album: string
  albumPage?: YouTubeMusicBrowse
  image?: string
  duration: number
  kind: YouTubeMusicKind
  like: YouTubeMusicRating
  hasVideo: boolean
}

/** What YouTube Music plays: the song, playing (and waiting for its sound), how far, the options, the volume,
 * the Song/Video switch, the queue around the song (`queue` from the whole queue's `start`; `index`: the
 * song's place in the whole queue), what it plays from, and whether an ad plays. */
export interface YouTubeMusicPlayback {
  track: YouTubeMusicTrack
  playing: boolean
  loading: boolean
  position: number
  duration: number
  shuffle: boolean
  repeat: YouTubeMusicRepeat
  volume: number | null
  video: boolean
  queue: YouTubeMusicItem[]
  start: number
  index: number
  from: string
  ad: boolean
}

/** What the YouTube app asks of YouTube's player (hidden, under the page) or of YouTube (`westplay_host::
 * youtube::Command`). `show` places the video, in the frame's pixels. */
export type YouTubeCommand =
  | { action: 'load'; video: string; start?: number }
  | { action: 'play' }
  | { action: 'pause' }
  | { action: 'seek'; seconds: number }
  | { action: 'volume'; percent: number }
  | { action: 'captions'; track: string | null }
  | { action: 'quality'; quality: string }
  | { action: 'rate'; rate: number }
  | { action: 'audioTrack'; id: string }
  | { action: 'stableVolume'; on: boolean }
  | { action: 'voiceBoost'; on: boolean }
  | { action: 'show'; x: number; y: number; width: number; height: number; crop?: boolean }
  | { action: 'hide' }
  | { action: 'close' }
  | { action: 'language'; code: string }
  | { action: 'search'; id: number; query: string; more?: string; filter?: 'channels' | 'playlists' }
  | { action: 'playlist'; id: number; playlist: string; more?: string }
  | { action: 'channel'; id: number; channel: string; more?: string }
  | { action: 'subscribe'; id: number; channel: string; on: boolean }
  | { action: 'suggest'; id: number; query: string }
  | { action: 'related'; id: number; video: string; music?: boolean }
  | { action: 'feed'; id: number; which: 'home' | 'subscriptions'; more?: string }
  | { action: 'signIn' }
  | { action: 'signOut' }

/** How YouTube's player plays. `state`: -1 unstarted, 0 ended, 1 playing, 2 paused, 3 buffering, 5 cued. */
export interface YouTubeState {
  video: string | null
  title: string
  author: string
  live: boolean
  state: number
  /** Seconds. */
  time: number
  duration: number
  volume: number
  ad: boolean
  /** The video's captions (YouTube's id for each: `.en`, `a.en` automatic) and the one shown (`null`: none). */
  captions: { track: string; name: string }[]
  caption: string | null
  /** The qualities the video has, best first (`hd1080`, "1080p60"); the one chosen (`auto`: YouTube's own
   * choice), and the one playing ("720p"). */
  qualities: { quality: string; label: string }[]
  quality: string
  qualityLabel: string
  /** The speeds it can play at and the one it plays at; its audio tracks (none: only its own) and the one
   * playing; YouTube's Stable volume and Voice boost (`null`: the video doesn't offer it). */
  rates: number[]
  rate: number
  audioTracks: { id: string; name: string; original: boolean }[]
  audioTrack: string | null
  stableVolume: boolean | null
  voiceBoost: boolean | null
}

/** A video as the YouTube app lists it; its texts are YouTube's own, in the cabin's language. */
export interface YouTubeVideo {
  video: string
  title: string
  channel: string
  avatar: string | null
  thumbnail: string | null
  /** "13:34"; empty for a live video. */
  duration: string
  /** "17K", "14 Mn" */
  views: string
  /** "2 days ago" */
  age: string
  live: boolean
  /** Its channel's id, to open the channel (absent: not known). */
  channelId?: string
}

/** A channel; its texts are YouTube's ("@LofiGirl", "15.8M subscribers", "468 videos"). */
export interface YouTubeChannel {
  channel: string
  name: string
  avatar: string | null
  banner: string | null
  handle: string
  subscribers: string
  videos: string
  /** Whether the signed-in player is subscribed (`null`: not signed in, or not known). */
  subscribed?: boolean | null
}

/** A playlist; its texts are YouTube's ("13 videos", "2M views"). In a search, `after`: how many of the
 * search's videos come before it. */
export interface YouTubePlaylist {
  playlist: string
  title: string
  channel: string
  channelId?: string
  thumbnail: string | null
  count: string
  views: string
  after: number
}

/** YouTube's answer: videos (and the token for more), suggestions, or that it didn't answer. */
export interface YouTubeAnswer {
  videos?: YouTubeVideo[]
  more?: string | null
  suggestions?: string[]
  /** Channels a search found; the channel a channel's page is. */
  channels?: YouTubeChannel[]
  channel?: YouTubeChannel | null
  /** Playlists a search found; the playlist a playlist's page is. */
  playlists?: YouTubePlaylist[]
  playlist?: YouTubePlaylist | null
  /** True when `related` detected music and built a pure-music Mix queue. */
  music?: boolean
  failed?: boolean
}

