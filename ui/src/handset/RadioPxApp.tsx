import { useEffect, useState } from 'react'
import { postToHost, type RadioPx, subscribeHostMessages } from '../shared/host'
import { keyLabel } from './AirHoseApp'
import { List, Row, Segmented } from './ios'

/**
 * The PX radio in the cab (owner 2026-12-22; crates/plugin radio_px): switched on, put anywhere in the truck driven
 * now, its roger beep, keys and settings. What it shows is what the plugin says (asked twice a second while open), so
 * a button pressed on the radio itself shows here too.
 */

const BEEPS: [pt: string, en: string][] = [
  ['Sem bipe', 'No beep'],
  ['1 · Clássico', '1 · Classic'],
  ['2 · Cobra', '2 · Cobra'],
  ['3 · Escadinha', '3 · Steps'],
  ['4 · Duplo', '4 · Double'],
  ['5 · Vai e volta', '5 · There and back'],
  ['6 · Dois tons', '6 · Two tones'],
  ['7 · Repique', '7 · Chime'],
  ['8 · NASA', '8 · NASA'],
  ['9 · Motorola', '9 · Motorola'],
  ['10 · Grilo', '10 · Cricket'],
  ['11 · Trinado', '11 · Trill'],
  ['12 · Morse K', '12 · Morse K'],
]
const MODES = ['AM', 'FM', 'USB', 'LSB']

export function RadioPxApp({ language }: { language: 'en' | 'pt' }) {
  const pt = language === 'pt'
  const [radio, setRadio] = useState<RadioPx | null>(null)
  const [asked, setAsked] = useState(false)

  useEffect(() => {
    const stop = subscribeHostMessages((message) => {
      if (message.type === 'radioPx') setRadio(message)
    })
    const ask = () => postToHost({ type: 'radioPx', action: 'estado' })
    ask()
    const timer = window.setInterval(ask, 500)
    const late = window.setTimeout(() => setAsked(true), 1500)
    return () => {
      stop()
      window.clearInterval(timer)
      window.clearTimeout(late)
    }
  }, [])

  if (!radio) {
    if (!asked) return null
    return (
      <p className="ios-empty">
        {pt ? 'Abra o jogo uma vez com o plugin novo para usar o rádio.' : 'Open the game once with the new plugin.'}
      </p>
    )
  }

  const send = (action: string, value = 0) => postToHost({ type: 'radioPx', action, value })
  /** Shown at once, before the plugin says it back. */
  const set = (action: string, value: number, now: Partial<RadioPx>) => {
    setRadio({ ...radio, ...now })
    send(action, value)
  }
  const number = (n: number, digits = 0) => {
    const text = Math.abs(n).toFixed(digits)
    return `${n < 0 ? '−' : ''}${pt ? text.replace('.', ',') : text}`
  }
  const cm = (metres: number) => `${number(Math.round(metres * 100))} cm`
  const degrees = (n: number) => `${number(Math.round(n))}°`
  const [across, height, depth, turn, tilt, lean, size] = radio.place
  const yes = pt ? 'Sim' : 'Yes'
  const no = pt ? 'Não' : 'No'
  const left = pt ? 'Esquerda' : 'Left'
  const right = pt ? 'Direita' : 'Right'
  const up = pt ? 'Subir' : 'Up'
  const down = pt ? 'Descer' : 'Down'
  const talk = keyLabel(radio.gameRadio && radio.keyGame ? radio.keyGame : radio.keyTalk, pt)
  const use = keyLabel(radio.keyUse, pt)

  return (
    <>
      <List
        footer={
          radio.gameRadio
            ? pt
              ? `Segure ${talk} para falar no rádio do jogo: o microfone vem até a boca. ${use} liga o mouse no rádio: clique nos botões e gire os knobs com a rodinha.`
              : `Hold ${talk} to talk on the game’s radio: the microphone comes to your mouth. ${use} puts the mouse on the radio: click its buttons, turn its knobs with the wheel.`
            : pt
            ? `Segure ${talk} para falar: o microfone vem até a boca, e ao soltar toca o bipe. ${use} liga o mouse no rádio: clique nos botões e gire os knobs com a rodinha. No multijogador, só ouve quem está com o rádio ligado no mesmo canal, e fala uma pessoa por vez: com o canal ocupado, a sua fala espera.`
            : `Hold ${talk} to talk: the microphone comes to your mouth, and letting go plays the beep. ${use} puts the mouse on the radio: click its buttons, turn its knobs with the wheel. In multiplayer, only players with the radio on the same channel hear you, one at a time: while someone speaks, yours waits.`
        }
      >
        <Row label={pt ? 'Rádio PX' : 'CB radio'}>
          <Segmented
            options={[
              ['on', pt ? 'Ligado' : 'On'],
              ['off', pt ? 'Desligado' : 'Off'],
            ]}
            chosen={radio.on ? 'on' : 'off'}
            choose={(v) => set('ligar', v === 'on' ? 1 : 0, { on: v === 'on' })}
          />
        </Row>
      </List>
      {radio.on && (
        <>
          <List
            footer={
              !radio.gameRadio
                ? pt
                  ? 'Para o comboio: o microfone acompanha a tecla de falar do jogo, e a sua voz sai pelo rádio do jogo.'
                  : 'For convoys: the microphone follows the game’s own talk key, and your voice goes over the game’s radio.'
                : radio.keyGame
                  ? pt
                    ? `A tecla é a do jogo: ${talk}. A sua voz não sai pelo Rádio PX nem pela voz por proximidade enquanto você segura. Só você vê o microfone.`
                    : `The key is the game’s: ${talk}. While held, your voice goes over neither the CB radio nor nearby voice. Only you see the microphone.`
                  : pt
                    ? `Não achei uma tecla de falar no teclado, nas opções do jogo. Com ${talk}, só a animação aparece.`
                    : `No talk key on the keyboard was found in the game’s options. With ${talk}, only the animation shows.`
            }
          >
            <Row label={pt ? 'Falar pelo rádio do jogo' : 'Talk on the game’s radio'}>
              <Segmented
                options={[
                  ['on', yes],
                  ['off', no],
                ]}
                chosen={radio.gameRadio ? 'on' : 'off'}
                choose={(v) => set('radio_jogo', v === 'on' ? 1 : 0, { gameRadio: v === 'on' })}
              />
            </Row>
          </List>
          <article className="ios-hero ios-camera-hero">
            <div className="ios-hero-kicker">{pt ? 'Mover na cabine' : 'Move in the cab'}</div>
            <div className="ios-camera-pad">
              <button type="button" className="ios-camera-key up" onClick={() => send('altura', 0.02)}>
                <span aria-hidden>▲</span>
                {up}
              </button>
              <button type="button" className="ios-camera-key forward" onClick={() => send('lado', -0.02)}>
                <span aria-hidden>◀</span>
                {left}
              </button>
              <div className="ios-camera-now">
                <div>
                  {pt ? 'Lado' : 'Sideways'} <b>{cm(across)}</b>
                </div>
                <div>
                  {pt ? 'Altura' : 'Height'} <b>{cm(height)}</b>
                </div>
              </div>
              <button type="button" className="ios-camera-key back" onClick={() => send('lado', 0.02)}>
                {right}
                <span aria-hidden>▶</span>
              </button>
              <button type="button" className="ios-camera-key down" onClick={() => send('altura', -0.02)}>
                {down}
                <span aria-hidden>▼</span>
              </button>
            </div>
          </article>
          <List
            footer={
              pt
                ? `Pelo mouse é mais rápido: aperte ${use} e arraste ao lado dos botões do rádio. Com o botão esquerdo ele encosta no painel; com o direito fica solto, e a rodinha leva para perto ou para longe. Só a rodinha dá zoom. O lugar fica guardado para cada caminhão.`
                : `Faster with the mouse: press ${use} and drag beside the radio’s buttons. The left button puts it on the panel; the right one moves it freely, the wheel bringing it nearer or further. The wheel alone zooms. Its place is kept for each truck.`
            }
          >
            <Pair
              name={pt ? 'Frente / trás' : 'Forward / back'}
              value={cm(-depth)}
              less={[pt ? 'Trás' : 'Back', () => send('fundo', 0.02)]}
              more={[pt ? 'Frente' : 'Forward', () => send('fundo', -0.02)]}
            />
            <Pair
              name={pt ? 'Girar' : 'Turn'}
              value={degrees(turn)}
              less={[left, () => send('girar', -3)]}
              more={[right, () => send('girar', 3)]}
            />
            <Pair
              name={pt ? 'Inclinar' : 'Tilt'}
              value={degrees(tilt)}
              less={[down, () => send('inclinar', -3)]}
              more={[up, () => send('inclinar', 3)]}
            />
            <Pair
              name={pt ? 'Tombar' : 'Lean'}
              value={degrees(lean)}
              less={[left, () => send('tombar', -3)]}
              more={[right, () => send('tombar', 3)]}
            />
            <Pair
              name={pt ? 'Tamanho' : 'Size'}
              value={`${number(size)}%`}
              less={[pt ? 'Menor' : 'Smaller', () => send('tamanho', -5)]}
              more={[pt ? 'Maior' : 'Bigger', () => send('tamanho', 5)]}
            />
            <Row label={pt ? 'Travar o lugar' : 'Lock its place'}>
              <Segmented
                options={[
                  ['on', yes],
                  ['off', no],
                ]}
                chosen={radio.locked ? 'on' : 'off'}
                choose={(v) => set('travar', v === 'on' ? 1 : 0, { locked: v === 'on' })}
              />
            </Row>
            <button type="button" className="ios-row ios-row-action" onClick={() => send('lugar_padrao')}>
              {pt ? 'Voltar ao lugar padrão' : 'Back to where it goes by itself'}
            </button>
          </List>
          <List header={pt ? 'Microfone guardado' : 'Microphone’s rest'}>
            <Row
              label={
                <Segmented
                  options={[
                    ['0', pt ? 'Em cima' : 'On top'],
                    ['2', left],
                    ['1', right],
                  ]}
                  chosen={String(radio.rest)}
                  choose={(v) => set('descanso', Number(v), { rest: Number(v) })}
                />
              }
            />
          </List>
          <List
            header={pt ? 'Bipe ao soltar o botão' : 'Beep on letting go'}
            footer={pt ? 'Toque em um para ouvir.' : 'Tap one to hear it.'}
          >
            {BEEPS.map((names, index) => (
              <Row
                key={names[1]}
                label={names[pt ? 0 : 1]}
                value={radio.beep === index ? '✓' : ' '}
                onClick={() => set('bipe', index, { beep: index })}
              />
            ))}
          </List>
          <List
            header={pt ? 'Ajustes do rádio' : 'Radio settings'}
            footer={
              pt
                ? 'Chiado: 0 deixa a voz limpa, 5 é o normal, 10 é o mais forte. Squelch abaixo de 3 abre o chiado do canal. O rádio só acende com a chave do caminhão ligada.'
                : 'Noise: 0 leaves the voices clean, 5 is normal, 10 the strongest. Squelch below 3 lets the channel’s noise through. The radio lights up only with the truck’s electrics on.'
            }
          >
            <Pair
              name={pt ? 'Canal' : 'Channel'}
              value={`${radio.channel} · ${number(radio.khz / 1000, 3)} MHz`}
              less={['−', () => send('canal', radio.channel > 1 ? radio.channel - 1 : 40)]}
              more={['+', () => send('canal', radio.channel < 40 ? radio.channel + 1 : 1)]}
            />
            <Row
              label={
                <Segmented
                  options={MODES.map((mode, index): [string, string] => [String(index), mode])}
                  chosen={String(radio.mode)}
                  choose={(v) => set('modo', Number(v), { mode: Number(v) })}
                />
              }
            />
            <Level name="Volume" now={radio.volume} most={10} set={(n) => set('volume', n, { volume: n })} />
            <Level name="Squelch" now={radio.squelch} most={10} set={(n) => set('squelch', n, { squelch: n })} />
            <Level
              name={pt ? 'Chiado' : 'Noise'}
              now={radio.hiss}
              most={10}
              set={(n) => set('chiado', n, { hiss: n })}
            />
            <Level
              name={pt ? 'Brilho do visor' : 'Display light'}
              now={radio.bright}
              least={1}
              most={4}
              set={(n) => set('brilho', n, { bright: n })}
            />
            <Row label={pt ? 'Mudo' : 'Mute'}>
              <Segmented
                options={[
                  ['on', yes],
                  ['off', no],
                ]}
                chosen={radio.mute ? 'on' : 'off'}
                choose={(v) => set('mudo', v === 'on' ? 1 : 0, { mute: v === 'on' })}
              />
            </Row>
          </List>
          <List
            header={pt ? 'Teclas' : 'Keys'}
            footer={pt ? 'Toque e aperte a tecla nova. Esc cancela.' : 'Tap, then press the new key. Esc cancels.'}
          >
            {(
              [
                [1, pt ? 'Falar no PX (segurar)' : 'Talk on CB (hold)', keyLabel(radio.keyTalk, pt)],
                [2, pt ? 'Mexer no rádio' : 'Use the radio', use],
              ] as const
            ).map(([which, name, key]) => (
              <Row
                key={which}
                label={name}
                value={radio.listening === which ? (pt ? 'Aperte a tecla…' : 'Press the key…') : key}
                onClick={() => set('ouvir', which, { listening: which })}
              />
            ))}
            <Row label={pt ? 'Mostrar na tela do jogo' : 'Show in the game'}>
              <Segmented
                options={[
                  ['on', yes],
                  ['off', no],
                ]}
                chosen={radio.hud ? 'on' : 'off'}
                choose={(v) => set('hud', v === 'on' ? 1 : 0, { hud: v === 'on' })}
              />
            </Row>
          </List>
        </>
      )}
    </>
  )
}

function Level({
  name,
  now,
  least = 0,
  most,
  set,
}: {
  name: string
  now: number
  least?: number
  most: number
  set: (value: number) => void
}) {
  return (
    <Pair
      name={name}
      value={String(now)}
      less={['−', () => now > least && set(now - 1)]}
      more={['+', () => now < most && set(now + 1)]}
    />
  )
}

/** A setting and a button each way (as the floating screen's rows). */
function Pair({
  name,
  value,
  less,
  more,
}: {
  name: string
  value: string
  less: [label: string, press: () => void]
  more: [label: string, press: () => void]
}) {
  return (
    <div className="ios-row ios-camera-row">
      <span className="ios-camera-name">
        {name} <b>{value}</b>
      </span>
      <span className="ios-camera-buttons">
        <button type="button" aria-label={`${name}: ${less[0]}`} onClick={less[1]}>
          {less[0]}
        </button>
        <button type="button" aria-label={`${name}: ${more[0]}`} onClick={more[1]}>
          {more[0]}
        </button>
      </span>
    </div>
  )
}
