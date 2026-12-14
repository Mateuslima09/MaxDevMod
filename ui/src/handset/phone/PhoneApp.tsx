import { useEffect, useRef, useState } from 'react'
import { useKeyboard } from '../../cabin/keyboard/store'
import { useLive } from '../../cabin/state/store'
import { type FleetSnapshot, isInHost } from '../../shared/host'
import { refreshFleet } from '../bankFleetBridge'
import { generateRenavam } from '../cnh/questions'
import { List, Row, Segmented } from '../ios'
import { dial, hangUp, press, useCall } from './call'
import { CENTRAL_NUMBER } from './lines'
import { CENTRAL_CONTACT, contactFor, digitsOf, PHONE_VOLUMES, type PhoneVolume, shownNumber, usePhone } from './store'
import { dtmf } from './tones'
import './phone.css'

/**
 * The Phone app (owner 2026-12-12: "when the central fails, a phone to call it, as a real phone's: the keys, call,
 * the contacts, settings"): its keypad, contacts, recent calls and settings; a call fills the screen. The player's
 * own keyboard types the numbers too (the truck stopped, as every field of the phone).
 */

type Tab = 'recentes' | 'contatos' | 'teclado' | 'ajustes'

const KEYS: [string, string][] = [
  ['1', ''],
  ['2', 'ABC'],
  ['3', 'DEF'],
  ['4', 'GHI'],
  ['5', 'JKL'],
  ['6', 'MNO'],
  ['7', 'PQRS'],
  ['8', 'TUV'],
  ['9', 'WXYZ'],
  ['*', ''],
  ['0', '+'],
  ['#', ''],
]

const FIELD = 'phoneKeypad'

export function PhoneApp() {
  const [tab, setTab] = useState<Tab>('teclado')
  const [number, setNumber] = useState('')
  const call = useCall((s) => s.call)
  const volume = usePhone((s) => PHONE_VOLUMES[s.volume])
  const keyTones = usePhone((s) => s.keyTones)

  // The truck's RENAVAM, for the central's line: the CNH app's CRV's (its own number, worked out from the truck).
  useEffect(() => {
    let alive = true
    void refreshFleet().then((res) => {
      if (!alive) return
      const fleet: FleetSnapshot | null = res.answer === 'ok' && res.data ? res.data : null
      const truck = fleet?.trucks.find((t) => t.isPlayer) ?? fleet?.trucks[0]
      // As the CRV works it out (CnhApp: the fleet's truck, else the game's).
      const seed = truck?.truckPtr || useLive.getState().truck?.id || 'maxdev-default-truck'
      useCall.setState({ renavam: generateRenavam(seed) })
    })
    return () => {
      alive = false
    }
  }, [])

  const tap = (key: string) => {
    if (call && call.state !== 'ended') return press(key)
    if (keyTones) dtmf(key, volume)
    setNumber((n) => (n + key).slice(0, 16))
  }
  const back = () => setNumber((n) => n.slice(0, -1))
  const ring = (n = number) => {
    if (digitsOf(n)) dial(n)
  }

  // The player's own keyboard: the digits, * #, Backspace, Enter to call.
  const ref = useRef({ tap, back, ring, number })
  ref.current = { tap, back, ring, number }
  const attach = () => {
    if (!isInHost()) return
    useKeyboard.getState().attach(
      {
        id: FIELD,
        returnKind: 'done',
        ownKeys: true,
        read: () => ref.current.number,
        write: (text) => {
          const was = ref.current.number
          if (text.length < was.length) ref.current.back()
          else for (const ch of text.slice(was.length)) if (/[0-9*#]/.test(ch)) ref.current.tap(ch)
        },
        submit: () => {
          ref.current.ring()
          window.setTimeout(attach, 0)
        },
      },
      'pt',
    )
  }
  const stopped = useLive((s) => (s.telemetry ? Math.abs(s.telemetry.speed) * 3.6 <= 1 : true))
  const typing = tab === 'teclado' || (call !== null && call.state !== 'ended')
  useEffect(() => {
    if (stopped && typing) attach()
    else useKeyboard.getState().detach(FIELD)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stopped, typing])
  useEffect(() => () => useKeyboard.getState().detach(FIELD), [])
  useEffect(() => {
    if (!isInHost()) return
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null
      if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA')) return
      if (!typing) return
      if (/^[0-9*#]$/.test(e.key)) ref.current.tap(e.key)
      else if (e.key === 'Backspace') ref.current.back()
      else if (e.key === 'Enter') ref.current.ring()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [typing])

  if (call) return <CallScreen onKey={tap} />

  return (
    <div className="ph-app">
      <div className="ph-tabs">
        <Segmented<Tab>
          options={[
            ['teclado', 'Teclado'],
            ['contatos', 'Contatos'],
            ['recentes', 'Recentes'],
            ['ajustes', 'Ajustes'],
          ]}
          chosen={tab}
          choose={setTab}
        />
      </div>
      <div className="ph-body">
        {tab === 'teclado' && (
          <div className="ph-dialer">
            <div className="ph-number">
              <span>{shownNumber(number) || ' '}</span>
              {contactFor(number) && <small>{contactFor(number)?.name}</small>}
            </div>
            <Pad onKey={tap} />
            <div className="ph-actions">
              <span />
              <button type="button" className="ph-call" aria-label="Ligar" onClick={() => ring()}>
                <HandsetGlyph />
              </button>
              {number ? (
                <button type="button" className="ph-del" aria-label="Apagar" onClick={back}>
                  ⌫
                </button>
              ) : (
                <span />
              )}
            </div>
          </div>
        )}
        {tab === 'contatos' && <Contacts onCall={(n) => ring(n)} />}
        {tab === 'recentes' && <Recents onCall={(n) => ring(n)} />}
        {tab === 'ajustes' && <PhoneSettings />}
      </div>
    </div>
  )
}

function Pad({ onKey }: { onKey: (key: string) => void }) {
  return (
    <div className="ph-pad">
      {KEYS.map(([key, letters]) => (
        <button key={key} type="button" className="ph-key" onClick={() => onKey(key)}>
          <b>{key}</b>
          <small>{letters || ' '}</small>
        </button>
      ))}
    </div>
  )
}

function HandsetGlyph() {
  return (
    <svg viewBox="0 0 24 24" width="30" height="30" aria-hidden="true">
      <path
        fill="currentColor"
        d="M6.6 10.8a15.1 15.1 0 0 0 6.6 6.6l2.2-2.2a1 1 0 0 1 1-.25 11.4 11.4 0 0 0 3.6.57 1 1 0 0 1 1 1V20a1 1 0 0 1-1 1A17 17 0 0 1 3 4a1 1 0 0 1 1-1h3.5a1 1 0 0 1 1 1c0 1.25.2 2.45.57 3.57a1 1 0 0 1-.25 1Z"
      />
    </svg>
  )
}

function clock(seconds: number) {
  const m = Math.floor(seconds / 60)
  const s = seconds % 60
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function CallScreen({ onKey }: { onKey: (key: string) => void }) {
  const call = useCall((s) => s.call)
  const [pad, setPad] = useState(false)
  const [mute, setMute] = useState(false)
  const [speaker, setSpeaker] = useState(true)
  const [, tick] = useState(0)
  useEffect(() => {
    const t = window.setInterval(() => tick((n) => n + 1), 500)
    return () => window.clearInterval(t)
  }, [])
  if (!call) return null
  const status =
    call.state === 'calling'
      ? 'chamando…'
      : call.state === 'ended'
        ? 'Chamada encerrada'
        : clock(Math.round((Date.now() - call.answeredAt) / 1000))
  return (
    <div className={`ph-call-screen${pad ? ' with-pad' : ''}`}>
      <div className="ph-who">
        {!pad && <div className="ph-avatar">{(call.name ?? '#').slice(0, 1)}</div>}
        <h2>{call.name ?? shownNumber(call.number)}</h2>
        <p>{status}</p>
      </div>
      {call.state === 'talking' && call.caption && <p className="ph-caption">{call.caption}</p>}
      {call.state === 'talking' && call.digits && <p className="ph-typed">{'•'.repeat(call.digits.length)}</p>}
      {pad ? (
        <Pad onKey={onKey} />
      ) : (
        <div className="ph-call-grid">
          <button type="button" className={mute ? 'on' : ''} onClick={() => setMute(!mute)}>
            <i>🎙</i>mudo
          </button>
          <button type="button" onClick={() => setPad(true)}>
            <i>⠿</i>teclado
          </button>
          <button type="button" className={speaker ? 'on' : ''} onClick={() => setSpeaker(!speaker)}>
            <i>🔊</i>viva-voz
          </button>
        </div>
      )}
      <div className="ph-actions">
        {pad ? (
          <button type="button" className="ph-link" onClick={() => setPad(false)}>
            Ocultar
          </button>
        ) : (
          <span />
        )}
        <button
          type="button"
          className="ph-end"
          aria-label="Encerrar"
          onClick={hangUp}
          disabled={call.state === 'ended'}
        >
          <HandsetGlyph />
        </button>
        <span />
      </div>
    </div>
  )
}

function Contacts({ onCall }: { onCall: (number: string) => void }) {
  const contacts = usePhone((s) => s.contacts)
  const add = usePhone((s) => s.addContact)
  const remove = usePhone((s) => s.removeContact)
  const [adding, setAdding] = useState(false)
  const [name, setName] = useState('')
  const [num, setNum] = useState('')
  return (
    <>
      <List header="Central" footer="A central atende 24 horas. Use quando o teclado da central não responder.">
        <Row
          label={CENTRAL_CONTACT.name}
          detail={shownNumber(CENTRAL_NUMBER)}
          value="Ligar"
          onClick={() => onCall(CENTRAL_NUMBER)}
        />
      </List>
      <List header="Meus contatos">
        {contacts.map((c) => (
          <Row
            key={c.id}
            label={c.name}
            detail={shownNumber(c.number)}
            onClick={() => onCall(c.number)}
            value={
              <button
                type="button"
                className="ph-link danger"
                onClick={(e) => {
                  e.stopPropagation()
                  remove(c.id)
                }}
              >
                Apagar
              </button>
            }
          />
        ))}
        {!adding && <Row label="Novo contato" value="+" onClick={() => setAdding(true)} />}
        {adding && (
          <div className="ph-new">
            <input placeholder="Nome" value={name} onChange={(e) => setName(e.target.value)} />
            <input placeholder="Número" inputMode="tel" value={num} onChange={(e) => setNum(e.target.value)} />
            <div>
              <button type="button" className="ph-link" onClick={() => setAdding(false)}>
                Cancelar
              </button>
              <button
                type="button"
                className="ph-link"
                disabled={!name.trim() || !digitsOf(num)}
                onClick={() => {
                  add(name.trim(), digitsOf(num))
                  setName('')
                  setNum('')
                  setAdding(false)
                }}
              >
                Salvar
              </button>
            </div>
          </div>
        )}
      </List>
    </>
  )
}

function Recents({ onCall }: { onCall: (number: string) => void }) {
  const recents = usePhone((s) => s.recents)
  const clear = usePhone((s) => s.clearRecents)
  if (recents.length === 0) return <p className="ph-empty">Nenhuma ligação ainda.</p>
  return (
    <List header="Recentes">
      {recents.map((r) => (
        <Row
          key={r.at}
          label={
            <span className={r.seconds ? '' : 'ph-missed'}>{contactFor(r.number)?.name ?? shownNumber(r.number)}</span>
          }
          detail={`${new Date(r.at).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })} · ${r.seconds ? clock(r.seconds) : 'não atendida'}`}
          onClick={() => onCall(r.number)}
        />
      ))}
      <Row label={<span className="ph-missed">Limpar recentes</span>} onClick={clear} />
    </List>
  )
}

function PhoneSettings() {
  const v = usePhone((s) => s.volume)
  const keyTones = usePhone((s) => s.keyTones)
  const set = usePhone((s) => s.set)
  const renavam = useCall((s) => s.renavam)
  return (
    <>
      <List header="Som">
        <Row label="Volume da chamada">
          <Segmented<PhoneVolume>
            options={[
              ['baixo', 'Baixo'],
              ['medio', 'Médio'],
              ['alto', 'Alto'],
            ]}
            chosen={v}
            choose={(volume) => set({ volume })}
          />
        </Row>
        <Row label="Sons do teclado">
          <Segmented<'sim' | 'nao'>
            options={[
              ['sim', 'Ligado'],
              ['nao', 'Desligado'],
            ]}
            chosen={keyTones ? 'sim' : 'nao'}
            choose={(c) => set({ keyTones: c === 'sim' })}
          />
        </Row>
      </List>
      <List
        header="Central"
        footer="Para desbloquear pelo telefone, a central pede os 4 últimos dígitos do RENAVAM (está no CRV do app CNH) e a senha do motorista."
      >
        <Row label="Número da central" value={shownNumber(CENTRAL_NUMBER)} />
        <Row label="RENAVAM do caminhão" value={renavam || 'abra o jogo'} />
      </List>
    </>
  )
}
