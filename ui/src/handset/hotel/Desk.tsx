import { useState } from 'react'
import { useLive } from '../../cabin/state/store'
import { type BankAnswer, postToHost } from '../../shared/host'
import { payAtShop } from '../bankFleetBridge'
import { FuelBill } from '../FuelBill'
import { formatMoney, shownCurrency, usePrefs } from '../prefs'
import { NIGHT } from './night'

const WORDS = {
  pt: {
    title: 'Hotel Estrada · 1 diária',
    night: '1x Quarto 101 (24 h)',
    attendant: 'Recepção',
    poor: 'Saldo insuficiente.',
    unsure: 'O jogo não respondeu. Confira o saldo no Nupay antes de tentar de novo.',
    failed: 'O pagamento não passou. Nada foi cobrado.',
  },
  en: {
    title: 'Hotel Estrada · 1 night',
    night: '1x Room 101 (24 h)',
    attendant: 'Reception',
    poor: 'Not enough money.',
    unsure: "The game didn't answer. Check your balance in Nupay before trying again.",
    failed: "The payment didn't go through. Nothing was charged.",
  },
} as const

/** The hotel's desk (owner 2026-12-31): the night paid on the card machine, from the game's account. */
export function Desk({ language }: { language: 'pt' | 'en' }) {
  const t = WORDS[language]
  const wallet = useLive((state) => state.wallet)
  const prefs = usePrefs()
  const [number] = useState(() => 1 + Math.floor(Math.random() * 999_998))
  const game = wallet?.currency ?? 'EUR'
  const price = formatMoney(NIGHT, game, shownCurrency(prefs.currency, game), language)
  const balance = wallet?.balance ?? null

  const charge = async (): Promise<string | null> => {
    if (balance !== null && balance < NIGHT) return t.poor
    const answer: BankAnswer = await payAtShop(NIGHT, t.title)
    if (answer === 'ok') return null
    return answer === 'insufficientFunds' ? t.poor : answer === 'noAnswer' ? t.unsure : t.failed
  }

  return (
    <main className="handset shell is-paper">
      <FuelBill
        bill={{ id: number, amount: 1, price: NIGHT, total: NIGHT, sign: '', gallons: false }}
        language={language}
        sale={{
          title: t.title,
          seller: 'HOTEL ESTRADA LTDA',
          lines: [{ name: t.night, price }],
          total: price,
          attendant: t.attendant,
          charge,
          done: (paid) => postToHost({ type: 'paperDone', collected: paid, bought: {} }),
        }}
      />
    </main>
  )
}
