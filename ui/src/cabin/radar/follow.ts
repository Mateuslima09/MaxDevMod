import { create } from 'zustand'
import { speedKmh } from '../../shared/format'
import type { MusicPlayer } from '../apps/musicWithGame'
import { liveRouteProgress } from '../maps/liveMap'
import { languageOf } from '../state/strings'
import { useCabin, useLive } from '../state/store'
import { radarOnRoute, radarStraightAhead, routeAheadOf } from './ahead'
import { duckMusic } from './duck'
import { spokenLimit } from './falas'
import { currentRadars, followMapRadars, learnRadarHere, rememberRadarLimit } from './radars'
import { RADAR_VOLUMES, reachFor, useRadarSettings } from './settings'
import { type Chime, playChime, say } from './sound'
import { isOver, type RadarEvent, START, watch, type WatchState } from './watch'
import { RADAR_WORDS } from './words'

/**
 * The radar warnings while driving: the radar ahead (ahead.ts) looked for a few times a second, the warnings it
 * calls for (watch.ts) said by the chime and the voice (sound.ts, the music turned down meanwhile: duck.ts) and
 * shown on the cab's screen (RadarAlert.tsx, from `useRadarAlert`).
 */

/** The warning on the screen: the radar's limit (km/h, 0 not known), how far it is (metres), whether the truck
 * is over the limit, and whether it's just been passed (the card on its way out). */
export interface RadarAlertShown {
  id: string
  limit: number
  distance: number
  /** How far it was when first warned of (the card's bar runs down from there). */
  from: number
  over: boolean
  passed: boolean
  /** A radar just learned from a fine ("Radar gravado"), not one ahead. */
  saved?: boolean
}

export const useRadarAlert = create<{ shown: RadarAlertShown | null }>()(() => ({ shown: null }))

/** How often the radar ahead is looked for (ms). */
const EVERY_MS = 250
/** How long the card stays once the radar is passed (ms). */
const PASSED_SHOWN_MS = 1500

/** Says (or chimes) what a warning calls for, by the player's choices. */
export function announce(event: RadarEvent, players: readonly MusicPlayer[]): void {
  const settings = useRadarSettings.getState()
  if (settings.mode === 'screen' || event.kind === 'gone') return
  const volume = RADAR_VOLUMES[settings.volume] ?? 1
  const words = RADAR_WORDS[languageOf(useLive.getState().gameLanguage)]
  const chime: Chime =
    event.kind === 'warn' ? (event.over ? 'urge' : 'warn') : event.kind === 'urge' ? 'urge' : 'passed'
  const chimeMs = playChime(chime, volume)
  if (settings.mode !== 'voice' || event.kind === 'passed') return
  const limit = words === RADAR_WORDS.pt ? spokenLimit(event.limit) : event.limit
  const text =
    event.kind === 'warn' ? [words.sayWarn(limit), ...(event.over ? [words.sayOver] : [])] : [words.sayUrge(limit)]
  const backUp = settings.duck ? duckMusic(players) : () => {}
  // After the chime, as a navigation's voice comes in.
  setTimeout(() => {
    if (!say(text, words.voiceLanguages, settings.voice, volume, backUp)) backUp()
  }, chimeMs * 0.6)
}

/** How long "Radar gravado" stays on the screen (ms). */
const SAVED_SHOWN_MS = 3500

/** Tells the player a radar was learned from the fine just given (owner 2026-12-02: "Radar gravado", short so
 * it isn't a bother): the card a moment, and the chime and voice by their choices. */
function savedNotice(limit: number, players: readonly MusicPlayer[]): void {
  const shown = useRadarAlert.getState().shown
  if (shown && !shown.passed) return
  useRadarAlert.setState({
    shown: { id: 'saved', limit, distance: 0, from: 0, over: false, passed: true, saved: true },
  })
  setTimeout(() => useRadarAlert.setState((s) => (s.shown?.id === 'saved' ? { shown: null } : s)), SAVED_SHOWN_MS)
  const settings = useRadarSettings.getState()
  if (settings.mode === 'screen') return
  const volume = RADAR_VOLUMES[settings.volume] ?? 1
  const chimeMs = playChime('passed', volume)
  if (settings.mode !== 'voice') return
  const words = RADAR_WORDS[languageOf(useLive.getState().gameLanguage)]
  const backUp = settings.duck ? duckMusic(players) : () => {}
  setTimeout(() => {
    if (!say(words.saySaved, words.voiceLanguages, settings.voice, volume, backUp)) backUp()
  }, chimeMs * 0.6)
}

/** The radar ahead of the truck now: on the route the map follows, else straight ahead. */
function lookAhead(reach: number) {
  const live = useLive.getState()
  const truck = live.telemetry
  if (!truck) return null
  const radars = currentRadars()
  if (radars.length === 0) return null
  const route = liveRouteProgress()
  if (route) {
    const { spans, progress } = route
    // The truck on the route (the map placed it within a few metres): along it.
    if (progress.distance < 25) {
      const points = routeAheadOf(spans, progress.span, progress.index, [truck.x, truck.z], reach)
      const onRoute = radarOnRoute(radars, points, reach)
      if (onRoute) return onRoute
    }
  }
  return radarStraightAhead(radars, { x: truck.x, z: truck.z, heading: truck.heading }, reach)
}

/** Learns a radar where the game fines the player for speeding at a camera (radars.ts): each new such fine in the
 * wallet's list, the truck where it is then. Returns the function that stops it. */
function learnFromFines(players: readonly MusicPlayer[]): () => void {
  let seen: Set<string> | null = null
  const keyOf = (entry: { at: number; amount: number; detail: string }) => `${entry.at}:${entry.amount}:${entry.detail}`
  const check = () => {
    const live = useLive.getState()
    const fines = (live.wallet?.entries ?? []).filter((entry) => entry.kind === 'fined')
    if (!live.wallet) return
    if (seen === null) {
      // The fines from before: where they were isn't known.
      seen = new Set(fines.map(keyOf))
      return
    }
    for (const fine of fines) {
      const key = keyOf(fine)
      if (seen.has(key)) continue
      seen.add(key)
      const truck = live.telemetry
      if (fine.detail !== 'speeding_camera' || !truck) continue
      const limit = speedKmh(truck.navigationSpeedLimit)
      if (learnRadarHere(truck.x, truck.z, truck.heading, limit)) savedNotice(limit, players)
    }
  }
  check()
  return useLive.subscribe((state, before) => {
    if (state.wallet !== before.wallet) check()
  })
}

/** Watches for radars from now, `players` the cab's music (turned down as the voice speaks). Returns the function
 * that stops it. */
export function followRadars(players: readonly MusicPlayer[]): () => void {
  const stopRadars = followMapRadars()
  const stopLearning = learnFromFines(players)
  let state: WatchState = START
  let hideTimer: ReturnType<typeof setTimeout> | undefined
  const tick = () => {
    const settings = useRadarSettings.getState()
    const live = useLive.getState()
    const telemetry = live.telemetry
    const { power } = useCabin.getState()
    const driving = settings.on && telemetry && !telemetry.paused && !(power.observed && power.phase === 'off')
    if (!driving) {
      state = START
      // (A browser's preview card, radar/preview.ts, stays.)
      const shown = useRadarAlert.getState().shown
      if (shown && shown.id !== 'preview') useRadarAlert.setState({ shown: null })
      return
    }
    const reach = reachFor(settings.distance, telemetry.speed)
    const ahead = lookAhead(reach)
    const speed = speedKmh(telemetry.speed)
    const limit = ahead ? ahead.radar.limit || speedKmh(telemetry.navigationSpeedLimit) : 0
    const result = watch(state, {
      ahead,
      speed,
      limit,
      reach,
      onlyOver: settings.onlyOver,
      urgeOver: settings.urgeOver,
      now: performance.now(),
    })
    state = result.state
    for (const event of result.events) {
      announce(event, players)
      if (event.kind === 'warn') {
        clearTimeout(hideTimer)
        useRadarAlert.setState({
          shown: {
            id: event.id,
            limit,
            distance: event.distance,
            from: event.distance,
            over: event.over,
            passed: false,
          },
        })
      } else if (event.kind === 'passed' || event.kind === 'gone') {
        // Passing it, the game's limit is the radar's own (a radar the map gives none: the road's where it was
        // warned of, which may be another).
        if (event.kind === 'passed') rememberRadarLimit(event.id, speedKmh(telemetry.navigationSpeedLimit))
        const shown = useRadarAlert.getState().shown
        if (shown?.id === event.id) {
          useRadarAlert.setState({ shown: { ...shown, distance: 0, passed: true } })
          clearTimeout(hideTimer)
          hideTimer = setTimeout(
            () => useRadarAlert.setState((s) => (s.shown?.id === event.id ? { shown: null } : s)),
            event.kind === 'passed' ? PASSED_SHOWN_MS : 0,
          )
        }
      }
    }
    // The card follows the radar as it nears.
    const shown = useRadarAlert.getState().shown
    if (shown && !shown.passed && ahead && ahead.radar.id === shown.id) {
      const over = isOver(speed, limit)
      if (
        Math.round(ahead.distance / 10) !== Math.round(shown.distance / 10) ||
        over !== shown.over ||
        limit !== shown.limit
      ) {
        useRadarAlert.setState({ shown: { ...shown, distance: ahead.distance, over, limit } })
      }
    }
  }
  const timer = setInterval(tick, EVERY_MS)
  return () => {
    clearInterval(timer)
    clearTimeout(hideTimer)
    stopRadars()
    stopLearning()
  }
}
