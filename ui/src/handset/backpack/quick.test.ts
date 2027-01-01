import { beforeEach, describe, expect, it, vi } from 'vitest'

const posted = vi.hoisted(() => {
  // The backpack is kept in the browser's storage, which there's none of here.
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} })
  return [] as unknown[]
})
vi.mock('../../shared/host', () => ({ postToHost: (message: unknown) => posted.push(message) }))
vi.mock('../../cabin/state/store', async () => {
  const { create } = await import('zustand')
  return { useBackpackOverlay: create(() => ({ open: false, viewingKeypad: false, wanted: null })) }
})
vi.mock('../shop/sounds', () => ({ playBite: () => {}, playSip: () => {} }))

import { useBackpackOverlay } from '../../cabin/state/store'
import { ITEM_CATALOG, type ItemId, isSnack } from './items'
import { haveQuick } from './quick'
import { useBackpack } from './store'

const snack = (Object.keys(ITEM_CATALOG) as ItemId[]).find(isSnack) as ItemId

describe('the quick places by their keys', () => {
  beforeEach(() => {
    posted.length = 0
    useBackpackOverlay.setState({ open: false, wanted: null })
    useBackpack.setState({
      backpack: [
        { id: snack, qty: 3 },
        { id: 'cnh', qty: 1 },
      ],
      quickSlots: [snack, 'cnh', null, null],
    })
  })

  it('has one, not one for each press in a row', () => {
    haveQuick(0, 10_000)
    haveQuick(0, 10_500)
    expect(posted).toEqual([{ type: 'needsHad', item: snack }])
    expect(useBackpack.getState().backpack[0].qty).toBe(2)
    haveQuick(0, 13_000)
    expect(useBackpack.getState().backpack[0].qty).toBe(1)
  })

  it('puts an open backpack away', () => {
    useBackpackOverlay.setState({ open: true })
    haveQuick(0, 40_000)
    expect(posted).toEqual([{ type: 'needsHad', item: snack }, { type: 'closeBackpack' }])
  })

  it('opens the backpack on a document, and leaves an empty place alone', () => {
    haveQuick(1, 20_000)
    expect(posted).toEqual([{ type: 'openBackpack' }])
    expect(useBackpackOverlay.getState().wanted).toBe('cnh')
    haveQuick(2, 30_000)
    expect(posted).toHaveLength(1)
  })
})
