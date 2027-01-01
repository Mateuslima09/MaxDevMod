// MAXDEV CORE — Host <-> WebView2 bridge contract and runtime transport.
// Domain types are organized under `./protocol/` and re-exported here for 100% backwards compatibility.

import type { CustomWallpaper, IconSet } from './customize'
import type {
  AudioOutput,
  BrakeFadeLevel,
  BrakeHudCorner,
  BrakeHudLayout,
  BrakeHudSize,
  CameraNudge,
  CursorSize,
  Damping,
  DrlMode,
  FloatScreenAction,
  GameWeather,
  GearHudSettings,
  NeedsSettings,
  HeadlightColorPreset,
  HeadlightSettings,
  HighBeamColorPreset,
  KeybindAction,
  LowFront,
  PlannedRoute,
  RouteAction,
  RouteAnswer,
  ScreenFitValues,
  ScreenResolution,
  ShifterKind,
  Telemetry,
  TruckInfo,
  TypedEvent,
  TypingState,
  VirtualMirrors,
} from './protocol/vehicle'
import type {
  BankAnswer,
  FleetAnswer,
  FleetSnapshot,
  FuelBill,
  GameCurrency,
  JobInfo,
  JobMarketAnswer,
  JobMarketMode,
  JobMarketSnapshot,
  PendingLoan,
  WalletEntry,
  WalletLoan,
  WalletLoanOffer,
  GalleryPhoto,
} from './protocol/economy'
import type {
  AppleMusicAnswers,
  AppleMusicCommand,
  AppleMusicPlayback,
  Equalizer,
  SpotifyAnswers,
  SpotifyCommand,
  SpotifyPlayback,
  YouTubeAnswer,
  YouTubeCommand,
  YouTubeMusicAnswers,
  YouTubeMusicCommand,
  YouTubeMusicPlayback,
  YouTubeState,
} from './protocol/media'
import type { AlertGroup, PhoneNotification, TikTokCommand } from './protocol/mobile'
import type { DirtRates } from './dirtRates'

export * from './protocol/vehicle'
export * from './protocol/economy'
export * from './protocol/media'
export * from './protocol/mobile'

/** The PX radio as it is (crates/host radio_px.rs, from the plugin): its keys virtual-key codes, `place` right, up,
 * back (metres), turned, tilted, leaned (degrees) and its size (percent); `listening` the key being chosen. */
export interface RadioPx {
  type: 'radioPx'
  on: boolean
  hud: boolean
  locked: boolean
  rest: number
  keyTalk: number
  keyUse: number
  channel: number
  khz: number
  mode: number
  beep: number
  volume: number
  squelch: number
  hiss: number
  bright: number
  mute: boolean
  listening: number
  /** The microphone comes with the game's own talk key (`keyGame`, 0: none found). */
  gameRadio: boolean
  keyGame: number
  place: [number, number, number, number, number, number, number]
}

export type HostMessage =
  | RadioPx
  | {
      type: 'dirt'
      truckPct: number
      trailerPct: number
      atStation: boolean
      washing: boolean
      intensity: number
      simulateStation: boolean
      rainIntensity?: number
      rainTest?: boolean
      /** Seconds the bodywork drops take to dry after the rain, parked (45 unless chosen). */
      rainDryS?: number
      wetPct?: number
      showPieces?: boolean
      /** The pace per situation in force (the preset's or Personalizado's), and Personalizado's own. */
      rates?: DirtRates
      custom?: DirtRates
    }
  | { type: 'telemetry'; data: Telemetry }
  | { type: 'truck'; data: TruckInfo }
  | { type: 'job'; data: JobInfo }
  /** The player's account (crates/host wallet.rs), for the phone's Nupay: its balance (`null`: no save read yet)
   * and its entries, the newest first. */
  | {
      type: 'wallet'
      balance: number | null
      currency?: GameCurrency
      liveBank?: boolean
      bankUnlocked?: boolean
      loanLimit?: number
      availableCredit?: number
      minAfterRepay?: number
      entries: WalletEntry[]
      loans?: WalletLoan[]
      offers?: WalletLoanOffer[]
      pendingLoan?: PendingLoan | null
    }
  /** Live in-memory Nupay bank RPC result. */
  | { type: 'bankAnswer'; id: number; action: string; answer: BankAnswer }
  /** The phone's Fotos: its own photos and the game's screenshots, newest first (`taken`: the one just taken). */
  | { type: 'gallery'; photos: GalleryPhoto[]; captures: GalleryPhoto[]; taken?: string | null }
  /** The phone's Câmera: the photo taken (being made a JPG; the gallery follows), or none. */
  | { type: 'photoTaken'; outcome: 'developing' | 'cancelled' | 'failed' }
  /** A photo given to (or taken from) the truck or trailer with `plate`. */
  | { type: 'galleryUsed'; plate: string; answer: 'ok' | 'failed' }
  /** Live in-memory Fleet / Garage snapshot. */
  | { type: 'fleetSnapshot'; id: number; answer: FleetAnswer; data?: FleetSnapshot }
  /** Live in-memory Fleet / Garage action result (includes refreshed snapshot on `ok`). */
  | { type: 'fleetAnswer'; id: number; action: string; answer: FleetAnswer; data?: FleetSnapshot }
  /** `null` until the game has drawn a WestPlay screen. Checked against the known ids on arrival. */
  | { type: 'screen'; layout: string | null }
  /** Adjust Screen from a phone (cabin/state/screenFit.ts), relayed by the host to the cab's page: a change, the fit
   * set back (`reset`), or neither (the phone asking what it is). */
  | { type: 'screenFit'; change?: Partial<ScreenFitValues>; reset?: boolean }
  /** The cab's page's fit on the vehicle's screen now (`key`: `null`, no screen yet), relayed to the phones. */
  | { type: 'screenFitShown'; key: string | null; fit: ScreenFitValues }
  /** Central de rastreamento state synced from the in-game phone to remote QR phones. */
  | { type: 'centralSync'; state: unknown }
  /** Central de rastreamento command sent from a remote QR phone to the in-game phone. */
  | { type: 'centralCmd'; cmd: string; payload?: unknown }
  /** The settings the page applies: whether the truck's own strip stays beside WestPlay
   * (`westplay_host::settings::TruckStrip`), the wallpaper (`null`: none chosen yet) and the player's icon set
   * (`null`: WestPlay's own). Sent as the page loads and whenever they change. */
  | {
      type: 'settings'
      truckStrip: string
      /** The split screen (`westplay_host::settings::ScreenSettings::split`): `off`, `mapLeft` or `mapRight`. */
      split?: string
      /** Live screen sharpness tier (`gameDefault`, `standard`, `high`, `ultra`). */
      screenResolution?: ScreenResolution
      /** Keep the in-cabin screen powered on even when the truck's electrics/engine are off. */
      keepScreenOn?: boolean
      wallpaper?: string | null
      iconSet?: string | null
      /** Light or dark icons, or as the screen is (`IconStyle`). */
      iconStyle?: string
      /** The opening chosen in the MaxDevMod Launcher (cabin/boot/abertura). */
      intro?: string
      /** The player's own tone curve (Settings › Equalizer), and whether it plays (Custom) or not (Recommended). */
      equalizer?: Equalizer
      equalizerCustom?: boolean
      /** Who walks in the Modo Personagem (a place in `CHARACTER_PEOPLE`), for the phone's Personagem app. */
      characterPerson?: number
      /** The Modo Personagem's switches (the app's settings): the cargo's papers, coupling by hand, refuelling
       * by hand, paying that fuel at the pump's attendant. */
      freightPapers?: boolean
      manualCoupling?: boolean
      manualRefuel?: boolean
      payAttendant?: boolean
      /** Which of the game's virtual mirrors show (the phones' Settings). */
      virtualMirrors?: VirtualMirrors
      /** The virtual mirrors on all the time in the cab, or only while reversing (the reversing camera's option). */
      virtualMirrorsAlways?: boolean
      /** Whether the game sets the suspension back by itself (the phone's Suspensão app). */
      suspensionAutoReset?: boolean
      /** The suspension by itself: lowered on the motorway, normal in town (the Suspensão app). */
      suspensionAuto?: boolean
      /** Seconds of rough road before automatic suspension raises (1..=5). */
      suspensionAutoDelay?: number
      /** Seconds of smooth road before automatic suspension lowers back down (3..=15). */
      suspensionAutoReturn?: number
      /** Seconds of hard braking before automatic suspension raises a little (1..=5). */
      suspensionAutoBrake?: number
      /** Brake fade (the phone's Freios app, owner 2026-11-21). */
      brakeFade?: boolean
      brakeFadeLevel?: BrakeFadeLevel
      brakeSquealVolume?: number
      brakeWarningVolume?: number
      brakeHud?: boolean
      brakeHudCorner?: BrakeHudCorner
      brakeHudSize?: BrakeHudSize
      brakeHudOnFoot?: boolean
      brakeHudLayout?: BrakeHudLayout
      brakeSmoke?: boolean
      policeInspection?: boolean
      brakeAlarm?: number
      /** How low the front may go (the Suspensão app). */
      suspensionLowFront?: LowFront
      /** How firm the dampers are (the Suspensão app). */
      suspensionDamping?: Damping
      /** How big the mouse's dot is (the phones' Settings). */
      cursorSize?: CursorSize
      /** Where YouTube & music audio plays (`cabin` = cab speakers + muffled outside, `device` = phone/iPad). */
      audioOutput?: AudioOutput
      /** Faróis (Headlights) app settings. */
      headlights?: HeadlightSettings
      /** Câmbio (Gear HUD) settings. */
      gearHud?: GearHudSettings
      /** Vida do Motorista's settings. */
      needs?: NeedsSettings
    }
  /** How full the driver's hunger, thirst and sleep are (0 to 100), and the key that hides their rings. */
  | { type: 'needs'; hunger: number; thirst: number; sleep: number; bathroom: number; calm: number; key: number; interactionKey: number | null; shopKey?: number; shopInteractionKey?: number | null; pumpKey?: number; pumpInteractionKey?: number | null; hotelKey?: number; hotelInteractionKey?: number | null; hotelLeft?: number | null; quickKeys?: [number, number | null][] }
  /** Live gearbox & H-shifter range/splitter state published by the plugin. */
  | {
      type: 'gearbox'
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
    }
  /** The player's own wallpapers and icon sets (shared/customize.ts), their files at `CABIN_FILES`. */
  | { type: 'customize'; wallpapers: CustomWallpaper[]; iconSets: IconSet[] }
  /** The music's spectrum as it plays, while the page asks for it (`spectrum`): bars from the lows to the
   * highs, spaced by octaves, each 0 (silent) to 255; all 0 when it stops. */
  | { type: 'spectrum'; bars: number[] }
  /** Whether the host draws the screen's cursor (into the frames the game takes, where the mouse is at once), or
   * the page draws its own (crates/host cursor.rs). */
  | { type: 'cursor'; host: boolean }
  /** The cities whose garages the player owns, and their headquarters', from their latest save. */
  | { type: 'garages'; owned: string[]; headquarters: string | null }
  /** The game's answer to the page's `route` request `id`. */
  | { type: 'routeAnswer'; id: number; answer: RouteAnswer }
  /** Live in-memory Job Market snapshot (Bolsa de Fretes) for `jobMarketRefresh` request `id`. */
  | { type: 'jobMarketSnapshot'; id: number; answer: JobMarketAnswer; data?: JobMarketSnapshot }
  /** Live in-memory Job Market accept result for `jobMarketAccept` request `id`. */
  | { type: 'jobMarketAnswer'; id: number; answer: JobMarketAnswer }
  /** On-demand cargo icon PNG data URL for `jobMarketIcon` request `id`. */
  | { type: 'jobMarketIcon'; id: number; dataUrl: string | null }
  /** WestPlay's own routes for the page's `routes` request `id` (none: no road graph, or no way there). */
  | { type: 'routes'; id: number; routes: PlannedRoute[] }
  /** Whether the game's GPS follows the route picked (`follow` request `id`): `answer` "ownWay" when the
   * game takes another way however held, else the game's answer. */
  | { type: 'followed'; id: number; follows: boolean; answer: string }
  /** What stopping at each place of the page's `detours` request `id` adds to the trip (seconds on the map's
   * ground, in the order asked; `null`: not known). */
  | { type: 'detours'; id: number; seconds: (number | null)[] }
  /** A job's way for the page's `jobRoute` request `id` ([x, z] metres; `null`: none found). */
  | { type: 'jobRoute'; id: number; line: [number, number][] | null }
  /** What the player typed on their own keyboard, oldest first (a paste comes as its text). */
  | { type: 'typed'; events: TypedEvent[] }
  /** Whether the player's own keyboard types into the field selected. */
  | { type: 'typingState'; state: TypingState }
  /** Whether the player plays on a map by HVT, which WestPlay doesn't allow; and the game's language. */
  | { type: 'mapBlock'; hvt: boolean; language: string | null }
  /** Whether the player's profile has the game's time zones on (its clock the time where the truck is). */
  | { type: 'timeZones'; on: boolean }
  /** The game's GPS route: its map nodes in order, `[x, z, forward x, forward z, distance left]` (metres;
   * the road's direction, either way along it; the distance left from the node to the destination, as the
   * game counts distances). `null` without a route. */
  | { type: 'route'; id: number | null; nodes: [number, number, number, number, number][] | null }
  /** The ways through the route's junctions (the junction's own lanes, from the game's files): each from
   * the node it starts at to the next, as `[x, z]` points; and the turns there, by the same node: the
   * turn (`right`, `exit-left`, `roundabout`…), its angle (degrees, right positive) and a roundabout's
   * exit; and how far to the right of its way the route runs at its nodes on roads (metres: on the
   * carriageway it drives on, where a road is drawn as two), by node. */
  | {
      type: 'routePaths'
      id: number
      paths: [number, [number, number][]][]
      maneuvers: [number, string, number, number | null][]
      shifts: [number, number][]
    }
  /** The truck's progress along the route: the index of the map node ahead of it. */
  | { type: 'routeNext'; next: number }
  /** Open (or close) WestPlay on the truck's screen: the companion window's switch. */
  | { type: 'westplay'; open: boolean }
  /** The game's weather (`null` when it can't be read: no game, or a game version whose weather the host
   * doesn't know). */
  | { type: 'weather'; weather: GameWeather | null }
  /** The brakes (host brake_fade.rs): the truck's and the trailer's discs (°C; the trailer's `null` without
   * one) and how much brake is left (percent). Once a second. */
  | { type: 'brakes'; truck: number; trailer: number | null; strength: number }
  /** How YouTube's player plays (`null`: YouTube isn't running). */
  | { type: 'youtube'; state: YouTubeState | null }
  /** YouTube's answer to the page's question `id` (a `youtube` command with an `id`). */
  | ({ type: 'youtubeAnswer'; id: number } & YouTubeAnswer)
  /** Whether the game's window shows (`false`: minimised, or on another desktop; in front or not: Lossless
   * Scaling's window is in front of it). */
  | { type: 'gameShown'; shown: boolean }
  /** Whether WestPlay's screen is in the game's view (not with the camera outside the cab, nor in its menu). */
  | { type: 'screenSeen'; seen: boolean }
  /** The player's stops along the route `id`: their map nodes' indices in it, ascending (not WestPlay's own
   * waypoints, nor the destination). */
  | { type: 'routeStops'; id: number | null; stops: number[] }
  /** The game's menu gone while it's still paused: its still picture before the truck moves on. */
  | { type: 'menuGone'; gone: boolean }
  /** The truck's speakers being placed in the cab itself (crates/host cab_placing.rs), or not any more. */
  | { type: 'placingSpeakers'; on: boolean }
  /** The phone in the game taken out on one of its apps (the keybind for its Personagem: crates/host). */
  | { type: 'openApp'; app: string }
  /** TikTok under the phone in the game's page (crates/host tiktok.rs): whether it's signed in (`null`: not known
   * yet) and as whom, whether its sign-in window is open, and whether the account's LIVE is on. */
  | { type: 'tiktok'; signedIn: boolean | null; user: string | null; signingIn: boolean; live: boolean }
  /** A notification for the phone to show and sound: what happened on the player's TikTok LIVE (who followed,
   * sent a gift, shared or subscribed; a gift's name and how many). */
  | ({ type: 'phoneNotification' } & PhoneNotification)
  /** The cargo's paper for the phone in the game's page to show in place of the phone (crates/host; the plugin's
   * `freight`): the nota fiscal to sign at the pick-up, the recipient's signature at the delivery; `null`: none. */
  | {
      type: 'paper'
      stage: 'pickup' | 'delivery' | 'lockPull' | 'lockPush' | 'legsUp' | 'legsDown' | 'inspection' | 'shop' | 'hotel' | null
      /** The shop's: what was taken off its shelves (each thing's name and how many), if it was walked into. */
      basket?: Record<string, number> | null
      /** And how many of each it still has, if said. */
      stock?: Record<string, number> | null
    }
  /** Whether the suspension's auto reset is in the games' options as chosen (else: once the games close). */
  | { type: 'suspensionOption'; applied: boolean }
  /** The fuel filled by hand at a pump, to pay on the phone's Nupay at its attendant (crates/host; the plugin's
   * `refuel`); `null`: none. */
  | { type: 'fuelBill'; bill: FuelBill | null }
  /** A keybind of the player's (the companion's Controls), pressed in the game. */
  | { type: 'keybind'; action: KeybindAction }
  /** A volume the player's phone set (0 to 1), for the cab to show as for a keybind (crates/host remote.rs). */
  | { type: 'volumeShown'; volume: number }
  /** Whether the game runs. As it closes, the host closes the web players; the page powers off and forgets
   * its last telemetry. */
  | { type: 'game'; running: boolean }
  /** Whether the game runs under TruckersMP (the page shows its other players, from TruckersMP's map feed). */
  | { type: 'truckersmp'; on: boolean }
  /** Under TruckersMP, the players around the player from its SDK (the plugin's): its game server's id, the
   * player's own number on it, and each other player's number, world x and z (m) and heading (turns); `null`s
   * and none when there are none to tell. */
  | { type: 'nearby'; server: number | null; local: number | null; players: [number, number, number, number][] }
  /** Whether YouTube is signed in, and the picture to show for the player: nothing else of the account. */
  | { type: 'youtubeAccount'; signedIn: boolean; avatar: string | null }
  /** Whether Google's sign-in window is open on the PC's desktop. */
  | { type: 'youtubeSignIn'; open: boolean }
  /** Whether YouTube's video visual is currently shown inside the in-game iPad/phone (not under the cab). */
  | { type: 'youtubeHandset'; on: boolean }
  /** Live Modo Personagem state: true while the driver is walking on foot outside the truck. */
  | { type: 'onFoot'; on: boolean }
  /** Opens or closes the standalone Backpack / Cabin Glovebox HUD overlay (no phone bezel). */
  | { type: 'backpackOverlay'; open: boolean }
  /** The key of one of the backpack's quick places (0 to 3) pressed in the game. */
  | { type: 'quickSlot'; slot: number }
  /** The map the cab shows: its folder in WestPlay's maps (served at `https://westplay.maps/`), and when it
   * was built; `null` for none (none built yet). */
  | { type: 'map'; folder: string | null; built: number | null }
  /** Spotify's web player: whether it's signed in and playing (`null`: not running), and whether its sign-in
   * window is open on the PC's desktop. Nothing else of the account. */
  | { type: 'spotify'; signedIn: boolean | null; playing: boolean | null; signingIn: boolean }
  /** Spotify's answer to the Spotify app's question `id` (`failed`: Spotify didn't answer). */
  | ({ type: 'spotifyAnswer'; id: number; failed?: boolean } & Partial<SpotifyAnswers>)
  /** What Spotify plays (on WestPlay, or elsewhere on the account through Spotify Connect); `null`: nothing. */
  | { type: 'spotifyPlayback'; playback: SpotifyPlayback | null }
  /** Apple Music's web player: whether it's signed in and playing (`null`: not running), and whether its
   * sign-in window is open on the PC. */
  | {
      type: 'appleMusic'
      signedIn: boolean | null
      playing: boolean | null
      signingIn: boolean
      /** The account's picture (its Apple Music profile's), if it has one. */
      avatar: string | null
    }
  /** Apple Music's answer to the Music app's question `id` (`failed`: Apple Music didn't answer). */
  | ({ type: 'appleMusicAnswer'; id: number; failed?: boolean } & Partial<AppleMusicAnswers>)
  /** What Apple Music plays; `null`: nothing. */
  | { type: 'appleMusicPlayback'; playback: AppleMusicPlayback | null }
  /** YouTube Music's web player: whether it's signed in and playing (`null`: not running), whether its sign-in
   * window is open on the PC, and the account's picture (Google's). YouTube's sign-in: they share it. */
  | {
      type: 'youtubeMusic'
      signedIn: boolean | null
      playing: boolean | null
      signingIn: boolean
      avatar: string | null
    }
  /** YouTube Music's answer to the app's question `id` (`failed`: YouTube Music didn't answer). */
  | ({ type: 'youtubeMusicAnswer'; id: number; failed?: boolean } & Partial<YouTubeMusicAnswers>)
  /** What YouTube Music plays; `null`: nothing. */
  | { type: 'youtubeMusicPlayback'; playback: YouTubeMusicPlayback | null }

export type PageMessage =
  | { type: 'ready' }
  /** Adjust Screen from a phone (cabin/state/screenFit.ts), relayed by the host to the cab's page: a change, the fit
   * set back (`reset`), or neither (the phone asking what it is). */
  | { type: 'screenFit'; change?: Partial<ScreenFitValues>; reset?: boolean }
  /** The cab's page's fit on the vehicle's screen now (`key`: `null`, no screen yet), relayed to the phones. */
  | { type: 'screenFitShown'; key: string | null; fit: ScreenFitValues }
  /** Central de rastreamento state synced from the in-game phone to remote QR phones. */
  | { type: 'centralSync'; state: unknown }
  /** Central de rastreamento command sent from a remote QR phone to the in-game phone. */
  | { type: 'centralCmd'; cmd: string; payload?: unknown }
  /** A startup stage reached (the boot screens shown), for the host's startup log. */
  | { type: 'startup'; stage: string }
  /** Whether WestPlay is open on the truck's screen (or the truck's original screen shows): posted as the
   * page connects and whenever it changes, for the companion window. */
  | { type: 'westplay'; open: boolean }
  /** The wallpaper chosen in Settings (wallpapers.ts), kept with WestPlay's settings (the companion's too). */
  | { type: 'wallpaper'; id: string }
  /** The Vehicle Bar (the truck's strip) kept or not, chosen in Settings › Appearance, kept the same way. */
  | { type: 'truckStrip'; strip: 'auto' | 'off' }
  /** Live screen sharpness tier chosen in Settings › Adjust Screen, applied immediately on the next frame. */
  | { type: 'screenResolution'; resolution: ScreenResolution }
  /** Keep the in-cabin screen powered on even when the truck's electrics/engine are off. */
  | { type: 'keepScreenOn'; on: boolean }
  /** Live 3D dirt & bodywork water-drops settings + wash command from the phone/iPad. */
  | {
      type: 'dirt'
      intensity?: number
      simulateStation?: boolean
      wash?: boolean
      rainIntensity?: number
      rainTest?: boolean
      /** Seconds the bodywork drops take to dry after the rain, parked (kept with the settings). */
      rainDryS?: number
      showPieces?: boolean
      /** Personalizado's pace per situation (a slider moved; `intensity` 5 with it). */
      custom?: DirtRates
    }
  /** Faróis (Headlights) app settings update. */
  | {
      type: 'headlights'
      autoLights?: boolean
      drl?: DrlMode
      lowColor?: HeadlightColorPreset
      highColor?: HighBeamColorPreset
      intensity?: number
      range?: number
      angle?: number
      pitch?: number
      highIntensity?: number
      highRange?: number
      highAngle?: number
      highPitch?: number
    }
  /** Faróis app: crisp 2x courtesy high-beam flash. */
  | { type: 'headlightsFlash' }
  /** The players' tone, set in Settings › Equalizer: the player's curve, and whether it plays (Custom) or the
   * speakers as tuned (Recommended); kept with WestPlay's settings and played by every player. */
  | ({ type: 'equalizer'; custom: boolean } & Equalizer)
  /** The music's spectrum wanted (Settings › Equalizer open) or not: the host answers `spectrum` as it plays. */
  | { type: 'spectrum'; on: boolean }
  /** Placing the truck's speakers in the cab itself (Settings › Sound): to start, or to finish. */
  | { type: 'placeSpeakers'; on: boolean }
  /** Whether what's under the cursor is light: the host draws it dark there. */
  | { type: 'cursorLight'; light: boolean }
  /** A volume the phone page set (0 to 1): the host has the cab show it (crates/host remote.rs). */
  | { type: 'volumeShown'; volume: number }
  /** One of the truck's commands (the game's control by name: `westplay_shared::TRUCK_COMMANDS`) pressed or let
   * go in the phone's Commands app; the plugin gives it to the game as held (crates/host truck_commands.rs). */
  | { type: 'truckCommand'; command: string; down: boolean }
  /** A change to the game's GPS route (Maps' search), at a map node (its uid, hex) for going or adding a
   * stop; the host answers with `routeAnswer` and the same `id`. */
  | { type: 'route'; id: number; action: RouteAction; node?: string }
  /** The routes to a map node (its uid, hex) from where the truck is, to offer before Go (Directions). */
  | { type: 'routes'; id: number; node: string }
  /** Go along the route at `index` of those offered for `routes` request `id`: the host hands it to the
   * game's GPS and answers `followed`. */
  | { type: 'follow'; id: number; index: number }
  /** What stopping at each of these map nodes (uids, hex) would add to the trip the game's route makes. */
  | { type: 'detours'; id: number; nodes: string[] }
  /** A job's way from its sender to its receiver, only to show (the job market's map): each a map node (uid,
   * hex) if its company is known, and where it is (metres). */
  | { type: 'jobRoute'; id: number; ends: [JobRouteEnd, JobRouteEnd] }
  /** Nupay's history let go, its balance kept (crates/host wallet.rs): the account comes back without it. */
  | { type: 'walletClear' }
  /** Request or cancel a new bank loan queued for the next game restart (owner 2026-11-22). */
  | { type: 'walletLoan'; amount: number; days: number; rate: number }
  | { type: 'walletLoanCancel' }
  /** Who walks in the Modo Personagem, chosen in the phone's Personagem app (a place in `CHARACTER_PEOPLE`). */
  | { type: 'characterPerson'; person: number }
  /** The text field selected, a number that changes with every selection (0: none), for the player's own
   * keyboard to type into while the truck stands still. */
  | { type: 'typing'; selection: number }
  /** A command for YouTube's player, or a question for YouTube (answered with `youtubeAnswer`). */
  | { type: 'youtube'; command: YouTubeCommand }
  /** A command for Spotify's web player (`westplay_host::spotify::Command`): `show` places it, in the frame's
   * pixels, where the Spotify app cuts the page open. */
  | { type: 'spotify'; command: SpotifyCommand }
  /** A command for Apple Music's web player (`westplay_host::apple_music::Command`). */
  | { type: 'appleMusic'; command: AppleMusicCommand }
  /** A command for YouTube Music's web player (`westplay_host::youtube_music::Command`). */
  | { type: 'youtubeMusic'; command: YouTubeMusicCommand }
  /** A command for TikTok under the phone in the game's page (`westplay_host::tiktok::Command`): the phone in
   * the game's alone to send. */
  | { type: 'tiktok'; command: TikTokCommand }
  /** A command for YouTube running in the in-game iPad/phone (shares YouTube's ad-free engine). */
  | { type: 'handsetYoutube'; command: YouTubeCommand }
  /** Whether a notification is on the phone's screen: put away, its top stays in view meanwhile. */
  | { type: 'phoneBanner'; showing: boolean }
  /** The game's notifications' groups turned off in the phone's Settings. */
  | { type: 'alerts'; off: AlertGroup[] }
  /** One of each of the game's notifications, to see and hear them. */
  | { type: 'testAlerts' }
  /** The cargo's paper collected, signed and stamped, or put down (`collected` false): the phone in the game's. */
  | { type: 'paperDone'; collected: boolean; bought?: Record<string, number> }
  /** How much more the backpack takes (grams). */
  | { type: 'backpackRoom'; grams: number }
  /** The trailer's crank turned so far (0 to 1): the person in the game turns theirs, slower. */
  | { type: 'crankTurned'; share: number }
  /** The fuel's bill paid on Nupay: `amount` in the game's money (negative), about `detail`. */
  | { type: 'fuelPaid'; id: number; amount: number; detail: string }
  /** The basket of the station's shop, to pay from the game's account (`amount` in the game's money); answered by a
   * `bankAnswer` with its `id`. */
  | { type: 'shopPay'; id: number; amount: number; detail: string }
  /** The fuel's bill put down without paying. */
  | { type: 'fuelPutDown'; id: number }
  /** The phone's Câmera: put away for the player to frame the game's view and click. */
  | { type: 'photoAim' }
  /** The phone's Fotos: its photos and the game's screenshots, please. */
  | { type: 'galleryList' }
  /** One of the phone's own photos deleted. */
  | { type: 'galleryDelete'; id: string }
  /** A photo as the picture of the truck or trailer with this plate. */
  | { type: 'galleryUse'; id: string; country: string; plate: string }
  /** The truck's or trailer's picture back to its brand's. */
  | { type: 'galleryForget'; country: string; plate: string }
  | { type: 'closeBackpack' }
  | { type: 'policeInspection'; on: boolean }
  | { type: 'policeTrigger' }
  /** The Central de rastreamento has the truck blocked (crates/plugin central.rs cuts the engine), or not. */
  | { type: 'centralBlock'; on: boolean }
  /** Where the cab's camera sits on a seat (0 driver's, 1 passenger's, 2 bed), centimetres (seats/store.ts). */
  | { type: 'seatNudge'; seat: number; side: number; up: number; forward: number }
  /** The cargo's papers, on or off (the phone's Settings). */
  | { type: 'freightPapers'; on: boolean }
  /** Manual trailer coupling on foot, on or off (the phone's Settings). */
  | { type: 'manualCoupling'; on: boolean }
  /** Refuelling by hand at the truck's tank, on or off (the phone's Settings). */
  | { type: 'manualRefuel'; on: boolean }
  /** Paying the fuel filled by hand at the pump's attendant, on or off (a phone's Settings). */
  | { type: 'payAttendant'; on: boolean }
  /** Which of the game's virtual mirrors show on the screen (a phone's Settings, owner 2026-11-18). */
  | { type: 'virtualMirrors'; which: VirtualMirrors }
  /** The virtual mirrors on all the time in the cab (they cost frames), or only while reversing (the default). */
  | { type: 'virtualMirrorsAlways'; on: boolean }
  /** Whether the game sets the suspension back by itself (the phone's Suspensão app). */
  | { type: 'suspensionAutoReset'; on: boolean }
  /** The suspension by itself, on or off (the Suspensão app, owner 2026-11-19). */
  | { type: 'suspensionAuto'; on: boolean }
  /** Seconds of rough road before automatic suspension raises (1..=5, owner 2026-11-22). */
  | { type: 'suspensionAutoDelay'; secs: number }
  /** Seconds of smooth road before automatic suspension lowers back down (3..=15, owner 2026-11-22). */
  | { type: 'suspensionAutoReturn'; secs: number }
  /** Seconds of hard braking before automatic suspension raises a little (1..=5, owner 2026-11-23). */
  | { type: 'suspensionAutoBrake'; secs: number }
  /** Brake fade (the Freios app, owner 2026-11-21): on or off, how soon, the sounds' volumes (0 off..100), the HUD. */
  | { type: 'brakeFade'; on: boolean }
  | { type: 'brakeFadeLevel'; which: BrakeFadeLevel }
  | { type: 'brakeSqueal'; volume: number }
  | { type: 'brakeWarning'; volume: number }
  | { type: 'brakeHud'; on: boolean }
  | { type: 'brakeHudCorner'; which: BrakeHudCorner }
  | { type: 'brakeHudSize'; which: BrakeHudSize }
  | { type: 'brakeHudOnFoot'; on: boolean }
  /** The brakes' HUD's fine place, size and transparency (only what changed). */
  | ({ type: 'brakeHudLayout' } & Partial<BrakeHudLayout>)
  | { type: 'brakeSmoke'; on: boolean }
  /** When the brake alarm comes (°C on the realistic level). */
  | { type: 'brakeAlarm'; celsius: number }
  /** How low the front may go (the Suspensão app): counts from the game's next start. */
  | { type: 'suspensionLowFront'; which: LowFront }
  /** How firm the dampers are (the Suspensão app): counts from the game's next start. */
  | { type: 'suspensionDamping'; which: Damping }
  /** How big the mouse's dot is on the truck's screen and the phone (a phone's Settings, owner 2026-11-19). */
  | { type: 'cursorSize'; which: CursorSize }
  /** Where the reversing camera shows the game's mirrors (frame pixels, the page see-through there); width 0: not. */
  | { type: 'mirrorCamera'; x: number; y: number; width: number; height: number }
  /** The reversing camera moved by the player on its screen (crates/plugin rear_camera.rs `nudged`), kept for the
   * truck or trailer it's on. */
  | { type: 'cameraNudge'; action: CameraNudge }
  /** MaxDevMod's floating screen in the cab (crates/plugin float_screen.rs): switched on or off, moved, turned. */
  | { type: 'floatScreen'; action: FloatScreenAction }
  /** 3D Cabin Air Hose (crates/plugin air_hose.rs): toggle, HUD visibility, independent Base & Nozzle adjustment, keys. */
  | { type: 'airHose'; action: string; value?: number }
  /** The PX radio in the cab (crates/plugin radio_px): a press of its app's, or `estado` to be told how it is. */
  | { type: 'radioPx'; action: string; value?: number }
  /** Live in-memory Job Market (Bolsa de Fretes): ask the plugin to snapshot live offers. */
  | { type: 'jobMarketRefresh'; id: number }
  /** Live in-memory Job Market: ask the plugin to accept an offer directly on the main thread. */
  | { type: 'jobMarketAccept'; id: number; mode: JobMarketMode; companyPtr: string; offerPtr: string }
  /** Live in-memory Job Market: ask the plugin to cancel the active job on the main thread. */
  | { type: 'jobMarketCancel'; id: number }
  /** On-demand cargo icon image lookup from game/DLC/mod archives. */
  | { type: 'jobMarketIcon'; id: number; icon: string; cargoId: string }
  /** Live in-memory Nupay Bank RPCs (zero restart). */
  | { type: 'bankRefresh'; id: number }
  | { type: 'bankTakeLoan'; id: number; offerIndex: number }
  | { type: 'bankRepayLoan'; id: number; loanIndex: number }
  /** Live in-memory Company / Fleet & Garage RPCs (zero restart). */
  | { type: 'fleetRefresh'; id: number }
  | { type: 'fleetDriveTruck'; id: number; truckPtr: string }
  | { type: 'fleetUseTrailer'; id: number; trailerPtr: string }
  | { type: 'fleetStoreTrailer'; id: number }
  | { type: 'fleetUpgradeGarage'; id: number; garagePtr: string }
  /** Switch the in-game handheld overlay live between iPhone (340x720) and vertical iPad (560x760). */
  | { type: 'phoneDevice'; device: 'phone' | 'ipad' }
  /** Switch media audio output live between truck cab speakers (`cabin`) and phone/iPad (`device`). */
  | { type: 'audioOutput'; which: AudioOutput }
  /** Câmbio (Gear HUD) live settings update (position, size, scale, opacity, RPM bar, visibility). */
  /** Vida do Motorista: a change of its settings; something had from the backpack; all full again. */
  | { type: 'needsConfig'; patch: Partial<NeedsSettings> }
  | { type: 'needsHad'; item: string }
  | { type: 'needsFill' }
  | { type: 'shopKey'; key: number }
  | { type: 'pumpKey'; key: number }
  | { type: 'hotelKey'; key: number }
  | { type: 'openBackpack' }
  | {
      type: 'gearHud'
      enabled?: boolean
      corner?: BrakeHudCorner
      size?: BrakeHudSize
      onFoot?: boolean
      showRpm?: boolean
      offsetX?: number
      offsetY?: number
      scalePct?: number
      opacityPct?: number
      g29RpmLeds?: boolean
    }

interface WebViewBridge {
  addEventListener(type: 'message', listener: (event: { data: HostMessage }) => void): void
  removeEventListener(type: 'message', listener: (event: { data: HostMessage }) => void): void
  postMessage(message: PageMessage): void
}

declare global {
  interface Window {
    chrome?: { webview?: WebViewBridge }
    /** The phone page (phone/socket.ts): its host is the PC it was served from, not WebView2's. */
    westplayPhone?: boolean
    /** The phone in the game's page (handset.html): beside the cab's, on its browser. */
    westplayHandset?: boolean
  }
}

/** The cabin page as a live demo in the companion's onboarding (`cabin.html?demo`): never the host's page,
 * even inside a WebView2 (the companion's own). See cabin/demo.ts. */
export const IS_DEMO = typeof location !== 'undefined' && new URLSearchParams(location.search).has('demo')

/**
 * The first id of the page's requests to the host (the music apps' questions, the Maps app's routes): the phone
 * page's from far above the cab's, so the answers each gets, the cab's and the phone's alike, are told apart by id.
 */
export function firstRequestId(): number {
  if (typeof window === 'undefined') return 1
  // The phone in the game's page on the player's phone is both: apart from either.
  if (window.westplayHandset && window.westplayPhone) return 1_500_000_000
  return window.westplayHandset ? 2_000_000_000 : window.westplayPhone ? 1_000_000_000 : 1
}

/** Whether the page runs inside the WestPlay host (and not in a plain browser preview, nor as the demo). */
export function isInHost(): boolean {
  return !IS_DEMO && window.chrome?.webview !== undefined
}

/**
 * Whether YouTube's picture is under this page: the cab's alone, inside the host. Not on a player's phone (its way
 * to the PC stands in for WebView2's: isInHost) nor the phone in the game, which have nothing under them (owner
 * 2026-11-03: the phone's panel was cut open to nothing).
 */
export function hasVideoUnder(): boolean {
  return isInHost() && !window.westplayPhone && !window.westplayHandset
}

/** Whether the page is one of the phones' (a player's, or the phone in the game): YouTube's picture can't show there. */
export function isPhonePage(): boolean {
  return window.westplayPhone === true || window.westplayHandset === true
}

/**
 * Calls `listener` for every host message. Returns the unsubscribe function.
 *
 * Subscribing also tells the host the page is ready, so it sends the current state again: anything it
 * sent before this page (re)loaded was lost, and some state (like the truck) is only sent on change.
 */
export function subscribeHostMessages(listener: (message: HostMessage) => void): () => void {
  const webview = window.chrome?.webview
  if (!webview) return () => {}
  const onMessage = (event: { data: HostMessage }) => listener(event.data)
  webview.addEventListener('message', onMessage)
  webview.postMessage({ type: 'ready' })
  return () => webview.removeEventListener('message', onMessage)
}

/** Sends a message to the host (nothing happens in a plain browser preview). */
export function postToHost(message: PageMessage): void {
  window.chrome?.webview?.postMessage(message)
}

/** An end of a job's way (`jobRoute`). */
export interface JobRouteEnd {
  node?: string
  x: number
  z: number
}
