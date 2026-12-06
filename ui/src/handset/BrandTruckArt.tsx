import { useId } from 'react'

/**
 * A truck drawn in its brand's colour, for the garage's cards without a photo (owner 2026-12-06: "make an example
 * truck for the trucks' images"): a studio's dark floor, the brand's glow behind, its name large, and the truck from
 * the side, facing right: a cab-over (European) or a long nose (American, the Brazilian "bicudo").
 */
export function BrandTruckArt({ brand, color, shape }: { brand: string; color: string; shape: 'cabover' | 'bonnet' }) {
  const id = useId().replace(/:/g, '')
  const g = (name: string) => `${name}-${id}`
  return (
    <svg className="garage-truck-art" viewBox="0 0 400 150" preserveAspectRatio="xMidYMax meet" aria-hidden>
      <defs>
        <radialGradient id={g('glow')} cx="70%" cy="85%" r="75%">
          <stop offset="0%" stopColor={color} stopOpacity="0.55" />
          <stop offset="55%" stopColor={color} stopOpacity="0.12" />
          <stop offset="100%" stopColor="#07090d" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={g('paint')} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.38" />
          <stop offset="35%" stopColor="#ffffff" stopOpacity="0.08" />
          <stop offset="100%" stopColor="#000000" stopOpacity="0.28" />
        </linearGradient>
        <linearGradient id={g('glass')} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#9fb4c8" />
          <stop offset="45%" stopColor="#2a3644" />
          <stop offset="100%" stopColor="#0d1218" />
        </linearGradient>
        <linearGradient id={g('chrome')} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#f2f4f7" />
          <stop offset="50%" stopColor="#8b95a1" />
          <stop offset="100%" stopColor="#d9dee4" />
        </linearGradient>
      </defs>
      <rect width="400" height="150" fill={`url(#${g('glow')})`} />
      <text x="16" y="76" className="garage-truck-art-name" fill="#ffffff">
        {brand.toUpperCase()}
      </text>
      <rect x="-400" y="138" width="1200" height="40" fill="#05070a" />
      <ellipse cx="215" cy="139" rx="190" ry="7" fill="#000" opacity="0.75" />
      {shape === 'bonnet' ? <Bonnet color={color} g={g} /> : <CabOver color={color} g={g} />}
    </svg>
  )
}

function Wheel({ cx }: { cx: number }) {
  return (
    <g>
      <circle cx={cx} cy="124" r="15" fill="#0b0c0e" />
      <circle cx={cx} cy="124" r="13.5" fill="none" stroke="#1d2024" strokeWidth="2" />
      <circle cx={cx} cy="124" r="8" fill="#9aa3ad" />
      <circle cx={cx} cy="124" r="6" fill="#c9cfd6" />
      <circle cx={cx} cy="124" r="2.4" fill="#4b525a" />
    </g>
  )
}

/** The chassis behind the cab: rails, fifth wheel, tank, rear axles with their mudguards. */
function Chassis({ g, tankX, cabX }: { g: (n: string) => string; tankX: number; cabX: number }) {
  return (
    <g>
      <rect x="48" y="104" width={cabX - 40} height="9" rx="2" fill="#16191e" />
      <rect x="70" y="97" width="46" height="7" rx="2" fill="#2a2f36" />
      <rect x="84" y="94" width="18" height="4" rx="1.5" fill="#3a4049" />
      <path d="M58 109 Q78 94 98 109 M100 109 Q120 94 140 109" fill="none" stroke="#1f2329" strokeWidth="7" />
      <Wheel cx={78} />
      <Wheel cx={120} />
      <rect x={tankX} y="96" width="44" height="16" rx="7" fill={`url(#${g('chrome')})`} />
      <rect x={tankX + 4} y="99" width="36" height="2" rx="1" fill="#ffffff" opacity="0.6" />
    </g>
  )
}

function CabOver({ color, g }: { color: string; g: (n: string) => string }) {
  return (
    <g>
      <Chassis g={g} tankX={170} cabX={330} />
      {/* Exhaust stack behind the cab. */}
      <rect x="226" y="26" width="5" height="80" rx="2" fill={`url(#${g('chrome')})`} />
      {/* The cab and its roof's spoiler. */}
      <path d="M246 28 L256 8 H344 Q350 8 352 14 L356 28 Z" fill={color} />
      <path d="M246 28 L256 8 H344 Q350 8 352 14 L356 28 Z" fill={`url(#${g('paint')})`} />
      <path d="M238 114 V38 Q238 28 250 28 H354 Q364 28 366 40 L374 98 Q376 114 362 114 Z" fill={color} />
      <path
        d="M238 114 V38 Q238 28 250 28 H354 Q364 28 366 40 L374 98 Q376 114 362 114 Z"
        fill={`url(#${g('paint')})`}
      />
      {/* Windscreen, door window, door. */}
      <path d="M344 36 H360 Q364 36 365 41 L370 74 H344 Z" fill={`url(#${g('glass')})`} />
      <rect x="292" y="38" width="44" height="32" rx="4" fill={`url(#${g('glass')})`} />
      <path d="M288 36 V110 M288 110 H340" fill="none" stroke="#000" strokeOpacity="0.35" strokeWidth="1.5" />
      <rect x="326" y="78" width="10" height="3" rx="1.5" fill="#000" opacity="0.45" />
      {/* Mirror. */}
      <rect x="370" y="40" width="4" height="22" rx="2" fill="#1b1f25" />
      {/* Grille, headlight, bumper, step. */}
      <rect x="364" y="78" width="9" height="20" rx="2" fill="#11151a" />
      <path d="M365 82 H372 M365 86 H372 M365 90 H372 M365 94 H372" stroke="#4b535d" strokeWidth="1.2" />
      <rect x="362" y="100" width="13" height="5" rx="2" fill="#fff3c4" />
      <rect x="346" y="106" width="32" height="9" rx="3" fill="#15181d" />
      <rect x="300" y="108" width="22" height="4" rx="1.5" fill="#2b3038" />
      {/* Front mudguard and wheel. */}
      <path d="M298 112 Q318 92 340 112" fill="none" stroke="#14171c" strokeWidth="7" />
      <Wheel cx={319} />
    </g>
  )
}

function Bonnet({ color, g }: { color: string; g: (n: string) => string }) {
  return (
    <g>
      <Chassis g={g} tankX={150} cabX={300} />
      {/* Exhaust stack. */}
      <rect x="198" y="16" width="5" height="90" rx="2" fill={`url(#${g('chrome')})`} />
      {/* Sleeper and cab. */}
      <path d="M206 112 V40 Q206 30 216 30 H262 Q272 30 274 40 L278 62 H286 V112 Z" fill={color} />
      <path
        d="M206 112 V40 Q206 30 216 30 H262 Q272 30 274 40 L278 62 H286 V112 Z"
        fill={`url(#${g('paint')})`}
      />
      {/* The long nose. */}
      <path d="M276 60 H360 Q372 60 374 72 L378 104 Q378 114 368 114 H276 Z" fill={color} />
      <path d="M276 60 H360 Q372 60 374 72 L378 104 Q378 114 368 114 H276 Z" fill={`url(#${g('paint')})`} />
      <path d="M290 72 H360" stroke="#000" strokeOpacity="0.3" strokeWidth="1.2" />
      {/* Windscreen, door window, door. */}
      <path d="M262 38 Q268 38 270 44 L274 60 H258 V38 Z" fill={`url(#${g('glass')})`} />
      <rect x="222" y="38" width="32" height="26" rx="4" fill={`url(#${g('glass')})`} />
      <path d="M218 36 V108 M218 108 H262" fill="none" stroke="#000" strokeOpacity="0.35" strokeWidth="1.5" />
      {/* Mirror on its arm. */}
      <path d="M266 44 L282 40" stroke="#1b1f25" strokeWidth="2" />
      <rect x="281" y="32" width="4" height="18" rx="2" fill="#1b1f25" />
      {/* Chrome grille, headlight, bumper. */}
      <rect x="370" y="64" width="9" height="40" rx="2" fill={`url(#${g('chrome')})`} />
      <path d="M371 70 H378 M371 76 H378 M371 82 H378 M371 88 H378 M371 94 H378" stroke="#59616b" strokeWidth="1" />
      <rect x="358" y="94" width="10" height="6" rx="2" fill="#fff3c4" />
      <rect x="352" y="106" width="30" height="9" rx="3" fill={`url(#${g('chrome')})`} />
      {/* Front mudguard and wheel. */}
      <path d="M302 112 Q322 92 344 112" fill="none" stroke="#14171c" strokeWidth="7" />
      <Wheel cx={323} />
    </g>
  )
}
