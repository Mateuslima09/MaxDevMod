import { useLive } from '../cabin/state/store'
import { postToHost } from '../shared/host'
import type { CabLightAction } from '../shared/protocol/vehicle'
import { List, Row, Segmented } from './ios'

/**
 * The cab's ceiling light (owner 2026-12-06: "a light on the cab's roof, only in the inside camera; its place and size
 * adjusted as the screen's"; crates/plugin cab_light.rs), in the Faróis app: on or off, and for the truck driven now
 * its place (5 cm a press), how far it reaches, how bright, and its colour. Kept for each truck.
 */
export const CAB_LIGHT_WORDS = {
  en: {
    header: 'Ceiling light (MaxDevMod)',
    light: 'Ceiling light',
    on: 'On',
    off: 'Off',
    note: 'A lamp on the cab’s roof, drawn by MaxDevMod in any truck. It shines only with the camera inside the cab: off from the outside camera and when you step out. Its settings are kept for each truck.',
    oldPlugin: 'The game’s plugin is older: restart the game',
    place: 'Place',
    across: 'Sideways',
    height: 'Height',
    depth: 'Forward / back',
    left: 'Left',
    right: 'Right',
    up: 'Up',
    down: 'Down',
    forward: 'Forward',
    back: 'Back',
    reach: 'Reach',
    less: 'Less',
    more: 'More',
    brightness: 'Brightness',
    dimmer: 'Dimmer',
    brighter: 'Brighter',
    colour: 'Colour',
    next: 'Next colour',
    colours: ['Warm white', 'White', 'Amber', 'Red', 'Blue'],
    reset: 'Back to the default place and light',
  },
  pt: {
    header: 'Luz de teto (MaxDevMod)',
    light: 'Luz de teto',
    on: 'Ligada',
    off: 'Desligada',
    note: 'Uma lâmpada no teto da cabine, desenhada pelo MaxDevMod em qualquer caminhão. Só acende com a câmera dentro da cabine: apaga na câmera de fora e quando você sai do caminhão. Os ajustes ficam guardados para cada caminhão.',
    oldPlugin: 'O plugin do jogo é antigo: reinicie o jogo',
    place: 'Lugar',
    across: 'Lado',
    height: 'Altura',
    depth: 'Frente / trás',
    left: 'Esquerda',
    right: 'Direita',
    up: 'Subir',
    down: 'Descer',
    forward: 'Frente',
    back: 'Trás',
    reach: 'Alcance',
    less: 'Menos',
    more: 'Mais',
    brightness: 'Força',
    dimmer: 'Mais fraca',
    brighter: 'Mais forte',
    colour: 'Cor',
    next: 'Próxima cor',
    colours: ['Branca quente', 'Branca', 'Amarela', 'Vermelha', 'Azul'],
    reset: 'Voltar ao lugar e à luz padrão',
  },
}

export function CabLightSection({ language }: { language: 'pt' | 'en' }) {
  const t = useLive((state) => state.telemetry)
  const words = CAB_LIGHT_WORDS[language]
  if (!t) return null
  const press = (action: CabLightAction) => postToHost({ type: 'floatScreen', action })
  const known = t.cabLightOn !== undefined
  const on = t.cabLightOn ?? false
  const [right, up, forward, reach, power, colour] = t.cabLight ?? [0, 0, 0, 0, 0, 0]
  const cm = (metres: number) => {
    const n = Math.round(metres * 100)
    return `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n)} cm`
  }
  const percent = (value: number) => `${Math.round(100 + value)}%`
  return (
    <>
      <List header={words.header} footer={known ? words.note : words.oldPlugin}>
        <Row label={words.light}>
          <Segmented
            options={[
              ['on', words.on],
              ['off', words.off],
            ]}
            chosen={on ? 'on' : 'off'}
            choose={(value) => {
              if (known && (value === 'on') !== on) press('lightToggle')
            }}
          />
        </Row>
      </List>
      {on && (
        <>
          <List header={words.place}>
            <PairRow
              name={words.across}
              value={cm(right)}
              less={{ label: words.left, press: () => press('lightLeft') }}
              more={{ label: words.right, press: () => press('lightRight') }}
            />
            <PairRow
              name={words.height}
              value={cm(up)}
              less={{ label: words.down, press: () => press('lightDown') }}
              more={{ label: words.up, press: () => press('lightUp') }}
            />
            <PairRow
              name={words.depth}
              value={cm(forward)}
              less={{ label: words.back, press: () => press('lightBack') }}
              more={{ label: words.forward, press: () => press('lightForward') }}
            />
          </List>
          <List header={words.reach}>
            <PairRow
              name={words.reach}
              value={percent(reach)}
              less={{ label: words.less, press: () => press('lightSmaller') }}
              more={{ label: words.more, press: () => press('lightBigger') }}
            />
            <PairRow
              name={words.brightness}
              value={percent(power)}
              less={{ label: words.dimmer, press: () => press('lightDimmer') }}
              more={{ label: words.brighter, press: () => press('lightBrighter') }}
            />
            <div className="ios-row ios-camera-row">
              <span className="ios-camera-name">
                {words.colour} <b>{words.colours[Math.round(colour)] ?? words.colours[0]}</b>
              </span>
              <span className="ios-camera-buttons">
                <button type="button" onClick={() => press('lightColour')}>
                  {words.next}
                </button>
              </span>
            </div>
          </List>
          <List>
            <button type="button" className="ios-row ios-row-action" onClick={() => press('lightReset')}>
              {words.reset}
            </button>
          </List>
        </>
      )}
    </>
  )
}

/** A setting: its name and value, and a button each way (as the floating screen's rows). */
function PairRow({
  name,
  value,
  less,
  more,
}: {
  name: string
  value: string
  less: { label: string; press: () => void }
  more: { label: string; press: () => void }
}) {
  return (
    <div className="ios-row ios-camera-row">
      <span className="ios-camera-name">
        {name} <b>{value}</b>
      </span>
      <span className="ios-camera-buttons">
        <button type="button" onClick={less.press}>
          {less.label}
        </button>
        <button type="button" onClick={more.press}>
          {more.label}
        </button>
      </span>
    </div>
  )
}
