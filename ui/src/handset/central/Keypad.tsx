import { type ReactNode, useEffect, useRef, useState } from 'react'
import { useKeyboard } from '../../cabin/keyboard/store'
import { useLive } from '../../cabin/state/store'
import { isInHost } from '../../shared/host'
import { speedKmh } from '../../shared/format'
import { answerTo, LOAD_BOOKED, MESSAGE_RECEIVED, OUTRAS } from './answers'
import { REASON_TEXT } from './rules'
import { click } from './sound'
import { useCentral } from './store'
import './central.css'

/**
 * The Central's keypad (owner 2026-12-11: "a green screen, black letters"; the trackers' terminal the owner sent, with
 * the MAXDEV MOD logo, as the approved model "Terminal MAXDEV MOD"; 2026-12-12: "wider, as in the preview"): the
 * speaker grilles and the two pads (volume and brightness, the arrows), the screen of 4 lines of 20 and its 20
 * lights, the load keys, the trip's macros, the messages, the extras and the numbers. Opened from the backpack
 * ("Usar teclado") or the phone's Central app. Drawn at its own size and scaled to the room it has.
 */

const W = 1040
const H = 810
const COLS = 20
/** The keypad's field, for the player's own keyboard (`useKeyboard`). */
const FIELD = 'centralKeypad'

type Screen =
  | { kind: 'home' }
  | { kind: 'confirm'; macro: Macro }
  | { kind: 'log'; at: number }
  | { kind: 'outras'; at: number }
  | { kind: 'criar'; text: string }
  | { kind: 'agendar' }

interface Macro {
  key: string
  label: string
  /** A stop's name (the stop informed), 'go' (back on the road). */
  does: string
}

const ICONS = {
  tin: (
    <>
      <path d="M3 21h22v-9H3zM25 15h6l4 4v2h-10" />
      <circle cx="9" cy="23" r="2" />
      <circle cx="29" cy="23" r="2" />
      <path d="M14 2v7M11 6l3 3 3-3" />
    </>
  ),
  tout: (
    <>
      <path d="M3 21h22v-9H3zM25 15h6l4 4v2h-10" />
      <circle cx="9" cy="23" r="2" />
      <circle cx="29" cy="23" r="2" />
      <path d="M14 9V2M11 5l3-3 3 3" />
    </>
  ),
  boxes: <path d="M7 16h13v12H7zM22 16h13v12H22zM14 4h13v12H14zM13.5 16v4M28.5 16v4M20.5 4v4" />,
  bulb: <path d="M17 24h8M18 28h6M21 4a8 8 0 0 0-5 14c1 1 1 2 1 4h8c0-2 0-3 1-4a8 8 0 0 0-5-14z" />,
  cal: (
    <>
      <rect x="9" y="8" width="24" height="20" rx="2" />
      <path d="M9 14h24M15 5v5M27 5v5M15 19h4M23 19h4M15 24h4" />
    </>
  ),
  people: (
    <>
      <circle cx="13" cy="7" r="3" />
      <circle cx="29" cy="7" r="3" />
      <path d="M13 11v14M9 16h8M29 11v14M25 16h8M19 18h4" />
    </>
  ),
  food: <path d="M9 5l12 12M21 5L9 17M27 4v6a3 3 0 0 0 6 0V4M30 13v15" />,
  bed: (
    <>
      <circle cx="12" cy="8" r="3" />
      <path d="M12 12v14M8 17h8M20 26V16h14a3 3 0 0 1 3 3v7M20 21h17" />
    </>
  ),
  desk: (
    <>
      <circle cx="14" cy="7" r="3" />
      <path d="M14 11v8M6 19h24v8M30 13l4-4" />
    </>
  ),
  fuel: <path d="M8 28V6h12v22M8 13h12M20 10l5 3v10a2 2 0 0 0 4 0V12l-3-3" />,
  tire: (
    <>
      <circle cx="21" cy="17" r="11" />
      <circle cx="21" cy="17" r="4" />
    </>
  ),
  p: (
    <>
      <circle cx="21" cy="17" r="11" />
      <path d="M18 23V11h5a3 3 0 0 1 0 6h-5" />
    </>
  ),
  cycle: <path d="M10 14a11 11 0 0 1 20-3M32 20a11 11 0 0 1-20 3M30 5v6h-6M12 29v-6h6" />,
  pencil: <path d="M10 28h22M12 24l14-14 4 4-14 14h-4z" />,
  mail: (
    <>
      <rect x="8" y="9" width="26" height="17" rx="2" />
      <path d="M8 10l13 9 13-9" />
    </>
  ),
  inbox: <path d="M8 18l5-9h16l5 9v8H8zM8 18h8l2 3h6l2-3h8" />,
}
type Icon = keyof typeof ICONS

/** The load keys, on the left (dark). */
const LOAD: { key: string; label: string; icon: Icon; does?: string }[] = [
  { key: 'INICIO_CARGA', label: 'INÍCIO CARGA', icon: 'tin', does: 'Carregando' },
  { key: 'INICIO_DESC', label: 'INÍCIO DESCARGA', icon: 'tout', does: 'Descarregando' },
  { key: 'FIM_CARGA', label: 'FIM CARGA', icon: 'boxes', does: 'go' },
  { key: 'FIM_DESC', label: 'FIM DESCARGA', icon: 'boxes', does: 'go' },
  { key: 'LUZ', label: '', icon: 'bulb' },
  { key: 'AGENDAR', label: 'AGENDAR CARGA', icon: 'cal' },
]

/** The macros' grid, row by row: 4 macros, a message key and an extra. */
type Cell =
  | { kind: 'macro'; key: string; label: string; icon?: Icon; does: string; tag?: 'g' | 'r' }
  | { kind: 'msg'; key: string; label: string; icon: Icon }
  | { kind: 'extra'; key: string; n: string }
  | { kind: 'cancel' }
  | { kind: 'ok' }
const GRID: Cell[] = [
  { kind: 'macro', key: 'INI', label: 'INÍCIO VIAGEM', does: 'go', tag: 'g' },
  { kind: 'macro', key: 'COLETA', label: 'COLETA', icon: 'people', does: 'Coleta' },
  { kind: 'macro', key: 'REFEICAO', label: 'REFEIÇÕES', icon: 'food', does: 'Refeição' },
  { kind: 'macro', key: 'PERNOITE', label: 'PERNOITE', icon: 'bed', does: 'Pernoite' },
  { kind: 'msg', key: 'CRIAR', label: 'CRIAR MSG', icon: 'pencil' },
  { kind: 'extra', key: 'EX1', n: '01' },
  { kind: 'macro', key: 'FIM', label: 'FIM VIAGEM', does: 'Fim de viagem', tag: 'r' },
  { kind: 'macro', key: 'ENTREGA', label: 'ENTREGA', icon: 'desk', does: 'Entrega' },
  { kind: 'macro', key: 'ABASTECER', label: 'ABASTECER', icon: 'fuel', does: 'Abastecimento' },
  { kind: 'macro', key: 'PNEUS', label: 'PNEUS', icon: 'tire', does: 'Pneus' },
  { kind: 'msg', key: 'ENVIAR', label: 'ENVIAR MSG', icon: 'mail' },
  { kind: 'extra', key: 'EX2', n: '02' },
  { kind: 'cancel' },
  { kind: 'macro', key: 'OUTRAS', label: 'OUTRAS', icon: 'p', does: '' },
  { kind: 'macro', key: 'REINICIO', label: 'REINÍCIO', icon: 'cycle', does: 'go' },
  { kind: 'ok' },
  { kind: 'msg', key: 'LER', label: 'LER MSG', icon: 'inbox' },
  { kind: 'extra', key: 'EX3', n: '03' },
]

/** The central isn't instant (owner 2026-12-12: "not robotic"): sending, then waiting for it, 2.5 to 4.5 s in all. */
const SENDING_MS = 1100
const centralDelay = () => 2500 + Math.random() * 2000

/** Now and then the central doesn't answer (owner 2026-12-12: "more real"): about one send in twelve, never two in a
 * row, so the second try always gets through. */
const FAIL_CHANCE = 1 / 12
/** A message's length on the keypad. */
const MSG_MAX = 60
/** The numbers' letters, as an old phone's (pressed again quickly: the next one). */
const T9: Record<string, string> = {
  '1': '.,@1',
  '2': 'ABC2',
  '3': 'DEF3',
  '4': 'GHI4',
  '5': 'JKL5',
  '6': 'MNO6',
  '7': 'PQRS7',
  '8': 'TUV8',
  '9': 'WXYZ9',
  '0': ' 0',
}
const T9_AGAIN_MS = 900

const NUMBERS: [string, string][] = [
  ['1', '.,@'],
  ['2', 'ABC'],
  ['3', 'DEF'],
  ['4', 'GHI'],
  ['5', 'JKL'],
  ['6', 'MNO'],
  ['7', 'PQRS'],
  ['8', 'TUV'],
  ['9', 'WXYZ'],
  ['DEL', 'APAGA'],
  ['0', '␣'],
  ['ENT', 'ENTER'],
]

const fit = (s: string) => (s.toUpperCase() + ' '.repeat(COLS)).slice(0, COLS)
/** The LCD's font has no accents. */
const plain = (s: string) => s.normalize('NFD').replace(/[̀-ͯ]/g, '')
const hhmm = (d: Date) => `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`

function Svg({ children }: { children: ReactNode }) {
  return <svg viewBox="0 0 42 34">{children}</svg>
}

export function Keypad({ onClose }: { onClose?: () => void }) {
  const config = useCentral((s) => s.config)
  const run = useCentral((s) => s.run)
  const log = useCentral((s) => s.log)
  const lockedUntil = useCentral((s) => s.lockedUntil)
  const kmh = useLive((s) => (s.telemetry ? speedKmh(s.telemetry.speed) : 0))
  const [screen, setScreen] = useState<Screen>({ kind: 'home' })
  const [input, setInput] = useState('')
  const [flash, setFlash] = useState<{ lines: string[]; until: number } | null>(null)
  const [now, setNow] = useState(() => Date.now())
  const [pressed, setPressed] = useState<string | null>(null)
  const [bright, setBright] = useState(3)
  const fitRef = useRef<HTMLDivElement>(null)
  const [scale, setScale] = useState(1)

  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 500)
    return () => window.clearInterval(id)
  }, [])
  useEffect(() => {
    const el = fitRef.current
    if (!el) return
    const update = () => {
      if (el.clientWidth > 20 && el.clientHeight > 20) {
        setScale(Math.max(0.18, Math.min(1.3, el.clientWidth / W, el.clientHeight / H)))
      }
    }
    update()
    const ro = new ResizeObserver(update)
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  // The computer's keys (outside the game, where the page has the keyboard): the numbers, Enter, Backspace, Esc and
  // the arrows.
  const pressRef = useRef<(key: string) => void>(() => {})
  useEffect(() => {
    const keys: Record<string, string> = {
      Enter: 'ENT',
      Backspace: 'DEL',
      Escape: 'CANCELAR',
      ArrowUp: 'UP',
      ArrowDown: 'DN',
    }
    const onKey = (e: KeyboardEvent) => {
      // Typing in a field (the app's passwords): the field's, not the keypad's.
      const el = e.target as HTMLElement | null
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) return
      const k = /^\d$/.test(e.key) ? e.key : (keys[e.key] ?? null)
      if (!k) return
      e.preventDefault()
      pressRef.current(k)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const show = (lines: string[], ms = 1800) => setFlash({ lines, until: Date.now() + ms })

  // Something sent to the central: "sending", "waiting for the central", then its answer; the keys wait meanwhile.
  const busyUntil = useRef(0)
  const failedLast = useRef(false)
  const [noSignalUntil, setNoSignalUntil] = useState(0)
  const viaCentral = (sending: string[], answer: () => string[], canFail = true) => {
    const total = centralDelay()
    // The password never fails: a blocked driver isn't kept waiting by a made-up fault.
    const fails = canFail && !failedLast.current && Math.random() < FAIL_CHANCE
    failedLast.current = fails
    busyUntil.current = Date.now() + total
    show(sending, SENDING_MS)
    window.setTimeout(() => show(['AGUARDANDO CENTRAL', 'PROCESSANDO...', '', 'AGUARDE'], total), SENDING_MS)
    window.setTimeout(() => {
      busyUntil.current = 0
      if (fails) {
        setNoSignalUntil(Date.now() + 6000)
        useCentral.getState().apply([
          { kind: 'beep', urgent: true },
          { kind: 'log', text: 'Falha de comunicação com a central: sem resposta' },
        ])
        show(['FALHA NA COMUNICACAO', 'SEM RESPOSTA', 'DA CENTRAL', 'TENTE NOVAMENTE'], 3200)
        return
      }
      show(answer(), 2600)
    }, total)
  }

  // A message typed on the numbers (CRIAR MSG): each one's letters, as an old phone's.
  const t9 = useRef<{ key: string; at: number; i: number }>({ key: '', at: 0, i: 0 })
  const typeT9 = (text: string, key: string) => {
    const now = Date.now()
    const letters = T9[key]
    const again = t9.current.key === key && now - t9.current.at < T9_AGAIN_MS
    const i = again ? (t9.current.i + 1) % letters.length : 0
    t9.current = { key, at: now, i }
    return ((again ? text.slice(0, -1) : text) + letters[i]).slice(0, MSG_MAX)
  }

  const press = (key: string) => {
    if (!attached()) attachRef.current()
    click(config.volume)
    setPressed(key)
    window.setTimeout(() => setPressed((p) => (p === key ? null : p)), 120)
    const central = useCentral.getState()
    // The pads work with the central off too.
    if (key === 'VOLUP' || key === 'VOLDN') {
      const steps = [0.2, 0.4, 0.6, 0.8, 1]
      const at = steps.findIndex((v) => v >= config.volume - 0.01)
      const next = steps[Math.max(0, Math.min(steps.length - 1, (at < 0 ? 3 : at) + (key === 'VOLUP' ? 1 : -1)))]
      central.setConfig({ volume: next })
      show([`VOLUME ${'#'.repeat(Math.round(next * 5))}`, '', '', ''], 800)
      return
    }
    if (key === 'BRUP' || key === 'BRDN' || key === 'LUZ') {
      setBright((b) => (key === 'LUZ' ? (b > 2 ? 1 : 4) : Math.max(0, Math.min(5, b + (key === 'BRUP' ? 1 : -1)))))
      return
    }
    if (!config.enabled) {
      show(['CENTRAL DESATIVADA', 'ATIVE NO APP', 'CENTRAL DO CELULAR', ''])
      return
    }
    if (Date.now() < busyUntil.current) return
    if (screen.kind === 'criar') {
      if (/^\d$/.test(key)) {
        setScreen({ kind: 'criar', text: typeT9(screen.text, key) })
        return
      }
      if (key === 'DEL') {
        t9.current.key = ''
        setScreen({ kind: 'criar', text: screen.text.slice(0, -1) })
        return
      }
      if (key === 'ENVIAR' || key === 'ENT' || key === 'OK') {
        const text = screen.text.trim()
        setScreen({ kind: 'home' })
        if (!text) return
        viaCentral(['ENVIANDO MENSAGEM...', '', '', 'AGUARDE'], () => {
          const central = useCentral.getState()
          central.addLog(`Motorista: ${text}`)
          central.apply([
            { kind: 'say', phrase: { key: 'resposta', text: MESSAGE_RECEIVED } },
            { kind: 'log', text: 'Central: mensagem recebida' },
          ])
          return ['CENTRAL INFORMA:', 'MENSAGEM RECEBIDA', '', '']
        })
        return
      }
    }
    if (screen.kind === 'agendar' && (key === 'OK' || key === 'ENT')) {
      setScreen({ kind: 'home' })
      viaCentral(['ENVIANDO PEDIDO...', 'AGENDAR CARGA', '', 'AGUARDE'], () => {
        const at = new Date(Date.now() + 24 * 3600_000)
        const when = `${String(at.getDate()).padStart(2, '0')}/${String(at.getMonth() + 1).padStart(2, '0')} 08:00`
        useCentral.getState().apply([
          { kind: 'say', phrase: { key: 'resposta', text: LOAD_BOOKED } },
          { kind: 'log', text: `Central: carga agendada para ${when}` },
        ])
        return ['CENTRAL INFORMA:', 'CARGA AGENDADA', when, '']
      })
      return
    }
    if (/^\d$/.test(key)) {
      if (screen.kind === 'outras' && /^[1-5]$/.test(key)) {
        setScreen({ kind: 'outras', at: Number(key) - 1 })
        return
      }
      setInput((v) => (v + key).slice(0, 8))
      return
    }
    if (key === 'DEL') {
      setInput((v) => v.slice(0, -1))
      return
    }
    if (key === 'ENT' && !input && screen.kind !== 'home') key = 'OK'
    if (key === 'ENT') {
      if (!input) return
      const code = input
      setInput('')
      if (Date.now() < central.lockedUntil) {
        show(['TECLADO TRAVADO', 'AGUARDE', '', ''])
        return
      }
      viaCentral(
        ['ENVIANDO SENHA...', '', '', 'AGUARDE'],
        () => {
          const wasBlocked = useCentral.getState().run.blocked
          const result = useCentral.getState().unlock(code)
          if (result === 'locked') return ['TECLADO TRAVADO', 'AGUARDE', '', '']
          if (result === 'wrong') return ['CENTRAL INFORMA:', 'SENHA INCORRETA', '', '']
          return wasBlocked
            ? ['CENTRAL INFORMA:', 'DESBLOQUEADO', 'MOTOR LIBERADO', 'BOA VIAGEM']
            : ['CENTRAL INFORMA:', 'SENHA CONFERIDA', '', '']
        },
        false,
      )
      return
    }
    if (key === 'CANCELAR') {
      setScreen({ kind: 'home' })
      setInput('')
      return
    }
    if (key === 'LER') {
      setScreen({ kind: 'log', at: 0 })
      return
    }
    if (key === 'UP' || key === 'DN') {
      const by = key === 'DN' ? 1 : -1
      if (screen.kind === 'log') setScreen({ kind: 'log', at: Math.max(0, Math.min(log.length - 1, screen.at + by)) })
      if (screen.kind === 'outras') setScreen({ kind: 'outras', at: (screen.at + by + OUTRAS.length) % OUTRAS.length })
      return
    }
    if (key === 'OK') {
      if (screen.kind === 'outras') {
        const name = OUTRAS[screen.at]
        setScreen({ kind: 'confirm', macro: { key: 'OUTRAS', label: name, does: name } })
        return
      }
      if (screen.kind === 'confirm') {
        const m = screen.macro
        if (run.blocked) show(['VEICULO BLOQUEADO', 'DIGITE A SENHA', '', ''])
        else {
          const answer = answerTo(m.key, m.does)
          viaCentral(['ENVIANDO MACRO...', plain(m.label), '', 'AGUARDE'], () => {
            useCentral.getState().setStop(m.does === 'go' ? null : m.does, answer)
            return [
              'CENTRAL INFORMA:',
              ...(plain(answer)
                .toUpperCase()
                .match(/.{1,20}(\s|$)|.{1,20}/g) ?? []),
            ]
              .map((l) => l.trim())
              .slice(0, 4)
          })
        }
        setScreen({ kind: 'home' })
      }
      return
    }
    if (key === 'CRIAR') {
      t9.current.key = ''
      setScreen({ kind: 'criar', text: '' })
      return
    }
    if (key === 'ENVIAR') {
      show(['NENHUMA MENSAGEM', 'USE CRIAR MSG', '', ''], 1400)
      return
    }
    if (key === 'AGENDAR') {
      if (run.blocked) show(['VEICULO BLOQUEADO', 'DIGITE A SENHA', '', ''])
      else setScreen({ kind: 'agendar' })
      return
    }
    if (key.startsWith('EX')) {
      show(['TECLA EXTRA', 'LIVRE PARA O MOD', '', ''], 1200)
      return
    }
    if (key === 'OUTRAS') {
      setScreen({ kind: 'outras', at: 0 })
      return
    }
    const load = LOAD.find((m) => m.key === key && m.does)
    if (load) {
      setScreen({ kind: 'confirm', macro: { key, label: load.label, does: load.does as string } })
      return
    }
    const cell = GRID.find((c) => c.kind === 'macro' && c.key === key)
    if (cell && cell.kind === 'macro') setScreen({ kind: 'confirm', macro: cell })
  }

  pressRef.current = press

  // In the game the page gets no keys of its own: the plugin passes the player's keyboard to a field selected while
  // the truck stands still (crates/plugin typing.rs). The keypad is such a field, with its own keys on the screen.
  const inputRef = useRef(input)
  inputRef.current = input
  const screenRef = useRef(screen)
  screenRef.current = screen
  const attachRef = useRef<() => void>(() => {})
  attachRef.current = () => {
    if (!isInHost() || !useCentral.getState().config.enabled) return
    useKeyboard.getState().attach(
      {
        id: FIELD,
        returnKind: 'done',
        ownKeys: true,
        read: () => (screenRef.current.kind === 'criar' ? screenRef.current.text : inputRef.current),
        write: (text) => {
          // A message: the computer's letters as typed.
          if (screenRef.current.kind === 'criar') {
            setScreen({ kind: 'criar', text: plain(text).toUpperCase().slice(0, MSG_MAX) })
            return
          }
          const was = inputRef.current
          if (text.length < was.length) pressRef.current('DEL')
          else for (const ch of text.slice(was.length)) if (/\d/.test(ch)) pressRef.current(ch)
        },
        submit: () => {
          pressRef.current('ENT')
          // Enter puts a field away: the keypad takes the keys again.
          window.setTimeout(() => attachRef.current(), 0)
        },
      },
      'pt',
    )
  }
  const attached = () => useKeyboard.getState().field?.id === FIELD
  const stopped = useLive((s) => (s.telemetry ? Math.abs(s.telemetry.speed) * 3.6 <= 1 : true))
  useEffect(() => {
    // Opened, and each time the truck comes to a stop (a selection made while moving doesn't type).
    if (stopped && config.enabled) attachRef.current()
  }, [stopped, config.enabled])
  useEffect(() => () => useKeyboard.getState().detach(FIELD), [])

  const panic = useRef<number | null>(null)
  const [holding, setHolding] = useState(false)
  const panicDown = () => {
    setHolding(true)
    panic.current = window.setTimeout(() => {
      if (useCentral.getState().config.enabled) useCentral.getState().blockNow('panico')
      panic.current = null
      setHolding(false)
    }, 2000)
  }
  const panicUp = () => {
    if (panic.current) window.clearTimeout(panic.current)
    panic.current = null
    setHolding(false)
  }

  const locked = now < lockedUntil
  let lines: { t: string; inv?: boolean; blink?: boolean }[]
  if (flash && now < flash.until) lines = flash.lines.map((t) => ({ t }))
  else if (!config.enabled)
    lines = [
      { t: `MAXDEV MOD    ${hhmm(new Date(now))}` },
      { t: 'CENTRAL DESATIVADA' },
      { t: 'ATIVE NO APP' },
      { t: 'CENTRAL DO CELULAR' },
    ]
  else if (screen.kind === 'confirm')
    lines = [
      { t: 'CONFIRMA MACRO?' },
      { t: plain(screen.macro.label), inv: true },
      { t: '' },
      { t: 'OK=SIM  CANCELAR=NAO' },
    ]
  else if (screen.kind === 'outras') {
    const top = Math.min(Math.max(screen.at - 1, 0), OUTRAS.length - 3)
    lines = [
      { t: 'OUTRAS     ▲▼ OK' },
      ...[0, 1, 2].map((i) => ({ t: `${top + i + 1} ${plain(OUTRAS[top + i])}`, inv: top + i === screen.at })),
    ]
  } else if (screen.kind === 'criar') {
    const rows = (screen.text + '_').match(/.{1,20}/g) ?? ['_']
    const from = Math.max(0, rows.length - 2)
    lines = [
      { t: 'NOVA MSG  ENVIAR=OK' },
      { t: rows[from] ?? '' },
      { t: rows[from + 1] ?? '' },
      { t: '2=ABC  APAGA=<' },
    ]
  } else if (screen.kind === 'agendar')
    lines = [
      { t: 'AGENDAR CARGA?' },
      { t: 'PEDIR HORARIO A', inv: true },
      { t: 'CENTRAL' },
      { t: 'OK=SIM  CANCELAR=NAO' },
    ]
  else if (screen.kind === 'log') {
    const e = log[screen.at]
    const words = e
      ? (plain(e.text)
          .toUpperCase()
          .match(/.{1,20}/g) ?? [])
      : ['NENHUMA MENSAGEM']
    lines = [
      { t: `MSG ${log.length ? screen.at + 1 : 0}/${log.length}  ${e ? hhmm(new Date(e.at)) : ''}` },
      { t: words[0] ?? '' },
      { t: words[1] ?? '' },
      { t: words[2] ?? 'CANCELAR=VOLTAR' },
    ]
  } else if (run.blocked)
    lines = locked
      ? [
          { t: 'TECLADO TRAVADO' },
          { t: 'MUITAS TENTATIVAS' },
          { t: `AGUARDE ${Math.ceil((lockedUntil - now) / 1000)}S` },
          { t: '' },
        ]
      : [
          { t: 'VEICULO BLOQUEADO', blink: true },
          { t: plain(run.reason ? REASON_TEXT[run.reason] : '') },
          { t: 'SENHA MOTORISTA:' },
          { t: `  ${'*'.repeat(input.length)}_` },
        ]
  else if (run.countdown)
    lines = [
      { t: '!! ALERTA CENTRAL !!', blink: true },
      { t: plain(REASON_TEXT[run.countdown.reason]) },
      { t: `BLOQUEIO EM ${Math.ceil(run.countdown.left)}S` },
      { t: `VEL ${kmh} KM/H` },
    ]
  else
    lines = [
      { t: `MAXDEV MOD    ${hhmm(new Date(now))}` },
      { t: run.stop ? `PARADA: ${plain(run.stop)}` : 'EM VIAGEM' },
      { t: config.speedOn ? `LIMITE ${config.speedLimit} KM/H` : 'SEM LIMITE' },
      { t: input ? `SENHA: ${'*'.repeat(input.length)}_` : `VEL ${kmh} KM/H` },
    ]

  const on = config.enabled
  const over = on && config.speedOn && kmh > config.speedLimit
  const stopOver = on && run.countdown?.reason === 'parada'
  // The 20 lights, column by column as on the model (4 across, 5 down).
  const leds: [string, string][] = [
    ['Veículo em viagem', on && !run.stop && !run.blocked ? 'g' : ''],
    ['Veículo bloqueado', run.blocked ? 'r' : ''],
    ['Msg recebida', log.length ? 'y' : ''],
    ['Sem sinal satélite', ''],
    ['Veículo em parada', run.stop ? 'y' : ''],
    ['Atraso na viagem', ''],
    ['Alerta da central', run.countdown ? 'y' : ''],
    ['Sem posição GPS', ''],
    ['Veículo disponível', on && run.stop === 'Fim de viagem' ? 'g' : ''],
    ['Excesso velocidade', over ? 'r' : ''],
    ['Extra 1', ''],
    ['Sem sinal celular', now < noSignalUntil ? 'r' : ''],
    ['Carregando', run.stop === 'Carregando' ? 'y' : ''],
    ['Combustível cortado', run.blocked ? 'r' : ''],
    ['Extra 2', ''],
    ['Comunicação', on ? (now < noSignalUntil ? 'r' : 'g') : ''],
    ['Descarregando', run.stop === 'Descarregando' ? 'y' : ''],
    ['Parada excedida', stopOver ? 'y' : ''],
    ['Senha / coação', ''],
    ['Teclado travado', locked ? 'r' : ''],
  ]

  const cls = (k: string, extra = '') => `cx-k${extra}${pressed === k ? ' down' : ''}`
  const btn = (k: string, extra: string, body: ReactNode, label?: string) => (
    <button key={k} type="button" className={cls(k, extra)} onClick={() => press(k)} aria-label={label}>
      {body}
    </button>
  )
  const pad = (keys: [string, string, ReactNode][]) => (
    <div className="cx-dia">
      {keys.map(([k, side, glyph]) => (
        <button
          key={k}
          type="button"
          className={`${side}${pressed === k ? ' down' : ''}`}
          onClick={() => press(k)}
          aria-label={k}
        >
          <svg viewBox="0 0 24 24">{glyph}</svg>
        </button>
      ))}
    </div>
  )

  return (
    <div className="cx-fit" ref={fitRef}>
      <div className="cx-dev" style={{ width: W, zoom: scale }} role="group" aria-label="Teclado da central">
        {onClose && (
          <button type="button" className="cx-close" onClick={onClose} aria-label="Fechar teclado">
            ×
          </button>
        )}
        <div className="cx-top">
          <div>
            <div className="cx-grill" />
            {pad([
              [
                'VOLUP',
                'u',
                <>
                  <path d="M3 9h4l5-4v14l-5-4H3z" fill="#2b2d31" />
                  <path d="M17 9v6M14 12h6" stroke="#2b2d31" strokeWidth="2.4" />
                </>,
              ],
              [
                'VOLDN',
                'd',
                <>
                  <path d="M3 9h4l5-4v14l-5-4H3z" fill="#2b2d31" />
                  <path d="M14 12h6" stroke="#2b2d31" strokeWidth="2.4" />
                </>,
              ],
              [
                'BRDN',
                'l',
                <>
                  <circle cx="12" cy="12" r="6" fill="#d9a400" />
                  <path d="M12 6a6 6 0 0 0 0 12z" fill="#2b2d31" />
                </>,
              ],
              ['BRUP', 'r', <circle cx="12" cy="12" r="6" fill="#ffd23f" />],
            ])}
          </div>
          <div className="cx-face">
            <div className="cx-logo">
              <svg viewBox="0 0 32 32" fill="none" stroke="#e4002b" strokeWidth="3" strokeLinecap="round" aria-hidden>
                <path d="M6 26a20 20 0 0 1 20-20" />
                <path d="M11 26a15 15 0 0 1 15-15" opacity=".7" />
                <circle cx="24" cy="24" r="3" fill="#1d2a44" stroke="none" />
              </svg>
              <b>
                MAXDEV <span>MOD</span>
              </b>
            </div>
            <div className="cx-lcd" aria-live="polite" style={{ filter: `brightness(${0.7 + bright * 0.1})` }}>
              {lines.map((l, i) => (
                <span key={i} className={`cx-ln${l.inv ? ' inv' : ''}${l.blink ? ' blink' : ''}`}>
                  {fit(l.t)}
                </span>
              ))}
            </div>
            <div className="cx-warn">CUIDADO: NÃO OPERAR COM O VEÍCULO EM MOVIMENTO</div>
            <div className="cx-leds">
              {leds.map(([label, c]) => (
                <span key={label}>
                  <i className={c} />
                  {label}
                </span>
              ))}
            </div>
          </div>
          <div>
            <div className="cx-grill" />
            {pad([
              ['UP', 'u', <path d="M12 4l7 8h-4v8H9v-8H5z" fill="#2b2d31" />],
              ['DN', 'd', <path d="M12 20l7-8h-4V4H9v8H5z" fill="#2b2d31" />],
              ['LT', 'l', <path d="M4 12l8-7v4h8v6h-8v4z" fill="#2b2d31" />],
              ['RT', 'r', <path d="M20 12l-8-7v4H4v6h8v4z" fill="#2b2d31" />],
            ])}
          </div>
        </div>
        <div className="cx-bot">
          <div className="cx-grid cx-load">
            {LOAD.map((m) =>
              btn(
                m.key,
                ' dk',
                <>
                  <Svg>{ICONS[m.icon]}</Svg>
                  {m.label}
                </>,
                m.label || 'Luz',
              ),
            )}
          </div>
          <div className="cx-grid cx-mac">
            {GRID.map((c) => {
              if (c.kind === 'cancel') return btn('CANCELAR', ' red', 'CANCELAR')
              if (c.kind === 'ok') return btn('OK', ' ok', 'OK')
              if (c.kind === 'extra')
                return btn(
                  c.key,
                  ' ex',
                  <>
                    EXTRA<b>{c.n}</b>
                  </>,
                )
              if (c.kind === 'msg')
                return btn(
                  c.key,
                  ' gy',
                  <>
                    <Svg>{ICONS[c.icon]}</Svg>
                    {c.label}
                  </>,
                )
              return btn(
                c.key,
                '',
                <>
                  {c.tag ? <span className={`cx-tag ${c.tag}`}>BOA VIAGEM</span> : c.icon && <Svg>{ICONS[c.icon]}</Svg>}
                  {c.label}
                </>,
              )
            })}
          </div>
          <div className="cx-grid cx-num">
            {NUMBERS.map(([k, s]) =>
              btn(
                k,
                k === 'DEL' ? ' del' : k === 'ENT' ? ' ent' : '',
                <>
                  {k === 'DEL' ? '⟵' : k === 'ENT' ? '↵' : k}
                  <small>{s}</small>
                </>,
              ),
            )}
          </div>
        </div>
        <button
          type="button"
          className={`cx-panic${holding ? ' hold' : ''}`}
          onPointerDown={panicDown}
          onPointerUp={panicUp}
          onPointerLeave={panicUp}
          aria-label="Pânico: segure 2 segundos"
        >
          PÂNICO
        </button>
      </div>
    </div>
  )
}
