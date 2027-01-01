import { useEffect, useState } from 'react'
import { useLive, usePaper } from '../../cabin/state/store'
import { type BankAnswer, postToHost } from '../../shared/host'
import { BACKPACK_MAX_KG, ITEM_CATALOG, type SnackId, totalWeight } from '../backpack/items'
import { useBackpack } from '../backpack/store'
import { payAtShop } from '../bankFleetBridge'
import { FuelBill } from '../FuelBill'
import { playPosClear, playPosError, playPosKey } from '../posSounds'
import { formatMoney, shownCurrency, usePrefs } from '../prefs'
import {
  type Basket,
  SHELVES,
  basketEntries,
  basketTotal,
  basketWords,
  changeBasket,
  fitsBackpack,
  mostOf,
  takenBasket,
} from './basket'
import shelves from './pictures/prateleira.jpg'
import { playDoorBell } from './sounds'
import './shop.css'

const WORDS = {
  pt: {
    name: 'Conveniência',
    ticket: 'Sua compra',
    total: 'Total',
    balance: 'Saldo Nupay',
    backpack: 'Mochila',
    empty: 'Clique num produto para pegar.',
    pay: 'Pagar',
    items: (count: number) => (count === 1 ? '1 item' : `${count} itens`),
    attendant: 'Atendente',
    seller: 'CONVENIÊNCIA RODOVIA LTDA',
    leave: 'Sair da loja',
    add: 'Pôr na cesta',
    remove: 'Tirar da cesta',
    full: 'Não cabe na mochila: tire algo ou guarde no porta-luvas.',
    out: 'Acabou',
    poor: 'Saldo insuficiente.',
    unsure: 'O jogo não respondeu. Confira o saldo no Nupay antes de tentar de novo.',
    failed: 'O pagamento não passou. Nada foi cobrado.',
    done: 'Compra feita! Está na sua mochila (tecla I).',
  },
  en: {
    name: 'Convenience store',
    ticket: 'Your purchase',
    total: 'Total',
    balance: 'Nupay balance',
    backpack: 'Backpack',
    empty: 'Click a product to take it.',
    pay: 'Pay',
    items: (count: number) => (count === 1 ? '1 item' : `${count} items`),
    attendant: 'Shop clerk',
    seller: 'HIGHWAY CONVENIENCE STORE',
    leave: 'Leave the shop',
    add: 'Add to basket',
    remove: 'Take out of basket',
    full: "It doesn't fit in the backpack: take something out, or use the glovebox.",
    out: 'Sold out',
    poor: 'Not enough money.',
    unsure: "The game didn't answer. Check your balance in Nupay before trying again.",
    failed: "The payment didn't go through. Nothing was charged.",
    done: "Done! It's in your backpack (I key).",
  },
} as const

/**
 * The fuel station's convenience store (owner 2026-12-28): the shelves, the basket, paid on the card machine from the
 * game's account. Walked into (owner 2026-12-29), what was taken off its shelves comes with it, straight to the machine.
 */
export function Shop({ language }: { language: 'pt' | 'en' }) {
  const t = WORDS[language]
  const wallet = useLive((state) => state.wallet)
  const prefs = usePrefs()
  const backpack = useBackpack((state) => state.backpack)
  const [basket, setBasket] = useState<Basket>(() => takenBasket(usePaper.getState().basket))
  const [taken] = useState(() => basketTotal(basket) > 0)
  // What the store still has, less what's bought meanwhile on its page.
  const [stock, setStock] = useState(() => usePaper.getState().stock)
  const [bought, setBought] = useState<Basket>({})
  const [fitted] = useState(() => fitsBackpack(backpack, basket))
  // The card machine out, with this sale's number.
  const [machine, setMachine] = useState(() => (taken && fitted ? saleNumber() : 0))
  const [note, setNote] = useState<{ text: string; good: boolean } | null>(() =>
    fitted ? null : { text: t.full, good: false },
  )
  useEffect(() => {
    if (!taken) playDoorBell()
  }, [taken])

  const game = wallet?.currency ?? 'EUR'
  const money = (amount: number) => formatMoney(amount, game, shownCurrency(prefs.currency, game), language)
  const total = basketTotal(basket)
  const balance = wallet?.balance ?? null
  const kg = totalWeight(backpack) + totalWeight(basketEntries(basket))
  const weight = kg.toLocaleString(language === 'pt' ? 'pt-BR' : 'en-US', { maximumFractionDigits: 1 })

  const change = (id: SnackId, by: 1 | -1) => {
    if (by === 1 && (basket[id] ?? 0) >= mostOf(stock, id)) return
    const next = changeBasket(basket, id, by)
    if (by === 1 && !fitsBackpack(backpack, next)) {
      playPosError()
      setNote({ text: t.full, good: false })
      return
    }
    if (by === 1) playPosKey()
    else playPosClear()
    setNote(null)
    setBasket(next)
  }

  const pay = () => {
    if (total === 0) return
    if (!fitsBackpack(backpack, basket)) {
      playPosError()
      setNote({ text: t.full, good: false })
      return
    }
    if (balance !== null && balance < total) {
      playPosError()
      setNote({ text: t.poor, good: false })
      return
    }
    setNote(null)
    setMachine(saleNumber())
  }

  /** Takes the money from the game's account; paid, it's all in the backpack at once. */
  const charge = async (): Promise<string | null> => {
    if (balance !== null && balance < total) return t.poor
    const answer: BankAnswer = await payAtShop(total, basketWords(basket, language))
    if (answer === 'ok') {
      useBackpack.getState().addBought(basketEntries(basket))
      return null
    }
    return answer === 'insufficientFunds' ? t.poor : answer === 'noAnswer' ? t.unsure : t.failed
  }

  const sold = SHELVES.flatMap((shelf) => shelf.items).filter(({ id }) => basket[id])
  if (machine !== 0) {
    return (
      <main className="handset shell is-paper">
        <FuelBill
          key={machine}
          bill={{ id: machine, amount: 1, price: total, total, sign: '', gallons: false }}
          language={language}
          sale={{
            title: `${t.name} · ${t.items(sold.reduce((sum, { id }) => sum + (basket[id] ?? 0), 0))}`,
            seller: t.seller,
            lines: sold.map(({ id, price }) => ({
              name: `${basket[id]}x ${ITEM_CATALOG[id].shortName[language]}`,
              price: money(price * (basket[id] ?? 0)),
            })),
            total: money(total),
            attendant: t.attendant,
            charge,
            done: (paid) => {
              if (taken) {
                postToHost({ type: 'paperDone', collected: paid, bought: paid ? basket : {} })
                return
              }
              setMachine(0)
              if (paid) {
                const all: Basket = { ...bought }
                const left = stock && { ...stock }
                for (const { id } of sold) {
                  all[id] = (all[id] ?? 0) + (basket[id] ?? 0)
                  if (left) left[id] = Math.max(0, (left[id] ?? 0) - (basket[id] ?? 0))
                }
                setBought(all)
                setStock(left)
                setBasket({})
                setNote({ text: t.done, good: true })
              }
            },
          }}
        />
      </main>
    )
  }

  return (
    <main className="handset shell is-paper is-shop">
      <section className="shop">
        <header className="shop-head">
          <h1>{t.name}</h1>
          <p>
            {t.balance} <strong>{balance === null ? '—' : money(balance)}</strong>
          </p>
        </header>

        <div className="shop-shelves">
          <img src={shelves} alt="" draggable={false} />
          {SHELVES.map((shelf) =>
            shelf.items.map(({ id, price }, index) => {
              const count = basket[id] ?? 0
              const name = ITEM_CATALOG[id].shortName[language]
              const width = 100 / shelf.items.length
              return (
                <button
                  key={id}
                  type="button"
                  className="shop-item"
                  style={{
                    left: `${index * width}%`,
                    width: `${width}%`,
                    top: `${shelf.top * 100}%`,
                    height: `calc(${(shelf.rail - shelf.top) * 100}% + 34px)`,
                  }}
                  aria-label={`${t.add}: ${name}`}
                  disabled={count >= mostOf(stock, id)}
                  onClick={() => change(id, 1)}
                >
                  <span className={shelf.items.length > 4 ? 'shop-tag is-narrow' : 'shop-tag'}>
                    <span>{name}</span>
                    <strong>{mostOf(stock, id) === 0 ? t.out : money(price)}</strong>
                  </span>
                  {count > 0 && <span className="shop-count">{count}</span>}
                </button>
              )
            }),
          )}
        </div>

        <footer className="shop-counter">
          <div className="shop-ticket">
            <h2>{t.ticket}</h2>
            {total === 0 ? (
              <p>{t.empty}</p>
            ) : (
              <ul>
                {sold.map(({ id, price }) => {
                  const name = ITEM_CATALOG[id].shortName[language]
                  return (
                    <li key={id}>
                      <button type="button" aria-label={`${t.remove}: ${name}`} onClick={() => change(id, -1)}>
                        −
                      </button>
                      <span>
                        {basket[id]} {name}
                      </span>
                      <span>{money(price * (basket[id] ?? 0))}</span>
                    </li>
                  )
                })}
              </ul>
            )}
            <div className="shop-total">
              <span>{t.total}</span>
              <strong>{money(total)}</strong>
            </div>
          </div>
          <div className="shop-till">
            <p className={`shop-note${note ? (note.good ? ' is-good' : ' is-bad') : ''}`} role="status">
              {note?.text ?? `${t.backpack}: ${weight} / ${BACKPACK_MAX_KG} kg`}
            </p>
            <button type="button" className="shop-pay" disabled={total === 0} onClick={pay}>
              {total > 0 ? `${t.pay} ${money(total)}` : t.pay}
            </button>
            <button
              type="button"
              className="shop-leave"
              onClick={() => postToHost({ type: 'paperDone', collected: basketTotal(bought) > 0, bought })}
            >
              {t.leave}
            </button>
          </div>
        </footer>
      </section>
    </main>
  )
}

/** A number for a sale (its receipt's), never 0. */
function saleNumber(): number {
  return 1 + Math.floor(Math.random() * 999_998)
}
