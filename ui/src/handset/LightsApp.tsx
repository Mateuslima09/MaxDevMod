import { useEffect, useRef, useState } from 'react'
import { useCharacterSwitches, useLive } from '../cabin/state/store'
import {
  type DrlMode,
  type HeadlightColorPreset,
  type HighBeamColorPreset,
  postToHost,
} from '../shared/host'
import { List, Row, Segmented } from './ios'
import { CabLightSection } from './CabLightSection'

/**
 * Faróis (Headlights) app:
 * - Instant live control of Off / Parking / Low Beam, High Beam, High-Beam Flash (hold) & 2x Courtesy Flash,
 *   plus Beacon, Hazard, Cabin Light, Blinkers, and F4 Auxiliary Lights panel.
 * - Live Auto-Headlights (Twilight + Rain sensor) and Highway DRL automation.
 * - Native engine beam customization (`westplay_farois.scs`, auto-mounted with no Mod Manager):
 *   Low & High Beam Kelvin/color presets, Intensity, Range, Spread Angle, and Aim Pitch.
 */

export const LIGHTS_WORDS = {
  en: {
    noGame: 'The game isn’t running',
    electricsOff: 'Turn on the truck electrics to switch the lights',
    stateOff: 'Off',
    stateParking: 'Parking lights',
    stateLow: 'Low beam',
    stateHigh: 'High beam',
    liveSection: 'Live control',
    liveFooter: 'Direct switches act immediately on the truck; hold Flash or tap 2x Signal for highway courtesy.',
    mainSwitch: 'Headlights',
    off: 'Off',
    parking: 'Parking',
    low: 'Low',
    highBeam: 'High beam',
    on: 'On',
    flashHold: 'Flash (hold)',
    doubleFlash: '2x Courtesy',
    auxSection: 'Auxiliary & Signals',
    beacon: 'Beacon',
    hazard: 'Hazard',
    cabin: 'Cabin',
    leftBlinker: 'Left',
    rightBlinker: 'Right',
    auxPanel: 'Aux F4',
    auxFront: 'Front aux',
    auxRoof: 'Roof aux',
    autoSection: 'Smart automation',
    autoLights: 'Auto headlights (night & rain)',
    drl: 'Highway DRL',
    autoFooter:
      'Auto headlights turn Low Beam on at dusk/night or in rain and back off in clear daylight (pauses 60s if you switch manually).',
    customSection: 'Color, Intensity & Beam',
    tabLow: 'Low Beam',
    tabHigh: 'High Beam',
    lowColor: 'Low beam color',
    highColor: 'High beam color',
    sameAsLow: 'Match low beam color',
    intensity: 'Intensity (brightness)',
    range: 'Beam range',
    angle: 'Beam width',
    pitch: 'Aim height',
    short: 'Short',
    normal: 'Normal',
    long: 'Long',
    max: 'Max',
    focused: 'Focused',
    wide: 'Wide',
    aimLow: 'Low',
    aimHigh: 'High',
    resetBeam: 'Reset both beams to stock',
    customFooterStock:
      'Using the game’s stock headlights. Adjust Low Beam and High Beam separately above — changes apply live right away and stay saved.',
    customFooterActive:
      'Low and High Beam applied live to your truck right now (no restart needed) and saved automatically.',
  },
  pt: {
    noGame: 'O jogo não está aberto',
    electricsOff: 'Ligue a elétrica do caminhão para acionar os faróis',
    stateOff: 'Desligado',
    stateParking: 'Meia-luz',
    stateLow: 'Farol baixo',
    stateHigh: 'Farol alto',
    liveSection: 'Controle ao vivo',
    liveFooter: 'Os comandos atuam na hora no caminhão; segure Lampejo ou toque em Sinal 2x para dar sinal de luz.',
    mainSwitch: 'Farol principal',
    off: 'Desl.',
    parking: 'Meia-luz',
    low: 'Baixo',
    highBeam: 'Farol alto',
    on: 'Ligado',
    flashHold: 'Lampejo',
    doubleFlash: 'Sinal 2x',
    auxSection: 'Auxiliares & Sinalização',
    beacon: 'Giroflex',
    hazard: 'Alerta',
    cabin: 'Cabine',
    leftBlinker: 'Seta Esq.',
    rightBlinker: 'Seta Dir.',
    auxPanel: 'Milhas F4',
    auxFront: 'Milha frontal',
    auxRoof: 'Milha de teto',
    autoSection: 'Sensor automático',
    autoLights: 'Farol automático (noite e chuva)',
    drl: 'Luz na rodovia (DRL)',
    autoFooter:
      'Liga o farol baixo automaticamente ao anoitecer ou na chuva e apaga de dia (pausa 60s se você trocar manualmente).',
    customSection: 'Cor, Intensidade & Facho',
    tabLow: 'Farol Baixo',
    tabHigh: 'Farol Alto',
    lowColor: 'Cor do farol baixo',
    highColor: 'Cor do farol alto',
    sameAsLow: 'Usar mesma cor do farol baixo',
    intensity: 'Intensidade (força)',
    range: 'Alcance do facho',
    angle: 'Abertura do feixe',
    pitch: 'Altura (regulagem)',
    short: 'Curto',
    normal: 'Normal',
    long: 'Longo',
    max: 'Máx.',
    focused: 'Focado',
    wide: 'Aberto',
    aimLow: 'Baixo',
    aimHigh: 'Alto',
    resetBeam: 'Restaurar faróis originais',
    customFooterStock:
      'Usando o farol original do jogo. Configure o Farol Baixo e o Farol Alto separados acima — aplica ao vivo na hora e fica salvo.',
    customFooterActive:
      'Farol Baixo e Farol Alto aplicados ao vivo no caminhão agora (sem sair do jogo) e salvos automaticamente.',
  },
}

export type LightsWords = (typeof LIGHTS_WORDS)['en']

interface Swatch {
  id: HeadlightColorPreset
  namePt: string
  nameEn: string
  sub: string
  hex: string
  glow: string
}

const SWATCHES: Swatch[] = [
  { id: 'original', namePt: 'Original', nameEn: 'Stock', sub: 'OEM', hex: '#fff4d8', glow: 'rgba(255, 244, 216, 0.72)' },
  { id: 'fog2700k', namePt: 'Neblina', nameEn: 'Fog', sub: '2700K', hex: '#ffc42e', glow: 'rgba(255, 196, 46, 0.85)' },
  { id: 'halogen3200k', namePt: 'Halógeno', nameEn: 'Halogen', sub: '3200K', hex: '#ffdd94', glow: 'rgba(255, 221, 148, 0.78)' },
  { id: 'neutral4300k', namePt: 'Neutro', nameEn: 'Neutral', sub: '4300K', hex: '#fff8eb', glow: 'rgba(255, 248, 235, 0.80)' },
  { id: 'led6000k', namePt: 'Super LED', nameEn: 'Super LED', sub: '6000K', hex: '#e8f4ff', glow: 'rgba(218, 238, 255, 0.88)' },
  { id: 'xenon8000k', namePt: 'Xenon', nameEn: 'Xenon', sub: '8000K', hex: '#86c8ff', glow: 'rgba(116, 194, 255, 0.90)' },
  { id: 'ice10000k', namePt: 'Ice Blue', nameEn: 'Ice Blue', sub: '10000K', hex: '#4ca6ff', glow: 'rgba(76, 166, 255, 0.92)' },
  { id: 'purple', namePt: 'Roxo', nameEn: 'Purple', sub: 'Custom', hex: '#c07aff', glow: 'rgba(192, 122, 255, 0.90)' },
]

function swatchOf(preset: HeadlightColorPreset): Swatch {
  return SWATCHES.find((s) => s.id === preset) ?? SWATCHES[0]
}

function pulseCommand(command: string, ms = 110) {
  postToHost({ type: 'truckCommand', command, down: true })
  window.setTimeout(() => postToHost({ type: 'truckCommand', command, down: false }), ms)
}

function nearestStep(value: number, steps: readonly number[]): string {
  let best = steps[0]
  let bestDiff = Math.abs(value - best)
  for (const s of steps) {
    const d = Math.abs(value - s)
    if (d < bestDiff) {
      best = s
      bestDiff = d
    }
  }
  return String(best)
}

const LOW_INTENSITIES = [50, 75, 100, 125, 150] as const
const HIGH_INTENSITIES = [50, 75, 100, 140, 180] as const
const BEAM_RANGES = [80, 100, 130, 165] as const
const BEAM_ANGLES = [85, 100, 120] as const
const BEAM_PITCHES = [-2, 0, 2] as const

export function LightsApp({ words, language }: { words: LightsWords; language: 'pt' | 'en' }) {
  const t = useLive((s) => s.telemetry)
  const connected = t !== null
  const lights = useCharacterSwitches((s) => s.headlights)
  const [flashing, setFlashing] = useState(false)
  const [editBeam, setEditBeam] = useState<'low' | 'high'>('low')
  const flashDown = useRef(false)

  useEffect(() => {
    return () => {
      if (flashDown.current) {
        flashDown.current = false
        postToHost({ type: 'truckCommand', command: 'lighthorn', down: false })
      }
    }
  }, [])

  const lowOn = Boolean(connected && t?.lowBeam)
  const highOn = Boolean(connected && (t?.highBeam || flashing))
  const parkOn = Boolean(connected && t?.parkingLights)
  const beaconOn = Boolean(connected && t?.beaconLights)
  const hazardOn = Boolean(connected && t?.hazardLights)
  const leftOn = Boolean(connected && t?.leftBlinker)
  const rightOn = Boolean(connected && t?.rightBlinker)
  const auxFront = connected ? (t?.auxFrontLights ?? 0) : 0
  const auxRoof = connected ? (t?.auxRoofLights ?? 0) : 0
  const electric = Boolean(connected && t?.electricEnabled)

  const mainMode: 'off' | 'parking' | 'low' = lowOn ? 'low' : parkOn ? 'parking' : 'off'
  const beam = lights.beam
  const highIntensity = beam.highIntensity ?? 100
  const highRange = beam.highRange ?? 100
  const highAngle = beam.highAngle ?? 100
  const highPitch = beam.highPitch ?? 0

  const activeLowSwatch = swatchOf(beam.lowColor)
  const resolvedHighPreset: HeadlightColorPreset = beam.highColor === 'sameAsLow' ? beam.lowColor : beam.highColor
  const activeHighSwatch = swatchOf(resolvedHighPreset)
  const previewSwatch = highOn ? activeHighSwatch : activeLowSwatch

  const isStock =
    beam.lowColor === 'original' &&
    resolvedHighPreset === 'original' &&
    beam.intensity === 100 &&
    beam.range === 100 &&
    beam.angle === 100 &&
    beam.pitch === 0 &&
    highIntensity === 100 &&
    highRange === 100 &&
    highAngle === 100 &&
    highPitch === 0

  const updateHeadlights = (patch: Partial<{
    autoLights: boolean
    drl: DrlMode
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
  }>) => {
    useCharacterSwitches.setState((s) => ({
      headlights: {
        autoLights: patch.autoLights ?? s.headlights.autoLights,
        drl: patch.drl ?? s.headlights.drl,
        beam: {
          lowColor: patch.lowColor ?? s.headlights.beam.lowColor,
          highColor: patch.highColor ?? s.headlights.beam.highColor,
          intensity: patch.intensity ?? s.headlights.beam.intensity,
          range: patch.range ?? s.headlights.beam.range,
          angle: patch.angle ?? s.headlights.beam.angle,
          pitch: patch.pitch ?? s.headlights.beam.pitch,
          highIntensity: patch.highIntensity ?? s.headlights.beam.highIntensity ?? 100,
          highRange: patch.highRange ?? s.headlights.beam.highRange ?? 100,
          highAngle: patch.highAngle ?? s.headlights.beam.highAngle ?? 100,
          highPitch: patch.highPitch ?? s.headlights.beam.highPitch ?? 0,
        },
      },
    }))
    postToHost({ type: 'headlights', ...patch })
  }

  const startFlash = () => {
    if (flashDown.current) return
    flashDown.current = true
    setFlashing(true)
    postToHost({ type: 'truckCommand', command: 'lighthorn', down: true })
  }
  const stopFlash = () => {
    if (!flashDown.current) return
    flashDown.current = false
    setFlashing(false)
    postToHost({ type: 'truckCommand', command: 'lighthorn', down: false })
  }

  // Visual beam geometry for the live preview card (reflects Low or High independent values).
  const beamActive = lowOn || highOn || parkOn
  const previewIntensity = highOn ? highIntensity : beam.intensity
  const previewRange = highOn ? highRange : beam.range
  const previewAngle = highOn ? highAngle : beam.angle
  const previewOpacity = !beamActive
    ? 0.0
    : highOn
      ? Math.min(0.95, 0.56 * (previewIntensity / 100))
      : lowOn
        ? Math.min(0.84, 0.40 * (previewIntensity / 100))
        : 0.16
  const beamSpread = Math.round(28 * (previewAngle / 100) * (highOn ? 1.15 : 1.0))
  const beamReach = Math.round(48 + (previewRange / 165) * (highOn ? 46 : 30))

  const statusText = !connected
    ? words.noGame
    : !electric
      ? words.electricsOff
      : highOn
        ? words.stateHigh
        : lowOn
          ? words.stateLow
          : parkOn
            ? words.stateParking
            : words.stateOff

  return (
    <div className="lights-app">
      {/* Live visual truck headlight preview stage */}
      <article className="lights-hero">
        <svg className="lights-stage" viewBox="0 0 280 128" aria-hidden>
          <defs>
            <linearGradient id="beamGrad" x1="0" y1="1" x2="0" y2="0">
              <stop offset="0%" stopColor={previewSwatch.hex} stopOpacity={Math.min(1, previewOpacity * 1.25)} />
              <stop offset="65%" stopColor={previewSwatch.hex} stopOpacity={previewOpacity * 0.45} />
              <stop offset="100%" stopColor={previewSwatch.hex} stopOpacity="0" />
            </linearGradient>
            <radialGradient id="lensGlow" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="#ffffff" stopOpacity="1" />
              <stop offset="55%" stopColor={previewSwatch.hex} stopOpacity="0.9" />
              <stop offset="100%" stopColor={previewSwatch.hex} stopOpacity="0" />
            </radialGradient>
          </defs>

          {/* Subtle night road perspective lines */}
          <path d="M98 118 124 22M182 118 156 22" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
          <path d="M140 118 140 24" stroke="rgba(255,255,255,0.10)" strokeWidth="1.2" strokeDasharray="5 6" />

          {/* Dual volumetric headlight cones reflecting active color, spread, range, and intensity */}
          {beamActive && (
            <g>
              <polygon
                points={`106,96 ${106 - beamSpread},${96 - beamReach} ${106 + beamSpread * 0.85},${96 - beamReach}`}
                fill="url(#beamGrad)"
              />
              <polygon
                points={`174,96 ${174 - beamSpread * 0.85},${96 - beamReach} ${174 + beamSpread},${96 - beamReach}`}
                fill="url(#beamGrad)"
              />
            </g>
          )}

          {/* Truck cab front silhouette */}
          <rect x="96" y="72" width="88" height="44" rx="10" fill="#17191f" stroke="rgba(255,255,255,0.16)" strokeWidth="1.2" />
          <rect x="106" y="77" width="68" height="14" rx="4" fill="#0d1118" stroke="rgba(255,255,255,0.10)" />
          <rect x="115" y="96" width="50" height="12" rx="3" fill="#0e1015" stroke="rgba(255,255,255,0.10)" />

          {/* Roof beacon bar */}
          <rect
            x="126"
            y="67"
            width="28"
            height="4"
            rx="2"
            fill={beaconOn ? '#ff9f0a' : 'rgba(255,255,255,0.16)'}
            style={beaconOn ? { filter: 'drop-shadow(0 0 8px #ff9f0a)' } : undefined}
          />

          {/* Headlight lenses */}
          <rect
            x="100"
            y="95"
            width="12"
            height="7"
            rx="2.5"
            fill={beamActive ? previewSwatch.hex : '#2a2e38'}
            style={beamActive ? { filter: `drop-shadow(0 0 8px ${previewSwatch.glow})` } : undefined}
          />
          <rect
            x="168"
            y="95"
            width="12"
            height="7"
            rx="2.5"
            fill={beamActive ? previewSwatch.hex : '#2a2e38'}
            style={beamActive ? { filter: `drop-shadow(0 0 8px ${previewSwatch.glow})` } : undefined}
          />
          {beamActive && (
            <>
              <circle cx="106" cy="98.5" r="7" fill="url(#lensGlow)" opacity={previewOpacity} />
              <circle cx="174" cy="98.5" r="7" fill="url(#lensGlow)" opacity={previewOpacity} />
            </>
          )}

          {/* Blinker / Hazard amber indicators */}
          <circle
            cx="99"
            cy="106"
            r="2.4"
            fill={leftOn || hazardOn ? '#ff9f0a' : '#262932'}
            style={leftOn || hazardOn ? { filter: 'drop-shadow(0 0 5px #ff9f0a)' } : undefined}
          />
          <circle
            cx="181"
            cy="106"
            r="2.4"
            fill={rightOn || hazardOn ? '#ff9f0a' : '#262932'}
            style={rightOn || hazardOn ? { filter: 'drop-shadow(0 0 5px #ff9f0a)' } : undefined}
          />
        </svg>

        <div className="lights-hero-bar">
          <span className={`lights-pill${highOn ? ' high' : lowOn ? ' low' : parkOn ? ' park' : ''}`}>
            <span className="lights-dot" style={{ background: beamActive ? previewSwatch.hex : '#6b7280' }} />
            {statusText}
          </span>
          <span className="lights-meta">
            {highOn
              ? `${activeHighSwatch.sub} · ${highIntensity}% · ${highRange}%`
              : `${activeLowSwatch.sub} · ${beam.intensity}% · ${beam.range}%`}
          </span>
        </div>
      </article>

      {/* Section 1: Instant Live Headlight Controls */}
      <List header={words.liveSection} footer={words.liveFooter}>
        <Row
          label={
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
              <span className="ios-row-detail">{words.mainSwitch}</span>
              <Segmented<'off' | 'parking' | 'low'>
                options={[
                  ['off', words.off],
                  ['parking', words.parking],
                  ['low', words.low],
                ]}
                chosen={mainMode}
                choose={(mode) => {
                  const cmd = mode === 'off' ? 'lightoff' : mode === 'parking' ? 'lightpark' : 'lighton'
                  pulseCommand(cmd)
                }}
              />
            </div>
          }
        />
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.highBeam}</span>
              <Segmented<'on' | 'off'>
                options={[
                  ['on', words.on],
                  ['off', words.off],
                ]}
                chosen={highOn ? 'on' : 'off'}
                choose={(want) => {
                  if ((want === 'on') !== Boolean(t?.highBeam)) {
                    pulseCommand('hblight')
                  }
                }}
              />
            </span>
          }
        />
        <Row
          label={
            <div className="lights-flash-row">
              <button
                type="button"
                className={`lights-action-btn${flashing ? ' on' : ''}`}
                onPointerDown={startFlash}
                onPointerUp={stopFlash}
                onPointerLeave={stopFlash}
                onPointerCancel={stopFlash}
              >
                {words.flashHold}
              </button>
              <button
                type="button"
                className="lights-action-btn accent"
                onClick={() => postToHost({ type: 'headlightsFlash' })}
              >
                {words.doubleFlash}
              </button>
            </div>
          }
        />
      </List>

      {/* Section 2: Auxiliary & Signals */}
      <List header={words.auxSection}>
        <Row
          label={
            <div className="lights-quick-grid">
              <button
                type="button"
                className={`lights-chip${beaconOn ? ' amber' : ''}`}
                onClick={() => pulseCommand('beacon')}
              >
                {words.beacon}
              </button>
              <button
                type="button"
                className={`lights-chip${hazardOn ? ' red' : ''}`}
                onClick={() => pulseCommand('flasher4way')}
              >
                {words.hazard}
              </button>
              <button type="button" className="lights-chip" onClick={() => pulseCommand('cabinlight')}>
                {words.cabin}
              </button>
              <button
                type="button"
                className={`lights-chip${leftOn ? ' green' : ''}`}
                onClick={() => pulseCommand('lblinker')}
              >
                {words.leftBlinker}
              </button>
              <button
                type="button"
                className={`lights-chip${rightOn ? ' green' : ''}`}
                onClick={() => pulseCommand('rblinker')}
              >
                {words.rightBlinker}
              </button>
              <button
                type="button"
                className={`lights-chip${auxFront > 0 || auxRoof > 0 ? ' blue' : ''}`}
                onClick={() => pulseCommand('adj_lights')}
              >
                {words.auxPanel}
              </button>
            </div>
          }
        />
        {(auxFront > 0 || auxRoof > 0) && (
          <Row
            label={`${words.auxFront} / ${words.auxRoof}`}
            value={`${auxFront > 0 ? words.on : words.off} · ${auxRoof > 0 ? words.on : words.off}`}
          />
        )}
      </List>

      {/* Section 3: Smart Auto-Headlights */}
      <List header={words.autoSection} footer={words.autoFooter}>
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.autoLights}</span>
              <Segmented<'on' | 'off'>
                options={[
                  ['on', words.on],
                  ['off', words.off],
                ]}
                chosen={lights.autoLights ? 'on' : 'off'}
                choose={(v) => updateHeadlights({ autoLights: v === 'on' })}
              />
            </span>
          }
        />
        <Row
          label={
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
              <span className="ios-row-detail">{words.drl}</span>
              <Segmented<DrlMode>
                options={[
                  ['off', words.off],
                  ['parking', words.parking],
                  ['lowBeam', words.low],
                ]}
                chosen={lights.drl}
                choose={(drl) => updateHeadlights({ drl })}
              />
            </div>
          }
        />
      </List>

      {/* Section 4: Independent Low Beam & High Beam Color, Intensity, Range, Width & Pitch */}
      <List header={words.customSection} footer={isStock ? words.customFooterStock : words.customFooterActive}>
        <Row
          label={
            <div style={{ width: '100%' }}>
              <Segmented<'low' | 'high'>
                options={[
                  ['low', `${words.tabLow} (${beam.intensity}%)`],
                  ['high', `${words.tabHigh} (${highIntensity}%)`],
                ]}
                chosen={editBeam}
                choose={setEditBeam}
              />
            </div>
          }
        />

        {editBeam === 'low' ? (
          <>
            <Row
              label={
                <div className="lights-swatch-block">
                  <span className="ios-row-detail">{words.lowColor}</span>
                  <div className="lights-swatches">
                    {SWATCHES.map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        className={`lights-swatch${beam.lowColor === s.id ? ' on' : ''}`}
                        onClick={() => updateHeadlights({ lowColor: s.id })}
                      >
                        <span
                          className="lights-swatch-orb"
                          style={{ background: s.hex, boxShadow: `0 0 8px ${s.glow}` }}
                        />
                        <span className="lights-swatch-name">{language === 'pt' ? s.namePt : s.nameEn}</span>
                        <span className="lights-swatch-sub">{s.sub}</span>
                      </button>
                    ))}
                  </div>
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.intensity}</span>
                  <Segmented
                    options={LOW_INTENSITIES.map((v) => [String(v), `${v}%`])}
                    chosen={nearestStep(beam.intensity, LOW_INTENSITIES)}
                    choose={(v) => updateHeadlights({ intensity: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.range}</span>
                  <Segmented
                    options={[
                      ['80', words.short],
                      ['100', words.normal],
                      ['130', words.long],
                      ['165', words.max],
                    ]}
                    chosen={nearestStep(beam.range, BEAM_RANGES)}
                    choose={(v) => updateHeadlights({ range: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.angle}</span>
                  <Segmented
                    options={[
                      ['85', words.focused],
                      ['100', words.normal],
                      ['120', words.wide],
                    ]}
                    chosen={nearestStep(beam.angle, BEAM_ANGLES)}
                    choose={(v) => updateHeadlights({ angle: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.pitch}</span>
                  <Segmented
                    options={[
                      ['-2', words.aimLow],
                      ['0', words.normal],
                      ['2', words.aimHigh],
                    ]}
                    chosen={nearestStep(beam.pitch, BEAM_PITCHES)}
                    choose={(v) => updateHeadlights({ pitch: Number(v) })}
                  />
                </div>
              }
            />
          </>
        ) : (
          <>
            <Row
              label={
                <div className="lights-swatch-block">
                  <span className="ios-row-detail">{words.highColor}</span>
                  <button
                    type="button"
                    className={`lights-match-btn${beam.highColor === 'sameAsLow' ? ' on' : ''}`}
                    onClick={() => updateHeadlights({ highColor: 'sameAsLow' })}
                  >
                    <span
                      className="lights-swatch-orb"
                      style={{ background: activeLowSwatch.hex, boxShadow: `0 0 8px ${activeLowSwatch.glow}` }}
                    />
                    <span>{words.sameAsLow}</span>
                    <span className="lights-swatch-sub">({activeLowSwatch.sub})</span>
                  </button>
                  <div className="lights-swatches">
                    {SWATCHES.map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        className={`lights-swatch${beam.highColor === s.id ? ' on' : ''}`}
                        onClick={() => updateHeadlights({ highColor: s.id })}
                      >
                        <span
                          className="lights-swatch-orb"
                          style={{ background: s.hex, boxShadow: `0 0 8px ${s.glow}` }}
                        />
                        <span className="lights-swatch-name">{language === 'pt' ? s.namePt : s.nameEn}</span>
                        <span className="lights-swatch-sub">{s.sub}</span>
                      </button>
                    ))}
                  </div>
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.intensity}</span>
                  <Segmented
                    options={HIGH_INTENSITIES.map((v) => [String(v), `${v}%`])}
                    chosen={nearestStep(highIntensity, HIGH_INTENSITIES)}
                    choose={(v) => updateHeadlights({ highIntensity: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.range}</span>
                  <Segmented
                    options={[
                      ['80', words.short],
                      ['100', words.normal],
                      ['130', words.long],
                      ['165', words.max],
                    ]}
                    chosen={nearestStep(highRange, BEAM_RANGES)}
                    choose={(v) => updateHeadlights({ highRange: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.angle}</span>
                  <Segmented
                    options={[
                      ['85', words.focused],
                      ['100', words.normal],
                      ['120', words.wide],
                    ]}
                    chosen={nearestStep(highAngle, BEAM_ANGLES)}
                    choose={(v) => updateHeadlights({ highAngle: Number(v) })}
                  />
                </div>
              }
            />
            <Row
              label={
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '100%' }}>
                  <span className="ios-row-detail">{words.pitch}</span>
                  <Segmented
                    options={[
                      ['-2', words.aimLow],
                      ['0', words.normal],
                      ['2', words.aimHigh],
                    ]}
                    chosen={nearestStep(highPitch, BEAM_PITCHES)}
                    choose={(v) => updateHeadlights({ highPitch: Number(v) })}
                  />
                </div>
              }
            />
          </>
        )}

        {!isStock && (
          <button
            type="button"
            className="ios-row ios-row-action"
            onClick={() =>
              updateHeadlights({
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
              })
            }
          >
            {words.resetBeam}
          </button>
        )}
      </List>

      <CabLightSection language={language} />
    </div>
  )
}
