/** How fast the dirt builds in each situation (owner 2026-12-09): a slider each, from "Mais devagar" to "Mais rápido",
 * and presets like the game's graphics options. The same steps as `crates/shared/src/dirt_rates.rs`: 0 is the
 * Realistic pace, every 5 steps twice (or half) as fast. Picking a preset sets every slider; moving one makes it
 * Personalizado, keeping them. */

export type DirtRates = {
  asphaltDry: number
  asphaltWet: number
  earthDry: number
  earthWet: number
  mud: number
  rainRinse: number
  wash: number
  drying: number
  /** Game minutes the ground stays muddy after the rain stops. */
  mudAfterMin: number
}

export type DirtSituation = Exclude<keyof DirtRates, 'mudAfterMin'>

export const STEP_MIN = -10
export const STEP_MAX = 18
export const MUD_AFTER_MAX = 600

export const LEVEL_OFF = 0
export const LEVEL_CUSTOM = 5

/** The situations, in the order shown, with their names. */
export const SITUATIONS: { key: DirtSituation; pt: string; en: string; hintPt: string; hintEn: string }[] = [
  {
    key: 'asphaltDry',
    pt: 'Asfalto seco',
    en: 'Dry asphalt',
    hintPt: 'Poeira fina e fuligem da estrada.',
    hintEn: 'Fine dust and road soot.',
  },
  {
    key: 'asphaltWet',
    pt: 'Asfalto molhado',
    en: 'Wet asphalt',
    hintPt: 'Respingo cinza de água com fuligem, na chuva e logo depois.',
    hintEn: 'Grey spray of water and soot, in the rain and just after.',
  },
  {
    key: 'earthDry',
    pt: 'Terra, cascalho e grama secos',
    en: 'Dry earth, gravel and grass',
    hintPt: 'Poeira da estrada de chão.',
    hintEn: 'Dust from unpaved roads.',
  },
  {
    key: 'earthWet',
    pt: 'Terra, cascalho e grama molhados',
    en: 'Wet earth, gravel and grass',
    hintPt: 'Lama, na chuva e enquanto o chão continua molhado.',
    hintEn: 'Mud, in the rain and while the ground stays wet.',
  },
  {
    key: 'mud',
    pt: 'Estrada de lama molhada',
    en: 'Wet mud road',
    hintPt: 'Atoleiros e estradas de lama dos mapas. Secas, viram terra.',
    hintEn: "The maps' mud roads and puddles. Dry, they count as earth.",
  },
  {
    key: 'rainRinse',
    pt: 'Chuva limpando',
    en: 'Rain rinsing',
    hintPt: 'A chuva tira a poeira e amolece a lama.',
    hintEn: 'The rain rinses the dust off and softens the mud.',
  },
  {
    key: 'wash',
    pt: 'Lavagem no posto',
    en: 'Station wash',
    hintPt: 'A lavagem pelo botão, parado no posto.',
    hintEn: 'The wash by the button, parked at a station.',
  },
  {
    key: 'drying',
    pt: 'Secagem da sujeira',
    en: 'Dirt drying',
    hintPt: 'A lama molhada secando depois da chuva.',
    hintEn: 'Wet mud drying after the rain.',
  },
]

const all = (dirty: number, rinse: number, wash: number, drying: number, mudAfterMin: number): DirtRates => ({
  asphaltDry: dirty,
  asphaltWet: dirty,
  earthDry: dirty,
  earthWet: dirty,
  mud: dirty,
  rainRinse: rinse,
  wash,
  drying,
  mudAfterMin,
})

/** The presets (Leve 1, Realista 2, Intenso 3, Teste 4), as the plugin's `dirt_rates::preset`. */
export const PRESETS: Record<number, DirtRates> = {
  1: all(-6, 0, 3, 0, 45),
  2: all(0, 0, 0, 0, 90),
  3: all(6, 6, 0, -2, 180),
  4: all(17, 17, 10, 5, 10),
}

export const REALISTIC: DirtRates = PRESETS[2]

/** What the sliders show at `level`: the preset's, or Personalizado's own (`custom`). */
export function ratesAt(level: number, custom: DirtRates): DirtRates {
  return PRESETS[level] ?? (level === LEVEL_CUSTOM ? custom : REALISTIC)
}

/** A slider moved: Personalizado, every other slider kept as it showed. */
export function withStep(shown: DirtRates, key: keyof DirtRates, value: number): DirtRates {
  const held =
    key === 'mudAfterMin'
      ? Math.max(0, Math.min(MUD_AFTER_MAX, Math.round(value)))
      : Math.max(STEP_MIN, Math.min(STEP_MAX, Math.round(value)))
  return { ...shown, [key]: held }
}

/** The pace a step gives against Realistic's. */
export function factor(step: number): number {
  return 2 ** (step / 5)
}

/** "×1 · Realista", "×0,5", "×2,3". */
export function paceText(step: number, pt: boolean): string {
  if (step === 0) return pt ? '×1 · Realista' : '×1 · Realistic'
  const f = factor(step)
  const shown = f >= 10 ? Math.round(f).toString() : f.toFixed(1)
  return `×${pt ? shown.replace('.', ',') : shown}`
}

/** "90 min de jogo", "Seca ao parar". */
/** How long the bodywork drops take to dry after the rain, parked (seconds; the road's wind dries them in a third):
 * the choices on the phone and in the Launcher (owner 2026-12-10). 45 is the usual. */
export const RAIN_DRY_CHOICES = [15, 30, 45, 90, 120, 300, 600, 1200] as const
export const RAIN_DRY_DEFAULT = 45

/** The choice nearest to `seconds` (its index in {@link RAIN_DRY_CHOICES}). */
export function rainDryIndex(seconds: number): number {
  let best = 0
  RAIN_DRY_CHOICES.forEach((c, i) => {
    if (Math.abs(c - seconds) < Math.abs(RAIN_DRY_CHOICES[best] - seconds)) best = i
  })
  return best
}

/** `seconds` as the phone shows them: "45 s", "2 min", "1 min 30 s". Real time, not the game's clock. */
export function rainDryText(seconds: number, pt: boolean): string {
  const m = Math.floor(seconds / 60)
  const s = seconds % 60
  const text = m === 0 ? `${s} s` : s === 0 ? `${m} min` : `${m} min ${s} s`
  return seconds === RAIN_DRY_DEFAULT ? `${text} (${pt ? 'padrão' : 'default'})` : text
}

export function mudAfterText(minutes: number, pt: boolean): string {
  if (minutes <= 0) return pt ? 'Seca quando a chuva para' : 'Dry when the rain stops'
  if (minutes < 60) return pt ? `${minutes} min no relógio do jogo` : `${minutes} min on the game clock`
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  const time = m ? `${h} h ${m} min` : `${h} h`
  return pt ? `${time} no relógio do jogo` : `${time} on the game clock`
}
