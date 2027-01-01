import { create } from 'zustand'
import type { ItemId } from '../../handset/backpack/items'
import { REALISTIC as REALISTIC_DIRT, type DirtRates } from '../../shared/dirtRates'
import { receiveGallery, receiveGalleryUsed, receivePhotoTaken } from './gallery'
import { isAbertura, useAbertura } from '../boot/abertura/escolha'
import { createJSONStorage, persist } from 'zustand/middleware'
import { applyPhoneFit, fitKey, readFit, useShownFit } from './screenFit'
import {
  type Equalizer,
  FLAT,
  type FuelBill,
  type HostMessage,
  type PhoneNotification,
  type GameWeather,
  hasTruck,
  type JobInfo,
  type GameCurrency,
  type WalletEntry,
  IS_DEMO,
  type KeybindAction,
  isInHost,
  isPhonePage,
  postToHost,
  type ScreenResolution,
  subscribeHostMessages,
  type Telemetry,
  toEqualizer,
  type TruckInfo,
  type VirtualMirrors,
  type LowFront,
  type BrakeFadeLevel,
  type BrakeHudCorner,
  type BrakeHudLayout,
  type BrakeHudSize,
  type CursorSize,
  type AudioOutput,
  type Damping,
  type GearHudSettings,
  type NeedsSettings,
  type HeadlightSettings,
  type ShifterKind,
  type PendingLoan,
  type WalletLoan,
  type WalletLoanOffer,
} from '../../shared/host'
import type { Maneuver, TurnKind } from '../maps/guidance'
import {
  receiveAnswer as receiveAppleMusicAnswer,
  receivePlayback as receiveAppleMusicPlayback,
  useAppleMusic,
} from '../apps/music/appleMusic'
import {
  receiveAnswer as receiveSpotifyAnswer,
  receivePlayback,
  receiveState as receiveSpotifyState,
} from '../apps/spotify/spotify'
import { receiveAnswer, receiveState, useYouTube } from '../apps/youtube/youtube'
import {
  receiveAnswer as receiveYouTubeMusicAnswer,
  receivePlayback as receiveYouTubeMusicPlayback,
  receiveState as receiveYouTubeMusicState,
} from '../apps/youtubeMusic/youtubeMusic'
import { useKeyboard } from '../keyboard/store'
import { receiveMapFolder } from '../maps/mapData'
import { receiveDetours, receiveFollowed, receiveJobRoute, receiveRouteAnswer, receiveRoutes } from '../maps/routeChange'
import {
  receiveJobMarketAnswer,
  receiveJobMarketIcon,
  receiveJobMarketSnapshot,
} from '../../handset/jobMarketBridge'
import {
  receiveBankAnswer,
  receiveFleetAnswer,
  receiveFleetSnapshot,
} from '../../handset/bankFleetBridge'
import type { Point, RouteNode } from '../maps/route'
import { DEFAULT_WALLPAPER_ID } from '../wallpapers'
import { isReleasedApp } from './apps'
import type { AppearanceMode } from './appearance'
import { afterRunningTransition, animateNavigation, launchFor, type LaunchOrigin } from './launch'
import {
  INITIAL_NAVIGATION,
  navigate,
  type NavigationAction,
  type NavigationState,
  type Route,
  routeKey,
} from './navigation'
import { isIconStyle, setIcons, useLooks } from './looks'
import type { OemMode } from './oem'
import { INITIAL_POWER, power, type PowerEvent, type PowerState } from './power'
import { isScreenLayoutId, type ScreenLayoutId } from './screen'
import { DEFAULT_TEXT_SIZE, STEPS_ADDED_BELOW, toTextSize } from './textSize'
import { showVolume } from '../shell/volumeShown'

/** The Dashboard's widgets the player can turn off (turn-by-turn always shows while there's a route). */
export type DashboardWidget = 'nowPlaying' | 'destination' | 'weather'

export const DASHBOARD_WIDGETS: readonly DashboardWidget[] = ['nowPlaying', 'destination', 'weather']

/**
 * Cabin state that the UI renders from. Telemetry lives in its own store (`useLive`) because it updates
 * up to 20 times a second; components subscribe to just the fields they need.
 */
interface CabinState {
  navigation: NavigationState
  appearanceMode: AppearanceMode
  wallpaperId: string
  /** The Dashboard's widgets shown (Settings, Dashboard). */
  dashboardWidgets: Record<DashboardWidget, boolean>
  /** Album art on Now Playing and in Music (Settings, Now Playing): off, a plain note instead. */
  albumArt: boolean
  /** The apps' text size, a step of `TEXT_SIZES` (Settings › Appearance › Text Size). */
  textSize: number
  /** Screen brightness (`BRIGHTNESS_LIMITS.min..=1`, Settings › Appearance). */
  brightness: number
  /** Show the game's original GPS map inside the Dashboard map card instead of MaxDevMod's blue map (owner 2026-11-22). */
  useGameMap: boolean
  /** Transient cutout rect of the Dashboard map card while `useGameMap` is on (not persisted). */
  mapHole: { x: number; y: number; width: number; height: number; radius: number } | null
  /** The truck's own strip: kept (`auto`) or not, as set in the companion window (the host sends it). */
  oemMode: OemMode
  /** The player's own tone curve (Settings › Equalizer), and whether it plays (Custom) or the speakers as tuned
   * (Recommended, flat): kept with WestPlay's settings, the host sends them. */
  equalizer: Equalizer
  equalizerCustom: boolean
  power: PowerState
  /**
   * The screen is handed back to the truck (its stock screen shows, with WestPlay's button to come back),
   * like CarPlay's car button. Not kept: WestPlay comes back with every power-up, like CarPlay reconnecting.
   */
  truckScreen: boolean
  /** The split screen as the player set it (the companion: the game's map squeezed into one half of the truck's
   * screen, from the game's start), and whether WestPlay keeps to the other half now (the sidebar's button; off, it
   * takes the whole screen, over the map). Not kept: the whole screen at every start, split only when picked. */
  split: 'off' | 'mapLeft' | 'mapRight'
  splitShown: boolean
  setSplitShown(shown: boolean): void
  navigate(action: NavigationAction): void
  setAppearanceMode(mode: AppearanceMode): void
  setWallpaper(id: string): void
  setDashboardWidget(widget: DashboardWidget, shown: boolean): void
  setAlbumArt(shown: boolean): void
  setTextSize(step: number): void
  setBrightness(value: number): void
  setUseGameMap(on: boolean): void
  setMapHole(hole: { x: number; y: number; width: number; height: number; radius: number } | null): void
  /** One band of the curve, set in Settings › Equalizer (choosing Custom): played by every player, and kept with
   * WestPlay's settings. */
  setEqualizerBand(band: keyof Equalizer, db: number): void
  /** Custom (the curve plays) or Recommended (flat), the curve kept either way. */
  chooseEqualizer(custom: boolean): void
  /** The curve flat again. */
  resetEqualizer(): void
  /** Placing the truck's speakers in the cab itself, started or finished (Settings › Sound): the host says when it
   * has (`placingSpeakers`). */
  placeSpeakers(on: boolean): void
  setOemMode(mode: OemMode): void
  /** The player's choice, in Settings: applied, and kept with WestPlay's settings. */
  chooseOemMode(mode: OemMode): void
  /** Live D3D11 screen sharpness tier (`gameDefault`, `standard`, `high`, `ultra`). */
  screenResolution: ScreenResolution
  setScreenResolution(resolution: ScreenResolution): void
  chooseScreenResolution(resolution: ScreenResolution): void
  /** Keep the in-cabin screen powered on even when the truck's electrics/engine are off. */
  keepScreenOn: boolean
  setKeepScreenOn(on: boolean): void
  chooseKeepScreenOn(on: boolean): void
  powerEvent(event: PowerEvent): void
  setTruckScreen(shown: boolean): void
}

/** Screen brightness range (Settings › Appearance, owner 2026-11-22): 25%..100% in 5% steps so the screen never
 * goes completely black by accident. */
export const BRIGHTNESS_LIMITS = { min: 0.25, max: 1, step: 0.05 } as const

export function toBrightness(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) return BRIGHTNESS_LIMITS.max
  const clamped = Math.min(BRIGHTNESS_LIMITS.max, Math.max(BRIGHTNESS_LIMITS.min, value))
  return Number(clamped.toFixed(2))
}

/** What survives a restart of the app: where you were and your choices, never the power state. */
type Persisted = Pick<
  CabinState,
  'navigation' | 'appearanceMode' | 'wallpaperId' | 'dashboardWidgets' | 'albumArt' | 'textSize' | 'brightness' | 'useGameMap'
>

const ALL_WIDGETS: Record<DashboardWidget, boolean> = { nowPlaying: true, destination: true, weather: true }

export const useCabin = create<CabinState>()(
  persist(
    (set) => ({
      navigation: INITIAL_NAVIGATION,
      appearanceMode: 'auto',
      wallpaperId: DEFAULT_WALLPAPER_ID,
      dashboardWidgets: ALL_WIDGETS,
      albumArt: true,
      textSize: DEFAULT_TEXT_SIZE,
      brightness: BRIGHTNESS_LIMITS.max,
      useGameMap: false,
      mapHole: null,
      oemMode: 'auto',
      equalizer: FLAT,
      equalizerCustom: false,
      power: INITIAL_POWER,
      navigate: (action) => set((state) => ({ navigation: navigate(state.navigation, action) })),
      setAppearanceMode: (appearanceMode) => set({ appearanceMode }),
      setWallpaper: (id) => {
        set({ wallpaperId: id })
        // Kept with WestPlay's settings, where the companion's Customize sees it.
        if (isInHost()) postToHost({ type: 'wallpaper', id })
      },
      setDashboardWidget: (widget, shown) =>
        set((state) => ({ dashboardWidgets: { ...state.dashboardWidgets, [widget]: shown } })),
      setAlbumArt: (albumArt) => set({ albumArt }),
      setTextSize: (step) => set({ textSize: toTextSize(step) }),
      setBrightness: (value) => set({ brightness: toBrightness(value) }),
      setUseGameMap: (useGameMap) => set((state) => (state.useGameMap === useGameMap ? state : { useGameMap })),
      setMapHole: (mapHole) => set({ mapHole }),
      setEqualizerBand: (band, db) => {
        const equalizer = toEqualizer({ ...useCabin.getState().equalizer, [band]: db })
        set({ equalizer, equalizerCustom: true })
        if (isInHost()) postToHost({ type: 'equalizer', custom: true, ...equalizer })
      },
      chooseEqualizer: (custom) => {
        set({ equalizerCustom: custom })
        if (isInHost()) postToHost({ type: 'equalizer', custom, ...useCabin.getState().equalizer })
      },
      resetEqualizer: () => {
        set({ equalizer: FLAT })
        if (isInHost()) postToHost({ type: 'equalizer', custom: useCabin.getState().equalizerCustom, ...FLAT })
      },
      placeSpeakers: (on) => {
        if (isInHost()) postToHost({ type: 'placeSpeakers', on })
      },
      setOemMode: (oemMode) => set({ oemMode }),
      chooseOemMode: (oemMode) => {
        set({ oemMode })
        if (isInHost()) postToHost({ type: 'truckStrip', strip: oemMode })
      },
      screenResolution: 'high',
      setScreenResolution: (screenResolution) => set({ screenResolution }),
      chooseScreenResolution: (screenResolution) => {
        set({ screenResolution })
        if (isInHost()) postToHost({ type: 'screenResolution', resolution: screenResolution })
      },
      keepScreenOn: false,
      setKeepScreenOn: (keepScreenOn) => {
        const was = useCabin.getState().keepScreenOn
        set({ keepScreenOn })
        if (was !== keepScreenOn) {
          const telemetry = useLive.getState().telemetry
          if (telemetry) {
            const truckScreen = useLive.getState().screenLayout !== 'tablet'
            useCabin
              .getState()
              .powerEvent({
                type: 'electrics',
                on: telemetry.electricEnabled || keepScreenOn,
                at: performance.now(),
                truckScreen,
              })
          }
        }
      },
      chooseKeepScreenOn: (keepScreenOn) => {
        useCabin.getState().setKeepScreenOn(keepScreenOn)
        if (isInHost()) postToHost({ type: 'keepScreenOn', on: keepScreenOn })
      },
      powerEvent: (event) =>
        set((state) => {
          const next = power(state.power, event)
          // Off: back to the truck, and WestPlay on the whole screen again at the next start (the split screen only when
          // the player picks it: owner 2026-11-02).
          return {
            power: next,
            truckScreen: next.phase === 'off' ? false : state.truckScreen,
            splitShown: next.phase === 'off' ? false : state.splitShown,
          }
        }),
      truckScreen: false,
      setTruckScreen: (truckScreen) => set({ truckScreen }),
      split: 'off',
      splitShown: false,
      setSplitShown: (splitShown) => set({ splitShown }),
    }),
    {
      // The onboarding's demo keeps its own: it never changes the player's.
      name: IS_DEMO ? 'westplay.cabin.demo' : 'westplay.cabin',
      // 2: Text Size's steps moved larger (2026-10-24): a step kept from before means another size now, so each
      // player starts on the new default. 3: two smaller steps added below them (the same day): a step kept is the
      // same size two steps further on.
      version: 3,
      migrate: (stored, version) => {
        const kept = (stored ?? {}) as Partial<Persisted>
        if (version < 2) return { ...kept, textSize: DEFAULT_TEXT_SIZE }
        if (version < 3 && typeof kept.textSize === 'number') {
          return { ...kept, textSize: kept.textSize + STEPS_ADDED_BELOW }
        }
        return kept
      },
      storage: createJSONStorage(() => localStorage),
      partialize: (state): Persisted => ({
        navigation: state.navigation,
        appearanceMode: state.appearanceMode,
        wallpaperId: state.wallpaperId,
        dashboardWidgets: state.dashboardWidgets,
        albumArt: state.albumArt,
        textSize: state.textSize,
        brightness: state.brightness,
        useGameMap: state.useGameMap,
      }),
      // Stored data comes from an earlier version of WestPlay (or was edited): keep only what is valid.
      merge: (stored, current) => ({ ...current, ...sanitize(stored as Partial<Persisted> | undefined) }),
    },
  ),
)

// Keep `useGameMap` live-synced between the handset FloatScreenApp and the cabin Dashboard. Only where the page has
// real window events (the tests give a bare `window` without them).
if (typeof window !== 'undefined' && typeof window.addEventListener === 'function') {
  const cabinKey = IS_DEMO ? 'westplay.cabin.demo' : 'westplay.cabin'
  window.addEventListener('storage', (event) => {
    if (event.key !== cabinKey || !event.newValue) return
    try {
      const parsed = JSON.parse(event.newValue) as { state?: Partial<Persisted> }
      if (typeof parsed.state?.useGameMap === 'boolean' && parsed.state.useGameMap !== useCabin.getState().useGameMap) {
        useCabin.setState({ useGameMap: parsed.state.useGameMap })
      }
    } catch {
      // Ignore malformed storage updates.
    }
  })
}

function sanitize(stored: Partial<Persisted> | undefined): Partial<Persisted> {
  if (!stored) return {}
  const result: Partial<Persisted> = {}
  if (stored.navigation && isRoute(stored.navigation.route) && Array.isArray(stored.navigation.recents)) {
    const { route, recents, base } = stored.navigation
    result.navigation = {
      route,
      recents: recents.filter(isReleasedApp),
      // Saved before WestPlay remembered it: the screen shown, or the Dashboard (where it starts).
      base: base === 'home' || base === 'dashboard' ? base : route.kind === 'home' ? 'home' : 'dashboard',
    }
  }
  if (stored.appearanceMode === 'auto' || stored.appearanceMode === 'dark' || stored.appearanceMode === 'light') {
    result.appearanceMode = stored.appearanceMode
  }
  // Any id: one of the player's wallpapers is only known once the host lists them (one gone shows the default).
  if (typeof stored.wallpaperId === 'string') result.wallpaperId = stored.wallpaperId
  if (typeof stored.dashboardWidgets === 'object' && stored.dashboardWidgets !== null) {
    const widgets = stored.dashboardWidgets as Partial<Record<DashboardWidget, unknown>>
    result.dashboardWidgets = Object.fromEntries(
      DASHBOARD_WIDGETS.map((widget) => [widget, widgets[widget] !== false]),
    ) as Record<DashboardWidget, boolean>
  }
  if (typeof stored.albumArt === 'boolean') result.albumArt = stored.albumArt
  if (stored.textSize !== undefined) result.textSize = toTextSize(stored.textSize)
  if (stored.brightness !== undefined) result.brightness = toBrightness(stored.brightness)
  if (typeof stored.useGameMap === 'boolean') result.useGameMap = stored.useGameMap
  return result
}

function isRoute(route: unknown): route is Route {
  if (typeof route !== 'object' || route === null) return false
  const { kind, app } = route as { kind?: unknown; app?: unknown }
  return kind === 'home' || kind === 'dashboard' || (kind === 'app' && isReleasedApp(app))
}

/** Live data from the game. */
export interface LiveState {
  telemetry: Telemetry | null
  truck: TruckInfo | null
  /** The player's job (`null`: none). */
  job: JobInfo | null
  /** The player's account, for the phone's Nupay (`null`: not told yet). */
  wallet: {
    balance: number | null
    currency: GameCurrency
    liveBank: boolean
    bankUnlocked: boolean
    loanLimit: number
    availableCredit: number
    minAfterRepay: number
    entries: WalletEntry[]
    loans: WalletLoan[]
    offers: WalletLoanOffer[]
    pendingLoan: PendingLoan | null
  } | null
  dirt: {
    truckPct: number
    trailerPct: number
    atStation: boolean
    washing: boolean
    intensity: number
    simulateStation: boolean
    rainIntensity: number
    rainTest: boolean
    /** Seconds the bodywork drops take to dry after the rain, parked (45 unless chosen). */
    rainDryS: number
    wetPct: number
    /** "Ver peças": the plugin colours the truck pieces it recognises (checking only). */
    showPieces: boolean
    /** The sliders: the pace per situation in force, and Personalizado's own (kept while a preset is chosen). */
    rates: DirtRates
    custom: DirtRates
  }
  /** The kind of screen the game draws WestPlay on; `null` until it has drawn one. */
  screenLayout: ScreenLayoutId | null
  /** The cities whose garages the player owns, and their headquarters' (none until the host has read their
   * save). */
  ownedGarages: string[]
  headquarters: string | null
  /** The player plays on a map by HVT, which WestPlay doesn't allow: the game's language to say so in.
   * `null`: not (or not known yet). */
  hvtMap: { language: string | null } | null
  /** The game's language (its `g_lang_init`, e.g. `tr_tr`; `null` until the host has read it). */
  gameLanguage: string | null
  /** The player's profile has the game's time zones on (its `g_time_zones`): the clock is the time where
   * the truck is (state/timeZone.ts). */
  timeZones: boolean
  /** How far the clock where the truck is runs from the game's time, minutes: its country's time zone with
   * the profile's time zones on, else 0 (state/timeZone.ts). Every clock shown adds it (`cabClock`). */
  clockShift: number
  /** The route the game's GPS plans (`null`: none): its map nodes, each one's distance left to the
   * destination (as the game counts distances), the ways through its junctions and the turns there (by the
   * node each starts at, once the host has found them), how far right of its way it runs at its nodes on
   * roads (on the carriageway it drives on), and the node ahead of the truck along it. */
  route: {
    id: number
    nodes: RouteNode[]
    distances: number[]
    paths: ReadonlyMap<number, Point[]>
    maneuvers: Maneuver[]
    shifts: ReadonlyMap<number, number>
  } | null
  routeNext: number
  /** The player's stops along the route: their map nodes' indices in it, ascending. */
  routeStops: readonly number[]
  /** The game's weather (`null`: not known). */
  weather: GameWeather | null
  /** Whether the game's window shows, in front or not (no game: as if it did). */
  gameShown: boolean
  /** Whether WestPlay's screen is in the game's view (crates/host camera.rs `Unseen`: not with the camera outside
   * the cab, nor in the game's menu; no game: as if it were). Out of view, the map and the animations hold still. */
  screenSeen: boolean
  /** Whether the driver is currently walking on foot in Modo Personagem (outside the cab). */
  onFoot: boolean
  /** The game's menu gone while it's still paused (the music comes back then, not 1.5 s later). */
  menuGone: boolean
  /** The truck's speakers being placed in the cab itself, as the host last said. */
  placingSpeakers: boolean
  /** The keybind last pressed in the game, and how many so far (each press a new one). */
  keybind: { action: KeybindAction; count: number } | null
  /** Whether the game runs under TruckersMP. */
  truckersmp: boolean
  /** Under TruckersMP, the players around the player from its SDK, as the host last said (`null`: none). */
  nearby: Nearby | null
  /** The music's spectrum as the host last said it (Settings › Equalizer's, `HostMessage` `spectrum`). */
  spectrum: readonly number[]
  /** The host draws the screen's cursor (`cursor` message): the page draws none of its own then. */
  cursorByHost: boolean
}

/** TruckersMP's players around the player, from its SDK: its game server's id, the player's own number on it,
 * the others (number, world x and z, heading in turns), and when it came (page clock, ms). */
export interface Nearby {
  server: number
  local: number
  players: [id: number, x: number, z: number, heading: number][]
  at: number
}

/** The Modo Personagem, for the phone in the game: who walks (the settings', `null` until they come), and the
 * phone's last ask to open one of its apps (its keybind: `count` changes with every ask). Not kept. */
export const useCharacter = create<{ person: number | null; opened: { app: string; count: number } | null }>()(() => ({
  person: null,
  opened: null,
}))

/** The Modo Personagem's switches as the app's settings have them (the companion's Personagem page, the phones'
 * Settings): on until the host says. */
export const useCharacterSwitches = create<{
  freightPapers: boolean
  manualCoupling: boolean
  manualRefuel: boolean
  payAttendant: boolean
  virtualMirrors: VirtualMirrors
  /** The virtual mirrors on all the time in the cab (they cost frames), or only while reversing. */
  virtualMirrorsAlways: boolean
  suspensionAutoReset: boolean
  suspensionAuto: boolean
  suspensionAutoDelay: number
  suspensionAutoReturn: number
  suspensionAutoBrake: number
  suspensionLowFront: LowFront
  suspensionDamping: Damping
  /** The PRF's check at the weigh stations (the CNH app and the Launcher's Controles change the same setting). */
  policeInspection: boolean
  cursorSize: CursorSize
  audioOutput: AudioOutput
  brakeFade: boolean
  brakeFadeLevel: BrakeFadeLevel
  brakeSquealVolume: number
  brakeWarningVolume: number
  brakeHud: boolean
  brakeHudCorner: BrakeHudCorner
  brakeHudSize: BrakeHudSize
  brakeHudOnFoot: boolean
  brakeHudLayout: BrakeHudLayout
  brakeSmoke: boolean
  brakeAlarm: number
  /** Whether the auto reset is in the games' options as chosen (`null`: not said yet). */
  suspensionApplied: boolean | null
  keepScreenOn: boolean
  headlights: HeadlightSettings
  gearHud: GearHudSettings
  needs: NeedsSettings
}>()(() => ({
  freightPapers: true,
  manualCoupling: true,
  manualRefuel: true,
  payAttendant: true,
  virtualMirrors: 'right',
  virtualMirrorsAlways: false,
  suspensionAutoReset: true,
  suspensionAuto: false,
  suspensionAutoDelay: 3,
  suspensionAutoReturn: 7,
  suspensionAutoBrake: 2,
  suspensionLowFront: 'normal',
  suspensionDamping: 'normal',
  policeInspection: true,
  cursorSize: 'normal',
  audioOutput: 'cabin',
  brakeFade: true,
  brakeFadeLevel: 'realistic',
  brakeSquealVolume: 70,
  brakeWarningVolume: 70,
  brakeHud: true,
  brakeHudCorner: 'bottomLeft',
  brakeHudSize: 'small',
  brakeHudOnFoot: false,
  brakeHudLayout: { offsetX: 0, offsetY: 0, scalePct: 100, opacityPct: 100 },
  brakeSmoke: true,
  brakeAlarm: 360,
  suspensionApplied: null,
  keepScreenOn: false,
  headlights: {
    autoLights: false,
    drl: 'off',
    beam: {
      lowColor: 'original',
      highColor: 'sameAsLow',
      intensity: 100,
      range: 100,
      angle: 100,
      pitch: 0,
      highIntensity: 100,
      highRange: 100,
      highAngle: 100,
      highPitch: 0,
    },
  },
  needs: {
    level: 0,
    custom: { hunger: 12, thirst: 8, sleep: 16, bathroom: 9, stress: 10 },
    food: true,
    sleep: true,
    bathroom: true,
    stress: true,
    nods: true,
    shakes: true,
    weak: true,
    drunk: true,
    shop: true,
    shopFound: false,
    pumpFound: false,
    fuelPriceCents: 620,
    fuelSpeed: 20,
    shown: true,
    coloured: true,
    onlyLow: false,
    place: 'bottomLeft',
    offsetX: 0,
    offsetY: -14,
    sizePct: 100,
    opacityPct: 90,
  },
  gearHud: {
    enabled: true,
    corner: 'bottomRight',
    size: 'medium',
    onFoot: false,
    showRpm: true,
    offsetX: 0,
    offsetY: 0,
    scalePct: 100,
    opacityPct: 88,
    g29RpmLeds: false,
  },
}))

/** Live gearbox & H-shifter range/splitter state from the game plugin. */
/** How full the driver's needs are (crates/host/src/needs.rs), and the key that hides their rings. */
export const useNeeds = create<{
  hunger: number
  thirst: number
  sleep: number
  bathroom: number
  calm: number
  key: number
  interactionKey: number | null
  shopKey: number
  shopInteractionKey: number | null
  pumpKey: number
  pumpInteractionKey: number | null
  hotelKey: number
  hotelInteractionKey: number | null
  /** The game's minutes the hotel's room is theirs still (0: none rented); null with the hotel off. */
  hotelLeft: number | null
  /** The backpack's quick places' keys, each with the one held for it. */
  quickKeys: [number, number | null][]
}>()(() => ({
  hunger: 100,
  thirst: 100,
  sleep: 100,
  bathroom: 100,
  calm: 100,
  key: 0x38,
  interactionKey: 0xa4,
  shopKey: 0x45,
  shopInteractionKey: 0xa4,
  pumpKey: 0x42,
  pumpInteractionKey: 0xa4,
  hotelKey: 0x48,
  hotelInteractionKey: 0xa4,
  hotelLeft: null,
  quickKeys: [
    [0x62, null],
    [0x63, null],
    [0x64, null],
    [0x65, null],
  ],
}))

export const useGearbox = create<{
  shifter: ShifterKind
  forwardGears: number
  reverseGears: number
  hasRange: boolean
  rangeHigh: boolean
  hasSplit: boolean
  splitHigh: boolean
  crawler: boolean
  slot: number
  rpmLimit: number
  seen: boolean
}>()(() => ({
  shifter: 'automatic',
  forwardGears: 12,
  reverseGears: 2,
  hasRange: true,
  rangeHigh: false,
  hasSplit: true,
  splitHigh: true,
  crawler: false,
  slot: 0,
  rpmLimit: 2500,
  seen: false,
}))

/** TikTok under the phone in the game's page (crates/host tiktok.rs), as the host last said: whether it's signed
 * in (`null`: not known yet) and as whom, its sign-in window open, the account's LIVE on. Not kept. */
export const useTikTok = create<{ signedIn: boolean | null; user: string | null; signingIn: boolean; live: boolean }>()(
  () => ({ signedIn: null, user: null, signingIn: false, live: false }),
)

/** The phone's notifications as they come (handset/notifications.tsx shows and sounds them): the latest, and a
 * count that changes with each. Not kept. */
export const usePhoneNotification = create<{ latest: PhoneNotification | null; count: number }>()(() => ({
  latest: null,
  count: 0,
}))

/** The cargo's paper the phone in the game's page shows in place of the phone (handset/Paper.tsx), as the host
 * last said: `null`, none. Not kept. */
export const usePaper = create<{
  stage: 'pickup' | 'delivery' | 'lockPull' | 'lockPush' | 'legsUp' | 'legsDown' | 'inspection' | 'shop' | 'hotel' | null
  /** What was taken off the shop's shelves, to pay. */
  basket: Record<string, number> | null
  stock: Record<string, number> | null
}>()(() => ({ stage: null, basket: null, stock: null }))

/** The fuel's bill the phone in the game's page shows to pay (handset/FuelBill.tsx), as the host last said: `null`,
 * none. Not kept. */
export const useFuelBill = create<{ bill: FuelBill | null }>()(() => ({ bill: null }))

let centralSyncListener: ((state: unknown) => void) | null = null
let centralCmdListener: ((cmd: string, payload: unknown) => void) | null = null

export function setCentralRelayListeners(
  onSync: ((state: unknown) => void) | null,
  onCmd: ((cmd: string, payload: unknown) => void) | null,
) {
  centralSyncListener = onSync
  centralCmdListener = onCmd
}

/** Standalone Backpack / Cabin Glovebox overlay (opened via I keybind, rendered without the phone frame). */
export const useBackpackOverlay = create<{
  open: boolean
  viewingKeypad: boolean
  /** A document's quick key pressed: the backpack shows it as it opens. */
  wanted: ItemId | null
}>()(() => ({ open: false, viewingKeypad: false, wanted: null }))

export const useLive = create<LiveState>()(() => ({
  telemetry: null,
  truck: previewTruck(),
  job: null,
  wallet: null,
  dirt: {
    truckPct: 0,
    trailerPct: 0,
    atStation: false,
    washing: false,
    intensity: 0,
    simulateStation: true,
    rainIntensity: 0,
    rainTest: false,
    rainDryS: 45,
    wetPct: 0,
    showPieces: false,
    rates: REALISTIC_DIRT,
    custom: REALISTIC_DIRT,
  },
  screenLayout: previewLayout(),
  ownedGarages: [],
  headquarters: null,
  hvtMap: null,
  gameLanguage: null,
  timeZones: false,
  clockShift: 0,
  route: null,
  routeNext: 0,
  routeStops: [],
  weather: null,
  gameShown: true,
  screenSeen: true,
  onFoot: false,
  menuGone: false,
  placingSpeakers: false,
  keybind: null,
  truckersmp: false,
  nearby: null,
  spectrum: [],
  cursorByHost: false,
}))

/** Plain browser previews have no game to report the screen: `?layout=scania-2025` stands in for it. */
/** In a browser, `?truck=scania.s_2016` drives that truck (its screen profile). */
function previewTruck(): TruckInfo | null {
  if (isInHost()) return null
  const model = new URLSearchParams(location.search).get('truck')
  if (!model) return null
  const brandId = model.split('.')[0]
  return { brandId, brand: brandId, id: `vehicle.${model}`, name: model }
}

function previewLayout(): ScreenLayoutId | null {
  if (isInHost()) return null
  const layout = new URLSearchParams(location.search).get('layout')
  return isScreenLayoutId(layout) ? layout : null
}

/**
 * Feeds host messages into the stores, and tells the host whether WestPlay is open on the truck's screen
 * (as the page connects, and whenever it opens or closes). Returns the unsubscribe function; call once at
 * startup. The power sequence follows the truck's electrics (and only changes when they change).
 */
export function connectHost(now: () => number = () => performance.now()): () => void {
  const stopMessages = subscribeHostMessages(receiveHostMessage(now))
  const report = () => postToHost({ type: 'westplay', open: !useCabin.getState().truckScreen })
  report()
  const stopReports = useCabin.subscribe((state, previous) => {
    if (state.truckScreen !== previous.truckScreen) report()
  })
  // The field selected, for the player's own keyboard to type into (the host passes it to the game plugin).
  const reportSelection = () => postToHost({ type: 'typing', selection: useKeyboard.getState().selection })
  reportSelection()
  const stopSelections = useKeyboard.subscribe((state, previous) => {
    if (state.selection !== previous.selection) reportSelection()
  })
  return () => {
    stopMessages()
    stopReports()
    stopSelections()
  }
}

/** How long the electrics must stay off before the screen goes off (ms): a key turned off and straight back to the
 * electrics (the phone's "engine off only", owner 2026-11-18) isn't a power off. What the screen was last told, and the
 * off waiting. */
const POWER_OFF_GRACE_MS = 1500
let poweredTold: boolean | undefined
let poweringOff: ReturnType<typeof setTimeout> | undefined

function receiveHostMessage(now: () => number): (message: HostMessage) => void {
  return (message) => {
    switch (message.type) {
      case 'telemetry': {
        const previous = useLive.getState().telemetry
        useLive.setState({ telemetry: message.data })
        const keepOn = useCabin.getState().keepScreenOn
        const nowOn = message.data.electricEnabled || keepOn
        // The tablet isn't the truck's screen: no brand as it starts.
        const tell = (on: boolean) => {
          poweredTold = on
          const truckScreen = useLive.getState().screenLayout !== 'tablet'
          useCabin.getState().powerEvent({ type: 'electrics', on, at: now(), truckScreen })
        }
        if (nowOn) {
          // Back within the moment: the electrics never went off as far as the screen goes.
          clearTimeout(poweringOff)
          poweringOff = undefined
          if (poweredTold !== true) tell(true)
        } else if (poweredTold === undefined || !previous) {
          tell(false)
        } else if (poweredTold && poweringOff === undefined) {
          // Off only if they stay off a moment (owner 2026-11-18: "engine off only" turns the key off and back to
          // the electrics at once, and the screen went off and started again).
          poweringOff = setTimeout(() => {
            poweringOff = undefined
            if (!(useLive.getState().telemetry?.electricEnabled ?? false)) tell(false)
          }, POWER_OFF_GRACE_MS)
        }
        break
      }
      case 'truck':
        useLive.setState({ truck: hasTruck(message.data) ? message.data : null })
        break
      case 'dirt':
        useLive.setState((was) => ({
          dirt: {
            truckPct: message.truckPct,
            trailerPct: message.trailerPct,
            atStation: message.atStation,
            washing: message.washing,
            intensity: message.intensity,
            simulateStation: message.simulateStation,
            rainIntensity: message.rainIntensity ?? was.dirt.rainIntensity,
            rainTest: message.rainTest ?? was.dirt.rainTest,
            rainDryS: message.rainDryS ?? was.dirt.rainDryS,
            wetPct: message.wetPct ?? was.dirt.wetPct,
            showPieces: message.showPieces ?? was.dirt.showPieces,
            rates: message.rates ?? was.dirt.rates,
            custom: message.custom ?? was.dirt.custom,
          },
        }))
        break
      case 'wallet':
        useLive.setState({
          wallet: {
            balance: message.balance,
            currency: message.currency ?? 'USD',
            liveBank: message.liveBank ?? false,
            bankUnlocked: message.bankUnlocked ?? true,
            loanLimit: message.loanLimit ?? 0,
            availableCredit: message.availableCredit ?? 0,
            minAfterRepay: message.minAfterRepay ?? 0,
            entries: message.entries,
            loans: message.loans ?? [],
            offers: message.offers ?? [],
            pendingLoan: message.pendingLoan ?? null,
          },
        })
        break
      case 'bankAnswer':
        receiveBankAnswer(message.id, message.answer)
        break
      case 'gallery':
        receiveGallery(message.photos, message.captures, message.taken)
        break
      case 'photoTaken':
        receivePhotoTaken(message.outcome)
        break
      case 'galleryUsed':
        receiveGalleryUsed(message.plate, message.answer)
        break
      case 'fleetSnapshot':
        receiveFleetSnapshot(message.id, message.answer, message.data)
        break
      case 'fleetAnswer':
        receiveFleetAnswer(message.id, message.answer, message.data)
        break
      case 'job':
        useLive.setState({ job: message.data.active ? message.data : null })
        break
      case 'garages':
        useLive.setState({ ownedGarages: message.owned, headquarters: message.headquarters })
        break
      case 'routeAnswer':
        receiveRouteAnswer(message.id, message.answer)
        break
      case 'jobMarketSnapshot':
        receiveJobMarketSnapshot(message.id, message.answer, message.data)
        break
      case 'jobMarketAnswer':
        receiveJobMarketAnswer(message.id, message.answer)
        break
      case 'jobMarketIcon':
        receiveJobMarketIcon(message.id, message.dataUrl)
        break
      case 'routes':
        receiveRoutes(message.id, message.routes)
        break
      case 'jobRoute':
        receiveJobRoute(message.id, message.line)
        break
      case 'followed':
        receiveFollowed(message.id, message.follows, message.answer)
        break
      case 'detours':
        receiveDetours(message.id, message.seconds)
        break
      case 'typed':
        for (const event of message.events) useKeyboard.getState().typed(event)
        break
      case 'typingState':
        useKeyboard.setState({ physical: message.state })
        break
      case 'mapBlock':
        useLive.setState({
          hvtMap: message.hvt ? { language: message.language } : null,
          gameLanguage: message.language,
        })
        break
      case 'timeZones':
        useLive.setState({ timeZones: message.on })
        break
      case 'route':
        useLive.setState({
          route:
            message.id === null || message.nodes === null
              ? null
              : {
                  id: message.id,
                  nodes: message.nodes.map(([x, z, fx, fz]) => ({ position: [x, z], forward: [fx, fz] })),
                  distances: message.nodes.map((node) => node[4]),
                  paths: new Map(),
                  maneuvers: [],
                  shifts: new Map(),
                },
          routeNext: 0,
          routeStops: [],
        })
        break
      case 'routeStops':
        if (useLive.getState().route?.id === message.id) useLive.setState({ routeStops: message.stops })
        break
      case 'routePaths': {
        const route = useLive.getState().route
        if (route?.id !== message.id) break
        const maneuvers = message.maneuvers.map(([node, turn, angle, exit]) => ({
          node,
          turn: turn as TurnKind,
          angle,
          exit,
        }))
        const shifts = new Map(message.shifts ?? [])
        useLive.setState({ route: { ...route, paths: new Map(message.paths), maneuvers, shifts } })
        break
      }
      case 'routeNext':
        useLive.setState({ routeNext: message.next })
        break
      case 'weather':
        useLive.setState({ weather: message.weather })
        break
      case 'brakes':
        useBrakes.setState({ truck: message.truck, trailer: message.trailer, strength: message.strength })
        break
      case 'screen':
        // A layout this UI doesn't know yet (newer plugin) is treated like a screen without a profile.
        useLive.setState({ screenLayout: isScreenLayoutId(message.layout) ? message.layout : null })
        break
      // A phone's Adjust Screen: the cab's page keeps the fit (the phones hear it too: theirs is what it tells).
      case 'screenFit':
        if (!window.westplayHandset && !window.westplayPhone) {
          const { screenLayout, truck } = useLive.getState()
          applyPhoneFit(fitKey(screenLayout, truck), message.change, message.reset === true)
        }
        break
      case 'screenFitShown':
        useShownFit.setState({ key: message.key, fit: readFit(message.fit) })
        break
      case 'centralSync':
        centralSyncListener?.(message.state)
        break
      case 'centralCmd':
        centralCmdListener?.(message.cmd, message.payload)
        break
      case 'settings': {
        const cabin = useCabin.getState()
        cabin.setOemMode(message.truckStrip === 'off' ? 'off' : 'auto')
        const split = message.split
        useCabin.setState({ split: split === 'mapLeft' || split === 'mapRight' ? split : 'off' })
        const res = message.screenResolution
        if (res === 'gameDefault' || res === 'standard' || res === 'high' || res === 'ultra') {
          cabin.setScreenResolution(res)
        }
        if (typeof message.keepScreenOn === 'boolean') {
          cabin.setKeepScreenOn(message.keepScreenOn)
        }
        // The opening the player chose in the MaxDevMod Launcher (boot/abertura).
        if (isAbertura(message.intro)) useAbertura.setState({ abertura: message.intro })
        // None is a choice too: the MaxDevMod default (owner, 2026-12-06: "Usar" on the Launcher's default did
        // nothing, this page sent back the one it remembered, taking None for a setting older than the Launcher's).
        useCabin.setState({ wallpaperId: message.wallpaper || DEFAULT_WALLPAPER_ID })
        useCabin.setState({
          equalizer: toEqualizer(message.equalizer),
          equalizerCustom: message.equalizerCustom === true,
        })
        setIcons({
          iconSet: message.iconSet ?? null,
          iconStyle: isIconStyle(message.iconStyle) ? message.iconStyle : 'auto',
        })
        if (typeof message.characterPerson === 'number') useCharacter.setState({ person: message.characterPerson })
        useCharacterSwitches.setState((was) => ({
          freightPapers: message.freightPapers ?? was.freightPapers,
          manualCoupling: message.manualCoupling ?? was.manualCoupling,
          manualRefuel: message.manualRefuel ?? was.manualRefuel,
          policeInspection: message.policeInspection ?? was.policeInspection,
          payAttendant: message.payAttendant ?? was.payAttendant,
          virtualMirrors: message.virtualMirrors ?? was.virtualMirrors,
          virtualMirrorsAlways: message.virtualMirrorsAlways ?? was.virtualMirrorsAlways,
          suspensionAutoReset: message.suspensionAutoReset ?? was.suspensionAutoReset,
          suspensionAuto: message.suspensionAuto ?? was.suspensionAuto,
          suspensionAutoDelay:
            typeof message.suspensionAutoDelay === 'number'
              ? Math.min(5, Math.max(1, Math.round(message.suspensionAutoDelay)))
              : was.suspensionAutoDelay,
          suspensionAutoReturn:
            typeof message.suspensionAutoReturn === 'number'
              ? Math.min(15, Math.max(3, Math.round(message.suspensionAutoReturn)))
              : was.suspensionAutoReturn,
          suspensionAutoBrake:
            typeof message.suspensionAutoBrake === 'number'
              ? message.suspensionAutoBrake === 15 || message.suspensionAutoBrake === 30
                ? message.suspensionAutoBrake
                : Math.min(5, Math.max(1, Math.round(message.suspensionAutoBrake)))
              : was.suspensionAutoBrake,
          suspensionLowFront: message.suspensionLowFront ?? was.suspensionLowFront,
          suspensionDamping: message.suspensionDamping ?? was.suspensionDamping,
          cursorSize: message.cursorSize ?? was.cursorSize,
          audioOutput: message.audioOutput ?? was.audioOutput,
          headlights: message.headlights
            ? {
                autoLights: message.headlights.autoLights ?? was.headlights.autoLights,
                drl: message.headlights.drl ?? was.headlights.drl,
                beam: {
                  ...was.headlights.beam,
                  ...message.headlights.beam,
                },
              }
            : was.headlights,
          brakeFade: message.brakeFade ?? was.brakeFade,
          brakeFadeLevel: message.brakeFadeLevel ?? was.brakeFadeLevel,
          brakeSquealVolume: message.brakeSquealVolume ?? was.brakeSquealVolume,
          brakeWarningVolume: message.brakeWarningVolume ?? was.brakeWarningVolume,
          brakeHud: message.brakeHud ?? was.brakeHud,
          brakeHudCorner: message.brakeHudCorner ?? was.brakeHudCorner,
          brakeHudSize: message.brakeHudSize ?? was.brakeHudSize,
          brakeHudOnFoot: message.brakeHudOnFoot ?? was.brakeHudOnFoot,
          brakeHudLayout: message.brakeHudLayout
            ? { ...was.brakeHudLayout, ...message.brakeHudLayout }
            : was.brakeHudLayout,
          brakeSmoke: message.brakeSmoke ?? was.brakeSmoke,
          brakeAlarm: message.brakeAlarm ?? was.brakeAlarm,
          keepScreenOn: message.keepScreenOn ?? was.keepScreenOn,
          gearHud: message.gearHud ? { ...was.gearHud, ...message.gearHud } : was.gearHud,
          needs: message.needs ?? was.needs,
        }))
        break
      }
      case 'needs':
        useNeeds.setState({
          hunger: message.hunger,
          thirst: message.thirst,
          sleep: message.sleep,
          bathroom: message.bathroom,
          calm: message.calm,
          key: message.key,
          interactionKey: message.interactionKey,
          shopKey: message.shopKey ?? 0x45,
          shopInteractionKey: message.shopInteractionKey ?? null,
          pumpKey: message.pumpKey ?? 0x42,
          pumpInteractionKey: message.pumpInteractionKey ?? null,
          hotelKey: message.hotelKey ?? 0x48,
          hotelInteractionKey: message.hotelInteractionKey ?? null,
          hotelLeft: message.hotelLeft ?? null,
          quickKeys: message.quickKeys ?? [],
        })
        break
      case 'gearbox':
        useGearbox.setState({
          shifter: message.shifter,
          forwardGears: message.forwardGears,
          reverseGears: message.reverseGears,
          hasRange: message.hasRange,
          rangeHigh: message.rangeHigh,
          hasSplit: message.hasSplit,
          splitHigh: message.splitHigh,
          crawler: message.crawler,
          slot: message.slot,
          rpmLimit: message.rpmLimit,
          seen: true,
        })
        break
      case 'tiktok':
        useTikTok.setState({
          signedIn: message.signedIn,
          user: message.user,
          signingIn: message.signingIn,
          live: message.live,
        })
        break
      case 'fuelBill':
        useFuelBill.setState({ bill: message.bill ?? null })
        break
      case 'suspensionOption':
        useCharacterSwitches.setState({ suspensionApplied: message.applied })
        break
      case 'paper':
        usePaper.setState({
          stage:
            message.stage === 'pickup' ||
            message.stage === 'delivery' ||
            message.stage === 'lockPull' ||
            message.stage === 'lockPush' ||
            message.stage === 'legsUp' ||
            message.stage === 'legsDown' ||
            message.stage === 'inspection' ||
            message.stage === 'shop' ||
            message.stage === 'hotel'
              ? message.stage
              : null,
          basket: message.basket ?? null,
          stock: message.stock ?? null,
        })
        break
      case 'phoneNotification':
        if (message.app !== 'tiktok' || (typeof message.user === 'string' && message.user)) {
          const { type: _type, ...notification } = message
          usePhoneNotification.setState((state) => ({ latest: notification, count: state.count + 1 }))
        }
        break
      case 'openApp':
        useCharacter.setState((state) => ({ opened: { app: message.app, count: (state.opened?.count ?? 0) + 1 } }))
        break
      case 'spectrum':
        useLive.setState({ spectrum: message.bars })
        break
      case 'cursor':
        useLive.setState({ cursorByHost: message.host })
        break
      case 'customize':
        useLooks.setState({ custom: { wallpapers: message.wallpapers, iconSets: message.iconSets } })
        break
      case 'westplay':
        useCabin.getState().setTruckScreen(!message.open)
        break
      case 'youtube':
        receiveState(message.state)
        break
      case 'gameShown':
        useLive.setState({ gameShown: message.shown })
        break
      case 'menuGone':
        useLive.setState({ menuGone: message.gone })
        break
      case 'placingSpeakers':
        useLive.setState({ placingSpeakers: message.on })
        break
      case 'screenSeen':
        // The cab's screen only: the message comes to the phones too (the host mirrors the cab page's), and the
        // phone in the hand is seen on foot (owner 2026-11-06: out of the truck an app opened black, its opening
        // animation held still).
        if (isPhonePage()) break
        useLive.setState({ screenSeen: message.seen })
        // Every CSS animation held where it is (shell.css), drawn again as it shows.
        document.documentElement.toggleAttribute('data-unseen', !message.seen)
        break
      case 'volumeShown':
        showVolume(message.volume)
        break
      case 'keybind':
        useLive.setState((live) => ({ keybind: { action: message.action, count: (live.keybind?.count ?? 0) + 1 } }))
        break
      case 'truckersmp':
        useLive.setState({ truckersmp: message.on, ...(message.on ? {} : { nearby: null }) })
        break
      case 'nearby':
        useLive.setState({
          nearby:
            message.server === null || message.local === null
              ? null
              : { server: message.server, local: message.local, players: message.players, at: now() },
        })
        break
      case 'game':
        // The game closed: the screen goes off as with the truck's electrics (the kept apps go with it), and
        // the next game's first telemetry powers it on afresh.
        if (!message.running) {
          useLive.setState({ telemetry: null })
          clearTimeout(poweringOff)
          poweringOff = undefined
          poweredTold = false
          useCabin.getState().powerEvent({ type: 'electrics', on: false, at: now() })
        }
        break
      case 'youtubeAccount':
        useYouTube.setState({ account: { signedIn: message.signedIn, avatar: message.avatar } })
        break
      case 'youtubeSignIn':
        useYouTube.setState({ signingIn: message.open })
        break
      case 'youtubeHandset':
        useYouTube.setState({ onHandset: message.on })
        break
      case 'onFoot':
        useLive.setState({ onFoot: message.on })
        break
      case 'quickSlot':
        window.dispatchEvent(new CustomEvent('maxdev-quick-slot', { detail: message.slot }))
        break
      case 'backpackOverlay':
        useBackpackOverlay.setState({ open: message.open, ...(message.open ? {} : { viewingKeypad: false, wanted: null }) })
        break
      case 'map':
        receiveMapFolder(message.folder, message.built)
        break
      case 'spotify':
        receiveSpotifyState(message.signedIn, message.playing, message.signingIn)
        break
      case 'spotifyAnswer':
        receiveSpotifyAnswer(message)
        break
      case 'spotifyPlayback':
        receivePlayback(message.playback)
        break
      case 'appleMusic':
        useAppleMusic.setState({
          signedIn: message.signedIn,
          playing: message.playing,
          signingIn: message.signingIn,
          avatar: message.avatar,
        })
        break
      case 'appleMusicAnswer':
        receiveAppleMusicAnswer(message)
        break
      case 'appleMusicPlayback':
        receiveAppleMusicPlayback(message.playback)
        break
      case 'youtubeMusic':
        receiveYouTubeMusicState(message)
        break
      case 'youtubeMusicAnswer':
        receiveYouTubeMusicAnswer(message)
        break
      case 'youtubeMusicPlayback':
        receiveYouTubeMusicPlayback(message.playback)
        break
      case 'youtubeAnswer': {
        const { type: _, id, ...answer } = message
        receiveAnswer(id, answer)
        break
      }
    }
  }
}

let latestNavigation = 0

/**
 * Navigates the way a player does, animated: an app grows out of the icon that opened it (`origin`) and
 * shrinks back into its Home or sidebar icon when it closes; Home and the Dashboard trade places
 * (state/launch.ts).
 *
 * Like a touchscreen, every press counts and the last one is what you see: a press during an animation
 * finishes it, presses overtaken by a later one apply at once, and the last one animates.
 */
export function go(action: NavigationAction, origin: LaunchOrigin | null = null): void {
  const id = ++latestNavigation
  afterRunningTransition(() => {
    const cabin = useCabin.getState()
    const before = cabin.navigation.route
    const after = navigate(cabin.navigation, action).route
    // Overtaken by a later press, nothing to change, or Home and the Dashboard trading places (animated live
    // by CabinApp's `Screens`): no View Transition.
    const betweenBases = before.kind !== 'app' && after.kind !== 'app'
    if (id !== latestNavigation || routeKey(after) === routeKey(before) || betweenBases) {
      cabin.navigate(action)
      return
    }
    animateNavigation(launchFor(before, after, origin), () => useCabin.getState().navigate(action))
  })
}

/** The brakes now (host brake_fade.rs, the `brakes` message): the discs' °C (the trailer's `null` without one)
 * and the brake left (percent); `null` until the host says. */
export const useBrakes = create<{ truck: number | null; trailer: number | null; strength: number | null }>()(() => ({
  truck: null,
  trailer: null,
  strength: null,
}))
