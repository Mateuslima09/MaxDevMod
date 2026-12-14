/**
 * What the central's phone line says (owner 2026-12-12: "when the central fails, call it on the phone: it rings,
 * then it answers as a call centre does, 'press 1 for…'"). Each one recorded with the natural voice, as the central's
 * own phrases (falas.ts), in public/central/voz/tel_<id>.ogg.
 */

export const CENTRAL_NUMBER = '0800 772 0190'

export const LINES = {
  boas_vindas: 'Olá! Bem-vindo à Central de Rastreamento MAXDEV. Sua ligação é muito importante para nós.',
  menu:
    'Para desbloquear o caminhão, digite um. Para informar uma parada, digite dois. ' +
    'Para saber a situação do veículo, digite três. Para falar com um atendente, digite nove. ' +
    'Para ouvir as opções de novo, digite zero.',
  aguarde: 'Por favor, aguarde enquanto verificamos.',
  renavam_pedir:
    'Para sua segurança, digite os quatro últimos dígitos do RENAVAM do veículo e, em seguida, a tecla jogo da velha.',
  renavam_errado: 'O RENAVAM informado não confere.',
  senha_pedir: 'Digite a senha de desbloqueio e, em seguida, a tecla jogo da velha.',
  senha_ok: 'Senha confirmada. O caminhão foi desbloqueado. Boa viagem.',
  senha_ok_livre: 'Senha confirmada. O seu caminhão não está bloqueado.',
  senha_errada: 'Senha incorreta.',
  senha_travada: 'Muitas tentativas incorretas. Aguarde um minuto e ligue novamente.',
  parada_menu:
    'Para refeição, digite um. Para abastecimento, digite dois. Para pernoite, digite três. ' +
    'Para pane mecânica, digite quatro. Para banheiro, digite cinco. Para voltar, digite asterisco.',
  parada_ok: 'Parada registrada e autorizada. Obrigado.',
  situacao_bloqueado: 'Situação do veículo: caminhão bloqueado. Para desbloquear, digite um no menu principal.',
  situacao_alerta: 'Situação do veículo: em alerta de bloqueio. Reduza a velocidade imediatamente.',
  situacao_parada: 'Situação do veículo: em parada autorizada.',
  situacao_viagem: 'Situação do veículo: em viagem, sem restrições.',
  situacao_desligada: 'O rastreamento deste veículo está desligado.',
  atendente:
    'No momento, todos os nossos atendentes estão ocupados. Por favor, utilize as opções do menu ou ligue mais tarde.',
  invalida: 'Opção inválida.',
  sem_resposta: 'Não identificamos nenhuma opção.',
  tchau: 'A Central MAXDEV agradece a sua ligação. Até logo.',
  nao_existe: 'O número chamado não existe. Verifique o número discado e tente novamente.',
} as const

export type LineId = keyof typeof LINES

/** The stops the line's menu 2 informs, by key (the central's own names). */
export const PHONE_STOPS: Record<string, string> = {
  '1': 'Refeição',
  '2': 'Abastecimento',
  '3': 'Pernoite',
  '4': 'Pane mecânica',
  '5': 'Banheiro',
}

/** clip -> words, for the recordings. */
export function phoneRecordings(): Record<string, string> {
  return Object.fromEntries(Object.entries(LINES).map(([id, text]) => [`tel_${id}`, text]))
}
