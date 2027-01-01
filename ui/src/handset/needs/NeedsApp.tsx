import type { ReactNode } from 'react'
import { useCharacterSwitches, useNeeds } from '../../cabin/state/store'
import { type HintsPlace, type NeedsHours, type NeedsSettings, postToHost } from '../../shared/host'
import { StepSlider } from '../GearsApp'
import { List, Row, Segmented } from '../ios'
import { hoursOf, keyName, LEVEL_CUSTOM, LEVEL_TEST, toneOf, withHours } from './levels'
import './needs.css'

/** The needs' icons, as the game's rings draw them (crates/plugin/src/needs.rs). */
const ICONS = {
  hunger: (
    <path
      d="M7.5 3.5v4.5M10 3.5v4.5M12.5 3.5v4.5M7.5 8.5a2.5 2.5 0 0 0 5 0M10 11v9.5M18 3.5c-2.5 1.200-3 4.5-3 8.5h3ZM17.5 12v8.5"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  ),
  thirst: <path d="M12 2.5C8.5 7.5 5.5 11 5.5 15a6.5 6.5 0 0 0 13 0c0-4-3-7.5-6.5-12.5Z" fill="currentColor" />,
  sleep: (
    <>
      <path d="M19.5 15.5A8.5 8.5 0 1 1 10 4a7.200 7.200 0 0 0 9.5 11.5Z" fill="currentColor" />
      <path
        d="M15 3.5h5L15 9h5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
        strokeLinecap="round"
      />
    </>
  ),
  bathroom: (
    <path
      d="M6 3h4.500v7H18c0 4-2 6.200-4.500 7l.8 3.500H7.500L8 16.500C6.700 15.400 6 13.700 6 11.500Z"
      fill="currentColor"
    />
  ),
  stress: <path d="M13.800 2.500 5.500 13.500h5L9.200 21.500l9.300-12h-5.400Z" fill="currentColor" />,
}

/** `fills`: seen filling up as it gets worse (the need to pee, the stress), not running out. */
function Ring({
  name,
  own,
  level,
  off,
  fills,
  children,
}: {
  name: string
  own?: string
  level: number
  off: boolean
  fills?: boolean
  children: ReactNode
}) {
  const seen = fills ? 100 - level : level
  return (
    <div className={`need-ring tone-${off ? 'off' : toneOf(level)} ${own && !off ? `own-${own}` : ''}`}>
      <svg viewBox="0 0 64 64" role="img" aria-label={`${name}: ${seen}%`}>
        <circle cx="32" cy="32" r="27" className="need-track" />
        <circle
          cx="32"
          cy="32"
          r="27"
          className="need-arc"
          pathLength={100}
          strokeDasharray={`${seen} 100`}
          transform="rotate(-90 32 32)"
        />
        <g transform="translate(18.5 18.5) scale(1.12)">{children}</g>
      </svg>
      <b>{name}</b>
      <span>{off ? '—' : `${seen}%`}</span>
    </div>
  )
}

const PLACES: (HintsPlace | null)[] = [
  'topLeft',
  'top',
  'topRight',
  'left',
  null,
  'right',
  'bottomLeft',
  'bottom',
  'bottomRight',
]
const PLACE_NAMES: Record<HintsPlace, [string, string]> = {
  topLeft: ['em cima, à esquerda', 'top left'],
  top: ['em cima, no meio', 'top middle'],
  topRight: ['em cima, à direita', 'top right'],
  left: ['à esquerda', 'left'],
  right: ['à direita', 'right'],
  bottomLeft: ['embaixo, à esquerda', 'bottom left'],
  bottom: ['embaixo, no meio', 'bottom middle'],
  bottomRight: ['embaixo, à direita', 'bottom right'],
}

function change(patch: Partial<NeedsSettings>) {
  useCharacterSwitches.setState((s) => ({ needs: { ...s.needs, ...patch } }))
  postToHost({ type: 'needsConfig', patch })
}

/** Vida do Motorista (owner 2026-12-28): how hungry, thirsty and tired the driver is, how fast, and how it shows. */
export function NeedsApp({ pt }: { pt: boolean }) {
  const cfg = useCharacterSwitches((s) => s.needs)
  const live = useNeeds()
  const hours = hoursOf(cfg)
  const key = keyName(live.key, live.interactionKey, pt)
  const off = cfg.level === 0
  const levels: [number, string, string][] = [
    [0, pt ? 'Desligado' : 'Off', pt ? 'não conta nada' : 'nothing counts'],
    [1, pt ? 'Leve' : 'Light', pt ? 'bem devagar' : 'slow'],
    [2, pt ? 'Realista' : 'Realistic', pt ? 'como no dia a dia' : 'true to life'],
    [3, pt ? 'Difícil' : 'Hard', pt ? 'gasta rápido' : 'fast'],
    [LEVEL_TEST, pt ? 'Teste' : 'Test', pt ? 'zera em minutos' : 'out in minutes'],
    [LEVEL_CUSTOM, pt ? 'Personalizado' : 'Custom', pt ? 'os seus ajustes' : 'your own'],
  ]
  const toggle = (label: string, on: boolean, set: (on: boolean) => void) => (
    <Row label={label}>
      <Segmented
        options={[
          ['on', pt ? 'Sim' : 'On'],
          ['off', pt ? 'Não' : 'Off'],
        ]}
        chosen={on ? 'on' : 'off'}
        choose={(v) => set(v === 'on')}
      />
    </Row>
  )
  const lasts = (label: string, which: keyof NeedsHours) => (
    <Row
      label={
        <StepSlider
          label={label}
          valueText={pt ? `${hours[which]} h do jogo` : `${hours[which]} game h`}
          value={hours[which]}
          min={2}
          max={48}
          step={1}
          onChange={(value) => change(withHours(cfg, { [which]: value }))}
        />
      }
    />
  )
  const percent = (value: number) => `${value > 0 ? '+' : ''}${value}%`

  return (
    <div className="needs-app">
      <div className="need-rings">
        <Ring
          own={cfg.coloured ? 'hunger' : undefined}
          name={pt ? 'Fome' : 'Hunger'}
          level={live.hunger}
          off={off || !cfg.food}
        >
          {ICONS.hunger}
        </Ring>
        <Ring
          own={cfg.coloured ? 'thirst' : undefined}
          name={pt ? 'Sede' : 'Thirst'}
          level={live.thirst}
          off={off || !cfg.food}
        >
          {ICONS.thirst}
        </Ring>
        <Ring
          own={cfg.coloured ? 'sleep' : undefined}
          name={pt ? 'Sono' : 'Sleep'}
          level={live.sleep}
          off={off || !cfg.sleep}
        >
          {ICONS.sleep}
        </Ring>
        <Ring
          own={cfg.coloured ? 'bathroom' : undefined}
          name={pt ? 'Bexiga' : 'Bladder'}
          level={live.bathroom}
          off={off || !cfg.bathroom}
          fills
        >
          {ICONS.bathroom}
        </Ring>
        <Ring
          own={cfg.coloured ? 'stress' : undefined}
          name={pt ? 'Estresse' : 'Stress'}
          level={live.calm}
          off={off || !cfg.stress}
          fills
        >
          {ICONS.stress}
        </Ring>
      </div>

      <List
        header={pt ? 'Modo' : 'Level'}
        footer={
          pt
            ? 'Coma, beba e fume pela mochila. Para dormir, pare o caminhão, vá para a cama e aperte Enter. Para esvaziar a bexiga, desça, segure o G e escolha Mijar. Parar, descansar e fumar tiram o estresse.'
            : 'Eat, drink and smoke from the backpack. To sleep, stop the truck, move to the bed and press Enter. To pee, get out, hold G and pick Pee. Stopping, resting and smoking take stress off.'
        }
      >
        <Row
          label={
            <div className="dirt-levels" role="radiogroup" aria-label={pt ? 'Modo' : 'Level'}>
              {levels.map(([level, name, hint]) => (
                <button
                  key={level}
                  type="button"
                  role="radio"
                  aria-checked={level === cfg.level}
                  className={level === cfg.level ? 'on' : undefined}
                  onClick={() => change(level === LEVEL_CUSTOM ? withHours(cfg, {}) : { level })}
                >
                  <b>{name}</b>
                  <small>{hint}</small>
                </button>
              ))}
            </div>
          }
        />
      </List>

      <List
        header={pt ? 'Bebida' : 'Drinking'}
        footer={
          pt
            ? 'Depois da segunda cerveja a visão fica mole, dobrada e embaçada, cada vez mais. Passa com o tempo, com um banho ou dormindo.'
            : 'From the second beer on the view sways, doubles and blurs, more and more. It wears off with time, a shower or a sleep.'
        }
      >
        {toggle(pt ? 'Ficar bêbado' : 'Get drunk', cfg.drunk, (drunk) => change({ drunk }))}
      </List>

      {!off && (
        <>
          <List header={pt ? 'O que conta' : 'What counts'}>
            {toggle(pt ? 'Fome e sede' : 'Hunger and thirst', cfg.food, (food) => change({ food }))}
            {toggle(pt ? 'Sono' : 'Sleep', cfg.sleep, (sleep) => change({ sleep }))}
            {toggle(pt ? 'Bexiga' : 'Bladder', cfg.bathroom, (bathroom) => change({ bathroom }))}
            {toggle(pt ? 'Estresse' : 'Stress', cfg.stress, (stress) => change({ stress }))}
          </List>

          <List
            header={pt ? 'Punições' : 'Penalties'}
            footer={
              pt
                ? 'Dormir no volante: os olhos fecham por uns segundos com o caminhão andando. Tremer: o coração bate e a visão treme no estresse alto. Fraqueza: com muita fome ou apertado, não corre; com muita sede, a visão escurece nas bordas.'
                : 'Falling asleep: the eyes close for a few seconds while driving. Shaking: the heart beats and the view shakes when stressed. Weakness: starving or bursting, no running; parched, the view dims at its edges.'
            }
          >
            {toggle(pt ? 'Dormir no volante' : 'Fall asleep driving', cfg.nods, (nods) => change({ nods }))}
            {toggle(pt ? 'Tremer de estresse' : 'Shake when stressed', cfg.shakes, (shakes) => change({ shakes }))}
            {toggle(pt ? 'Fraqueza' : 'Weakness', cfg.weak, (weak) => change({ weak }))}
          </List>

          {cfg.level !== LEVEL_TEST && (
            <List
              header={pt ? 'Quanto tempo dura' : 'How long each lasts'}
              footer={pt ? 'Mexer aqui passa para o Personalizado.' : 'Moving one switches to Custom.'}
            >
              {lasts(pt ? 'Fome' : 'Hunger', 'hunger')}
              {lasts(pt ? 'Sede' : 'Thirst', 'thirst')}
              {lasts(pt ? 'Sono' : 'Sleep', 'sleep')}
              {lasts(pt ? 'Bexiga' : 'Bladder', 'bathroom')}
              {lasts(pt ? 'Estresse (dirigindo)' : 'Stress (driving)', 'stress')}
            </List>
          )}

          <List
            header={pt ? 'Anéis na tela' : 'Rings on the screen'}
            footer={
              pt ? 'A tecla muda no Launcher, em Controles.' : 'The key is changed in the Launcher, under Controls.'
            }
          >
            {toggle(pt ? 'Mostrar' : 'Show', cfg.shown, (shown) => change({ shown }))}
            <Row label={pt ? 'Cor' : 'Colour'}>
              <Segmented
                options={[
                  ['own', pt ? 'Coloridos' : 'Coloured'],
                  ['white', pt ? 'Brancos' : 'White'],
                ]}
                chosen={cfg.coloured ? 'own' : 'white'}
                choose={(v) => change({ coloured: v === 'own' })}
              />
            </Row>
            {toggle(pt ? 'Só quando estiver baixo' : 'Only when low', cfg.onlyLow, (onlyLow) => change({ onlyLow }))}
            <Row label={pt ? 'Tecla para esconder' : 'Key that hides them'}>
              <span className="need-key">{key ?? (pt ? 'veja no Launcher' : 'see the Launcher')}</span>
            </Row>
            <Row
              label={
                <StepSlider
                  label={pt ? 'Tamanho' : 'Size'}
                  valueText={`${cfg.sizePct}%`}
                  value={cfg.sizePct}
                  min={50}
                  max={200}
                  step={5}
                  onChange={(sizePct) => change({ sizePct })}
                />
              }
            />
            <Row
              label={
                <StepSlider
                  label={pt ? 'Opacidade' : 'Opacity'}
                  valueText={`${cfg.opacityPct}%`}
                  value={cfg.opacityPct}
                  min={20}
                  max={100}
                  step={5}
                  onChange={(opacityPct) => change({ opacityPct })}
                />
              }
            />
          </List>

          <List header={pt ? 'Lugar na tela' : 'Place on the screen'}>
            <Row
              label={
                <div
                  className="need-places"
                  role="radiogroup"
                  aria-label={pt ? 'Lugar na tela' : 'Place on the screen'}
                >
                  {PLACES.map((place) =>
                    place ? (
                      <button
                        key={place}
                        type="button"
                        role="radio"
                        aria-label={PLACE_NAMES[place][pt ? 0 : 1]}
                        aria-checked={place === cfg.place}
                        className={place === cfg.place ? 'on' : undefined}
                        onClick={() => change({ place, offsetX: 0, offsetY: 0 })}
                      />
                    ) : (
                      <span key="middle" />
                    ),
                  )}
                </div>
              }
            />
            <Row
              label={
                <StepSlider
                  label={pt ? 'Para o lado' : 'Sideways'}
                  valueText={percent(cfg.offsetX)}
                  value={cfg.offsetX}
                  min={-50}
                  max={50}
                  step={1}
                  onChange={(offsetX) => change({ offsetX })}
                />
              }
            />
            <Row
              label={
                <StepSlider
                  label={pt ? 'Para baixo' : 'Down'}
                  valueText={percent(cfg.offsetY)}
                  value={cfg.offsetY}
                  min={-50}
                  max={50}
                  step={1}
                  onChange={(offsetY) => change({ offsetY })}
                />
              }
            />
          </List>

          <List>
            <Row
              label={
                <button type="button" className="gear-reset-btn" onClick={() => postToHost({ type: 'needsFill' })}>
                  {pt ? 'Deixar tudo bem' : 'Everything well'}
                </button>
              }
            />
          </List>
        </>
      )}
    </div>
  )
}
