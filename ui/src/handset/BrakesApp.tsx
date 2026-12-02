import { useBrakes, useCharacterSwitches } from '../cabin/state/store'
import {
  type BrakeFadeLevel,
  type BrakeHudCorner,
  type BrakeHudLayout,
  type BrakeHudSize,
  postToHost,
} from '../shared/host'
import { StepSlider } from './GearsApp'
import { List, Row, Segmented } from './ios'

/**
 * Brake fade (owner 2026-11-21, host brake_fade.rs): the truck's and the trailer's discs live, how much brake is left,
 * and its options: on or off, how soon, the sounds' volumes and the brakes' HUD in the game.
 */

export const BRAKES_WORDS = {
  en: {
    noGame: 'The game isn’t running',
    truck: 'Truck',
    trailer: 'Trailer',
    noTrailer: 'No trailer',
    strength: 'Brake left',
    fade: 'Brake fade',
    on: 'On',
    off: 'Off',
    level: 'Fades from',
    light: 'Light',
    realistic: 'Realistic',
    hard: 'Hard',
    levelNote:
      'The brakes heat up as you use them and, overheated, lose force until they cool (faster at speed, in the rain and at night). Realistic: weaker from 250 °C, no brake left at 400 °C. Light: 100 °C later. Hard: 50 °C sooner. Down long hills use the engine brake and the retarder.',
    sounds: 'Sounds',
    alarm: 'Warning at',
    alarmNote:
      'When the dashboard’s warning sounds and the phone says “no brakes”. The grinding starts at about 320 °C.',
    squeal: 'Grinding (no brakes)',
    warning: 'Dashboard warning',
    mute: 'Off',
    low: 'Low',
    mid: 'Mid',
    high: 'High',
    hud: 'Brakes in the game',
    hudShown: 'Show',
    hudOnFoot: 'In Character Mode',
    smoke: 'Brake smoke',
    smokeNote:
      'Light smoke rises from overheated wheels in the orange ({orange} °C) and thickens in the red ({red} °C+), separately for the truck and the trailer.',
    hudNote: 'Turn “In Character Mode” off to hide the brake HUD while walking outside the truck.',
    corner: 'Corner',
    bottomLeft: '↙',
    bottomRight: '↘',
    topLeft: '↖',
    topRight: '↗',
    size: 'Size',
    small: 'S',
    medium: 'M',
    large: 'L',
    layout: 'Brake HUD: place and look',
    layoutNote:
      'Use the arrows to move the HUD from its corner, 2 % of the screen a tap (● puts it back in the corner). It changes live in the game and never leaves the screen.',
    move: 'Move',
    left: 'Left',
    right: 'Right',
    up: 'Up',
    down: 'Down',
    recenter: 'Back to the corner',
    across: 'Sideways',
    upDown: 'Up / down',
    scale: 'Fine size',
    transparency: 'Transparency',
    reset: 'Reset place and look',
  },
  pt: {
    noGame: 'O jogo não está aberto',
    truck: 'Cavalo',
    trailer: 'Carreta',
    noTrailer: 'Sem carreta',
    strength: 'Freio que sobrou',
    fade: 'Fadiga do freio',
    on: 'Ligada',
    off: 'Desligada',
    level: 'Começa',
    light: 'Leve',
    realistic: 'Realista',
    hard: 'Dura',
    levelNote:
      'Os freios esquentam com o uso e, superaquecidos, perdem força até esfriar (mais rápido em velocidade, na chuva e à noite). Realista: enfraquece a partir de 250 °C, sem freio aos 400 °C. Leve: 100 °C depois. Dura: 50 °C antes. Na serra, use o freio motor e o retarder.',
    sounds: 'Sons',
    alarm: 'Alarme aos',
    alarmNote: 'Quando o aviso do painel toca e o celular avisa “Sem freio!”. O rangido começa por volta de 320 °C.',
    squeal: 'Rangido (sem freio)',
    warning: 'Aviso no painel',
    mute: 'Desl.',
    low: 'Baixo',
    mid: 'Médio',
    high: 'Alto',
    hud: 'Freios no jogo',
    hudShown: 'Mostrar',
    hudOnFoot: 'No Modo Personagem',
    smoke: 'Fumaça nos freios',
    smokeNote:
      'Solta fumaça leve das rodas quando os freios entram no laranja ({orange} °C) e aumenta no vermelho ({red} °C+), separado entre cavalo e carreta.',
    hudNote: 'Desligue “No Modo Personagem” para esconder o HUD dos freios quando estiver a pé fora do caminhão.',
    corner: 'Canto',
    bottomLeft: '↙',
    bottomRight: '↘',
    topLeft: '↖',
    topRight: '↗',
    size: 'Tamanho',
    small: 'P',
    medium: 'M',
    large: 'G',
    layout: 'HUD dos freios: posição e aparência',
    layoutNote:
      'Use as setas para mover o HUD a partir do canto, 2 % da tela por toque (● volta para o canto). Muda na hora no jogo e nunca sai da tela.',
    move: 'Mover',
    left: 'Esquerda',
    right: 'Direita',
    up: 'Para cima',
    down: 'Para baixo',
    recenter: 'Voltar para o canto',
    across: 'Para os lados',
    upDown: 'Para cima / baixo',
    scale: 'Tamanho fino',
    transparency: 'Transparência',
    reset: 'Restaurar posição e aparência',
  },
}

export type BrakesWords = (typeof BRAKES_WORDS)['en']

/** A disc's colour by its temperature: blue cold, green, yellow, orange, red (as the game's HUD draws it). */
export function discColour(celsius: number): string {
  if (celsius < 100) return '#3a8dff'
  if (celsius < 230) return '#2ecc71'
  if (celsius < 300) return '#f5c400'
  if (celsius < 380) return '#ff7a00'
  return '#d71920'
}

/** The alarm's temperatures to choose from (on the realistic level), and how far each level moves them. */
const ALARMS = [320, 340, 360, 380]
const SHIFT: Record<BrakeFadeLevel, number> = { light: 100, realistic: 0, hard: -50 }

const VOLUMES: [string, number][] = [
  ['0', 0],
  ['30', 30],
  ['70', 70],
  ['100', 100],
]

/** A volume as the nearest of the four steps. */
function step(volume: number): string {
  return VOLUMES.reduce((best, [key, v]) => (Math.abs(v - volume) < Math.abs(Number(best) - volume) ? key : best), '70')
}

const DEFAULT_LAYOUT: BrakeHudLayout = { offsetX: 0, offsetY: 0, scalePct: 100, opacityPct: 100 }
/** The HUD's height of the screen's by size and its width to height, as the game draws it (plugin brake_hud.rs). */
const HUD_HEIGHTS: Record<BrakeHudSize, number> = { small: 0.085, medium: 0.115, large: 0.15 }
const HUD_ASPECT = 1.9

/** Changes the HUD's place, size or transparency: here at once, and in the game. */
function updateLayout(patch: Partial<BrakeHudLayout>) {
  useCharacterSwitches.setState((s) => ({ brakeHudLayout: { ...s.brakeHudLayout, ...patch } }))
  postToHost({ type: 'brakeHudLayout', ...patch })
}

const clampOffset = (v: number) => Math.max(-50, Math.min(50, v))
const signed = (v: number) => `${v > 0 ? '+' : ''}${v}%`

/** A little 16:9 screen with the HUD where it will be in the game (as plugin brake_hud.rs `place`). */
function HudPreview({ corner, size, layout }: { corner: BrakeHudCorner; size: BrakeHudSize; layout: BrakeHudLayout }) {
  const aspect = 16 / 9
  const h = Math.max(0.045, Math.min(0.28, (HUD_HEIGHTS[size] * layout.scalePct) / 100))
  const w = (h * HUD_ASPECT) / aspect
  const marginY = 0.025
  const marginX = marginY / aspect
  const right = corner === 'bottomRight' || corner === 'topRight'
  const top = corner === 'topLeft' || corner === 'topRight'
  const baseLeft = right ? 1 - marginX - w : marginX
  const baseTop = top ? marginY : 1 - marginY - h
  const left = Math.max(0.005, Math.min(1 - w - 0.005, baseLeft + layout.offsetX / 100))
  const topAt = Math.max(0.005, Math.min(1 - h - 0.005, baseTop + layout.offsetY / 100))
  return (
    <div className="brake-hud-preview" aria-hidden>
      <div
        className="brake-hud-preview-hud"
        style={{
          left: `${left * 100}%`,
          top: `${topAt * 100}%`,
          width: `${w * 100}%`,
          height: `${h * 100}%`,
          opacity: layout.opacityPct / 100,
        }}
      >
        <i />
        <i />
      </div>
    </div>
  )
}

/** Arrows that nudge the HUD 2 % a tap, the middle back to its corner. */
function MovePad({ words, layout }: { words: BrakesWords; layout: BrakeHudLayout }) {
  const nudge = (dx: number, dy: number) =>
    updateLayout({ offsetX: clampOffset(layout.offsetX + dx), offsetY: clampOffset(layout.offsetY + dy) })
  return (
    <div className="brake-hud-move">
      <span className="gear-slider-label">{words.move}</span>
      <div className="brake-hud-pad">
        <button type="button" className="gear-step-btn up" aria-label={words.up} onClick={() => nudge(0, -2)}>
          ▲
        </button>
        <button type="button" className="gear-step-btn left" aria-label={words.left} onClick={() => nudge(-2, 0)}>
          ◀
        </button>
        <button
          type="button"
          className="gear-step-btn mid"
          aria-label={words.recenter}
          onClick={() => updateLayout({ offsetX: 0, offsetY: 0 })}
        >
          ●
        </button>
        <button type="button" className="gear-step-btn right" aria-label={words.right} onClick={() => nudge(2, 0)}>
          ▶
        </button>
        <button type="button" className="gear-step-btn down" aria-label={words.down} onClick={() => nudge(0, 2)}>
          ▼
        </button>
      </div>
      <span className="gear-slider-val">
        X {signed(layout.offsetX)} · Y {signed(-layout.offsetY)}
      </span>
    </div>
  )
}

function Disc({ name, celsius, shift }: { name: string; celsius: number | null; shift: number }) {
  const colour = celsius === null ? '#8e8e93' : discColour(celsius - shift)
  return (
    <div className="ios-brake-disc">
      <svg viewBox="0 0 64 64" width="64" height="64" aria-hidden>
        <circle cx="32" cy="32" r="28" fill={colour} />
        <circle cx="32" cy="32" r="10" fill="#1c1c1e" />
        {[0, 60, 120, 180, 240, 300].map((a) => (
          <circle
            key={a}
            cx={32 + 19 * Math.cos((a * Math.PI) / 180)}
            cy={32 + 19 * Math.sin((a * Math.PI) / 180)}
            r="2.6"
            fill="#1c1c1e"
          />
        ))}
        <path d="M46 10a26 26 0 0 1 8 10l-6 3a20 20 0 0 0-6-8Z" fill="#2c2c2e" />
      </svg>
      <div>{name}</div>
      <b>{celsius === null ? '—' : `${Math.round(celsius)} °C`}</b>
    </div>
  )
}

export function BrakesApp({ words }: { words: BrakesWords }) {
  const brakes = useBrakes()
  const o = useCharacterSwitches()
  const volumes = VOLUMES.map(
    ([key]) =>
      [
        key,
        ({ '0': words.mute, '30': words.low, '70': words.mid, '100': words.high } as Record<string, string>)[key],
      ] as [string, string],
  )
  return (
    <>
      {brakes.truck === null ? (
        <p className="ios-empty">{words.noGame}</p>
      ) : (
        <article className="ios-hero">
          <div className="ios-brake-discs">
            <Disc name={words.truck} celsius={brakes.truck} shift={SHIFT[o.brakeFadeLevel]} />
            <Disc
              name={brakes.trailer === null ? words.noTrailer : words.trailer}
              celsius={brakes.trailer}
              shift={SHIFT[o.brakeFadeLevel]}
            />
          </div>
          <div className="ios-hero-kicker">
            {words.strength}: <b>{brakes.strength ?? 100}%</b>
          </div>
        </article>
      )}
      <List footer={words.levelNote}>
        <Row label={words.fade}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={o.brakeFade ? 'on' : 'off'}
            choose={(value) => postToHost({ type: 'brakeFade', on: value === 'on' })}
          />
        </Row>
        <Row label={words.level}>
          <Segmented<BrakeFadeLevel>
            options={[
              ['light', words.light],
              ['realistic', words.realistic],
              ['hard', words.hard],
            ]}
            chosen={o.brakeFadeLevel}
            choose={(which) => postToHost({ type: 'brakeFadeLevel', which })}
          />
        </Row>
      </List>
      <List footer={words.alarmNote}>
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.alarm}</span>
              <Segmented
                options={ALARMS.map((c) => [String(c), `${c + SHIFT[o.brakeFadeLevel]}°`] as [string, string])}
                chosen={String(
                  ALARMS.reduce((best, c) => (Math.abs(c - o.brakeAlarm) < Math.abs(best - o.brakeAlarm) ? c : best)),
                )}
                choose={(c) => postToHost({ type: 'brakeAlarm', celsius: Number(c) })}
              />
            </span>
          }
        />
      </List>
      <List header={words.sounds}>
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.squeal}</span>
              <Segmented
                options={volumes}
                chosen={step(o.brakeSquealVolume)}
                choose={(key) => postToHost({ type: 'brakeSqueal', volume: Number(key) })}
              />
            </span>
          }
        />
        <Row
          label={
            <span className="ios-alert-row">
              <span>{words.warning}</span>
              <Segmented
                options={volumes}
                chosen={step(o.brakeWarningVolume)}
                choose={(key) => postToHost({ type: 'brakeWarning', volume: Number(key) })}
              />
            </span>
          }
        />
      </List>
      <List
        footer={words.smokeNote
          .replace('{orange}', String(300 + SHIFT[o.brakeFadeLevel]))
          .replace('{red}', String(380 + SHIFT[o.brakeFadeLevel]))}
      >
        <Row label={words.smoke}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={o.brakeSmoke ? 'on' : 'off'}
            choose={(value) => {
              const on = value === 'on'
              useCharacterSwitches.setState({ brakeSmoke: on })
              postToHost({ type: 'brakeSmoke', on })
            }}
          />
        </Row>
      </List>
      <List header={words.hud} footer={words.hudNote}>
        <Row label={words.hudShown}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={o.brakeHud ? 'on' : 'off'}
            choose={(value) => postToHost({ type: 'brakeHud', on: value === 'on' })}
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
                chosen={o.brakeHudOnFoot ? 'on' : 'off'}
                choose={(value) => postToHost({ type: 'brakeHudOnFoot', on: value === 'on' })}
              />
            </span>
          }
        />
        <Row label={words.corner}>
          <Segmented<BrakeHudCorner>
            options={[
              ['topLeft', words.topLeft],
              ['topRight', words.topRight],
              ['bottomLeft', words.bottomLeft],
              ['bottomRight', words.bottomRight],
            ]}
            chosen={o.brakeHudCorner}
            choose={(which) => {
              postToHost({ type: 'brakeHudCorner', which })
              updateLayout({ offsetX: 0, offsetY: 0 })
            }}
          />
        </Row>
        <Row label={words.size}>
          <Segmented<BrakeHudSize>
            options={[
              ['small', words.small],
              ['medium', words.medium],
              ['large', words.large],
            ]}
            chosen={o.brakeHudSize}
            choose={(which) => postToHost({ type: 'brakeHudSize', which })}
          />
        </Row>
      </List>
      <List header={words.layout} footer={words.layoutNote}>
        <Row label={<HudPreview corner={o.brakeHudCorner} size={o.brakeHudSize} layout={o.brakeHudLayout} />} />
        <Row label={<MovePad words={words} layout={o.brakeHudLayout} />} />
        <Row
          label={
            <StepSlider
              label={words.across}
              valueText={signed(o.brakeHudLayout.offsetX)}
              value={o.brakeHudLayout.offsetX}
              min={-50}
              max={50}
              step={2}
              onChange={(offsetX) => updateLayout({ offsetX: Math.round(offsetX / 2) * 2 })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.upDown}
              valueText={signed(-o.brakeHudLayout.offsetY)}
              value={-o.brakeHudLayout.offsetY}
              min={-50}
              max={50}
              step={2}
              onChange={(up) => updateLayout({ offsetY: -Math.round(up / 2) * 2 })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.scale}
              valueText={`${o.brakeHudLayout.scalePct}%`}
              value={o.brakeHudLayout.scalePct}
              min={60}
              max={175}
              step={5}
              onChange={(scalePct) => updateLayout({ scalePct: Math.round(scalePct / 5) * 5 })}
            />
          }
        />
        <Row
          label={
            <StepSlider
              label={words.transparency}
              valueText={`${100 - o.brakeHudLayout.opacityPct}%`}
              value={100 - o.brakeHudLayout.opacityPct}
              min={0}
              max={65}
              step={5}
              onChange={(clear) => updateLayout({ opacityPct: 100 - Math.round(clear / 5) * 5 })}
            />
          }
        />
        <Row
          label={
            <button type="button" className="gear-reset-btn" onClick={() => updateLayout(DEFAULT_LAYOUT)}>
              {words.reset}
            </button>
          }
        />
      </List>
    </>
  )
}
