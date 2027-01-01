// MAXDEV CORE / GAME INTEGRATION — Telemetry, truck, weather, headlights, camera, HUD, and routing protocol types.

/** Live screen sharpness tier applied in D3D11 on the next frame (without restarting the game). */
export type ScreenResolution = 'gameDefault' | 'standard' | 'high' | 'ultra'

/**
 * Messages from the WestPlay host to the cabin page (WebView2 web messages). Mirrors the Rust side:
 * `westplay_shared::Telemetry`, `westplay_shared::TruckInfo`, the screen layout the game draws WestPlay on
 * (an id from crates/shared/screen_layouts.txt), and the app's dev commands.
 */

export interface Telemetry {
  x: number
  y: number
  z: number
  /** Turns (0..1), 0 = north. */
  heading: number
  pitch: number
  roll: number
  /** m/s, negative when reversing. */
  speed: number
  engineRpm: number
  gear: number
  displayedGear: number
  cruiseControlSpeed: number
  /** Litres. */
  fuel: number
  /** km. */
  fuelRange: number
  /** m / s / m/s (0 = no limit known). */
  navigationDistance: number
  navigationTime: number
  navigationSpeedLimit: number
  /** Minutes since day 0, 00:00 (day 0 is a Monday): the player's own time, which a job's times are in. */
  gameTime: number
  /** In a Convoy session, the session's time less the player's own, in-game minutes (0 out of one): the cab's
   * clock shows `gameTime` plus this ([`cabClock`]). */
  multiplayerTimeOffset: number
  localScale: number
  dashboardBacklight: number
  electricEnabled: boolean
  engineEnabled: boolean
  parkingBrake: boolean
  lowBeam: boolean
  highBeam: boolean
  leftBlinker: boolean
  rightBlinker: boolean
  paused: boolean
  /** The steering as the truck has it (-1 to 1, left positive). */
  steering: number
  /** The reversing camera's (cabin/reversing): the steered wheels' turn (radians, left positive), and the truck
   * laid out in its own space (metres, z back): its steered axle, the axle it turns about, its fifth wheel, its
   * rear end and its half width (0 until known). */
  wheelSteering: number
  frontAxleZ: number
  rearAxleZ: number
  hookZ: number
  rearZ: number
  halfWidth: number
  /** The first trailer, coupled: where it is and how it's turned (turns), and laid out in its own space (its
   * kingpin, its axle, its rear end, its half width). */
  trailerConnected: boolean
  trailerX: number
  trailerY: number
  trailerZ: number
  trailerHeading: number
  trailerHookZ: number
  trailerAxleZ: number
  trailerRearZ: number
  trailerHalfWidth: number
  /** The parking sensors through the game's own physics (crates/plugin ray.rs): each rear sensor's nearest thing
   * (metres, in cabin/reversing/sensor.ts SENSORS' order; -1: nothing in range, or not known), and how the rays
   * are (`rays`: 0 not yet, 1 working, 2 off after the game closed while they were tested, 3 not available). */
  raySensors: number[]
  rays: number
  /** Whether the game drew its rear-view mirrors lately (crates/plugin mirror.rs): the reversing camera shows them. */
  mirror: boolean
  /** Whether the plugin's reversing camera is settled and can be shown (the page covers the screen till then). */
  cameraReady?: boolean
  /** The reversing camera as the player moved it for this truck or trailer (metres: further back, higher, sideways). */
  cameraBack?: number
  cameraUp?: number
  cameraSide?: number
  /** And turned (degrees: further up, to the right, how much wider, lateral roll: rear_camera.rs `nudge`). */
  cameraTilt?: number
  cameraTurn?: number
  cameraWide?: number
  cameraRoll?: number
  /** How many units are coupled behind the truck: 1 a trailer of its own, 2 a bitrem, 3 a rodotrem (its dolly counts).
   * From 2 the reversing screen shows the camera over the cab, without guide lines nor sensors. Missing from an
   * older plugin. */
  trailerUnits?: number
  /** The parking sensors as the player moved them for this truck or trailer (metres: further back, higher, right). */
  sensorBack?: number
  sensorUp?: number
  sensorSide?: number
  /** MaxDevMod's floating screen (float_screen.rs): switched on, drawn lately (the camera in the cab), and its move in
   * this truck (metres right, up, forward; degrees turned right, tilted up, rolled right). Missing from an older plugin. */
  floatOn?: boolean
  floatSeen?: boolean
  floatPose?: [number, number, number, number, number, number]
  /** The cab's ceiling light (cab_light.rs): switched on, and for this truck its move (metres right, up, forward),
   * reach and brightness (percent more or less) and colour (0 warm white, 1 white, 2 amber, 3 red, 4 blue). Missing
   * from an older plugin. */
  cabLightOn?: boolean
  cabLight?: [number, number, number, number, number, number]
  /** How far the springs are pressed in (metres): the truck's front axle, its rear axles, the trailer's; -1 not known
   * (the phone's Suspensão app). Missing from an older plugin. */
  suspension?: [number, number, number]
  /** Live light states for the Faróis (Headlights) app (`truck.light.*` SDK channels). */
  parkingLights?: boolean
  beaconLights?: boolean
  hazardLights?: boolean
  auxFrontLights?: number
  auxRoofLights?: number
}

/** The time the cab's clock shows (minutes since day 0, 00:00): the game's, or in a Convoy session the
 * session's, shifted by `shift` minutes, the time zone where the truck is with the profile's time zones on
 * (the cab's `clockShift`, cabin/state/timeZone.ts: an hour on in Finland, an hour back in the UK).
 * Everything shown as a time goes by it; whether a job is late, by `gameTime`. */
export function cabClock(telemetry: Telemetry, shift: number): number {
  // A telemetry without it (none sent yet) is out of a session.
  return telemetry.gameTime + (telemetry.multiplayerTimeOffset || 0) + shift
}

export interface TruckInfo {
  /** e.g. "daf" */
  brandId: string
  /** Display brand, localized by the game, e.g. "DAF". */
  brand: string
  /** Model id, e.g. "vehicle.daf.2021". */
  id: string
  /** Display model name, localized by the game, e.g. "XG+". */
  name: string
}


/** What a keybind does: the music's volume a step up or down, or it paused or played on. */
export type KeybindAction = 'volumeUp' | 'volumeDown' | 'playPause'

/** A vehicle screen's fit (cabin/state/screenFit.ts): each edge's margin, the proportion and the size. */
export interface ScreenFitValues {
  top: number
  bottom: number
  left: number
  right: number
  stretch: number
  size: number
}


/** The game's weather: the one there is and the one it's turning to (the same once it has); in game minutes,
 * how long until the game changes it next; and how wet the roads are, percent. Each of the last two `null`
 * (or missing, from an older host) when the host can't read it. */
export interface GameWeather {
  now: Sky
  coming: Sky
  changeIn?: number | null
  wetness?: number | null
}

/** One of the game's two weathers. */
export type Sky = 'clear' | 'rain'


export type HeadlightColorPreset =
  | 'original'
  | 'fog2700k'
  | 'halogen3200k'
  | 'neutral4300k'
  | 'led6000k'
  | 'xenon8000k'
  | 'ice10000k'
  | 'purple'

export type HighBeamColorPreset = 'sameAsLow' | HeadlightColorPreset

export type DrlMode = 'off' | 'parking' | 'lowBeam'

export interface HeadlightBeamConfig {
  lowColor: HeadlightColorPreset
  highColor: HighBeamColorPreset
  intensity: number
  range: number
  angle: number
  pitch: number
  highIntensity: number
  highRange: number
  highAngle: number
  highPitch: number
}

export interface HeadlightSettings {
  autoLights: boolean
  drl: DrlMode
  beam: HeadlightBeamConfig
}


export type FloatScreenAction =
  | 'toggle'
  | 'forward'
  | 'back'
  | 'up'
  | 'down'
  | 'left'
  | 'right'
  | 'turnLeft'
  | 'turnRight'
  | 'tiltUp'
  | 'tiltDown'
  | 'rollLeft'
  | 'rollRight'
  | 'reset'
  | 'bigger'
  | 'smaller'
  | 'panel'
  | CabLightAction

/** The cab's ceiling light (crates/plugin cab_light.rs), through the floating screen's presses (the Faróis app). */
export type CabLightAction =
  | 'lightToggle'
  | 'lightForward'
  | 'lightBack'
  | 'lightUp'
  | 'lightDown'
  | 'lightLeft'
  | 'lightRight'
  | 'lightBigger'
  | 'lightSmaller'
  | 'lightBrighter'
  | 'lightDimmer'
  | 'lightColour'
  | 'lightReset'

export type CameraNudge =
  | 'back'
  | 'forward'
  | 'backFar'
  | 'forwardFar'
  | 'up'
  | 'down'
  | 'left'
  | 'right'
  | 'reset'
  | 'tiltUp'
  | 'tiltDown'
  | 'turnLeft'
  | 'turnRight'
  | 'rollLeft'
  | 'rollRight'
  | 'wider'
  | 'narrower'
  | 'sensorBack'
  | 'sensorForward'
  | 'sensorUp'
  | 'sensorDown'
  | 'sensorLeft'
  | 'sensorRight'
  | 'sensorReset'


/** Text typed, or a key with a meaning of its own. */
export type TypedEvent = { text: string } | { key: 'backspace' | 'wordBackspace' | 'enter' | 'escape' }

/** Whether the player's own keyboard types into the field selected: no field selected (`off`), typing, or
 * the keys the game's (`paused`: the truck moved, or the field was selected while it moved). */
export type TypingState = 'off' | 'typing' | 'paused'

/** What the page asks of the game's route: a stop added (before a job's destination), the route to a place
 * alone (not on a job), or no more stops. */
export type RouteAction = 'addStop' | 'go' | 'end'

/** A route WestPlay planned (crates/host planner.rs): what it's planned for, its length (metres) and time
 * (seconds), both on the map's ground (the page gives them in the game's scale), and its line through its
 * map nodes (`[x, z]`, metres). */
export interface PlannedRoute {
  plan: 'fastest' | 'shortest' | 'smallRoads' | 'other'
  length: number
  seconds: number
  line: [number, number][]
}

/** How the game answered: done, or why not (`noAnswer`: no game to ask, or it didn't answer in time;
 * `elevated`: the game runs as administrator, so WestPlay can't see its route, a `followed` answer's). */
export type RouteAnswer =
  'done' | 'alreadyThere' | 'onJob' | 'full' | 'noSuchNode' | 'unsupported' | 'unexpected' | 'noAnswer' | 'elevated'


/** A truck with no identity (the SDK reports empty strings when there is no truck). */
export function hasTruck(truck: TruckInfo | null): truck is TruckInfo {
  return truck !== null && truck.brandId !== ''
}

/** Which of the game's virtual mirrors show (crates/host settings.rs `VirtualMirrors`): the reversing camera is
 * made from the left one whatever is chosen. */
export type VirtualMirrors = 'none' | 'right' | 'left' | 'both'

/** How low the truck's front may go (crates/host settings.rs `LowFront`): the game's own, lower, the lowest. */
export type LowFront = 'normal' | 'low' | 'lowest'

/** How firm the dampers are (crates/host settings.rs `Damping`). */
export type Damping = 'soft' | 'normal' | 'firm' | 'firmest'
/** How big the mouse's dot is (the phones' Settings). */
export type CursorSize = 'small' | 'normal' | 'large' | 'larger'
/** Where media audio plays (`westplay_host::settings::AudioOutput`). */
export type AudioOutput = 'cabin' | 'device'

/** How soon the brakes fade (`westplay_host::brake_fade::Level`). */
export type BrakeFadeLevel = 'light' | 'realistic' | 'hard'
/** Where the brakes' HUD sits, and how big. */
export type BrakeHudCorner = 'bottomLeft' | 'bottomRight' | 'topLeft' | 'topRight'
export type BrakeHudSize = 'small' | 'medium' | 'large'
/** The brakes' HUD's fine place (% of the screen from its corner; + right and down), size % and opacity %. */
export interface BrakeHudLayout {
  offsetX: number
  offsetY: number
  scalePct: number
  opacityPct: number
}
export type ShifterKind = 'arcade' | 'automatic' | 'sequential' | 'hshifter'

/** Where on the screen something of the plugin's stands (the host's `HintsPlace`). */
export type HintsPlace = 'topLeft' | 'top' | 'topRight' | 'left' | 'right' | 'bottomLeft' | 'bottom' | 'bottomRight'

/** Hours of the game each need lasts from full to empty. */
export interface NeedsHours {
  hunger: number
  thirst: number
  sleep: number
  bathroom: number
  /** Of driving, from calm to stressed out. */
  stress: number
}

/** The driver's needs (crates/host/src/needs.rs): level 0 off, 1 to 3 presets, 4 test, 5 the player's own hours. */
export interface NeedsSettings {
  level: number
  custom: NeedsHours
  food: boolean
  sleep: boolean
  bathroom: boolean
  stress: boolean
  nods: boolean
  shakes: boolean
  weak: boolean
  /** Too much beer bends the view, whatever the level. */
  drunk: boolean
  shop: boolean
  shopFound: boolean
  pumpFound: boolean
  /** Diesel price per litre/gallon in cents (0 = use the game's station price; default 620 = R$ 6.20). */
  fuelPriceCents: number
  /** Refuelling flow speed in 0.1 L/s steps (5..=200 => 0.5..=20.0 L/s; 255 = full game speed; default 20 = 2.0 L/s). */
  fuelSpeed: number
  shown: boolean
  coloured: boolean
  onlyLow: boolean
  place: HintsPlace
  offsetX: number
  offsetY: number
  sizePct: number
  opacityPct: number
}

export interface GearHudSettings {
  enabled: boolean
  corner: BrakeHudCorner
  size: BrakeHudSize
  onFoot: boolean
  showRpm: boolean
  offsetX: number
  offsetY: number
  scalePct: number
  opacityPct: number
  g29RpmLeds: boolean
}
