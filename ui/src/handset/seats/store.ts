import { useEffect } from 'react'
import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import { postToHost } from '../../shared/host'

/**
 * Where the cab's camera sits on each seat (owner 2026-12-12: "on some trucks the bed is higher and I end up inside
 * it: a setting for each place, the driver's, the passenger's and the bed: up and down, forward and back, to the
 * sides"): centimetres added to the seat's place, kept on the phone and sent to the plugin (crates/plugin
 * character/seats.rs, `HostBlock::seat_nudges`) again every few seconds, as the Central's block is.
 */

export type SeatId = 'driver' | 'passenger' | 'bed'
export const SEATS: [SeatId, string][] = [
  ['driver', 'Motorista'],
  ['passenger', 'Passageiro'],
  ['bed', 'Cama'],
]
export const SEAT_INDEX: Record<SeatId, number> = { driver: 0, passenger: 1, bed: 2 }

export interface Nudge {
  /** To the right (cm, + right, - left, as sitting facing the windscreen). */
  side: number
  /** Up (cm). */
  up: number
  /** Forward, toward the windscreen (cm). */
  forward: number
}

export const NUDGE_MOST = 60
const ZERO: Nudge = { side: 0, up: 0, forward: 0 }

interface SeatStore {
  nudges: Record<SeatId, Nudge>
  set: (seat: SeatId, nudge: Partial<Nudge>) => void
  reset: (seat: SeatId) => void
}

const clamp = (n: number) => Math.max(-NUDGE_MOST, Math.min(NUDGE_MOST, Math.round(n)))

export const useSeats = create<SeatStore>()(
  persist(
    (set, get) => ({
      nudges: { driver: ZERO, passenger: ZERO, bed: ZERO },
      set: (seat, nudge) => {
        const was = get().nudges[seat]
        const now = {
          side: clamp(nudge.side ?? was.side),
          up: clamp(nudge.up ?? was.up),
          forward: clamp(nudge.forward ?? was.forward),
        }
        set({ nudges: { ...get().nudges, [seat]: now } })
        send(seat, now)
      },
      reset: (seat) => {
        set({ nudges: { ...get().nudges, [seat]: ZERO } })
        send(seat, ZERO)
      },
    }),
    { name: 'maxdev.seats', version: 1, storage: createJSONStorage(() => localStorage) },
  ),
)

function send(seat: SeatId, n: Nudge) {
  postToHost({ type: 'seatNudge', seat: SEAT_INDEX[seat], side: n.side, up: n.up, forward: n.forward })
}

/** Sends the three seats' places now and every few seconds (the game opened later, the app restarted). */
export function useSeatSender(on: boolean) {
  useEffect(() => {
    if (!on) return
    const all = () => {
      const { nudges } = useSeats.getState()
      for (const [seat] of SEATS) send(seat, nudges[seat])
    }
    all()
    const id = window.setInterval(all, 3000)
    return () => window.clearInterval(id)
  }, [on])
}
