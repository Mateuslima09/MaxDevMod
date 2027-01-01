import { type PointerEvent as ReactPointerEvent, useEffect, useMemo, useState } from 'react'
import { useBackpackOverlay, useLive, useNeeds } from '../../cabin/state/store'
import { postToHost } from '../../shared/host'
import { CnhCard } from '../cnh/CnhCard'
import { CrvCard } from '../cnh/CrvCard'
import { useCnh } from '../cnh/store'
import { Keypad } from '../central/Keypad'
import { DanfePreview } from '../Paper'
import { BackpackLogoIcon, ItemIcon } from './icons'
import {
  BACKPACK_MAX_KG,
  CABIN_MAX_KG,
  ITEM_CATALOG,
  type ContainerKind,
  type InventoryEntry,
  type ItemId,
  isSnack,
  totalWeight,
} from './items'
import { keyName } from '../needs/levels'
import { playBite, playSip } from '../shop/sounds'
import { useBackpack } from './store'
import './backpack.css'

interface Selected {
  id: ItemId
  container: ContainerKind
}

interface DragState {
  id: ItemId
  from: ContainerKind
  startX: number
  startY: number
  x: number
  y: number
  active: boolean
}

const DRAG_THRESHOLD_PX = 8

const WORDS = {
  pt: {
    brand: 'MAXDEVMOD • MODO PERSONAGEM',
    title: 'MOCHILA',
    backpackTitle: 'MOCHILA DO MOTORISTA',
    cabinTitle: 'PORTA-LUVAS / CABINE',
    quickTitle: 'ACESSO RÁPIDO',
    itemsTitle: 'ITENS NA MOCHILA',
    weight: 'Peso',
    docs: 'Documentos',
    snacks: 'Comida e bebida',
    eat: 'Comer',
    drink: 'Beber',
    smoke: 'Fumar',
    smoked: 'Você acendeu um cigarro.',
    ate: 'Você comeu:',
    drank: 'Você bebeu:',
    viewDoc: 'Ver',
    useKeypad: 'Usar teclado',
    moveToCabin: 'Guardar na Cabine',
    moveToBackpack: 'Pegar p/ Mochila',
    discard: 'Jogar fora',
    discardAsk: 'Jogar fora?',
    discardOne: 'Jogar 1',
    discardAll: 'Todos',
    keep: 'Cancelar',
    msgDiscarded: 'Jogado fora:',
    close: 'Fechar',
    footerHint: '[I] Fechar  •  Arraste com o mouse para mover ou clique em Ver',
    msgFullCabin: 'Porta-luvas cheio (limite 50 kg).',
    msgFullBackpack: `Mochila cheia (limite ${BACKPACK_MAX_KG} kg). Guarde algo no porta-luvas.`,
    msgMovedCabin: 'Guardado no porta-luvas da cabine.',
    msgMovedBackpack: 'Colocado na mochila.',
    msgReordered: 'Posição atualizada.',
    msgQuickPinned: 'Fixado no acesso rápido.',
    selectHint: 'Selecione um item para usar ou arraste para mover.',
    emptyBackpack: 'Mochila vazia. Tire sua CNH, gere o CRV no app ou colete a Nota Fiscal de uma carga.',
    noCnhData: 'CNH não encontrada. Faça a prova no app CNH Digital.',
    noCrvData: 'CRV não gerado ainda. Gere o CRV do caminhão no app CNH Digital.',
    noInvoiceData: 'Nenhuma Nota Fiscal ativa no momento.',
  },
  en: {
    brand: 'MAXDEVMOD • CHARACTER MODE',
    title: 'BACKPACK',
    backpackTitle: "DRIVER'S BACKPACK",
    cabinTitle: 'GLOVEBOX / CABIN',
    quickTitle: 'QUICK ACCESS',
    itemsTitle: 'ITEMS IN BACKPACK',
    weight: 'Weight',
    docs: 'Documents',
    snacks: 'Food and drink',
    eat: 'Eat',
    drink: 'Drink',
    smoke: 'Smoke',
    smoked: 'You lit a cigarette.',
    ate: 'You ate:',
    drank: 'You drank:',
    viewDoc: 'View',
    useKeypad: 'Use keypad',
    moveToCabin: 'Store in Cabin',
    moveToBackpack: 'Take to Backpack',
    discard: 'Throw away',
    discardAsk: 'Throw away?',
    discardOne: 'Throw 1',
    discardAll: 'All',
    keep: 'Cancel',
    msgDiscarded: 'Thrown away:',
    close: 'Close',
    footerHint: '[I] Close  •  Drag with mouse to move or click View',
    msgFullCabin: 'Glovebox is full (50 kg limit).',
    msgFullBackpack: `Backpack is full (${BACKPACK_MAX_KG} kg limit). Put something in the glovebox.`,
    msgMovedCabin: 'Stored in truck cabin.',
    msgMovedBackpack: 'Moved to backpack.',
    msgReordered: 'Slot updated.',
    msgQuickPinned: 'Pinned to quick access.',
    selectHint: 'Select an item to use or drag to move.',
    emptyBackpack: 'Backpack is empty. Earn your CNH, issue your CRV, or collect a cargo invoice.',
    noCnhData: 'No CNH issued yet. Take the exam in the CNH Digital app.',
    noCrvData: 'No CRV issued yet. Generate your truck CRV in the CNH Digital app.',
    noInvoiceData: 'No active freight invoice right now.',
  },
} as const

/**
 * Standalone floating Backpack & Cabin Glovebox HUD overlay (NO phone frame):
 * - Inside the truck (`!onFoot`): Model 1 — centered two-panel glass overlay (Mochila + Porta-Luvas / Cabine).
 * - Outside the truck (`onFoot`, Modo Personagem): Model 2 — compact right-side floating Backpack with 1–4 Quick Access.
 * - Supports mouse drag-and-drop to reorder items, transfer between Mochila <-> Cabine, or drop onto Quick Slots 1–4.
 * - Pressing "Ver" on CNH, CRV, or Nota Fiscal opens the full document directly on screen.
 */
export function BackpackApp({ language = 'pt', onClose }: { language?: 'en' | 'pt'; onClose?: () => void }) {
  const t = WORDS[language]
  const onFoot = useLive((s) => s.onFoot)
  const backpack = useBackpack((s) => s.backpack)
  const cabin = useBackpack((s) => s.cabin)
  const quickSlots = useBackpack((s) => s.quickSlots)
  const quickKeys = useNeeds((s) => s.quickKeys)
  const activeInvoice = useBackpack((s) => s.activeInvoice)
  const consume = useBackpack((s) => s.consume)
  const discard = useBackpack((s) => s.discard)
  const transfer = useBackpack((s) => s.transfer)
  const moveItem = useBackpack((s) => s.moveItem)
  const assignQuickSlot = useBackpack((s) => s.assignQuickSlot)
  const toggleQuick = useBackpack((s) => s.toggleQuick)
  const license = useCnh((s) => s.license)
  const crv = useCnh((s) => s.crv)

  const [selected, setSelected] = useState<Selected | null>(() =>
    backpack[0]
      ? { id: backpack[0].id, container: 'backpack' }
      : cabin[0]
        ? { id: cabin[0].id, container: 'cabin' }
        : null,
  )
  const [viewing, setViewing] = useState<ItemId | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const [drag, setDrag] = useState<DragState | null>(null)
  // Asked whether what's selected is really to be thrown away.
  const [throwing, setThrowing] = useState(false)

  const bpWeight = useMemo(() => totalWeight(backpack), [backpack])
  const cabWeight = useMemo(() => totalWeight(cabin), [cabin])

  const activeSelected = useMemo<Selected | null>(() => {
    if (!selected) return null
    if (onFoot && selected.container === 'cabin') return null
    const list = selected.container === 'backpack' ? backpack : cabin
    return list.some((e) => e.id === selected.id) ? selected : null
  }, [selected, onFoot, backpack, cabin])

  const selectedDef = activeSelected ? ITEM_CATALOG[activeSelected.id] : null
  const isPinned = activeSelected?.container === 'backpack' && quickSlots.includes(activeSelected.id)

  // Another one selected: nothing asked about it yet.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each selected
  useEffect(() => setThrowing(false), [activeSelected?.id, activeSelected?.container])

  // Global mouse drag tracking so dragging works seamlessly across panels & quick slots.
  useEffect(() => {
    if (!drag) return

    const onMove = (e: PointerEvent) => {
      setDrag((prev) => {
        if (!prev) return null
        const dist = Math.hypot(e.clientX - prev.startX, e.clientY - prev.startY)
        return {
          ...prev,
          x: e.clientX,
          y: e.clientY,
          active: prev.active || dist >= DRAG_THRESHOLD_PX,
        }
      })
    }

    const onUp = (e: PointerEvent) => {
      const current = drag
      setDrag(null)
      if (!current.active) {
        // Simple click without dragging: select the tile.
        setSelected({ id: current.id, container: current.from })
        return
      }
      const el = document.elementFromPoint(e.clientX, e.clientY)
      if (!el) return

      // 1. Dropped onto a Quick Access slot (1–4)
      const quickTarget = el.closest<HTMLElement>('[data-bp-drop-quick]')
      if (quickTarget) {
        const slotIdx = Number(quickTarget.dataset.bpDropQuick)
        if (!Number.isNaN(slotIdx)) {
          if (current.from === 'cabin') {
            const moved = moveItem(current.id, 'cabin', 'backpack')
            if (!moved.ok) {
              setNotice(t.msgFullBackpack)
              return
            }
          }
          assignQuickSlot(slotIdx, current.id)
          setSelected({ id: current.id, container: 'backpack' })
          setNotice(t.msgQuickPinned)
          return
        }
      }

      // 2. Dropped onto a specific tile/slot or container panel (Mochila <-> Cabine)
      const containerTarget = el.closest<HTMLElement>('[data-bp-drop-container]')
      if (!containerTarget) return
      const to = containerTarget.dataset.bpDropContainer as ContainerKind
      const idxAttr = el.closest<HTMLElement>('[data-bp-drop-index]')?.dataset.bpDropIndex
      const toIndex = idxAttr !== undefined ? Number(idxAttr) : undefined

      const res = moveItem(current.id, current.from, to, Number.isNaN(toIndex) ? undefined : toIndex)
      if (!res.ok) {
        setNotice(to === 'cabin' ? t.msgFullCabin : t.msgFullBackpack)
        return
      }
      setSelected({ id: current.id, container: to })
      if (current.from !== to) {
        setNotice(to === 'cabin' ? t.msgMovedCabin : t.msgMovedBackpack)
      } else {
        setNotice(t.msgReordered)
      }
    }

    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', onUp)
    return () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', onUp)
    }
  }, [drag, moveItem, assignQuickSlot, t])

  const startDrag = (id: ItemId, from: ContainerKind, e: ReactPointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0) return
    setDrag({
      id,
      from,
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX,
      y: e.clientY,
      active: false,
    })
  }

  const handleView = (itemId: ItemId) => {
    if (itemId === 'cnh' && !license) {
      setNotice(t.noCnhData)
      return
    }
    if (itemId === 'crv' && !crv) {
      setNotice(t.noCrvData)
      return
    }
    if (itemId === 'notaFiscal' && !activeInvoice) {
      setNotice(t.noInvoiceData)
      return
    }
    setNotice(null)
    setViewing(itemId)
  }

  /** The main button: a document seen, food or drink had. */
  const handleUse = (itemId: ItemId, from: ContainerKind) => {
    if (!isSnack(itemId)) {
      handleView(itemId)
      return
    }
    if (!consume(itemId, from)) return
    postToHost({ type: 'needsHad', item: itemId })
    const { category } = ITEM_CATALOG[itemId]
    if (category === 'drink') playSip()
    else if (category === 'food') playBite()
    // Out of the way, for it to be seen had (owner 2026-12-29).
    if (onClose) onClose()
    else if (category === 'smoke') setNotice(t.smoked)
    else setNotice(`${category === 'drink' ? t.drank : t.ate} ${ITEM_CATALOG[itemId].name[language]}`)
  }

  const labelOf = (itemId: ItemId) => {
    if (itemId === 'tecladoCentral') return t.useKeypad
    const { category } = ITEM_CATALOG[itemId]
    return category === 'drink' ? t.drink : category === 'food' ? t.eat : category === 'smoke' ? t.smoke : t.viewDoc
  }

  const handleTransfer = (itemId: ItemId, from: ContainerKind) => {
    const res = transfer(itemId, from)
    if (!res.ok) {
      setNotice(from === 'backpack' ? t.msgFullCabin : t.msgFullBackpack)
      return
    }
    const to: ContainerKind = from === 'backpack' ? 'cabin' : 'backpack'
    setSelected({ id: itemId, container: to })
    setNotice(from === 'backpack' ? t.msgMovedCabin : t.msgMovedBackpack)
  }

  const handleDiscard = (qty: number) => {
    setThrowing(false)
    if (!activeSelected || !discard(activeSelected.id, activeSelected.container, qty)) return
    setNotice(`${t.msgDiscarded} ${qty}x ${ITEM_CATALOG[activeSelected.id].name[language]}`)
  }
  const held = activeSelected
    ? ((activeSelected.container === 'backpack' ? backpack : cabin).find((e) => e.id === activeSelected.id)?.qty ?? 0)
    : 0
  const asking = (
    <div className="bp-discard">
      <span>{t.discardAsk}</span>
      <button type="button" className="bp-btn is-primary" onClick={() => handleDiscard(1)}>
        {t.discardOne}
      </button>
      {held > 1 && (
        <button type="button" className="bp-btn is-primary" onClick={() => handleDiscard(held)}>
          {t.discardAll} ({held})
        </button>
      )}
      <button type="button" className="bp-btn is-ghost" onClick={() => setThrowing(false)}>
        {t.keep}
      </button>
    </div>
  )

  const fmtKg = (v: number) => (language === 'pt' ? v.toFixed(1).replace('.', ',') : v.toFixed(1))

  // A document's quick key pressed in the game.
  const wanted = useBackpackOverlay((s) => s.wanted)
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each asked for
  useEffect(() => {
    if (!wanted) return
    useBackpackOverlay.setState({ wanted: null })
    handleView(wanted)
  }, [wanted])

  // Tell HandsetApp when the Central keypad is open so it expands & centers even when on foot.
  useEffect(() => {
    useBackpackOverlay.setState({ viewingKeypad: viewing === 'tecladoCentral' })
    return () => useBackpackOverlay.setState({ viewingKeypad: false })
  }, [viewing])

  // -------------------- BORDERLESS CENTERED KEYPAD VIEW --------------------
  if (viewing === 'tecladoCentral') {
    return (
      <div className="bp-keypad-only">
        <Keypad onClose={() => setViewing(null)} />
      </div>
    )
  }

  // -------------------- FULL-SCREEN DOCUMENT VIEWER MODAL (CNH, CRV, OR NOTA FISCAL) --------------------
  if (viewing) {
    return (
      <div className="bp-doc-modal">
        <div className={`bp-doc-stage${viewing === 'notaFiscal' ? ' is-danfe' : ' is-cnh'}`}>
          <div className="bp-doc-topbar">
            <strong>{ITEM_CATALOG[viewing].name[language]}</strong>
            <button type="button" className="bp-close-pill" onClick={() => setViewing(null)}>
              × {t.close}
            </button>
          </div>
          <div className="bp-doc-body">
            {viewing === 'cnh' && license && <CnhCard doc={license} language={language} />}
            {viewing === 'crv' && crv && <CrvCard doc={crv} language={language} />}
            {viewing === 'notaFiscal' && activeInvoice && <DanfePreview invoice={activeInvoice} language={language} />}
          </div>
        </div>
      </div>
    )
  }

  const ghost = drag?.active ? (
    <div
      className="bp-drag-ghost"
      style={{ transform: `translate(${drag.x - 34}px, ${drag.y - 34}px)` }}
      aria-hidden="true"
    >
      <span className="bp-tile-ico">
        <ItemIcon id={drag.id} />
      </span>
      <span className="bp-tile-name">{ITEM_CATALOG[drag.id].shortName[language]}</span>
    </div>
  ) : null

  // -------------------- MODELO 2: On foot (Compact floating Backpack on right) --------------------
  if (onFoot) {
    const emptySlots = Math.max(0, 9 - backpack.length)
    return (
      <div className={`bp-overlay is-foot${drag?.active ? ' is-dragging' : ''}`}>
        <div className="bp-foot-shell">
          <header className="bp-foot-head">
            <div className="bp-foot-title">
              <span className="bp-head-icon">
                <BackpackLogoIcon />
              </span>
              <strong>{t.title}</strong>
              <span className="bp-weight-pill">
                {fmtKg(bpWeight)} / {BACKPACK_MAX_KG} kg
              </span>
            </div>
            {onClose && (
              <button type="button" className="bp-close-btn" onClick={onClose} aria-label={t.close}>
                ×
              </button>
            )}
          </header>

          <div className="bp-section">
            <div className="bp-section-label">{t.quickTitle}</div>
            <div className="bp-quick-row">
              {quickSlots.map((id, idx) => {
                const def = id ? ITEM_CATALOG[id] : null
                return (
                  <button
                    key={idx}
                    type="button"
                    data-bp-drop-quick={idx}
                    className={`bp-quick-slot${def ? ' is-filled' : ''}${drag?.active ? ' is-drop-ready' : ''}`}
                    onClick={() => {
                      if (!id) return
                      setSelected({ id, container: 'backpack' })
                      handleUse(id, 'backpack')
                    }}
                  >
                    <span className="bp-slot-num">
                      {(quickKeys[idx] && keyName(quickKeys[idx][0], quickKeys[idx][1], language === 'pt')) ?? idx + 1}
                    </span>
                    {def ? (
                      <>
                        <span className="bp-slot-ico">
                          <ItemIcon id={def.id} />
                        </span>
                        <span className="bp-slot-name">{def.shortName[language]}</span>
                      </>
                    ) : (
                      <span className="bp-slot-empty">—</span>
                    )}
                  </button>
                )
              })}
            </div>
          </div>

          <div className="bp-section" data-bp-drop-container="backpack">
            <div className="bp-section-row">
              <span className="bp-section-label">{t.itemsTitle}</span>
            </div>
            <div className="bp-grid is-3">
              {backpack.map((entry, idx) => (
                <SlotTile
                  key={entry.id}
                  entry={entry}
                  index={idx}
                  container="backpack"
                  language={language}
                  selected={activeSelected?.id === entry.id && activeSelected.container === 'backpack'}
                  dragging={drag?.active && drag.id === entry.id && drag.from === 'backpack'}
                  onPointerDown={(e) => startDrag(entry.id, 'backpack', e)}
                />
              ))}
              {Array.from({ length: emptySlots }, (_, i) => (
                <div
                  key={`empty-${i}`}
                  className="bp-tile is-empty"
                  data-bp-drop-container="backpack"
                  data-bp-drop-index={backpack.length + i}
                  aria-hidden
                />
              ))}
            </div>
          </div>

          {notice && <div className="bp-notice">{notice}</div>}

          <div className="bp-foot-actions">
            {activeSelected && selectedDef && throwing ? (
              asking
            ) : activeSelected && selectedDef ? (
              <>
                <button
                  type="button"
                  className="bp-btn is-primary"
                  onClick={() => handleUse(activeSelected.id, activeSelected.container)}
                >
                  {labelOf(activeSelected.id)}
                </button>
                <button type="button" className="bp-btn is-ghost" onClick={() => toggleQuick(activeSelected.id)}>
                  {isPinned ? '★ 2–5' : '☆ 2–5'}
                </button>
                {isSnack(activeSelected.id) && (
                  <button type="button" className="bp-btn is-ghost" onClick={() => setThrowing(true)}>
                    {t.discard}
                  </button>
                )}
              </>
            ) : (
              <span className="bp-hint">{backpack.length === 0 ? t.emptyBackpack : t.selectHint}</span>
            )}
          </div>
        </div>
        {ghost}
      </div>
    )
  }

  // -------------------- MODELO 1: Inside truck (Centered 2-panel Backpack + Cabin Glovebox) --------------------
  const bpEmpty = Math.max(0, 12 - backpack.length)
  const cabEmpty = Math.max(0, 8 - cabin.length)

  return (
    <div className={`bp-overlay is-cab${drag?.active ? ' is-dragging' : ''}`}>
      <div className="bp-brand-pill">{t.brand}</div>

      <div className="bp-cab-panels">
        {/* Left Panel: Driver's Backpack */}
        <section
          className={`bp-panel${drag?.active && drag.from === 'cabin' ? ' is-drop-panel' : ''}`}
          data-bp-drop-container="backpack"
        >
          <div className="bp-panel-head">
            <span className="bp-panel-title">{t.backpackTitle}</span>
            <div className="bp-panel-weight">
              <span>
                {t.weight}: {fmtKg(bpWeight)} / {fmtKg(BACKPACK_MAX_KG)} kg
              </span>
              <div className="bp-bar">
                <div
                  className="bp-bar-fill"
                  style={{ width: `${Math.min(100, (bpWeight / BACKPACK_MAX_KG) * 100)}%` }}
                />
              </div>
            </div>
          </div>

          <div className="bp-grid is-4">
            {backpack.map((entry, idx) => (
              <SlotTile
                key={entry.id}
                entry={entry}
                index={idx}
                container="backpack"
                language={language}
                selected={activeSelected?.id === entry.id && activeSelected.container === 'backpack'}
                dragging={drag?.active && drag.id === entry.id && drag.from === 'backpack'}
                onPointerDown={(e) => startDrag(entry.id, 'backpack', e)}
              />
            ))}
            {Array.from({ length: bpEmpty }, (_, i) => (
              <div
                key={`bp-empty-${i}`}
                className="bp-tile is-empty"
                data-bp-drop-container="backpack"
                data-bp-drop-index={backpack.length + i}
                aria-hidden
              />
            ))}
          </div>
        </section>

        {/* Right Panel: Cabin Glovebox + Selected Document Detail */}
        <section
          className={`bp-panel${drag?.active && drag.from === 'backpack' ? ' is-drop-panel' : ''}`}
          data-bp-drop-container="cabin"
        >
          <div className="bp-panel-head">
            <span className="bp-panel-title">{t.cabinTitle}</span>
            <div className="bp-panel-weight">
              <span>
                {fmtKg(cabWeight)} / {fmtKg(CABIN_MAX_KG)} kg
              </span>
              <div className="bp-bar">
                <div className="bp-bar-fill" style={{ width: `${Math.min(100, (cabWeight / CABIN_MAX_KG) * 100)}%` }} />
              </div>
            </div>
          </div>

          <div className="bp-grid is-4">
            {cabin.map((entry, idx) => (
              <SlotTile
                key={entry.id}
                entry={entry}
                index={idx}
                container="cabin"
                language={language}
                selected={activeSelected?.id === entry.id && activeSelected.container === 'cabin'}
                dragging={drag?.active && drag.id === entry.id && drag.from === 'cabin'}
                onPointerDown={(e) => startDrag(entry.id, 'cabin', e)}
              />
            ))}
            {Array.from({ length: cabEmpty }, (_, i) => (
              <div
                key={`cab-empty-${i}`}
                className="bp-tile is-empty"
                data-bp-drop-container="cabin"
                data-bp-drop-index={cabin.length + i}
                aria-hidden
              />
            ))}
          </div>

          <div className="bp-detail">
            {activeSelected && selectedDef ? (
              <>
                <div className="bp-detail-top">
                  <div className="bp-detail-ico">
                    <ItemIcon id={selectedDef.id} />
                  </div>
                  <div className="bp-detail-copy">
                    <div className="bp-detail-name">
                      <strong>{selectedDef.name[language]}</strong>
                      {activeSelected.container === 'backpack' && (
                        <button type="button" className="bp-pin-tag" onClick={() => toggleQuick(activeSelected.id)}>
                          {isPinned ? '★ 2–5' : '☆ 2–5'}
                        </button>
                      )}
                    </div>
                    <span className="bp-detail-meta">
                      {fmtKg(selectedDef.weightKg)} kg • {isSnack(selectedDef.id) ? t.snacks : t.docs}
                    </span>
                    <p>{selectedDef.description[language]}</p>
                  </div>
                </div>
                {throwing && asking}
                <div className={`bp-detail-actions${throwing ? ' is-hidden' : ''}`}>
                  <button
                    type="button"
                    className="bp-btn is-primary"
                    onClick={() => handleUse(activeSelected.id, activeSelected.container)}
                  >
                    {labelOf(activeSelected.id)}
                  </button>
                  <button
                    type="button"
                    className="bp-btn is-secondary"
                    onClick={() => handleTransfer(activeSelected.id, activeSelected.container)}
                  >
                    {activeSelected.container === 'backpack' ? t.moveToCabin : t.moveToBackpack}
                  </button>
                  {isSnack(activeSelected.id) && (
                    <button type="button" className="bp-btn is-ghost" onClick={() => setThrowing(true)}>
                      {t.discard}
                    </button>
                  )}
                </div>
              </>
            ) : (
              <span className="bp-hint">
                {backpack.length === 0 && cabin.length === 0 ? t.emptyBackpack : t.selectHint}
              </span>
            )}
          </div>
        </section>
      </div>

      {notice && <div className="bp-notice is-floating">{notice}</div>}

      <div className="bp-footer-bar">
        <span>{t.footerHint}</span>
        {onClose && (
          <button type="button" className="bp-close-pill" onClick={onClose}>
            × {t.close}
          </button>
        )}
      </div>

      {ghost}
    </div>
  )
}

function SlotTile({
  entry,
  index,
  container,
  language,
  selected,
  dragging,
  onPointerDown,
}: {
  entry: InventoryEntry
  index: number
  container: ContainerKind
  language: 'en' | 'pt'
  selected: boolean
  dragging?: boolean
  onPointerDown: (e: ReactPointerEvent<HTMLButtonElement>) => void
}) {
  const def = ITEM_CATALOG[entry.id]
  return (
    <button
      type="button"
      data-bp-drop-container={container}
      data-bp-drop-index={index}
      className={`bp-tile${selected ? ' is-selected' : ''}${dragging ? ' is-dragging-source' : ''}`}
      onPointerDown={onPointerDown}
    >
      <span className="bp-tile-qty">{entry.qty}x</span>
      <span className="bp-tile-ico">
        <ItemIcon id={def.id} />
      </span>
      <span className="bp-tile-name">{def.shortName[language]}</span>
    </button>
  )
}
