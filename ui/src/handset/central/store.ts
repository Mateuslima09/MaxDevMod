import { useEffect } from 'react'
import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import { setCentralRelayListeners, useLive } from '../../cabin/state/store'
import { postToHost } from '../../shared/host'
import { speedKmh } from '../../shared/format'
import { useBackpack } from '../backpack/store'
import {
  block,
  type CentralConfig,
  type CentralRun,
  checkPassword,
  DEFAULT_CONFIG,
  type Effect,
  IDLE_RUN,
  type Reason,
  REASON_TEXT,
  step,
  type UnlockResult,
} from './rules'
import { beep, say } from './sound'

/**
 * The Central de rastreamento (owner 2026-12-11): its settings, its state and its log, kept in the phone's storage
 * (a blocked truck stays blocked after the game is closed, as a real tracker's), and the rules run here, in the phone
 * in the game (`useCentralEngine`). The block itself the plugin does (crates/plugin central.rs): it's told with the
 * `centralBlock` message.
 */

export interface LogEntry {
  at: number
  text: string
}

interface CentralStore {
  config: CentralConfig
  run: CentralRun
  log: LogEntry[]
  /** Wrong passwords in a row, and till when the keypad is locked (ms). */
  tries: number
  lockedUntil: number
  setConfig: (patch: Partial<CentralConfig>) => void
  apply: (effects: Effect[]) => void
  /** `quiet`: no voice (the phone's line says it). */
  unlock: (code: string, quiet?: boolean) => UnlockResult | 'locked'
  blockNow: (reason: Reason) => void
  /** A macro's stop informed (null: back on the road), and the central's answer to say (its own phrase if none). */
  setStop: (name: string | null, answer?: string, quiet?: boolean) => void
  markPlace: (name: string) => boolean
  removePlace: (id: string) => void
  addLog: (text: string) => void
}

const MAX_LOG = 80
let isRemoteClient = false

function sendRemoteCmd(cmd: string, payload?: unknown) {
  if (isRemoteClient) postToHost({ type: 'centralCmd', cmd, payload })
}

function play(effects: Effect[], cfg: CentralConfig) {
  for (const e of effects) {
    if (e.kind === 'beep') beep(cfg.volume, e.urgent)
    if (e.kind === 'say') say(e.phrase, cfg.volume, cfg.voiceOn)
  }
}

export const useCentral = create<CentralStore>()(
  persist(
    (set, get) => ({
      config: DEFAULT_CONFIG,
      run: IDLE_RUN,
      log: [],
      tries: 0,
      lockedUntil: 0,
      setConfig: (patch) => {
        const was = get().config.enabled
        set({ config: { ...get().config, ...patch } })
        if (patch.enabled !== undefined && patch.enabled !== was) {
          get().addLog(patch.enabled ? 'Central ativada' : 'Central desativada')
          if (patch.enabled) say({ key: 'ativada' }, get().config.volume, get().config.voiceOn)
        }
        sendRemoteCmd('setConfig', patch)
      },
      apply: (effects) => {
        const texts = effects.flatMap((e) => (e.kind === 'log' ? [e.text] : []))
        if (texts.length) {
          const at = Date.now()
          set({ log: [...texts.reverse().map((text) => ({ at, text })), ...get().log].slice(0, MAX_LOG) })
        }
        play(effects, get().config)
      },
      unlock: (code, quiet) => {
        const s = get()
        const said = (fx: Effect[]) => (quiet ? fx.filter((f) => f.kind !== 'say') : fx)
        if (Date.now() < s.lockedUntil) return 'locked'
        const result = checkPassword(s.config, code)
        if (result === 'wrong') {
          const tries = s.tries + 1
          set({ tries, lockedUntil: tries >= 3 ? Date.now() + 60_000 : 0 })
          s.apply(
            said([
              { kind: 'say', phrase: { key: 'senha_errada' } },
              {
                kind: 'log',
                text: tries >= 3 ? 'Senha incorreta 3 vezes: teclado travado por 60s' : 'Senha incorreta',
              },
            ]),
          )
          if (tries >= 3) set({ tries: 0 })
          return result
        }
        const wasBlocked = s.run.blocked
        const clearStop = s.run.reason === 'retorno_viagem' ? null : s.run.stop
        set({
          tries: 0,
          run: {
            ...s.run,
            blocked: false,
            reason: null,
            countdown: null,
            stop: clearStop,
            stopDist: 0,
            over: 0,
            under: 0,
            still: 0,
          },
        })
        s.apply(
          said([
            ...(wasBlocked ? [{ kind: 'say' as const, phrase: { key: 'desbloqueado' as const } }] : []),
            {
              kind: 'log',
              text:
                result === 'duress'
                  ? 'Desbloqueio com SENHA DE COAÇÃO (central avisada)'
                  : wasBlocked
                    ? 'Desbloqueado com a senha do motorista'
                    : 'Senha conferida',
            },
          ]),
        )
        sendRemoteCmd('unlock', { code, quiet })
        return result
      },
      blockNow: (reason) => {
        const run = { ...get().run }
        const fx = block(run, reason)
        set({ run })
        get().apply(reason === 'panico' ? [{ kind: 'say', phrase: { key: 'panico' } }, ...fx.slice(1)] : fx)
        sendRemoteCmd('blockNow', { reason })
      },
      setStop: (name, answer, quiet) => {
        const s = get()
        const releaseTripStart = name === null && s.run.blocked && s.run.reason === 'inicio_viagem'
        set({
          run: {
            ...s.run,
            stop: name,
            stopDist: 0,
            still: 0,
            moving: 0,
            ...(releaseTripStart ? { blocked: false, reason: null, countdown: null } : {}),
          },
        })
        const fx: Effect[] = [
          answer
            ? { kind: 'say', phrase: { key: 'resposta', text: answer } }
            : { kind: 'say', phrase: { key: name ? 'parada_liberada' : 'boa_viagem' } },
          {
            kind: 'log',
            text: name
              ? `Parada informada: ${name}`
              : releaseTripStart
                ? 'Viagem iniciada: caminhão desbloqueado'
                : 'Viagem iniciada',
          },
          ...(answer ? [{ kind: 'log' as const, text: `Central: ${answer}` }] : []),
        ]
        s.apply(quiet ? fx.filter((f) => f.kind !== 'say') : fx)
        sendRemoteCmd('setStop', { name, answer, quiet })
      },
      markPlace: (name) => {
        if (isRemoteClient) {
          sendRemoteCmd('markPlace', { name })
          return true
        }
        const t = useLive.getState().telemetry
        if (!t) return false
        const id = `p${Date.now().toString(36)}`
        const places = [...get().config.places, { id, name, x: t.x, z: t.z, radius: 150 }]
        set({ config: { ...get().config, places } })
        get().addLog(`Ponto de parada marcado: ${name}`)
        return true
      },
      removePlace: (id) => {
        set({ config: { ...get().config, places: get().config.places.filter((p) => p.id !== id) } })
        sendRemoteCmd('removePlace', { id })
      },
      addLog: (text) => {
        set({ log: [{ at: Date.now(), text }, ...get().log].slice(0, MAX_LOG) })
        sendRemoteCmd('addLog', { text })
      },
    }),
    {
      name: 'maxdev.central',
      version: 1,
      storage: createJSONStorage(() => localStorage),
      partialize: (s) => ({
        config: s.config,
        run: { ...IDLE_RUN, blocked: s.run.blocked, reason: s.run.reason, stop: s.run.stop },
        log: s.log,
        // A keypad locked by wrong passwords stays locked if the game is closed meanwhile.
        tries: s.tries,
        lockedUntil: s.lockedUntil,
      }),
      merge: (stored, current) => {
        const s = (stored ?? {}) as Partial<CentralStore>
        return {
          ...current,
          config: { ...DEFAULT_CONFIG, ...(s.config ?? {}) },
          run: { ...IDLE_RUN, ...(s.run ?? {}) },
          log: Array.isArray(s.log) ? s.log.slice(0, MAX_LOG) : [],
          tries: typeof s.tries === 'number' ? s.tries : 0,
          lockedUntil: typeof s.lockedUntil === 'number' ? s.lockedUntil : 0,
        }
      },
    },
  ),
)

export { REASON_TEXT }

const TICK_MS = 250
const RESEND_MS = 3000

/**
 * Runs the Central in the phone in the game (`on`: not the remote phone): its rules each quarter second on the
 * telemetry, the keypad item in the backpack while it's on, and the block told to the plugin on each change and
 * every few seconds (the host started after the page, or restarted).
 */
export function useCentralEngine(on: boolean) {
  useEffect(() => {
    isRemoteClient = !on
    if (!on) {
      // Remote QR phone: receive authoritative state from PC and request an immediate sync.
      let synced = false
      setCentralRelayListeners(
        (raw) => {
          const s = raw as Partial<CentralStore> | null
          if (!s || !s.config || !s.run) return
          synced = true
          useCentral.setState({
            config: { ...DEFAULT_CONFIG, ...s.config },
            run: { ...IDLE_RUN, ...s.run },
            log: Array.isArray(s.log) ? s.log.slice(0, MAX_LOG) : [],
            tries: typeof s.tries === 'number' ? s.tries : 0,
            lockedUntil: typeof s.lockedUntil === 'number' ? s.lockedUntil : 0,
          })
        },
        null,
      )
      postToHost({ type: 'centralCmd', cmd: 'syncReq' })
      const reqId = window.setInterval(() => {
        if (!synced) postToHost({ type: 'centralCmd', cmd: 'syncReq' })
      }, 2500)
      return () => {
        window.clearInterval(reqId)
        setCentralRelayListeners(null, null)
      }
    }

    // In-game PC handset: authoritative engine + broadcast state to remote QR phones.
    const broadcastSync = () => {
      const s = useCentral.getState()
      postToHost({
        type: 'centralSync',
        state: {
          config: s.config,
          run: s.run,
          log: s.log,
          tries: s.tries,
          lockedUntil: s.lockedUntil,
        },
      })
    }
    let lastSyncKey = ''
    const maybeBroadcast = (force = false) => {
      const s = useCentral.getState()
      const key = JSON.stringify([
        s.config,
        s.run.blocked,
        s.run.reason,
        s.run.stop,
        s.run.countdown ? Math.ceil(s.run.countdown.left) : null,
        s.log.length,
        s.log[0]?.at ?? 0,
        s.tries,
        s.lockedUntil,
      ])
      if (force || key !== lastSyncKey) {
        lastSyncKey = key
        broadcastSync()
      }
    }
    const unsub = useCentral.subscribe(() => maybeBroadcast(false))
    setCentralRelayListeners(null, (cmd, payload) => {
      const c = useCentral.getState()
      const p = (payload ?? {}) as Record<string, unknown>
      if (cmd === 'syncReq') {
        maybeBroadcast(true)
      } else if (cmd === 'unlock' && typeof p.code === 'string') {
        c.unlock(p.code, true)
        maybeBroadcast(true)
      } else if (cmd === 'setStop') {
        const name = typeof p.name === 'string' ? p.name : null
        const answer = typeof p.answer === 'string' ? p.answer : undefined
        c.setStop(name, answer, true)
        maybeBroadcast(true)
      } else if (cmd === 'setConfig' && payload && typeof payload === 'object') {
        c.setConfig(payload as Partial<CentralConfig>)
        maybeBroadcast(true)
      } else if (cmd === 'blockNow' && typeof p.reason === 'string') {
        c.blockNow(p.reason as Reason)
        maybeBroadcast(true)
      } else if (cmd === 'markPlace' && typeof p.name === 'string') {
        c.markPlace(p.name)
        maybeBroadcast(true)
      } else if (cmd === 'removePlace' && typeof p.id === 'string') {
        c.removePlace(p.id)
        maybeBroadcast(true)
      } else if (cmd === 'addLog' && typeof p.text === 'string') {
        c.addLog(p.text)
        maybeBroadcast(true)
      }
    })
    maybeBroadcast(true)

    let last = performance.now()
    let sent: boolean | null = null
    let sentAt = 0
    let syncAt = 0
    const id = window.setInterval(() => {
      const now = performance.now()
      const dt = Math.min(1, (now - last) / 1000)
      last = now
      const central = useCentral.getState()
      const t = useLive.getState().telemetry
      if (t && !t.paused) {
        const { run, effects } = step(
          central.run,
          central.config,
          { kmh: speedKmh(t.speed), x: t.x, z: t.z, trailerConnected: t.trailerConnected },
          dt,
        )
        useCentral.setState({ run })
        if (effects.length) central.apply(effects)
      }
      const blocked = central.config.enabled && useCentral.getState().run.blocked
      if (blocked !== sent || now - sentAt > RESEND_MS) {
        postToHost({ type: 'centralBlock', on: blocked })
        sent = blocked
        sentAt = now
      }
      if (now - syncAt > 2000) {
        maybeBroadcast(false)
        syncAt = now
      }
      // The keypad in the backpack while the central is on.
      if (central.config.enabled) {
        const bp = useBackpack.getState()
        const owned =
          bp.backpack.some((e) => e.id === 'tecladoCentral') || bp.cabin.some((e) => e.id === 'tecladoCentral')
        if (!owned) bp.giveItem('tecladoCentral')
      }
    }, TICK_MS)
    return () => {
      window.clearInterval(id)
      unsub()
      setCentralRelayListeners(null, null)
    }
  }, [on])
}
