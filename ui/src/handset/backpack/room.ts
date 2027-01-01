import { postToHost } from '../../shared/host'
import { BACKPACK_MAX_KG, type InventoryEntry, totalWeight } from './items'
import { useBackpack } from './store'

/** How much more it takes (grams). */
export function roomLeft(backpack: readonly InventoryEntry[]): number {
  return Math.max(0, Math.round((BACKPACK_MAX_KG - totalWeight(backpack)) * 1000))
}

/** Tells the game how much more the backpack takes, now and as it changes (what's taken in the store stops there);
 * what it returns stops it. */
export function followBackpackRoom(): () => void {
  let told = -1
  const tell = () => {
    const grams = roomLeft(useBackpack.getState().backpack)
    if (grams === told) return
    told = grams
    postToHost({ type: 'backpackRoom', grams })
  }
  tell()
  // Said again now and then: the game may have started after this page.
  const again = setInterval(() => {
    told = -1
    tell()
  }, 15_000)
  const stop = useBackpack.subscribe(tell)
  return () => {
    clearInterval(again)
    stop()
  }
}
