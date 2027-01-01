import { useBackpackOverlay } from '../../cabin/state/store'
import { postToHost } from '../../shared/host'
import { playBite, playSip } from '../shop/sounds'
import { ITEM_CATALOG, isSnack } from './items'
import { useBackpack } from './store'

/** Held down or pressed again and again, only one is had in this long (ms). */
const AGAIN = 2500
let last = Number.NEGATIVE_INFINITY

/**
 * One of the quick places' keys pressed in the game (owner 2026-12-29): food, drink or a cigarette is had at once; a
 * document is shown on the backpack, opened for it.
 */
export function haveQuick(slot: number, now = performance.now()): void {
  const { quickSlots, consume } = useBackpack.getState()
  const id = quickSlots[slot]
  if (!id) return
  if (!isSnack(id)) {
    useBackpackOverlay.setState({ wanted: id })
    if (!useBackpackOverlay.getState().open) postToHost({ type: 'openBackpack' })
    return
  }
  if (now - last < AGAIN || !consume(id, 'backpack')) return
  last = now
  postToHost({ type: 'needsHad', item: id })
  // Open, it's put away, as with its own button.
  if (useBackpackOverlay.getState().open) {
    useBackpackOverlay.setState({ open: false })
    postToHost({ type: 'closeBackpack' })
  }
  const { category } = ITEM_CATALOG[id]
  if (category === 'drink') playSip()
  else if (category === 'food') playBite()
}

/** Follows the keys; what it returns stops it. */
export function followQuickKeys(): () => void {
  const pressed = (event: Event) => haveQuick((event as CustomEvent<number>).detail)
  window.addEventListener('maxdev-quick-slot', pressed)
  return () => window.removeEventListener('maxdev-quick-slot', pressed)
}
