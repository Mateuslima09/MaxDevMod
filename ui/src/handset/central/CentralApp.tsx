import { useEffect, useRef, useState } from 'react'
import { useKeyboard } from '../../cabin/keyboard/store'
import { isInHost } from '../../shared/host'
import { List, Row, Segmented } from '../ios'
import { Keypad } from './Keypad'
import { REASON_TEXT } from './rules'
import { useCentral } from './store'
import './central.css'

/**
 * The phone's Central app (owner 2026-12-11: "an app Central on the phone with all the settings: on, off, the stops
 * on the map, the passwords"): the tracker's state, its keypad, its rules, the marked stops and its log. With the
 * central on, its settings ask the driver's password first, as a real tracker's.
 */
export function CentralApp() {
  const config = useCentral((s) => s.config)
  const run = useCentral((s) => s.run)
  const log = useCentral((s) => s.log)
  const set = useCentral((s) => s.setConfig)
  const [newPass, setNewPass] = useState('')
  const [newDuress, setNewDuress] = useState('')
  const [note, setNote] = useState<string | null>(null)
  const free = true

  const status = run.blocked
    ? `BLOQUEADO — ${run.reason ? REASON_TEXT[run.reason] : ''}`
    : run.countdown
      ? `Alerta: bloqueio em ${Math.ceil(run.countdown.left)} s`
      : config.enabled
        ? run.stop
          ? `Em parada (${run.stop})`
          : 'Em viagem'
        : 'Desligada'

  const step = (value: number, by: number, min: number, max: number) => Math.max(min, Math.min(max, value + by))

  return (
    <>
      <List header="Rastreador">
        <Row
          label="Estado"
          value={
            <span className={`cx-app-status${run.blocked ? ' blocked' : config.enabled ? ' on' : ''}`}>{status}</span>
          }
        />
        <Row label="Central ligada">
          <OnOff free={free} on={config.enabled} choose={(enabled) => set({ enabled })} />
        </Row>
      </List>

      {config.enabled && (
        <section className="cx-app-keypad">
          <Keypad />
        </section>
      )}

      <List
        header="Velocidade"
        footer="Passou do limite: bipe. Insistiu além da tolerância: aviso por voz e contagem. Depois do aviso não tem volta: ao fim da contagem o caminhão é bloqueado (corte de combustível), mesmo que a velocidade baixe."
      >
        <Row label="Regra de velocidade">
          <OnOff free={free} on={config.speedOn} choose={(speedOn) => set({ speedOn })} />
        </Row>
        <Row label="Limite">
          <Stepper
            free={free}
            value={config.speedLimit}
            unit="km/h"
            onChange={(by) => set({ speedLimit: step(config.speedLimit, by * 5, 30, 150) })}
          />
        </Row>
        <Row label="Bipe de aviso">
          <OnOff free={free} on={config.beepOn} choose={(beepOn) => set({ beepOn })} />
        </Row>
        <Row label="Tolerância">
          <Stepper
            free={free}
            value={config.tolerance}
            unit="s"
            onChange={(by) => set({ tolerance: step(config.tolerance, by * 5, 5, 120) })}
          />
        </Row>
        <Row label="Contagem até bloquear">
          <Stepper
            free={free}
            value={config.countdown}
            unit="s"
            onChange={(by) => set({ countdown: step(config.countdown, by * 15, 15, 120) })}
          />
        </Row>
      </List>

      <List
        header="Paradas e carreta"
        footer="Ao engatar a carreta o caminhão bloqueia até iniciar a viagem. Parado fora de um ponto marcado ou sem aviso, ou ao andar em parada sem solicitar retorno: bloqueio."
      >
        <Row label="Bloquear ao engatar carreta">
          <OnOff free={free} on={config.tripStartRuleOn} choose={(tripStartRuleOn) => set({ tripStartRuleOn })} />
        </Row>
        <Row label="Regra de parada">
          <OnOff free={free} on={config.stopRuleOn} choose={(stopRuleOn) => set({ stopRuleOn })} />
        </Row>
        <Row label="Parada sem aviso até">
          <Stepper
            free={free}
            value={config.stopMinutes}
            unit="min"
            onChange={(by) => {
              const delta = config.stopMinutes < 10 || (config.stopMinutes === 10 && by < 0) ? by : by * 5
              set({ stopMinutes: step(config.stopMinutes, delta, 1, 120) })
            }}
          />
        </Row>
        <Row label="Regra da carreta">
          <OnOff free={free} on={config.trailerRuleOn} choose={(trailerRuleOn) => set({ trailerRuleOn })} />
        </Row>
      </List>

      <List
        header="Pontos de parada"
        footer="Marque onde o caminhão pode parar (postos, pátios, casa): ali as regras de parada e da carreta não contam. Raio de 150 m."
      >
        {config.places.map((p) => (
          <Row key={p.id} label={p.name} detail={`x ${Math.round(p.x)} · z ${Math.round(p.z)}`}>
            <button
              type="button"
              className="cx-remove"
              disabled={!free}
              onClick={() => useCentral.getState().removePlace(p.id)}
            >
              Remover
            </button>
          </Row>
        ))}
        <Row
          label="Marcar parada aqui"
          onClick={() => {
            if (!free) return
            const ok = useCentral.getState().markPlace(`Ponto ${config.places.length + 1}`)
            setNote(ok ? null : 'Só com o jogo rodando.')
          }}
        />
      </List>

      <List header="Voz e som" footer="A voz funciona sem internet: falas gravadas do mod ou a voz do próprio Windows.">
        <Row label="Voz da central">
          <OnOff free={free} on={config.voiceOn} choose={(voiceOn) => set({ voiceOn })} />
        </Row>
        <Row label="Voz de aviso de velocidade">
          <OnOff free={free} on={config.speedVoiceOn} choose={(speedVoiceOn) => set({ speedVoiceOn })} />
        </Row>
        <Row label="Volume">
          <Segmented
            options={[
              ['0.4', 'Baixo'],
              ['0.8', 'Médio'],
              ['1', 'Alto'],
            ]}
            chosen={String(config.volume) as '0.4' | '0.8' | '1'}
            choose={(v) => set({ volume: Number(v) })}
          />
        </Row>
      </List>

      {free && (
        <List
          header="Senhas"
          footer="A senha de coação desbloqueia como a normal, mas fica registrada como coação no histórico."
        >
          <Row label={`Senha do motorista (atual ${config.password.replace(/./g, '•')})`}>
            <PinInput id="centralNewPass" value={newPass} placeholder="nova" onChange={setNewPass} />
          </Row>
          <Row label="Senha de coação">
            <PinInput id="centralNewDuress" value={newDuress} placeholder="nova" onChange={setNewDuress} />
          </Row>
          <Row
            label="Salvar senhas"
            onClick={() => {
              const patch: { password?: string; duress?: string } = {}
              if (newPass.length >= 4) patch.password = newPass
              if (newDuress.length >= 4) patch.duress = newDuress
              if ((patch.password ?? config.password) === (patch.duress ?? config.duress)) {
                setNote('As duas senhas precisam ser diferentes.')
                return
              }
              if (!patch.password && !patch.duress) {
                setNote('Use 4 a 8 números.')
                return
              }
              set(patch)
              useCentral.getState().addLog('Senhas alteradas')
              setNewPass('')
              setNewDuress('')
              setNote('Senhas salvas.')
            }}
          />
          {note && <Row label={note} />}
          {config.enabled && (
            <Row label="Testar bloqueio agora" onClick={() => useCentral.getState().blockNow('manual')} />
          )}
        </List>
      )}

      <List header="Histórico">
        {log.length === 0 && <Row label="Nada ainda." />}
        {log.slice(0, 30).map((e, i) => (
          <Row
            key={`${e.at}-${i}`}
            label={
              <span className="cx-log">
                <time>
                  {new Date(e.at).toLocaleString('pt-BR', {
                    day: '2-digit',
                    month: '2-digit',
                    hour: '2-digit',
                    minute: '2-digit',
                  })}
                </time>
                {e.text}
              </span>
            }
          />
        ))}
      </List>
    </>
  )
}

function Stepper({
  value,
  unit,
  free,
  onChange,
}: {
  value: number
  unit: string
  free: boolean
  onChange: (by: -1 | 1) => void
}) {
  return (
    <span className="cx-stepper">
      <button type="button" disabled={!free} onClick={() => onChange(-1)} aria-label="Menos">
        −
      </button>
      <b>
        {value} {unit}
      </b>
      <button type="button" disabled={!free} onClick={() => onChange(1)} aria-label="Mais">
        +
      </button>
    </span>
  )
}

function PinInput({
  id,
  value,
  placeholder,
  secret,
  onChange,
  onSubmit,
}: {
  id: string
  value: string
  placeholder: string
  secret?: boolean
  onChange: (next: string) => void
  onSubmit?: (typed: string) => void
}) {
  const ref = useRef({ value, onChange, onSubmit })
  ref.current = { value, onChange, onSubmit }
  useEffect(() => () => useKeyboard.getState().detach(id), [id])

  const attach = () => {
    if (!isInHost()) return
    useKeyboard.getState().attach(
      {
        id,
        returnKind: 'done',
        read: () => ref.current.value,
        write: (text) => ref.current.onChange(text.replace(/\D/g, '').slice(0, 8)),
        submit: () => ref.current.onSubmit?.(ref.current.value),
      },
      'pt',
    )
  }

  return (
    <input
      className="cx-input"
      type={secret ? 'password' : 'text'}
      inputMode="numeric"
      value={value}
      placeholder={placeholder}
      onFocus={attach}
      onClick={attach}
      onBlur={() => useKeyboard.getState().detach(id)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && onSubmit) {
          e.preventDefault()
          onSubmit(value)
        }
      }}
      onChange={(e) => onChange(e.target.value.replace(/\D/g, '').slice(0, 8))}
    />
  )
}

function OnOff({ on, free, choose }: { on: boolean; free: boolean; choose: (on: boolean) => void }) {
  return (
    <span className={free ? 'cx-onoff' : 'cx-onoff locked'}>
      <Segmented
        options={[
          ['on', 'Sim'],
          ['off', 'Não'],
        ]}
        chosen={on ? 'on' : 'off'}
        choose={(v) => free && choose(v === 'on')}
      />
    </span>
  )
}
