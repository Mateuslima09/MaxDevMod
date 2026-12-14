/**
 * What the central answers (owner 2026-12-12: "the central answers me too"): to each macro, to a message, to a load
 * booked. Its own words, each one recorded (falas.ts).
 */

/** By the stop a macro informs, or by the macro's key when it puts the truck back on the road. */
export const ANSWERS: Record<string, string> = {
  INI: 'viagem iniciada. Boa viagem',
  REINICIO: 'viagem reiniciada. Boa viagem',
  FIM_CARGA: 'fim de carga registrado. Boa viagem',
  FIM_DESC: 'fim de descarga registrado. Boa viagem',
  Coleta: 'parada para coleta autorizada',
  Refeição: 'parada para refeição autorizada. Bom apetite',
  Pernoite: 'pernoite autorizado. Bom descanso',
  'Fim de viagem': 'fim de viagem registrado. Obrigado',
  Entrega: 'parada para entrega autorizada',
  Abastecimento: 'abastecimento autorizado',
  Pneus: 'parada para pneus autorizada',
  Carregando: 'início de carga autorizado',
  Descarregando: 'início de descarga autorizado',
}

/** OUTRAS: the stops with no key of their own. */
export const OUTRAS = ['Trânsito parado', 'Fiscalização', 'Pane mecânica', 'Banheiro', 'Desvio justificado']

/** The answer to a macro (`does`: its stop, or 'go'). */
export function answerTo(key: string, does: string): string {
  return ANSWERS[does === 'go' ? key : does] ?? `parada autorizada: ${does.toLowerCase()}`
}

export const MESSAGE_RECEIVED = 'mensagem recebida'
export const LOAD_BOOKED = 'carga agendada para amanhã, às oito horas'

/** Every answer the central can give. */
export function allAnswers(): string[] {
  return [...Object.values(ANSWERS), ...OUTRAS.map((name) => answerTo('OUTRAS', name)), MESSAGE_RECEIVED, LOAD_BOOKED]
}
