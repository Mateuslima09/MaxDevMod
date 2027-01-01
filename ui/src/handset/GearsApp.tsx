import { useCharacterSwitches, useGearbox, useLive } from '../cabin/state/store'
import { type BrakeHudCorner, type BrakeHudSize, type GearHudSettings, type ShifterKind, postToHost } from '../shared/host'
import { List, Row, Segmented } from './ios'

/**
 * Câmbio (Gear HUD) app:
 * - Live preview mirroring the in-game D3D11 Gear HUD (current gear, split notation, Caixa Baixa/Alta,
 *   Reduzida/Normal splitter, shifter mode, and live RPM shift bar).
 * - Full live controls for visibility, corner, fine horizontal (X) & vertical (Y) position, size preset (P/M/G),
 *   fine scale %, opacity %, RPM bar toggle, and Character Mode visibility.
 */

export const GEARS_WORDS = {
  en: {
    noGame: 'The game isn’t running — preview mode',
    caixa: 'Range',
    split: 'Splitter',
    lowBox: 'BOX 1 LOW',
    highBox: 'BOX 2 HIGH',
    crawler: 'CRAWLER',
    direct: 'DIRECT',
    reverse: 'REVERSE',
    reduced: 'L REDUCED',
    normal: 'H NORMAL',
    simple: 'SIMPLE',
    neutral: 'NEUTRAL',
    gearsCount: '{n} gears',
    modeHshifter: 'H-SHIFTER',
    modeSequential: 'SEQUENTIAL',
    modeAutomatic: 'AUTOMATIC',
    modeArcade: 'SIMPLE',
    hudSection: 'Gear HUD in the game',
    hudShown: 'Show HUD',
    hudOnFoot: 'In Character Mode',
    showRpm: 'RPM shift bar',
    on: 'On',
    off: 'Off',
    hudNote: 'Shows your live gear, range (low/high box), and splitter (reduced/normal) directly over the game.',
    g29Section: 'Logitech G29 Wheel',
    g29Leds: 'RPM LEDs (G29)',
    g29Note:
      'Lights up the RPM shift LEDs on top of the Logitech G29 wheel according to the truck engine RPM (green, amber, red, and flashes at shift limit).',
    layoutSection: 'Position & Size',
    corner: 'Corner',
    bottomLeft: '↙',
    bottomRight: '↘',
    topLeft: '↖',
    topRight: '↗',
    posX: 'Horizontal (X)',
    posY: 'Vertical (Y)',
    size: 'Size',
    small: 'S',
    medium: 'M',
    large: 'L',
    scale: 'Fine scale',
    opacity: 'Opacity',
    resetLayout: 'Reset position & size',
    layoutNote: 'Tap a corner to snap quickly, then fine-tune X/Y position, scale, and opacity live while driving.',
  },
  pt: {
    noGame: 'O jogo não está aberto — prévia ao vivo',
    caixa: 'Caixa',
    split: 'Split',
    lowBox: 'CX 1 BAIXA',
    highBox: 'CX 2 ALTA',
    crawler: 'CRAWLER',
    direct: 'DIRETA',
    reverse: 'RÉ',
    reduced: 'L REDUZIDA',
    normal: 'H NORMAL',
    simple: 'SIMPLES',
    neutral: 'NEUTRO',
    gearsCount: '{n} marchas',
    modeHshifter: 'H-SHIFTER',
    modeSequential: 'SEQUENCIAL',
    modeAutomatic: 'AUTOMÁTICO',
    modeArcade: 'SIMPLES',
    hudSection: 'HUD de Marchas no jogo',
    hudShown: 'Mostrar HUD',
    hudOnFoot: 'No Modo Personagem',
    showRpm: 'Barra de RPM',
    on: 'Ligado',
    off: 'Desligado',
    hudNote:
      'Mostra a marcha atual, a caixa (baixa/alta) e se está na reduzida ou normal ao vivo na tela do jogo.',
    g29Section: 'Volante Logitech G29',
    g29Leds: 'LEDs de RPM (G29)',
    g29Note:
      'Acende as luzinhas de RPM no topo do volante Logitech G29 de acordo com o giro do motor (verde, amarelo, vermelho e pisca no limite de troca).',
    layoutSection: 'Posição e Tamanho',
    corner: 'Canto',
    bottomLeft: '↙',
    bottomRight: '↘',
    topLeft: '↖',
    topRight: '↗',
    posX: 'Posição X (horizontal)',
    posY: 'Posição Y (vertical)',
    size: 'Tamanho',
    small: 'P',
    medium: 'M',
    large: 'G',
    scale: 'Ajuste fino',
    opacity: 'Opacidade',
    resetLayout: 'Restaurar posição e tamanho',
    layoutNote: 'Escolha o canto e ajuste X/Y, tamanho e transparência ao vivo na hora enquanto dirige.',
  },
}

export type GearsWords = (typeof GEARS_WORDS)['en']

function mainGearLabel(gear: number, reverseGears: number): string {
  if (gear === 0) return 'N'
  if (gear < 0) return reverseGears <= 1 ? 'R' : `R${-gear}`
  return String(gear)
}

function subGearLabel(
  gear: number,
  forwardGears: number,
  reverseGears: number,
  hasSplit: boolean,
  splitHigh: boolean,
  words: GearsWords,
): string {
  if (gear === 0) return words.neutral
  if (gear < 0) {
    const r = -gear
    if (reverseGears >= 2) return `R${Math.ceil(r / 2)}${splitHigh ? 'H' : 'L'}`
    return words.reverse
  }
  if (forwardGears === 14) {
    if (gear <= 2) return `C${gear}`
    const adj = gear - 2
    return `${Math.ceil(adj / 2)}${adj % 2 === 1 ? 'L' : 'H'}`
  }
  if (forwardGears === 18) {
    if (gear <= 2) return gear === 1 ? 'CL' : 'CH'
    const adj = gear - 2
    return `${Math.ceil(adj / 2)}${adj % 2 === 1 ? 'L' : 'H'}`
  }
  if (forwardGears === 13) {
    if (gear === 1) return 'LOW'
    if (gear <= 5) return `${gear - 1}M`
    const adj = gear - 6
    return `${5 + Math.floor(adj / 2)}${adj % 2 === 0 ? 'L' : 'H'}`
  }
  if (forwardGears === 12 || forwardGears === 16) {
    return `${Math.ceil(gear / 2)}${gear % 2 === 1 ? 'L' : 'H'}`
  }
  if (hasSplit) {
    return `${Math.ceil(gear / 2)}${splitHigh ? 'H' : 'L'}`
  }
  return `${Math.max(forwardGears, gear)}M`
}

function modeLabel(shifter: ShifterKind, words: GearsWords): string {
  switch (shifter) {
    case 'hshifter':
      return words.modeHshifter
    case 'sequential':
      return words.modeSequential
    case 'automatic':
      return words.modeAutomatic
    default:
      return words.modeArcade
  }
}

function updateGearHud(patch: Partial<GearHudSettings>) {
  useCharacterSwitches.setState((s) => ({ gearHud: { ...s.gearHud, ...patch } }))
  postToHost({ type: 'gearHud', ...patch })
}

export function StepSlider({
  label,
  valueText,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string
  valueText: string
  value: number
  min: number
  max: number
  step: number
  onChange: (next: number) => void
}) {
  const clamp = (v: number) => Math.max(min, Math.min(max, v))
  return (
    <div className="gear-slider-row">
      <div className="gear-slider-head">
        <span className="gear-slider-label">{label}</span>
        <span className="gear-slider-val">{valueText}</span>
      </div>
      <div className="gear-slider-controls">
        <button
          type="button"
          className="gear-step-btn"
          aria-label={`${label} -`}
          onClick={() => onChange(clamp(value - step))}
        >
          −
        </button>
        <input
          type="range"
          className="gear-range-input"
          min={min}
          max={max}
          step={1}
          value={value}
          onChange={(e) => onChange(clamp(Number(e.target.value)))}
        />
        <button
          type="button"
          className="gear-step-btn"
          aria-label={`${label} +`}
          onClick={() => onChange(clamp(value + step))}
        >
          +
        </button>
      </div>
    </div>
  )
}

export function GearsApp({ words }: { words: GearsWords }) {
  const cfg = useCharacterSwitches((s) => s.gearHud)
  const live = useLive((s) => s.telemetry)
  const connected = live !== null
  const gb = useGearbox()

  const gear = live ? live.displayedGear : 9
  const rpm = live ? live.engineRpm : 1580
  const rpmLimit = Math.max(1500, gb.rpmLimit || 2500)
  const rpmPct = Math.max(0, Math.min(100, (rpm / rpmLimit) * 100))

  const mainGear = mainGearLabel(gear, gb.reverseGears)
  const subGear = subGearLabel(gear, gb.forwardGears, gb.reverseGears, gb.hasSplit, gb.splitHigh, words)

  const caixaTone = gb.crawler
    ? 'amber'
    : gb.hasRange
      ? gb.rangeHigh
        ? 'green'
        : 'blue'
      : gear < 0
        ? 'red'
        : 'muted'
  const caixaText = gb.crawler
    ? words.crawler
    : gb.hasRange
      ? gb.rangeHigh
        ? words.highBox
        : words.lowBox
      : gear < 0
        ? words.reverse
        : words.direct

  const splitTone = gb.hasSplit ? (gb.splitHigh ? 'green' : 'amber') : 'muted'
  const splitText = gb.hasSplit ? (gb.splitHigh ? words.normal : words.reduced) : words.simple

  const gearTone =
    gear === 0 ? 'neutral' : gear < 0 ? 'reverse' : rpmPct >= 88 ? 'redline' : rpmPct >= 76 ? 'warn' : 'drive'
  const rpmTone = rpmPct >= 85 ? 'red' : rpmPct >= 66 ? 'amber' : 'green'

  return (
    <div className="gears-app">
      {/* Live Hero Preview mimicking the exact in-game D3D11 Gear HUD */}
      <article className={`gear-hero${rpmPct >= 88 && gear > 0 ? ' redline' : ''}`}>
        <div className="gear-hero-top">
          <div className={`gear-tile tone-${gearTone}`}>
            <span className="gear-tile-num">{mainGear}</span>
            <span className="gear-tile-sub">{subGear}</span>
          </div>
          <div className="gear-pills">
            <div className={`gear-pill tone-${caixaTone}`}>
              <span className="gear-pill-dot">{gb.hasRange && !gb.crawler ? (gb.rangeHigh ? '▲' : '▼') : '●'}</span>
              <span className="gear-pill-col">
                <span className="gear-pill-cap">{words.caixa}</span>
                <span className="gear-pill-val">{caixaText}</span>
              </span>
            </div>
            <div className={`gear-pill tone-${splitTone}`}>
              <span className="gear-pill-dot">{gb.hasSplit ? (gb.splitHigh ? '▲' : '▼') : '●'}</span>
              <span className="gear-pill-col">
                <span className="gear-pill-cap">{words.split}</span>
                <span className="gear-pill-val">{splitText}</span>
              </span>
            </div>
          </div>
        </div>
        {cfg.showRpm && (
          <div className="gear-hero-rpm">
            <div className="gear-rpm-track">
              <div className={`gear-rpm-fill tone-${rpmTone}`} style={{ width: `${rpmPct.toFixed(1)}%` }} />
            </div>
            <span className="gear-rpm-meta">
              {Math.round(rpm)} RPM · {modeLabel(gb.shifter, words)}
            </span>
          </div>
        )}
        <div className="gear-hero-foot">
          <span>{connected ? words.gearsCount.replace('{n}', String(gb.forwardGears)) : words.noGame}</span>
          <span>{modeLabel(gb.shifter, words)}</span>
        </div>
      </article>

      <List header={words.hudSection} footer={words.hudNote}>
        <Row label={words.hudShown}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={cfg.enabled ? 'on' : 'off'}
            choose={(v) => updateGearHud({ enabled: v === 'on' })}
          />
        </Row>
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.hudOnFoot}</span>
              <Segmented
                options={[
                  ['on', words.on],
                  ['off', words.off],
                ]}
                chosen={cfg.onFoot ? 'on' : 'off'}
                choose={(v) => updateGearHud({ onFoot: v === 'on' })}
              />
            </span>
          }
        />
        <Row label={words.showRpm}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={cfg.showRpm ? 'on' : 'off'}
            choose={(v) => updateGearHud({ showRpm: v === 'on' })}
          />
        </Row>
      </List>

      <List header={words.g29Section} footer={words.g29Note}>
        <Row label={words.g29Leds}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={cfg.g29RpmLeds ? 'on' : 'off'}
            choose={(v) => updateGearHud({ g29RpmLeds: v === 'on' })}
          />
        </Row>
      </List>

      <List header={words.layoutSection} footer={words.layoutNote}>
        <Row label={words.corner}>
          <Segmented<BrakeHudCorner>
            options={[
              ['topLeft', words.topLeft],
              ['topRight', words.topRight],
              ['bottomLeft', words.bottomLeft],
              ['bottomRight', words.bottomRight],
            ]}
            chosen={cfg.corner}
            choose={(corner) => updateGearHud({ corner, offsetX: 0, offsetY: 0 })}
          />
        </Row>
        <Row label={words.size}>
          <Segmented<BrakeHudSize>
            options={[
              ['small', words.small],
              ['medium', words.medium],
              ['large', words.large],
            ]}
            chosen={cfg.size}
            choose={(size) => updateGearHud({ size, scalePct: 100 })}
          />
        </Row>
        <Row
          label={
            <StepSlider
              label={words.posX}
              valueText={`${cfg.offsetX > 0 ? '+' : ''}${cfg.offsetX}%`}
              value={cfg.offsetX}
              min={-50}
              max={50}
              step={2}
              onChange={(offsetX) => updateGearHud({ offsetX })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.posY}
              valueText={`${cfg.offsetY > 0 ? '+' : ''}${cfg.offsetY}%`}
              value={cfg.offsetY}
              min={-50}
              max={50}
              step={2}
              onChange={(offsetY) => updateGearHud({ offsetY })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.scale}
              valueText={`${cfg.scalePct}%`}
              value={cfg.scalePct}
              min={60}
              max={180}
              step={5}
              onChange={(scalePct) => updateGearHud({ scalePct })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.opacity}
              valueText={`${cfg.opacityPct}%`}
              value={cfg.opacityPct}
              min={35}
              max={100}
              step={5}
              onChange={(opacityPct) => updateGearHud({ opacityPct })}
            />
          }
        />
        <Row
          label={
            <button
              type="button"
              className="gear-reset-btn"
              onClick={() =>
                updateGearHud({
                  corner: 'bottomRight',
                  size: 'medium',
                  offsetX: 0,
                  offsetY: 0,
                  scalePct: 100,
                  opacityPct: 88,
                })
              }
            >
              {words.resetLayout}
            </button>
          }
        />
      </List>
    </div>
  )
}
