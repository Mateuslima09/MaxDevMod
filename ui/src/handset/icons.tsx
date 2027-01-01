import type { ReactNode } from 'react'

/** The phone's apps (HandsetApp.tsx). */
export type AppId =
  | 'maps'
  | 'music'
  | 'youtubeMusic'
  | 'spotify'
  | 'commands'
  | 'freight'
  | 'truck'
  | 'settings'
  | 'nupay'
  | 'services'
  | 'character'
  | 'tiktok'
  | 'suspension'
  | 'camera'
  | 'floatScreen'
  | 'airHose'
  | 'radioPx'
  | 'brakes'
  | 'gears'
  | 'needs'
  | 'fuel'
  | 'hotel'
  | 'lights'
  | 'jobMarket'
  | 'garage'
  | 'youtube'
  | 'photoCamera'
  | 'gallery'
  | 'cnh'
  | 'central'
  | 'phone'

/**
 * The apps that are the cab's too: their real icons (owner 2026-11-03: "the apps' real logos"), the cab's light
 * set drawn once into plain images (public/icons/phone, 180 px): drawn from their SVGs, with their blurred
 * shadows, a phone's browser stalled on them (the owner's: its dock and Settings' icon never came).
 */
const REAL: Partial<Record<AppId, string>> = {
  maps: 'maps',
  music: 'music',
  youtubeMusic: 'youtube-music',
  spotify: 'spotify',
  settings: 'settings',
}

/** An app's icon as iOS draws them (`small`: a list row's): its real one, or for the phone's own apps a rounded
 * square of its colours, its glyph in white. */
export function AppIcon({ id, small = false }: { id: AppId; small?: boolean }) {
  const file = REAL[id]
  return file ? (
    <RealIcon file={file} small={small} />
  ) : (
    <span className={`ios-icon ios-icon-${id}${small ? ' small' : ''}`} aria-hidden>
      <svg viewBox="0 0 24 24">{GLYPHS[id]}</svg>
    </span>
  )
}

/** A real icon in its colours, as the apps' own, whatever the phone's look. */
function RealIcon({ file, small }: { file: string; small: boolean }) {
  const src = `/icons/phone/${file}.png`
  return (
    <span className={`ios-icon ios-icon-real${small ? ' small' : ''}`} aria-hidden>
      <img src={src} alt="" draggable={false} />
    </span>
  )
}

/** A small rounded square with a glyph, as iOS Settings' rows have (`tone`: its colour). */
export function RowIcon({ tone, children }: { tone: string; children: ReactNode }) {
  return (
    <span className="ios-row-icon" style={{ background: tone }} aria-hidden>
      <svg viewBox="0 0 24 24">{children}</svg>
    </span>
  )
}

const STROKE = {
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 2,
  strokeLinecap: 'round',
  strokeLinejoin: 'round',
} as const

const GLYPHS: Record<AppId, ReactNode> = {
  // YouTube: iconic red play pill with centered white triangle.
  youtube: (
    <>
      <rect x="2.2" y="5.2" width="19.6" height="13.6" rx="4.2" fill="#ff0000" />
      <path d="M10 8.8 15.8 12 10 15.2Z" fill="#ffffff" />
    </>
  ),
  // CNH Digital: Brazilian driver's license card with yellow band, portrait and lines.
  cnh: (
    <>
      <rect x="3" y="5.2" width="18" height="13.6" rx="2.4" fill="none" stroke="#ffffff" strokeWidth={1.7} />
      <rect x="3.8" y="8.4" width="16.4" height="1.4" fill="#fde047" />
      <rect x="5.4" y="11.2" width="4.4" height="5.4" rx="0.8" fill="#ffffff" />
      <path d="M11.6 12.2h6.6M11.6 14.6h5.2M11.6 16.8h3.6" {...STROKE} stroke="#ffffff" strokeWidth={1.6} />
    </>
  ),
  // Bolsa de Fretes / Job Market: a shipping manifest clipboard with an active route arrow.
  jobMarket: (
    <>
      <rect x="4.5" y="4" width="15" height="17" rx="2.5" fill="none" stroke="#ffffff" strokeWidth={1.8} />
      <rect x="8.5" y="2.2" width="7" height="3.2" rx="1.2" fill="#ffffff" />
      <path d="M8 10h8M8 13.5h5.5" {...STROKE} stroke="#ffffff" strokeWidth={1.8} />
      <path d="M13.5 17h4.5m0 0-1.8-1.8M18 17l-1.8 1.8" {...STROKE} stroke="#a7f3d0" strokeWidth={1.8} />
    </>
  ),
  // Minha Empresa / Garagem: sleek modern garage building with bay doors and roof accent.
  garage: (
    <>
      <path d="M3 10.2 12 4l9 6.2V20H3Z" fill="none" stroke="#ffffff" strokeWidth={1.8} strokeLinejoin="round" />
      <rect x="7" y="12.5" width="10" height="7.5" rx="1.2" fill="none" stroke="#ffd60a" strokeWidth={1.7} />
      <path d="M7 15.3h10M7 17.8h10" {...STROKE} stroke="#ffd60a" strokeWidth={1.5} />
    </>
  ),
  // The reversing camera (owner 2026-11-20: "make an app for it"): a camera, and the reverse arrow under it.
  // MaxDevMod's floating screen in the cab (owner 2026-11-20): a screen on a stand, its picture in red.
  // The brakes (owner 2026-11-21): a disc, red hot, its caliper over it.
  brakes: (
    <>
      <circle cx="12" cy="12" r="8.5" fill="#ff453a" />
      <circle cx="12" cy="12" r="3" fill="#ffffff" />
      <path d="M17 3.5a9.5 9.5 0 0 1 4 5l-3 1.4a6.5 6.5 0 0 0-2.6-3.4Z" fill="#ffffff" />
    </>
  ),
  // Câmbio (Gear HUD): classic H-pattern truck shifter gate with highlighted knob.
  gears: (
    <>
      <path d="M6.5 5.5v13M12 5.5v13M17.5 5.5v6.5H6.5" {...STROKE} stroke="#ffffff" strokeWidth={2.1} />
      <circle cx="6.5" cy="5.5" r="1.4" fill="#ffffff" />
      <circle cx="12" cy="5.5" r="1.4" fill="#ffffff" />
      <circle cx="17.5" cy="5.5" r="2.1" fill="#30d158" />
      <circle cx="6.5" cy="18.5" r="1.4" fill="#ffffff" />
      <circle cx="12" cy="18.5" r="1.4" fill="#ffffff" />
    </>
  ),
  // Vida do Motorista (owner 2026-12-28): a ring, half full, round a fork and a knife.
  needs: (
    <>
      <circle cx="12" cy="12" r="9" fill="none" stroke="#ffffff" strokeOpacity={0.25} strokeWidth={2.4} />
      <path d="M12 3a9 9 0 1 1-8.5 6" {...STROKE} stroke="#ffb320" strokeWidth={2.4} />
      <path d="M8.5 7.5v2.300a1.5 1.5 0 0 0 3 0V7.5M10 11.5v5M15 16.5v-9c-1.300.8-1.700 2.700-1.700 5H15" {...STROKE} stroke="#ffffff" strokeWidth={1.5} />
    </>
  ),
  // Abastecimento (owner 2026-12-30): a pump and its hose.
  fuel: (
    <>
      <path d="M5 20V6a2 2 0 0 1 2-2h5a2 2 0 0 1 2 2v14M3.500 20h12" {...STROKE} stroke="#ffffff" strokeWidth={2} />
      <path d="M7.500 7.500h4v3.500h-4Z" fill="#ffffff" />
      <path d="M14 12.500h1.500a1.500 1.500 0 0 1 1.500 1.500v2.500a1.500 1.500 0 0 0 3 0V9l-3-3" {...STROKE} stroke="#ffd9b8" strokeWidth={1.8} />
    </>
  ),
  // Hotel: a bed under the moon.
  hotel: (
    <>
      <path d="M4 8v11M4 16.500h16V19M20 16.500V14a2.500 2.500 0 0 0-2.500-2.500H11v5" {...STROKE} stroke="#ffffff" strokeWidth={2} />
      <circle cx="7.500" cy="13" r="1.700" fill="#ffffff" />
      <path d="M17.500 3.500a3 3 0 1 0 2.700 4.300 3.400 3.400 0 0 1-2.700-4.300Z" fill="#ffd98a" />
    </>
  ),
  // Faróis (Headlights): glowing automotive headlight dome + 3 high/low beam light rays.
  lights: (
    <>
      <path
        d="M12.5 6.2c-4.3 0-7.5 2.5-7.5 5.8s3.2 5.8 7.5 5.8c1.1 0 1.8-.8 1.8-1.8V8c0-1-.7-1.8-1.8-1.8Z"
        fill="#ffffff"
      />
      <path d="M16.8 8.2 21 6.8M17.2 12h4.2M16.8 15.8 21 17.2" {...STROKE} stroke="#ffe066" strokeWidth={2.1} />
    </>
  ),
  floatScreen: (
    <>
      <rect x="3" y="4.5" width="18" height="11" rx="2" fill="none" stroke="#ffffff" strokeWidth={1.8} />
      <rect x="5.5" y="7" width="13" height="6" rx="1" fill="#ff453a" />
      <path d="M12 15.5v3.5M8 19.5h8" {...STROKE} stroke="#ffffff" strokeWidth={1.8} />
    </>
  ),
  airHose: (
    <>
      <path d="M5 18c1.5-2.5 3.5-2.5 5 0s3.5 2.5 5 0" {...STROKE} stroke="#93c5fd" strokeWidth={2.0} />
      <path d="M8 14.5 9.5 8.5h6.5l3 1" {...STROKE} stroke="#ffffff" strokeWidth={2.0} />
      <path d="M19.5 7.5 21.5 6.8M19.8 9.8h2.2M19.5 12 21.5 12.7" {...STROKE} stroke="#7dd3fc" strokeWidth={1.5} />
    </>
  ),
  // The PX radio (owner 2026-12-22): its box, display and knob, and the aerial.
  radioPx: (
    <>
      <path d="M7 9.5 15.5 4" {...STROKE} stroke="#ffffff" strokeWidth={1.8} />
      <rect x="3" y="9.5" width="18" height="10" rx="2" fill="none" stroke="#ffffff" strokeWidth={1.8} />
      <rect x="5.6" y="12.2" width="8" height="4.6" rx="0.8" fill="#ff6a2b" />
      <circle cx="17.3" cy="14.5" r="1.7" fill="#ffffff" />
    </>
  ),
  // The phone's Câmera (owner 2026-12-06): a camera, its lens and flash.
  photoCamera: (
    <>
      <path
        d="M3.5 8.5a2 2 0 0 1 2-2h2.2L9.3 4.5h5.4l1.6 2h2.2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z"
        fill="none"
        stroke="#3a3a3c"
        strokeWidth={1.8}
        strokeLinejoin="round"
      />
      <circle cx="12" cy="13" r="3.6" fill="none" stroke="#3a3a3c" strokeWidth={1.8} />
      <circle cx="17.4" cy="9.4" r="0.9" fill="#3a3a3c" />
    </>
  ),
  // The phone's Fotos (owner 2026-12-06): a flower of colours, as a gallery's.
  gallery: (
    <>
      <ellipse cx="12" cy="6.6" rx="2.4" ry="3.6" fill="#ff9f0a" />
      <ellipse cx="12" cy="17.4" rx="2.4" ry="3.6" fill="#0a84ff" />
      <ellipse cx="6.6" cy="12" rx="3.6" ry="2.4" fill="#30d158" />
      <ellipse cx="17.4" cy="12" rx="3.6" ry="2.4" fill="#ff375f" />
      <ellipse cx="8.2" cy="8.2" rx="2.4" ry="3.6" transform="rotate(-45 8.2 8.2)" fill="#ffd60a" opacity="0.9" />
      <ellipse cx="15.8" cy="15.8" rx="2.4" ry="3.6" transform="rotate(-45 15.8 15.8)" fill="#5e5ce6" opacity="0.9" />
      <ellipse cx="15.8" cy="8.2" rx="2.4" ry="3.6" transform="rotate(45 15.8 8.2)" fill="#ff453a" opacity="0.9" />
      <ellipse cx="8.2" cy="15.8" rx="2.4" ry="3.6" transform="rotate(45 8.2 15.8)" fill="#64d2ff" opacity="0.9" />
    </>
  ),
  camera: (
    <>
      <rect x="3" y="5.5" width="13" height="9" rx="2" fill="none" stroke="#ffffff" strokeWidth={1.8} />
      <path d="M16 8.5 21 6v8l-5-2.5Z" fill="#ffffff" />
      <circle cx="9.5" cy="10" r="2.2" fill="#ffd60a" />
      <path d="M17 19.5H7m0 0 2.5-2.3M7 19.5l2.5 2.3" {...STROKE} stroke="#ffd60a" strokeWidth={1.8} />
    </>
  ),
  // A coilover (owner 2026-11-19: "a real suspension, with the spring red"): the shock in grey, its spring around it
  // in red, the coils behind it darker.
  suspension: (
    <>
      <circle cx="12" cy="2.9" r="1.5" fill="none" stroke="#d1d1d6" strokeWidth={1.2} />
      <circle cx="12" cy="21.1" r="1.5" fill="none" stroke="#d1d1d6" strokeWidth={1.2} />
      <rect x="11.2" y="4.2" width="1.6" height="7" fill="#e5e5ea" />
      <rect x="9.7" y="10.4" width="4.6" height="9.4" rx="1.1" fill="#8e8e93" />
      <path
        d="M16.5 7.95 7.5 9.3M16.5 10.65 7.5 12M16.5 13.35 7.5 14.7M16.5 16.05 7.5 17.4"
        {...STROKE}
        stroke="#a3171f"
        strokeWidth={1.5}
      />
      <path
        d="M7.5 6.6 16.5 7.95M7.5 9.3 16.5 10.65M7.5 12 16.5 13.35M7.5 14.7 16.5 16.05"
        {...STROKE}
        stroke="#ff3b30"
        strokeWidth={1.7}
      />
      <rect x="6.2" y="4.6" width="11.6" height="1.5" rx="0.6" fill="#d1d1d6" />
      <rect x="6.2" y="17.8" width="11.6" height="1.5" rx="0.6" fill="#d1d1d6" />
    </>
  ),
  tiktok: (
    <path d="M19.3 6.4a4.8 4.8 0 0 1-3.5-4v-.4h-3.4v13.7a2.9 2.9 0 1 1-3.9-2.7c.3 0 .7.1 1 .2v-3.5a6.4 6.4 0 0 0-1-.1 6.3 6.3 0 0 0-6.3 6.3c0 3.5 2.8 6.3 6.3 6.3a6.3 6.3 0 0 0 6.3-6.3V9a8.2 8.2 0 0 0 4.8 1.5V7a4.8 4.8 0 0 1-.3-.6Z" />
  ),
  character: (
    <>
      <circle cx="12" cy="7.5" r="3.5" />
      <path d="M5 20.5c.6-4.2 3.3-6.8 7-6.8s6.4 2.6 7 6.8Z" />
    </>
  ),
  // The tracker's terminal in small (owner 2026-12-12: "make it better"): its grey face, the green screen with the
  // MAXDEV signal, and its keys (OK, cancel, the numbers).
  central: (
    <g transform="translate(12 12) scale(1.3) translate(-12 -12)">
      <rect x="3" y="3.6" width="18" height="16.8" rx="3.4" fill="#d3d6db" />
      <rect x="4.7" y="5.3" width="14.6" height="6.4" rx="1.1" fill="#9db86a" stroke="#1f2328" strokeWidth="0.7" />
      <rect x="6.2" y="7" width="6.6" height="1.1" rx="0.3" fill="#1f2a14" />
      <rect x="6.2" y="9" width="4.4" height="1.1" rx="0.3" fill="#1f2a14" />
      <path
        d="M14.6 10.2a3.4 3.4 0 0 1 3.4-3.4M15.9 10.2a2.1 2.1 0 0 1 2.1-2.1"
        fill="none"
        stroke="#e4002b"
        strokeWidth="0.95"
        strokeLinecap="round"
      />
      <circle cx="18" cy="10.2" r="0.75" fill="#1d2a44" />
      <rect x="4.7" y="13.2" width="4.3" height="2.7" rx="0.8" fill="#e2342f" />
      <rect x="9.85" y="13.2" width="4.3" height="2.7" rx="0.8" fill="#22a447" />
      <rect x="15" y="13.2" width="4.3" height="2.7" rx="0.8" fill="#3b3e44" />
      <rect x="4.7" y="16.6" width="4.3" height="2.2" rx="0.7" fill="#3b3e44" />
      <rect x="9.85" y="16.6" width="4.3" height="2.2" rx="0.7" fill="#3b3e44" />
      <rect x="15" y="16.6" width="4.3" height="2.2" rx="0.7" fill="#3b3e44" />
    </g>
  ),
  // A real phone's: the white handset on green (owner 2026-12-12).
  phone: (
    <path
      fill="#fff"
      stroke="none"
      d="M7.2 10.9a13.6 13.6 0 0 0 5.9 5.9l2-2a.9.9 0 0 1 .92-.22 10.3 10.3 0 0 0 3.2.51.9.9 0 0 1 .9.9v3.2a.9.9 0 0 1-.9.9A15.3 15.3 0 0 1 3.9 4.7a.9.9 0 0 1 .9-.9H8a.9.9 0 0 1 .9.9c0 1.12.18 2.2.51 3.2a.9.9 0 0 1-.22.92Z"
    />
  ),
  services: <path d="M14.7 6.3a4 4 0 0 0-5.4 5l-6 6a1.4 1.4 0 0 0 2 2l6-6a4 4 0 0 0 5-5.4l-2.6 2.6-2-.6-.6-2Z" />,
  nupay: (
    <>
      <rect x="2.5" y="5.5" width="19" height="13" rx="3" {...STROKE} />
      <path d="M2.5 10h19" {...STROKE} />
      <path d="M6 14.5h4" {...STROKE} />
    </>
  ),
  maps: (
    <>
      <path d="M3 6.5 9 4l6 2.5L21 4v13.5L15 20l-6-2.5-6 2.5Z" {...STROKE} strokeWidth={1.6} opacity={0.55} />
      <path d="M12 6.5 16.5 17 12 14.6 7.5 17Z" />
    </>
  ),
  music: (
    <>
      <path d="M9 17.5V5.5l11-2v12" {...STROKE} />
      <circle cx="6.5" cy="17.5" r="2.7" />
      <circle cx="17.5" cy="15.5" r="2.7" />
    </>
  ),
  youtubeMusic: (
    <>
      <circle cx="12" cy="12" r="8.2" {...STROKE} strokeWidth={1.8} />
      <path d="M10 8.6v6.8l5.8-3.4Z" />
    </>
  ),
  spotify: (
    <path
      d="M5 9.2c4.5-1.4 9.5-1 13.5 1.2M6 12.8c3.8-1.1 7.8-.7 11 1M7.2 16.2c3-.8 6-.5 8.6.8"
      {...STROKE}
      strokeWidth={2.2}
    />
  ),
  commands: (
    <>
      <rect x="3.5" y="3.5" width="7.5" height="7.5" rx="2.2" />
      <rect x="13" y="3.5" width="7.5" height="7.5" rx="3.75" opacity={0.75} />
      <rect x="3.5" y="13" width="7.5" height="7.5" rx="3.75" opacity={0.75} />
      <rect x="13" y="13" width="7.5" height="7.5" rx="2.2" />
    </>
  ),
  freight: (
    <>
      <path d="M3.5 7.5 12 3.5l8.5 4v9L12 20.5l-8.5-4Z" {...STROKE} />
      <path d="M3.5 7.5 12 11.5l8.5-4M12 11.5v9" {...STROKE} />
    </>
  ),
  truck: (
    <>
      <path d="M2.5 6.5h11v9h-11ZM13.5 9h4l3 3.5v3h-7Z" />
      <circle cx="6.5" cy="17" r="2" stroke="currentColor" strokeWidth={1.5} fill="#1c7ed6" />
      <circle cx="17" cy="17" r="2" stroke="currentColor" strokeWidth={1.5} fill="#1c7ed6" />
    </>
  ),
  settings: (
    <path
      d="M12 8.6a3.4 3.4 0 1 0 0 6.8 3.4 3.4 0 0 0 0-6.8Zm8.3 3.4 1.9-1.5-1.9-3.4-2.3.8a7.3 7.3 0 0 0-2-1.1L15.6 4.4h-3.9l-.4 2.4a7.3 7.3 0 0 0-2 1.1l-2.3-.8-1.9 3.4 1.9 1.5a7.3 7.3 0 0 0 0 2.2L5.1 15.7l1.9 3.4 2.3-.8a7.3 7.3 0 0 0 2 1.1l.4 2.4h3.9l.4-2.4a7.3 7.3 0 0 0 2-1.1l2.3.8 1.9-3.4-1.9-1.5a7.3 7.3 0 0 0 0-2.2Z"
      fillRule="evenodd"
    />
  ),
}
