import { useLive } from '../cabin/state/store'
import {
  type DirtRates,
  LEVEL_CUSTOM,
  MUD_AFTER_MAX,
  PRESETS,
  RAIN_DRY_CHOICES,
  SITUATIONS,
  STEP_MAX,
  STEP_MIN,
  mudAfterText,
  paceText,
  rainDryIndex,
  rainDryText,
  ratesAt,
  withStep,
} from '../shared/dirtRates'
import { postToHost } from '../shared/host'
import { List, Row } from './ios'

/** The dirt's level: Off, the presets and Personalizado (owner 2026-12-09, like the game's graphics options). */
export function DirtLevel({ pt }: { pt: boolean }) {
  const intensity = useLive((s) => s.dirt.intensity)
  // Six profiles didn't fit one line (owner 2026-12-09: the names cut, "tudo meio que dentro da outra"): a grid of
  // three by two, each with its name whole and a word on how fast it dirties.
  const options: [number, string, string][] = [
    [0, pt ? 'Desligada' : 'Off', pt ? 'sem sujeira' : 'no dirt'],
    [1, pt ? 'Leve' : 'Light', pt ? 'suja devagar' : 'slow'],
    [2, pt ? 'Realista' : 'Realistic', pt ? 'como na estrada' : 'true to life'],
    [3, pt ? 'Intenso' : 'Intense', pt ? 'suja rápido' : 'fast'],
    [4, pt ? 'Teste' : 'Test', pt ? 'quase na hora' : 'almost at once'],
    [LEVEL_CUSTOM, pt ? 'Personalizado' : 'Custom', pt ? 'os seus ajustes' : 'your own'],
  ]
  const choose = (level: number) => {
    useLive.setState((s) => ({
      dirt: { ...s.dirt, intensity: level, rates: ratesAt(level, s.dirt.custom) },
    }))
    postToHost({ type: 'dirt', intensity: level })
  }
  return (
    <Row
      label={
        <div className="dirt-levels" role="radiogroup" aria-label={pt ? 'Perfil da sujeira' : 'Dirt profile'}>
          {options.map(([level, name, hint]) => (
            <button
              key={level}
              type="button"
              role="radio"
              aria-checked={level === intensity}
              className={level === intensity ? 'on' : undefined}
              onClick={() => choose(level)}
            >
              <b>{name}</b>
              <small>{hint}</small>
            </button>
          ))}
        </div>
      }
    />
  )
}

/** A slider moved: Personalizado, the others as they showed (the preset's, if one was chosen). */
function move(key: keyof DirtRates, value: number) {
  const dirt = useLive.getState().dirt
  const custom = withStep(dirt.rates, key, value)
  useLive.setState((s) => ({ dirt: { ...s.dirt, intensity: LEVEL_CUSTOM, rates: custom, custom } }))
  postToHost({ type: 'dirt', intensity: LEVEL_CUSTOM, custom })
}

function Slider({
  label,
  hint,
  valueText,
  value,
  min,
  max,
  step,
  slower,
  faster,
  onChange,
}: {
  label: string
  hint: string
  valueText: string
  value: number
  min: number
  max: number
  step: number
  slower: string
  faster: string
  onChange: (next: number) => void
}) {
  const clamp = (v: number) => Math.max(min, Math.min(max, v))
  return (
    <div className="gear-slider-row dirt-rate">
      <div className="gear-slider-head">
        <span className="gear-slider-label">{label}</span>
        <span className="gear-slider-val">{valueText}</span>
      </div>
      <div className="dirt-rate-hint">{hint}</div>
      <div className="gear-slider-controls">
        <button type="button" className="gear-step-btn" aria-label={`${label}: ${slower}`} onClick={() => onChange(clamp(value - step))}>
          −
        </button>
        <input
          type="range"
          className="gear-range-input"
          min={min}
          max={max}
          step={step}
          value={value}
          aria-label={label}
          onChange={(e) => onChange(clamp(Number(e.target.value)))}
        />
        <button type="button" className="gear-step-btn" aria-label={`${label}: ${faster}`} onClick={() => onChange(clamp(value + step))}>
          +
        </button>
      </div>
      <div className="dirt-rate-ends">
        <span>{slower}</span>
        <span>{faster}</span>
      </div>
    </div>
  )
}

/** How long the bodywork drops take to dry after the rain stops (owner 2026-12-10), with the drops on. */
export function RainDrySlider({ pt }: { pt: boolean }) {
  const seconds = useLive((s) => s.dirt.rainDryS)
  const index = rainDryIndex(seconds)
  return (
    <Slider
      label={pt ? 'Gotas secam em' : 'Drops dry in'}
      hint={
        pt
          ? 'Depois que a chuva para, com o caminhão parado. Andando, o vento seca em um terço disso.'
          : 'After the rain stops, with the truck parked. Driving, the wind dries them in a third of it.'
      }
      valueText={rainDryText(seconds, pt)}
      value={index}
      min={0}
      max={RAIN_DRY_CHOICES.length - 1}
      step={1}
      slower={pt ? 'Secam logo' : 'Dry soon'}
      faster={pt ? 'Ficam mais tempo' : 'Stay longer'}
      onChange={(i) => {
        const rainDryS = RAIN_DRY_CHOICES[i]
        useLive.setState((s) => ({ dirt: { ...s.dirt, rainDryS } }))
        postToHost({ type: 'dirt', rainDryS })
      }}
    />
  )
}

/** A slider per situation, and how long the ground stays muddy after the rain (owner 2026-12-09). */
export function DirtSliders({ pt }: { pt: boolean }) {
  const intensity = useLive((s) => s.dirt.intensity)
  const rates = useLive((s) => s.dirt.rates)
  if (intensity === 0) return null
  const preset = PRESETS[intensity]
  const slower = pt ? 'Mais devagar' : 'Slower'
  const faster = pt ? 'Mais rápido' : 'Faster'
  return (
    <List
      header={pt ? 'Velocidade da sujeira' : 'Dirt pace'}
      footer={
        pt
          ? `${preset ? 'Mexer em qualquer controle passa para Personalizado, guardando os valores. ' : ''}A lama só aparece na chuva e pelo tempo escolhido depois dela; no seco, terra e estrada de lama dão só poeira. O relógio do jogo anda bem mais rápido que o real na estrada.`
          : `${preset ? 'Moving any slider switches to Custom, keeping the values. ' : ''}Mud only forms in the rain and for the time chosen after it; when dry, earth and mud roads give dust only. The game clock runs much faster than real time on the road.`
      }
    >
      {SITUATIONS.map((s) => (
        <Row
          key={s.key}
          label={
            <Slider
              label={pt ? s.pt : s.en}
              hint={pt ? s.hintPt : s.hintEn}
              valueText={paceText(rates[s.key], pt)}
              value={rates[s.key]}
              min={STEP_MIN}
              max={STEP_MAX}
              step={1}
              slower={slower}
              faster={faster}
              onChange={(v) => move(s.key, v)}
            />
          }
        />
      ))}
      <Row
        label={
          <Slider
            label={pt ? 'Lama depois que a chuva para' : 'Mud after the rain stops'}
            hint={pt ? 'Por quanto tempo o chão continua molhado e enlameando.' : 'How long the ground stays wet and muddy.'}
            valueText={mudAfterText(rates.mudAfterMin, pt)}
            value={rates.mudAfterMin}
            min={0}
            max={MUD_AFTER_MAX}
            step={10}
            slower={pt ? 'Seca logo' : 'Dries soon'}
            faster={pt ? 'Fica mais tempo' : 'Lasts longer'}
            onChange={(v) => move('mudAfterMin', v)}
          />
        }
      />
    </List>
  )
}
