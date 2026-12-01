import { create } from 'zustand'
import { setConnectingMs } from '../../state/power'

/**
 * Which opening the truck's screen plays as it powers on: the one the player chose in the MaxDevMod Launcher
 * (Configurações, "Abertura"; owner 2026-12-01: "if I change it in the Launcher it changes on the truck's screen
 * too"). The Launcher keeps it in the settings (`look.intro`), and the host sends it in the `settings` message.
 */
export type Abertura = 'ignicao' | 'caminhao' | 'velocimetro' | 'nenhuma'

export function isAbertura(value: unknown): value is Abertura {
  return value === 'ignicao' || value === 'caminhao' || value === 'velocimetro' || value === 'nenhuma'
}

/** The Launcher's own default. */
export const useAbertura = create<{ abertura: Abertura }>(() => ({ abertura: 'ignicao' }))

/** How long each opening shows before it fades out: the Launcher's own times (launcher/ui/js/06-abertura.js). */
export const ABERTURA_MS: Record<Abertura, number> = { ignicao: 3500, caminhao: 2800, velocimetro: 2350, nenhuma: 0 }

/** Its fade out (`#abertura.saindo`). */
export const SAIDA_MS = 450

/** The whole of it on screen, the fade included: the screen comes on after it. */
export function aberturaTotalMs(abertura: Abertura): number {
  return abertura === 'nenhuma' ? 0 : ABERTURA_MS[abertura] + SAIDA_MS
}

// The power sequence's `connecting` lasts as long as the chosen opening.
setConnectingMs(aberturaTotalMs(useAbertura.getState().abertura))
useAbertura.subscribe(({ abertura }) => setConnectingMs(aberturaTotalMs(abertura)))
