/**
 * CNH Digital — Question bank, randomized exam builder, grading, and CTB fine-points engine.
 * Pure TypeScript (no React) so every rule is unit-tested in `cnh.test.ts`.
 */

export interface RawQuestion {
  id: string
  topic: 'legislacao' | 'defensiva' | 'sinalizacao' | 'carga' | 'mecanica'
  prompt: string
  /** Exactly 4 options; `options[0]` is always the correct answer before shuffling. */
  options: readonly [string, string, string, string]
}

export interface ShuffledOption {
  id: string
  text: string
  correct: boolean
}

export interface ExamQuestion {
  id: string
  topic: RawQuestion['topic']
  prompt: string
  options: readonly ShuffledOption[]
}

export const EXAM_QUESTION_COUNT = 7
export const EXAM_PASS_SCORE = 5
export const CNH_MAX_POINTS = 40

/**
 * 28 Brazilian CTB / DETRAN / Direção Defensiva & Transporte de Carga questions.
 * Each exam draws 7 random questions AND shuffles the 4 alternatives independently.
 */
export const QUESTION_BANK: readonly RawQuestion[] = [
  {
    id: 'q01',
    topic: 'legislacao',
    prompt: 'Qual categoria de CNH é exigida para conduzir caminhão articulado (cavalo mecânico + carreta) com mais de 6.000 kg?',
    options: [
      'Categoria E',
      'Categoria B',
      'Categoria C',
      'Categoria A',
    ],
  },
  {
    id: 'q02',
    topic: 'legislacao',
    prompt: 'De acordo com o CTB, qual é o limite máximo de pontos na CNH em 12 meses para motorista profissional com EAR?',
    options: [
      '40 pontos, independentemente da gravidade das infrações',
      '20 pontos, sem exceções',
      '15 pontos para caminhões pesados',
      '60 pontos para categoria E',
    ],
  },
  {
    id: 'q03',
    topic: 'legislacao',
    prompt: 'Dirigir veículo sem possuir CNH ou Permissão para Dirigir é classificado como infração:',
    options: [
      'Gravíssima (fator multiplicador 3x) com retenção do veículo',
      'Leve, apenas com advertência por escrito',
      'Média, com multa simples sem retenção',
      'Grave, sem retenção do veículo',
    ],
  },
  {
    id: 'q04',
    topic: 'sinalizacao',
    prompt: 'Em uma rodovia de pista simples com faixa contínua amarela no centro, o motorista de caminhão pode ultrapassar?',
    options: [
      'Não, a faixa contínua amarela proíbe a ultrapassagem nos dois sentidos',
      'Sim, desde que o caminhão esteja vazio',
      'Sim, se ligar o pisca-alerta durante a manobra',
      'Sim, apenas durante a noite com farol alto',
    ],
  },
  {
    id: 'q05',
    topic: 'defensiva',
    prompt: 'Ao descer uma serra longa com o caminhão carregado, qual é o procedimento mais seguro para evitar superaquecimento dos freios (fade)?',
    options: [
      'Engatar marcha reduzida e usar o freio motor / retarder antes de iniciar a descida',
      'Descer em ponto morto ("banguela") e segurar apenas no pedal do freio',
      'Manter a marcha mais alta e frear continuamente até o pé da serra',
      'Desligar o motor nas retas e religar nas curvas',
    ],
  },
  {
    id: 'q06',
    topic: 'defensiva',
    prompt: 'Sob chuva forte e pista molhada, o que o motorista deve fazer para evitar aquaplanagem?',
    options: [
      'Reduzir a velocidade, aumentar a distância do veículo à frente e evitar frenagens bruscas',
      'Acelerar para que os pneus cortem a lâmina d’água mais rápido',
      'Frear bruscamente ao sentir o volante leve',
      'Trafegar pelo acostamento com farol alto ligado',
    ],
  },
  {
    id: 'q07',
    topic: 'carga',
    prompt: 'Qual documento fiscal obrigatório acompanha a mercadoria transportada no transporte rodoviário de cargas?',
    options: [
      'DANFE (Documento Auxiliar da Nota Fiscal Eletrônica) e documentos do frete',
      'Apenas o recibo do posto de combustível',
      'Somente a carteira de trabalho do motorista',
      'Comprovante de pedágio da viagem anterior',
    ],
  },
  {
    id: 'q08',
    topic: 'legislacao',
    prompt: 'Qual a penalidade prevista ao evadir-se da balança de pesagem rodoviária obrigatória?',
    options: [
      'Infração grave, multa e pontuação na CNH',
      'Não há infração se o caminhão estiver abaixo do peso',
      'Apenas orientação verbal no próximo pedágio',
      'Infração leve sem pontos na carteira',
    ],
  },
  {
    id: 'q09',
    topic: 'defensiva',
    prompt: 'Em uma rodovia à noite, ao cruzar com outro veículo no sentido contrário, o motorista deve:',
    options: [
      'Trocar do farol alto para o farol baixo com antecedência para não ofuscar o outro condutor',
      'Manter o farol alto ligado para enxergar melhor o acostamento',
      'Apagar totalmente os faróis até o outro veículo passar',
      'Ligar o pisca-alerta e manter o farol alto',
    ],
  },
  {
    id: 'q10',
    topic: 'mecanica',
    prompt: 'Antes de engatar uma carreta na quinta roda, qual verificação é essencial para segurança?',
    options: [
      'Conferir o travamento do pino-rei, levantar os pés de apoio e conectar mangueiras de ar e elétrica',
      'Apenas encostar o cavalo mecânico e sair acelerando',
      'Deixar os pés de apoio abaixados durante toda a viagem',
      'Esvaziar o reservatório de ar dos freios antes de engatar',
    ],
  },
  {
    id: 'q11',
    topic: 'sinalizacao',
    prompt: 'Placas de trânsito de formato circular com borda vermelha e fundo branco indicam:',
    options: [
      'Regulamentação (obrigações, limitações ou proibições)',
      'Advertência sobre perigos à frente',
      'Indicação de pontos turísticos e restaurantes',
      'Obras temporárias na rodovia',
    ],
  },
  {
    id: 'q12',
    topic: 'sinalizacao',
    prompt: 'Placas amarelas em formato de losango têm qual finalidade nas rodovias?',
    options: [
      'Advertir o condutor sobre condições potencialmente perigosas na via',
      'Proibir o tráfego de caminhões pesados',
      'Informar a distância até o próximo pedágio',
      'Autorizar estacionamento em fila dupla',
    ],
  },
  {
    id: 'q13',
    topic: 'defensiva',
    prompt: 'O que caracteriza a "direção defensiva"?',
    options: [
      'Dirigir prevendo situações de risco para evitar acidentes, apesar dos erros de outros condutores',
      'Dirigir sempre abaixo de 30 km/h em qualquer rodovia',
      'Usar a buzina constantemente para abrir passagem no trânsito',
      'Confiar apenas nos sistemas eletrônicos do caminhão',
    ],
  },
  {
    id: 'q14',
    topic: 'legislacao',
    prompt: 'Avançar o sinal vermelho do semáforo é considerada uma infração de natureza:',
    options: [
      'Gravíssima (7 pontos na CNH)',
      'Leve (3 pontos na CNH)',
      'Média (4 pontos na CNH)',
      'Grave (5 pontos na CNH)',
    ],
  },
  {
    id: 'q15',
    topic: 'defensiva',
    prompt: 'Ao perceber sinais de sono e fadiga ao volante durante uma viagem longa, o motorista deve:',
    options: [
      'Parar em local seguro (posto ou ponto de apoio) para descansar antes de seguir viagem',
      'Aumentar a velocidade para chegar mais rápido ao destino',
      'Abrir o vidro e continuar dirigindo sem parar até o amanhecer',
      'Trafegar no acostamento em velocidade reduzida',
    ],
  },
  {
    id: 'q16',
    topic: 'legislacao',
    prompt: 'Qual a regra geral para uso do acostamento em rodovias?',
    options: [
      'É destinado apenas a paradas de emergência ou conversões sinalizadas; trafegar nele é infração gravíssima',
      'Pode ser usado livremente para ultrapassar caminhões lentos',
      'É a faixa exclusiva para veículos pesados acima de 20 toneladas',
      'Pode ser usado sempre que houver congestionamento',
    ],
  },
  {
    id: 'q17',
    topic: 'mecanica',
    prompt: 'Se a pressão de ar do sistema pneumático de freios do caminhão cair abaixo do nível seguro, o que ocorre?',
    options: [
      'O alarme de baixa pressão dispara e os freios de emergência (cuícas) podem travar as rodas',
      'O caminhão ganha mais potência no motor',
      'A suspensão dianteira sobe automaticamente ao máximo',
      'Os faróis baixos se apagam para economizar bateria',
    ],
  },
  {
    id: 'q18',
    topic: 'carga',
    prompt: 'Para que serve a sigla "EAR" impressa no campo de observações da CNH?',
    options: [
      'Indica que o condutor Exerce Atividade Remunerada ao volante',
      'Autoriza dirigir sem usar cinto de segurança',
      'Significa Estacionamento Autorizado em Rodovias',
      'Dispensa o motorista de renovar a CNH',
    ],
  },
  {
    id: 'q19',
    topic: 'defensiva',
    prompt: 'Por que o motorista de caminhão precisa redobrar a atenção com os "pontos cegos" ao fazer conversões?',
    options: [
      'Porque motos, carros e pedestres próximos às laterais e traseira podem não aparecer nos retrovisores',
      'Porque os retrovisores só funcionam com o caminhão acima de 60 km/h',
      'Porque o ponto cego só existe quando o caminhão está sem carreta',
      'Porque o pisca-alerta elimina todos os pontos cegos',
    ],
  },
  {
    id: 'q20',
    topic: 'sinalizacao',
    prompt: 'Em uma rotatória sem sinalização semafórica, de quem é a preferência de passagem?',
    options: [
      'Do veículo que já estiver circulando pela rotatória',
      'Do veículo maior ou mais pesado que está entrando',
      'De quem estiver na velocidade mais alta',
      'De quem buzinar primeiro ao se aproximar',
    ],
  },
  {
    id: 'q21',
    topic: 'mecanica',
    prompt: 'Qual é a importância de manter a calibragem correta dos pneus do caminhão e da carreta?',
    options: [
      'Garante estabilidade, reduz o desgaste irregular, evita estouros e economiza diesel',
      'Serve apenas para deixar o caminhão mais alto esteticamente',
      'Aumenta o consumo de combustível para aquecer o motor',
      'Só é necessária em viagens internacionais',
    ],
  },
  {
    id: 'q22',
    topic: 'legislacao',
    prompt: 'Transitar pela contramão de direção em via de sentido único é uma infração:',
    options: [
      'Gravíssima (7 pontos na CNH)',
      'Média (4 pontos na CNH)',
      'Leve (3 pontos na CNH)',
      'Permitida para manobras de até 500 metros',
    ],
  },
  {
    id: 'q23',
    topic: 'carga',
    prompt: 'Ao transportar cargas frágeis ou com centro de gravidade elevado, o motorista deve:',
    options: [
      'Entrar em curvas com velocidade reduzida e evitar mudanças bruscas de faixa',
      'Fazer as curvas acelerando para estabilizar a carreta',
      'Manter a suspensão pneumática totalmente levantada na estrada',
      'Frear dentro do ápice da curva com força máxima',
    ],
  },
  {
    id: 'q24',
    topic: 'defensiva',
    prompt: 'Em caso de neblina intensa na rodovia, qual iluminação deve ser utilizada?',
    options: [
      'Farol baixo e faróis de neblina (se equipados), evitando o farol alto que reflete na neblina',
      'Farol alto no máximo junto com o pisca-alerta em movimento',
      'Apenas luz interna da cabine ligada',
      'Todos os faróis desligados para enxergar as faixas',
    ],
  },
  {
    id: 'q25',
    topic: 'legislacao',
    prompt: 'Qual documento comprova o registro e o licenciamento anual do caminhão (CRLV-e / CRV)?',
    options: [
      'Certificado de Registro e Licenciamento de Veículo (físico ou digital no app)',
      'Apenas a nota fiscal da carga atual',
      'O cartão do banco do motorista',
      'O manual do rádio da cabine',
    ],
  },
  {
    id: 'q26',
    topic: 'defensiva',
    prompt: 'Ao realizar uma parada de emergência no acostamento à noite, o motorista deve:',
    options: [
      'Ligar o pisca-alerta, vestir o colete refletivo e posicionar o triângulo a uma distância segura',
      'Deixar todas as luzes apagadas para não chamar atenção',
      'Parar no meio da faixa da direita sem sinalizar',
      'Colocar o triângulo a menos de 2 metros do para-choque traseiro',
    ],
  },
  {
    id: 'q27',
    topic: 'legislacao',
    prompt: 'Dirigir utilizando o telefone celular segurando-o ou manuseando-o com a mão é infração:',
    options: [
      'Gravíssima (7 pontos na CNH)',
      'Leve (3 pontos na CNH)',
      'Permitida abaixo de 60 km/h',
      'Média, sem pontos na CNH',
    ],
  },
  {
    id: 'q28',
    topic: 'mecanica',
    prompt: 'O que indica a luz de advertência vermelha de temperatura do motor acesa no painel?',
    options: [
      'Superaquecimento do motor — pare em local seguro o quanto antes e verifique o arrefecimento',
      'Que o ar-condicionado da cabine está ligado no máximo',
      'Que o tanque de diesel está completamente cheio',
      'Que o piloto automático foi ativado corretamente',
    ],
  },
]

/** Fisher-Yates shuffle returning a new array. */
export function shuffle<T>(items: readonly T[], rng: () => number = Math.random): T[] {
  const copy = [...items]
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1))
    const tmp = copy[i]
    copy[i] = copy[j]
    copy[j] = tmp
  }
  return copy
}

/**
 * Generates a fresh 7-question exam:
 * 1. Prioritizes questions NOT seen in `previousIds` so consecutive attempts feel distinct.
 * 2. Shuffles question order randomly.
 * 3. Shuffles all 4 options of every question independently so even repeated questions never share answer order.
 */
export function generateExam(
  previousIds: readonly string[] = [],
  rng: () => number = Math.random,
  count: number = EXAM_QUESTION_COUNT,
): ExamQuestion[] {
  const prev = new Set(previousIds)
  const fresh = shuffle(
    QUESTION_BANK.filter((q) => !prev.has(q.id)),
    rng,
  )
  const recycled = shuffle(
    QUESTION_BANK.filter((q) => prev.has(q.id)),
    rng,
  )
  const picked = shuffle([...fresh, ...recycled].slice(0, count), rng)

  return picked.map((q) => {
    const tagged: ShuffledOption[] = q.options.map((text, idx) => ({
      id: `${q.id}-opt-${idx}`,
      text,
      correct: idx === 0,
    }))
    return {
      id: q.id,
      topic: q.topic,
      prompt: q.prompt,
      options: shuffle(tagged, rng),
    }
  })
}

export interface ExamResult {
  correct: number
  total: number
  passed: boolean
  wrongQuestionIds: string[]
}

export function gradeExam(
  exam: readonly ExamQuestion[],
  answers: Readonly<Record<string, string>>,
  passScore: number = EXAM_PASS_SCORE,
): ExamResult {
  let correct = 0
  const wrongQuestionIds: string[] = []
  for (const q of exam) {
    const chosenId = answers[q.id]
    const hit = q.options.some((o) => o.id === chosenId && o.correct)
    if (hit) correct++
    else wrongQuestionIds.push(q.id)
  }
  return {
    correct,
    total: exam.length,
    passed: correct >= passScore,
    wrongQuestionIds,
  }
}

export type FineGravity = 'gravissima' | 'grave' | 'media' | 'leve'

export interface FineClassification {
  gravity: FineGravity
  points: number
  label: { pt: string; en: string }
}

const GRAVISSIMA = new Set([
  'red_signal',
  'wrong_way',
  'illegal_border_crossing',
  'hard_shoulder_violation',
  'crash',
])
const GRAVE = new Set([
  'speeding',
  'speeding_camera',
  'avoid_weighing',
  'avoid_inspection',
  'illegal_trailer',
])
const MEDIA = new Set(['no_lights', 'avoid_sleeping', 'damaged_vehicle_usage'])

export function classifyFine(offence: string): FineClassification {
  if (GRAVISSIMA.has(offence)) {
    return { gravity: 'gravissima', points: 7, label: { pt: 'Gravíssima', en: 'Severe' } }
  }
  if (GRAVE.has(offence)) {
    return { gravity: 'grave', points: 5, label: { pt: 'Grave', en: 'Serious' } }
  }
  if (MEDIA.has(offence)) {
    return { gravity: 'media', points: 4, label: { pt: 'Média', en: 'Medium' } }
  }
  return { gravity: 'leve', points: 3, label: { pt: 'Leve', en: 'Minor' } }
}

/** Deterministic pseudo-random helper from a string seed (used for RENAVAM / VIN / Registro). */
export function hashString(seed: string): number {
  let h = 2166136261 >>> 0
  for (let i = 0; i < seed.length; i++) {
    h ^= seed.charCodeAt(i)
    h = Math.imul(h, 16777619) >>> 0
  }
  return h
}

export function generateRegistro(seed: string): string {
  let h = hashString(`cnh-reg-${seed}`)
  let digits = ''
  for (let i = 0; i < 11; i++) {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    digits += String(h % 10)
  }
  return digits
}

export function generateCpf(seed: string): string {
  let h = hashString(`cnh-cpf-${seed}`)
  const nums: number[] = []
  for (let i = 0; i < 9; i++) {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    nums.push(h % 10)
  }
  const calc = (arr: number[]) => {
    const sum = arr.reduce((acc, n, i) => acc + n * (arr.length + 1 - i), 0)
    const rem = (sum * 10) % 11
    return rem === 10 ? 0 : rem
  }
  nums.push(calc(nums))
  nums.push(calc(nums))
  const s = nums.join('')
  return `${s.slice(0, 3)}.${s.slice(3, 6)}.${s.slice(6, 9)}-${s.slice(9, 11)}`
}

export function generateRenavam(seed: string): string {
  let h = hashString(`renavam-${seed}`)
  let out = ''
  for (let i = 0; i < 11; i++) {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    out += String(h % 10)
  }
  return out
}

export function generateVin(brandId: string, seed: string): string {
  const prefix = (brandId || 'TRK').toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 3).padEnd(3, 'X')
  const alphabet = 'ABCDEFGHJKLMNPRSTUVWXYZ0123456789'
  let h = hashString(`vin-${seed}`)
  let body = ''
  for (let i = 0; i < 14; i++) {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    body += alphabet[h % alphabet.length]
  }
  return `9B${prefix.slice(0, 1)}${body}`
}

export function fallbackMercosulPlate(seed: string): string {
  const letters = 'ABCDEFGHJKLMNPQRSTUVWXYZ'
  let h = hashString(`plate-${seed}`)
  const next = () => {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    return h
  }
  const l = () => letters[next() % letters.length]
  const d = () => String(next() % 10)
  return `${l()}${l()}${l()}${d()}${l()}${d()}${d()}`
}
