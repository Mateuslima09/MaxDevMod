import { create } from 'zustand'
import { useCentral } from '../central/store'
import { LINES, type LineId, PHONE_STOPS } from './lines'
import { contactFor, digitsOf, PHONE_VOLUMES, usePhone } from './store'
import { busy, dtmf, hush, lineClick, ringOnce, speak } from './tones'

/**
 * A call (owner 2026-12-12): it rings a few seconds ("tu... tu..."), then the central's line answers as a call
 * centre does: its menu, the keys pressed to choose, a moment's wait while it "checks". It unlocks the truck (the
 * last 4 digits of the truck's RENAVAM, then the password), informs a stop, tells the truck's state. Any other number: "doesn't
 * exist". The RENAVAM is the CRV's (the app works it out from the game's truck).
 */

export type Stage = 'menu' | 'renavam' | 'senha' | 'parada' | 'busy'

export interface Call {
  number: string
  name: string | null
  state: 'calling' | 'talking' | 'ended'
  /** When it was answered (ms), 0 before. */
  answeredAt: number
  startedAt: number
  stage: Stage
  digits: string
  /** What the line says now (on the screen too, as a caption). */
  caption: string
}

/** `renavam`: the truck's, as the CNH app's CRV shows it (11 digits; '' before the game says which truck). */
export const useCall = create<{ call: Call | null; renavam: string }>()(() => ({ call: null, renavam: '' }))

const timers: number[] = []
let silentFor = 0

function later(ms: number, then: () => void) {
  timers.push(window.setTimeout(then, ms))
}

function clearTimers() {
  while (timers.length) window.clearTimeout(timers.pop())
}

function volume() {
  return PHONE_VOLUMES[usePhone.getState().volume] ?? 0.75
}

function patch(p: Partial<Call>) {
  const call = useCall.getState().call
  if (call) useCall.setState({ call: { ...call, ...p } })
}

function live() {
  const call = useCall.getState().call
  return call && call.state !== 'ended' ? call : null
}

/** The line says `ids`, then `then`. */
function say(ids: LineId[], then: () => void) {
  patch({ caption: ids.map((id) => LINES[id]).join(' ') })
  speak(
    ids.map((id) => `tel_${id}`),
    volume(),
    () => {
      if (live()) then()
    },
  )
}

/** Waits for a key; nothing in 8 s: the menu again, twice, then goodbye. */
function waitKey() {
  clearTimers()
  later(8000, () => {
    if (!live()) return
    silentFor++
    if (silentFor >= 2) say(['sem_resposta', 'tchau'], () => hangUp())
    else say(['sem_resposta'], menu)
  })
}

function menu() {
  patch({ stage: 'menu', digits: '' })
  say(['menu'], waitKey)
}

/** "Please wait while we check", a moment's silence, then `then`. */
function checking(then: () => void) {
  patch({ stage: 'busy' })
  clearTimers()
  say(['aguarde'], () => later(1500 + Math.random() * 1500, () => live() && then()))
}

/** What the line asks to unlock: the RENAVAM's last 4 digits (owner 2026-12-12: "the CRV's number"). */
export function renavamEnd(renavam: string): string {
  return renavam.replace(/\D/g, '').slice(-4)
}

export function dial(number: string) {
  if (live() || !digitsOf(number)) return
  clearTimers()
  hush()
  silentFor = 0
  const contact = contactFor(number)
  const toCentral = contact?.id === 'central'
  useCall.setState({
    call: {
      number,
      name: contact?.name ?? null,
      state: 'calling',
      answeredAt: 0,
      startedAt: Date.now(),
      stage: 'menu',
      digits: '',
      caption: '',
    },
  })
  const v = volume()
  // Brazil's ringback: 1 s on, 4 s off. The central answers after the second ring.
  ringOnce(v)
  if (!toCentral) {
    later(2600, () => {
      if (!live()) return
      patch({ state: 'talking', answeredAt: Date.now() })
      say(['nao_existe'], () => hangUp())
    })
    return
  }
  later(5000, () => live() && ringOnce(v))
  later(5000 + 2200 + Math.random() * 2500, () => {
    if (!live()) return
    lineClick(v)
    patch({ state: 'talking', answeredAt: Date.now() })
    const central = useCentral.getState()
    if (!central.config.enabled) return say(['boas_vindas', 'situacao_desligada', 'tchau'], () => hangUp())
    say(['boas_vindas'], menu)
  })
}

export function hangUp() {
  const call = useCall.getState().call
  clearTimers()
  hush()
  if (!call || call.state === 'ended') return
  lineClick(volume())
  if (call.state === 'calling') busy(volume())
  usePhone.getState().addRecent({
    at: call.startedAt,
    number: call.number,
    seconds: call.answeredAt ? Math.round((Date.now() - call.answeredAt) / 1000) : 0,
  })
  useCall.setState({ call: { ...call, state: 'ended' } })
  later(1600, () => {
    if (useCall.getState().call?.state === 'ended') useCall.setState({ call: null })
  })
}

/** A key pressed during the call. */
export function press(key: string) {
  const call = live()
  if (usePhone.getState().keyTones) dtmf(key, volume())
  if (!call || call.state !== 'talking' || call.name === null) return
  silentFor = 0
  const central = useCentral.getState()
  switch (call.stage) {
    case 'busy':
      return
    case 'menu':
      hush()
      clearTimers()
      if (key === '1') {
        if (renavamEnd(useCall.getState().renavam)) {
          patch({ stage: 'renavam', digits: '' })
          return say(['renavam_pedir'], waitKey)
        }
        patch({ stage: 'senha', digits: '' })
        return say(['senha_pedir'], waitKey)
      }
      if (key === '2') {
        patch({ stage: 'parada', digits: '' })
        return say(['parada_menu'], waitKey)
      }
      if (key === '3')
        return checking(() => {
          const run = useCentral.getState().run
          const line: LineId = run.blocked
            ? 'situacao_bloqueado'
            : run.countdown
              ? 'situacao_alerta'
              : run.stop
                ? 'situacao_parada'
                : 'situacao_viagem'
          say([line], menu)
        })
      if (key === '9') return say(['atendente'], menu)
      if (key === '0') return menu()
      return say(['invalida'], menu)
    case 'renavam':
    case 'senha': {
      if (key === '*') {
        hush()
        return menu()
      }
      if (key !== '#') {
        hush()
        clearTimers()
        if (/\d/.test(key)) patch({ digits: (call.digits + key).slice(0, 12) })
        return waitKey()
      }
      hush()
      const typed = call.digits
      if (call.stage === 'renavam')
        return checking(() => {
          if (typed && typed === renavamEnd(useCall.getState().renavam)) {
            patch({ stage: 'senha', digits: '' })
            return say(['senha_pedir'], waitKey)
          }
          say(['renavam_errado'], menu)
        })
      return checking(() => {
        const wasBlocked = useCentral.getState().run.blocked
        const result = central.unlock(typed, true)
        if (result === 'locked') return say(['senha_travada', 'tchau'], () => hangUp())
        if (result === 'wrong') return say(['senha_errada'], menu)
        useCentral.getState().addLog('Desbloqueio pelo telefone da central')
        if (wasBlocked) return say(['senha_ok', 'tchau'], () => hangUp())
        say(['senha_ok_livre'], menu)
      })
    }
    case 'parada': {
      hush()
      clearTimers()
      if (key === '*') return menu()
      const name = PHONE_STOPS[key]
      if (!name) return say(['invalida', 'parada_menu'], waitKey)
      return checking(() => {
        useCentral.getState().setStop(name, undefined, true)
        useCentral.getState().addLog(`Parada informada pelo telefone: ${name}`)
        say(['parada_ok'], menu)
      })
    }
  }
}
