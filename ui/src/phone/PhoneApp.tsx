import { useEffect, useState, useSyncExternalStore } from 'react'
import { Dashboard } from '../cabin/dashboard/Dashboard'
import { useLook, useLookChanges } from '../cabin/state/hooks'
import { connectHost, useLive } from '../cabin/state/store'
import { type Language, languageOf } from '../cabin/state/strings'
import { followTimeZone } from '../cabin/state/timeZone'
import { PhonePanel } from './PhonePanel'
import { PhoneVolume } from './PhoneVolume'
import { connection } from './socket'

/**
 * The phone page (owner 2026-11-01), beside the truck's screen, not instead of it: held upright, the cab's
 * Dashboard (the map following the truck, what plays with its controls and volume, the delivery); held sideways,
 * the cab's whole panel (PhonePanel.tsx). From the same host messages the cab has (phone/socket.ts). Nothing of
 * the cab's own doing runs here (pausing with the game, the keybinds, one player at a time): the cab does it, once.
 */
export function PhoneApp({ connects }: { connects: boolean }) {
  useEffect(() => connectHost(), [])
  // The clock where the truck is, as the cab's.
  useEffect(() => followTimeZone(), [])
  const language = languageOf(useLive((state) => state.gameLanguage))
  useEffect(() => {
    document.documentElement.lang = language
  }, [language])
  // Dark or light as the cab is (the headlights, the time of day, or the player's choice), its colours the shell's.
  useLookChanges()
  const { appearance } = useLook()
  const connected = useConnected()
  const full = useFullScreen()
  const sideways = useSideways()
  const words = WORDS[language]

  if (sideways) {
    return (
      <main className={`phone phone-sideways appearance-${appearance}`}>
        <PhonePanel />
        {(!connects || !connected) && (
          <span className="phone-link phone-link-over">{!connects ? words.noKey : words.connecting}</span>
        )}
        <MultimediaFullscreenPrompt pt={language === 'pt'} />
      </main>
    )
  }

  return (
    <main className={`phone phone-upright shell appearance-${appearance}`}>
      <header className="phone-bar">
        <span className="phone-name">MaxDevMod</span>
        <span className={`phone-link${connected ? ' on' : ''}`}>
          {!connects ? words.noKey : connected ? words.connected : words.connecting}
        </span>
        <PhoneVolume label={words.volume} />
        {document.fullscreenEnabled && (
          <button
            type="button"
            className="phone-full"
            aria-label={full ? words.leaveFullScreen : words.fullScreen}
            onClick={() => void (full ? document.exitFullscreen() : goFullScreenAndRotate())}
          >
            <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden>
              <path
                d={full ? 'M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5' : 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5'}
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
              />
            </svg>
          </button>
        )}
      </header>
      <Dashboard />
      <MultimediaFullscreenPrompt pt={language === 'pt'} />
    </main>
  )
}

/** The page full screen, without the browser's bar, and rotated to landscape for the multimedia panel. */
async function goFullScreenAndRotate(): Promise<void> {
  const el = document.documentElement as HTMLElement & {
    webkitRequestFullscreen?: () => Promise<void> | void
  }
  try {
    if (el.requestFullscreen) {
      await el.requestFullscreen({ navigationUI: 'hide' })
    } else if (el.webkitRequestFullscreen) {
      await el.webkitRequestFullscreen()
    }
  } catch {
    // Ignore if browser blocks fullscreen.
  }
  try {
    const orientation = screen.orientation as ScreenOrientation & { lock?: (mode: string) => Promise<void> }
    await orientation?.lock?.('landscape')
  } catch {
    // Ignore if browser/device doesn't support orientation lock (e.g. desktop or iOS Safari).
  }
}

function MultimediaFullscreenPrompt({ pt }: { pt: boolean }) {
  const isStandalone =
    typeof window !== 'undefined' &&
    (window.matchMedia?.('(display-mode: standalone)').matches ||
      (navigator as unknown as { standalone?: boolean }).standalone === true)
  const [fs, setFs] = useState(
    () => typeof document !== 'undefined' && Boolean(document.fullscreenElement || isStandalone),
  )
  const [dismissed, setDismissed] = useState(false)

  useEffect(() => {
    const onChange = () => setFs(Boolean(document.fullscreenElement || isStandalone))
    document.addEventListener('fullscreenchange', onChange)
    document.addEventListener('webkitfullscreenchange', onChange)
    return () => {
      document.removeEventListener('fullscreenchange', onChange)
      document.removeEventListener('webkitfullscreenchange', onChange)
    }
  }, [isStandalone])

  if (fs || dismissed) return null

  const enter = () => {
    void goFullScreenAndRotate()
    setDismissed(true)
  }

  return (
    <div className="phone-fs-overlay" role="dialog" aria-modal="true">
      <button type="button" className="phone-fs-btn" onClick={enter}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
        </svg>
        <strong>{pt ? 'Tela cheia + Girar' : 'Fullscreen + Rotate'}</strong>
        <span>{pt ? 'Toque para abrir a multimídia 100% na horizontal' : 'Tap to open 100% landscape fullscreen'}</span>
      </button>
      <button type="button" className="phone-fs-skip" onClick={() => setDismissed(true)}>
        {pt ? 'Continuar no navegador' : 'Continue in browser'}
      </button>
    </div>
  )
}

/** Whether the page is full screen now. */
function useFullScreen(): boolean {
  const [full, setFull] = useState(() => document.fullscreenElement !== null)
  useEffect(() => {
    const follow = () => setFull(document.fullscreenElement !== null)
    document.addEventListener('fullscreenchange', follow)
    document.addEventListener('webkitfullscreenchange', follow)
    return () => {
      document.removeEventListener('fullscreenchange', follow)
      document.removeEventListener('webkitfullscreenchange', follow)
    }
  }, [])
  return full
}

/** Whether the phone is held sideways (wider than tall). */
function useSideways(): boolean {
  return useSyncExternalStore(
    (changed) => {
      const query = window.matchMedia('(orientation: landscape)')
      query.addEventListener('change', changed)
      return () => query.removeEventListener('change', changed)
    },
    () => window.matchMedia('(orientation: landscape)').matches,
  )
}

/** Whether the phone is connected to the PC now. */
function useConnected(): boolean {
  return useSyncExternalStore(
    (changed) => {
      connection.listeners.add(changed)
      return () => {
        connection.listeners.delete(changed)
      }
    },
    () => connection.connected,
  )
}

interface Words {
  connected: string
  connecting: string
  noKey: string
  volume: string
  fullScreen: string
  leaveFullScreen: string
}

const WORDS: Record<Language, Words> = {
  en: {
    connected: 'Connected to your PC',
    connecting: 'Connecting to your PC…',
    noKey: 'Scan the QR code in MaxDevMod on your PC',
    volume: 'Volume',
    fullScreen: 'Full screen',
    leaveFullScreen: 'Leave full screen',
  },
  pt: {
    connected: 'Conectado ao seu PC',
    connecting: 'Conectando ao seu PC…',
    noKey: 'Escaneie o QR Code no MaxDevMod do seu PC',
    volume: 'Volume',
    fullScreen: 'Tela cheia',
    leaveFullScreen: 'Sair da tela cheia',
  },
  tr: {
    connected: 'Bilgisayarınıza bağlı',
    connecting: 'Bilgisayarınıza bağlanıyor…',
    noKey: 'Bilgisayarınızdaki MaxDevMod’de QR kodu okutun',
    volume: 'Ses',
    fullScreen: 'Tam ekran',
    leaveFullScreen: 'Tam ekrandan çık',
  },
}
