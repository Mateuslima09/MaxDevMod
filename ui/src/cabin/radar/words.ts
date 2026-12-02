import type { Language } from '../state/strings'
import type { RadarDistance, RadarMode } from './settings'

/**
 * What the radar warnings say and show, in the game's language (kept apart from state/strings.ts: one subject,
 * one file). The voice's words are written out in full ("quilômetros por hora"), as a voice reads them best.
 */
export interface RadarWords {
  /** Settings. */
  title: string
  hint: string
  /** On the list, switched off. */
  off: string
  on: string
  onNote: string
  mode: string
  modes: Record<RadarMode, string>
  modeNote: string
  volume: string
  test: string
  distance: string
  distances: (distance: RadarDistance) => string
  distanceNote: string
  onlyOver: string
  urgeOver: string
  duck: string
  onMap: string
  voice: string
  bestVoice: string
  noVoice: string
  count: (count: number) => string
  noRadars: string
  /** On the screen. */
  radar: string
  ahead: string
  slowDown: string
  /** A radar learned from a fine (radars.ts learnRadarHere): on the screen, and what the voice says. */
  saved: string
  savedNote: string
  saySaved: string
  /** The voice. */
  sayWarn: (limit: number) => string
  sayOver: string
  sayUrge: (limit: number) => string
  /** The language the voice speaks (BCP 47), its own first. */
  voiceLanguages: string[]
}

const PT: RadarWords = {
  title: 'Radar',
  hint: 'Avisos com voz e bipe',
  off: 'Desligado',
  on: 'Avisar de Radar',
  onNote: 'Os radares vêm do mapa do seu jogo: as câmeras de velocidade que o próprio jogo usa para multar.',
  mode: 'Como Avisar',
  modes: { voice: 'Voz e Bipe', chime: 'Só Bipe', screen: 'Só na Tela' },
  modeNote: 'O aviso também aparece na tela da cabine, com o limite e a distância até o radar.',
  volume: 'Volume do Aviso',
  test: 'Ouvir um Exemplo',
  distance: 'Avisar a',
  distances: (distance) => (distance === 'auto' ? 'Automático' : `${distance} m`),
  distanceNote: 'Automático: uns 20 segundos antes de chegar no radar, pela velocidade (de 250 m a 1 km).',
  onlyOver: 'Só Acima do Limite',
  urgeOver: 'Repetir se Estiver Rápido',
  duck: 'Abaixar a Música no Aviso',
  onMap: 'Mostrar Radares no Mapa',
  voice: 'Voz',
  bestVoice: 'Automática',
  noVoice:
    'Nenhuma voz em português no Windows: o aviso toca só o bipe. Instale a voz em Configurações › Hora e idioma › Fala.',
  count: (count) => (count === 1 ? '1 radar neste mapa' : `${count.toLocaleString('pt-BR')} radares neste mapa`),
  noRadars: 'Nenhum radar neste mapa ainda (ele é montado de novo ao abrir o jogo).',
  radar: 'Radar',
  ahead: 'à frente',
  slowDown: 'Reduza a velocidade',
  saved: 'Radar gravado',
  savedNote: 'Aviso na próxima vez',
  saySaved: 'Radar gravado.',
  sayWarn: (limit) => (limit > 0 ? `Radar de ${limit} quilômetros por hora à frente.` : 'Radar à frente.'),
  sayOver: 'Reduza a velocidade.',
  sayUrge: (limit) =>
    limit > 0 ? `Atenção! Radar de ${limit}. Reduza a velocidade.` : 'Atenção! Reduza a velocidade.',
  voiceLanguages: ['pt-BR', 'pt'],
}

const EN: RadarWords = {
  title: 'Speed Cameras',
  hint: 'Voice and chime warnings',
  off: 'Off',
  on: 'Warn of Speed Cameras',
  onNote: 'The cameras come from your game’s map: the speed cameras the game itself fines you with.',
  mode: 'Warning',
  modes: { voice: 'Voice and Chime', chime: 'Chime Only', screen: 'Screen Only' },
  modeNote: 'The warning also shows on the cab’s screen, with the limit and how far the camera is.',
  volume: 'Warning Volume',
  test: 'Hear an Example',
  distance: 'Warn At',
  distances: (distance) => (distance === 'auto' ? 'Automatic' : `${distance} m`),
  distanceNote: 'Automatic: some 20 seconds before the camera, by your speed (250 m to 1 km).',
  onlyOver: 'Only Over the Limit',
  urgeOver: 'Repeat When Too Fast',
  duck: 'Lower the Music',
  onMap: 'Show Cameras on the Map',
  voice: 'Voice',
  bestVoice: 'Automatic',
  noVoice: 'No English voice in Windows: the warning plays the chime only.',
  count: (count) => (count === 1 ? '1 camera on this map' : `${count.toLocaleString('en')} cameras on this map`),
  noRadars: 'No cameras on this map yet (it’s built again as the game opens).',
  radar: 'Speed camera',
  ahead: 'ahead',
  slowDown: 'Slow down',
  saved: 'Speed camera saved',
  savedNote: 'Warned of next time',
  saySaved: 'Speed camera saved.',
  sayWarn: (limit) => (limit > 0 ? `Speed camera ahead. ${limit} kilometres per hour.` : 'Speed camera ahead.'),
  sayOver: 'Slow down.',
  sayUrge: (limit) => (limit > 0 ? `Warning! ${limit} camera. Slow down.` : 'Warning! Slow down.'),
  voiceLanguages: ['en-GB', 'en-US', 'en'],
}

const TR: RadarWords = {
  ...EN,
  title: 'Hız Kamerası',
  hint: 'Sesli ve bip uyarıları',
  off: 'Kapalı',
  on: 'Hız Kamerası Uyarısı',
  mode: 'Uyarı',
  modes: { voice: 'Ses ve Bip', chime: 'Yalnızca Bip', screen: 'Yalnızca Ekran' },
  volume: 'Uyarı Sesi',
  test: 'Örnek Dinle',
  distance: 'Uyarı Mesafesi',
  distances: (distance) => (distance === 'auto' ? 'Otomatik' : `${distance} m`),
  onlyOver: 'Yalnızca Sınır Aşılınca',
  urgeOver: 'Hızlıysa Tekrarla',
  duck: 'Müziği Kıs',
  onMap: 'Kameraları Haritada Göster',
  voice: 'Ses',
  bestVoice: 'Otomatik',
  radar: 'Hız kamerası',
  ahead: 'ileride',
  slowDown: 'Yavaşlayın',
  saved: 'Radar kaydedildi',
  savedNote: 'Bir dahaki sefere uyarılır',
  saySaved: 'Radar kaydedildi.',
  sayWarn: (limit) => (limit > 0 ? `İleride hız kamerası. Saatte ${limit} kilometre.` : 'İleride hız kamerası.'),
  sayOver: 'Yavaşlayın.',
  sayUrge: (limit) => (limit > 0 ? `Dikkat! ${limit} kamerası. Yavaşlayın.` : 'Dikkat! Yavaşlayın.'),
  voiceLanguages: ['tr-TR', 'tr'],
}

export const RADAR_WORDS: Record<Language, RadarWords> = { pt: PT, en: EN, tr: TR }

/** Metres as a radar app counts them down: by tens, by fifties further off. */
export function roundedMetres(metres: number): number {
  const step = metres >= 300 ? 50 : 10
  return Math.max(0, Math.round(metres / step) * step)
}
