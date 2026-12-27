import { lazy } from 'react'

/*
 * The phone's heavy parts, loaded only once opened (owner 2026-11-03: "it opens stalling, the whole phone"): the
 * map (its engine, over a megabyte of script) and the cab's music apps, with their keyboard. Loaded with the page,
 * the phone's report showed it held for most of a second at a time for its first seconds.
 */

export const MapView = lazy(() => import('../cabin/dashboard/MapView').then((m) => ({ default: m.MapView })))

// The map of a job's way (the job market's detail): the same engine.
export const JobRouteMap = lazy(() => import('../cabin/maps/JobRouteMap').then((m) => ({ default: m.JobRouteMap })))

export const YouTubeMusicApp = lazy(() =>
  import('../cabin/apps/youtubeMusic/YouTubeMusicApp').then((m) => ({ default: m.YouTubeMusicApp })),
)

export const SpotifyApp = lazy(() =>
  import('../cabin/apps/spotify/SpotifyApp').then((m) => ({ default: m.SpotifyApp })),
)

export const Keyboard = lazy(() => import('../cabin/keyboard/Keyboard').then((m) => ({ default: m.Keyboard })))

// YouTube (its look, its own font): loaded as it's first opened.
export const YouTubeApp = lazy(() => import('./youtube/YouTubeApp').then((m) => ({ default: m.IpadYouTubeApp })))

// Backpack & Cabin Glovebox: loaded as it's first opened.
export const BackpackApp = lazy(() => import('./backpack/BackpackApp').then((m) => ({ default: m.BackpackApp })))

// CNH Digital (exam, CNH card, CRV, fines): loaded as it's first opened.
export const CnhApp = lazy(() => import('./cnh/CnhApp').then((m) => ({ default: m.CnhApp })))
