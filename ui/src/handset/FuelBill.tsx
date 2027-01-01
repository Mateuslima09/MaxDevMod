import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useLive } from '../cabin/state/store'
import { type FuelBill as Bill, postToHost } from '../shared/host'
import { CardGraphic } from './NupayCardTab'
import { receiptCodes, verifyNupayPin } from './nupayCard'
import { playPosApproved, playPosCardInsert, playPosClear, playPosError, playPosKey, playPosPrint } from './posSounds'
import { convert, type Currency, usePrefs } from './prefs'
import './pos.css'

type PayMode = 'debit' | 'credit'
type PosStep = 'method' | 'insert' | 'inserting' | 'pin' | 'processing' | 'refused' | 'approved' | 'receipt'

/** Something else than fuel paid on the machine (the shop's basket): charged as the machine says it's authorizing. */
export type Sale = {
  /** On the machine's screen, over the total. */
  title: string
  /** The seller and what's sold, on the receipt. */
  seller: string
  lines: { name: string; price: string }[]
  total: string
  /** Who says a card is needed. */
  attendant: string
  /** Charges it: `null` once paid, or why not. */
  charge: (mode: PayMode) => Promise<string | null>
  /** The machine put down, paid or not. */
  done: (paid: boolean) => void
}

/** The money a pump's sign stands for. */
function currencyOf(sign: string): Currency {
  if (sign.includes('R$')) return 'BRL'
  if (sign.includes('€')) return 'EUR'
  return 'USD'
}

/** A sum as the language writes it, with the pump's sign. */
function money(value: number, sign: string, language: 'en' | 'pt'): string {
  const number = value.toLocaleString(language === 'pt' ? 'pt-BR' : 'en-US', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })
  return `${sign} ${number}`
}

/** Formats current date/time for the status bar and thermal receipt. */
function receiptStamp(now: Date, language: 'en' | 'pt'): { date: string; time: string; shortTime: string } {
  const locale = language === 'pt' ? 'pt-BR' : 'en-US'
  return {
    date: now.toLocaleDateString(locale, { day: '2-digit', month: '2-digit', year: 'numeric' }),
    time: now.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false }),
    shortTime: now.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit', hour12: false }),
  }
}

/**
 * Fuel payment at the pump's attendant (owner 2026-12-07):
 * - Without a Nupay card: shows the attendant's message guiding the player to Nupay > Card on the phone.
 * - With an active card: opens a realistic Brazilian-style POS terminal (printer hood with MaxDevMod branding,
 *   bright screen, side magstripe reader, authentic 4x4 keypad with red/yellow/tall-green right column, bottom
 *   chip-card slot, sounds, and realistic thermal customer receipt).
 */
export function FuelBill({ bill, language, sale }: { bill: Bill; language: 'en' | 'pt'; sale?: Sale }) {
  const words = WORDS[language]
  const card = usePrefs().nupayCard
  const gameCurrency = useLive((state) => state.wallet?.currency ?? 'USD')

  const [step, setStep] = useState<PosStep>('method')
  const [mode, setMode] = useState<PayMode>('debit')
  const [pin, setPin] = useState('')
  const [pinWrong, setPinWrong] = useState(false)
  const [paidAt, setPaidAt] = useState<Date | null>(null)
  const [finished, setFinished] = useState(false)
  const [refusal, setRefusal] = useState('')
  const charging = useRef(false)
  const saleNow = useRef(sale)
  saleNow.current = sale
  const total = sale?.total ?? money(bill.total, bill.sign, language)

  const unit = bill.gallons ? words.gallons : words.litres
  const amount = bill.amount.toLocaleString(language === 'pt' ? 'pt-BR' : 'en-US', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })
  const codes = useMemo(() => receiptCodes(bill.id, bill.total), [bill.id, bill.total])
  const openedAt = useMemo(() => new Date(), [])

  const completePayment = useCallback(() => {
    if (finished) return
    setFinished(true)
    if (saleNow.current) {
      saleNow.current.done(true)
      return
    }
    const game = Math.round(-convert(bill.total, currencyOf(bill.sign), gameCurrency))
    const modeTag = mode === 'debit' ? words.debitShort : words.creditShort
    postToHost({
      type: 'fuelPaid',
      id: bill.id,
      amount: game,
      detail: `${words.diesel} · ${amount} ${unit} (${modeTag})`,
    })
  }, [finished, bill, gameCurrency, mode, words.debitShort, words.creditShort, words.diesel, amount, unit])

  const cancelBill = useCallback(() => {
    // Being charged: not to be put down till it's known.
    if (saleNow.current && step === 'processing') return
    playPosClear()
    if (step === 'approved' || step === 'receipt') {
      completePayment()
      return
    }
    if (saleNow.current) {
      saleNow.current.done(false)
      return
    }
    postToHost({ type: 'fuelPutDown', id: bill.id })
  }, [step, completePayment, bill.id])

  const chooseMode = useCallback((nextMode: PayMode) => {
    playPosKey()
    setMode(nextMode)
    setStep('insert')
  }, [])

  const insertCard = useCallback(() => {
    if (step !== 'insert') return
    playPosCardInsert()
    setStep('inserting')
  }, [step])

  useEffect(() => {
    if (step !== 'inserting') return
    const timer = window.setTimeout(() => {
      setStep('pin')
    }, 460)
    return () => window.clearTimeout(timer)
  }, [step])

  useEffect(() => {
    if (step !== 'processing') return
    const approve = () => {
      playPosApproved()
      setPaidAt(new Date())
      setStep('approved')
    }
    const timer = window.setTimeout(() => {
      const charge = saleNow.current?.charge
      if (!charge) {
        approve()
        return
      }
      if (charging.current) return
      charging.current = true
      void charge(mode).then((why) => {
        charging.current = false
        if (why === null) {
          approve()
          return
        }
        playPosError()
        setRefusal(why)
        setPin('')
        setStep('refused')
      })
    }, 680)
    return () => window.clearTimeout(timer)
  }, [step, mode])

  const confirmPin = useCallback(
    (digits: string) => {
      if (digits.length < 4) return
      if (verifyNupayPin(card, digits)) {
        playPosKey()
        setPinWrong(false)
        setStep('processing')
      } else {
        playPosError()
        setPinWrong(true)
        setPin('')
      }
    },
    [card],
  )

  const pressDigit = useCallback(
    (digit: string) => {
      if (step === 'method') {
        if (digit === '1') chooseMode('debit')
        if (digit === '2') chooseMode('credit')
        return
      }
      if (step === 'approved') {
        if (digit === '1') {
          playPosPrint()
          setStep('receipt')
        } else if (digit === '2') {
          playPosKey()
          completePayment()
        }
        return
      }
      if (step !== 'pin' || pin.length >= 4) return
      playPosKey()
      setPinWrong(false)
      setPin((prev) => prev + digit)
    },
    [step, pin.length, chooseMode, completePayment],
  )

  const pressClear = useCallback(() => {
    if (step === 'pin') {
      playPosClear()
      setPinWrong(false)
      if (pin.length > 0) {
        setPin((prev) => prev.slice(0, -1))
      } else {
        setStep('method')
      }
      return
    }
    if (step === 'insert' || step === 'refused') {
      playPosClear()
      setStep('method')
    }
  }, [step, pin.length])

  const pressEnter = useCallback(() => {
    if (step === 'insert') {
      insertCard()
      return
    }
    if (step === 'pin') {
      confirmPin(pin)
      return
    }
    if (step === 'refused') {
      playPosKey()
      setStep('method')
      return
    }
    if (step === 'approved') {
      playPosPrint()
      setStep('receipt')
      return
    }
    if (step === 'receipt') {
      playPosKey()
      completePayment()
    }
  }, [step, insertCard, confirmPin, pin, completePayment])

  // Physical keyboard support (numbers, Enter, Backspace, Escape) while paying on the card machine.
  useEffect(() => {
    if (!card) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key >= '0' && event.key <= '9') {
        event.preventDefault()
        pressDigit(event.key)
      } else if (event.key === 'Enter') {
        event.preventDefault()
        pressEnter()
      } else if (event.key === 'Backspace') {
        event.preventDefault()
        pressClear()
      } else if (event.key === 'Escape') {
        event.preventDefault()
        cancelBill()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [card, pressDigit, pressEnter, pressClear, cancelBill])

  // Player does not have a Nupay card yet: show the attendant's message directing them to Nupay > Card.
  if (!card) {
    return (
      <article className="pos-nocard">
        <header className="pos-nocard-head">
          <div className="pos-nocard-brand">
            <img src="./maxdevmod-logo.png" alt="" className="pos-logo-img" />
            <span>MAXDEVMOD PAY</span>
          </div>
          <button type="button" className="pos-close-btn" aria-label={words.close} onClick={cancelBill}>
            ×
          </button>
        </header>

        <section className="pos-nocard-body">
          <div className="pos-attendant-card">
            <div className="pos-attendant-avatar" aria-hidden="true">
              <svg viewBox="0 0 24 24">
                <path d="M5 3h8a1 1 0 0 1 1 1v7h1a2 2 0 0 1 2 2v4a1 1 0 0 0 2 0V9l-2-2 1.4-1.4L21 8.2V17a3 3 0 0 1-6 0v-4h-1v8H4V4a1 1 0 0 1 1-1Zm1 2v5h6V5Z" />
              </svg>
            </div>
            <div>
              <span className="pos-attendant-role">{sale?.attendant ?? words.attendantSays}</span>
              <p className="pos-attendant-speech">“{words.noCardSpeech}”</p>
            </div>
          </div>

          <div className="pos-nocard-steps">
            <div className="pos-nocard-step">
              <b>1</b>
              <span>{words.step1}</span>
            </div>
            <div className="pos-nocard-step">
              <b>2</b>
              <span>{words.step2}</span>
            </div>
            <div className="pos-nocard-step">
              <b>3</b>
              <span>{words.step3}</span>
            </div>
          </div>

          <dl className="pos-nocard-bill">
            {!sale && (
              <>
                <dt>{words.diesel}</dt>
                <dd>
                  {amount} {unit}
                </dd>
              </>
            )}
            <dt>{words.total}</dt>
            <dd className="strong">{total}</dd>
          </dl>

          <button type="button" className="pos-nocard-btn" onClick={cancelBill}>
            {words.understood}
          </button>
        </section>
      </article>
    )
  }

  const cardInserted = step === 'inserting' || step === 'pin' || step === 'processing' || step === 'approved'
  const stamp = receiptStamp(paidAt ?? openedAt, language)
  const modeLabel = mode === 'debit' ? words.debitLabel : words.creditLabel
  const keysLocked = step === 'processing' || step === 'inserting'

  // Thermal receipt view: realistic printed customer slip emerging from the top printer hood.
  if (step === 'receipt') {
    return (
      <article className="pos-receipt-stage">
        <div className="pos-printer-hood">
          <div className="pos-printer-cap">
            <img src="./maxdevmod-logo.png" alt="" className="pos-logo-img" />
            <span>MaxDevMod</span>
            <small>PAY</small>
          </div>
          <div className="pos-printer-slot" aria-hidden="true" />
        </div>

        <div className="pos-receipt-scroll">
          <div className="pos-receipt-paper" role="document" aria-label={words.receiptAria}>
            <div className="pos-receipt-edge top" aria-hidden="true" />
            <div className="pos-receipt-inner">
              <div className="pos-rcpt-center pos-rcpt-title">MAXDEVMOD PAY</div>
              <div className="pos-rcpt-center pos-rcpt-sub">{words.customerCopy}</div>
              <div className="pos-rcpt-center pos-rcpt-sub">{words.saleSlip}</div>

              <div className="pos-rcpt-sep" />

              <div className="pos-rcpt-bold">{sale?.seller ?? words.stationName}</div>
              <div className="pos-rcpt-small">{words.stationDoc}</div>
              <div className="pos-rcpt-row">
                <span>
                  {stamp.date} {stamp.time}
                </span>
                <span>TERM: MDM-04</span>
              </div>

              <div className="pos-rcpt-sep" />

              {sale ? (
                sale.lines.map((line) => (
                  <div key={line.name} className="pos-rcpt-row">
                    <span>{line.name}</span>
                    <span>{line.price}</span>
                  </div>
                ))
              ) : (
                <>
                  <div className="pos-rcpt-row pos-rcpt-bold">
                    <span>{words.dieselItem}</span>
                    <span>{total}</span>
                  </div>
                  <div className="pos-rcpt-row pos-rcpt-small">
                    <span>
                      {amount} {unit} × {money(bill.price, bill.sign, language)}
                    </span>
                  </div>
                </>
              )}

              <div className="pos-rcpt-sep" />

              <div className="pos-rcpt-row pos-rcpt-total">
                <span>{words.totalUpper}</span>
                <span>{total}</span>
              </div>

              <div className="pos-rcpt-sep" />

              <div className="pos-rcpt-row pos-rcpt-bold">
                <span>NUPAY {modeLabel}</span>
                <span>{words.approvedShort}</span>
              </div>
              <div className="pos-rcpt-row pos-rcpt-small">
                <span>{words.cardMask}</span>
                <span>•••• •••• •••• {card.last4}</span>
              </div>
              <div className="pos-rcpt-row pos-rcpt-small">
                <span>{words.holderShort}</span>
                <span>{card.holder}</span>
              </div>
              <div className="pos-rcpt-row pos-rcpt-small">
                <span>AUT: {codes.auth}</span>
                <span>NSU: {codes.nsu}</span>
              </div>
              <div className="pos-rcpt-row pos-rcpt-small">
                <span>DOC: {codes.doc}</span>
                <span>CV: {String(bill.id).padStart(6, '0')}</span>
              </div>

              <div className="pos-rcpt-sep" />

              <div className="pos-rcpt-center pos-rcpt-auth">{words.pinVerified}</div>
              <div className="pos-rcpt-barcode" aria-hidden="true">
                <ReceiptBarcode seed={bill.id} />
              </div>
              <div className="pos-rcpt-center pos-rcpt-thanks">{words.thanks}</div>
            </div>
            <div className="pos-receipt-edge bottom" aria-hidden="true" />
          </div>
        </div>

        <button type="button" className="pos-receipt-done" onClick={completePayment}>
          {words.keepReceipt}
        </button>
      </article>
    )
  }

  return (
    <div className="pos-shell">
      <article className="pos-machine">
        {/* Side magnetic stripe reader ridge (classic Brazilian POS silhouette) */}
        <div className="pos-side-reader" aria-hidden="true" />

        {/* Upper rounded thermal printer hood with MaxDevMod Pay faceplate */}
        <header className="pos-hood">
          <div className="pos-hood-slot" aria-hidden="true" />
          <div className="pos-hood-plate">
            <img src="./maxdevmod-logo.png" alt="" className="pos-hood-logo" />
            <div className="pos-hood-brand">
              <strong>MaxDevMod</strong>
              <span>PAY</span>
            </div>
            {step !== 'processing' && step !== 'approved' && (
              <button type="button" className="pos-close-btn" aria-label={words.close} onClick={cancelBill}>
                ×
              </button>
            )}
          </div>
        </header>

        {/* Glossy framed bright POS display (CrediSIS / Moderninha Pro style) */}
        <div className="pos-bezel">
          <section className={`pos-display${pinWrong ? ' is-error' : ''}${step === 'approved' ? ' is-ok' : ''}`}>
            <div className="pos-status-bar">
              <span>{stamp.shortTime}</span>
              <span className="pos-status-icons">
                <span>4G</span>
                <svg viewBox="0 0 16 12" aria-hidden="true">
                  <rect x="1" y="8" width="2" height="4" rx="0.5" />
                  <rect x="4.5" y="6" width="2" height="6" rx="0.5" />
                  <rect x="8" y="3.5" width="2" height="8.5" rx="0.5" />
                  <rect x="11.5" y="1" width="2" height="11" rx="0.5" />
                </svg>
                <span className="pos-battery" aria-hidden="true">
                  <i />
                </span>
              </span>
            </div>

            <div className="pos-display-body">
              <div className="pos-display-head">
                <span className="pos-display-station">{sale?.title ?? `${words.diesel} · ${amount} ${unit}`}</span>
                <strong className="pos-display-amount">{total}</strong>
              </div>

              {step === 'method' && (
                <div className="pos-display-step">
                  <p className="pos-display-prompt">{words.chooseMethod}</p>
                  <div className="pos-mode-grid">
                    <button type="button" className="pos-mode-btn" onClick={() => chooseMode('debit')}>
                      <span className="pos-mode-num">1</span>
                      <b>{words.debitShort}</b>
                    </button>
                    <button type="button" className="pos-mode-btn" onClick={() => chooseMode('credit')}>
                      <span className="pos-mode-num">2</span>
                      <b>{words.creditShort}</b>
                    </button>
                  </div>
                </div>
              )}

              {(step === 'insert' || step === 'inserting') && (
                <div className="pos-display-step">
                  <span className="pos-mode-pill">{modeLabel}</span>
                  <p className="pos-display-prompt">
                    {step === 'inserting' ? words.readingChip : words.insertCardPrompt}
                  </p>
                  <p className="pos-display-sub">{step === 'inserting' ? words.doNotRemove : words.tapCardBelow}</p>
                </div>
              )}

              {step === 'pin' && (
                <div className="pos-display-step">
                  <span className="pos-mode-pill">
                    {modeLabel} · •••• {card.last4}
                  </span>
                  <p className={`pos-display-prompt${pinWrong ? ' err' : ''}`}>
                    {pinWrong ? words.wrongPin : words.enterPin}
                  </p>
                  <div className="pos-pin-boxes" aria-label={words.pinAria}>
                    {[0, 1, 2, 3].map((slot) => (
                      <span key={slot} className={`pos-pin-box${slot < pin.length ? ' filled' : ''}`}>
                        {slot < pin.length ? '●' : ''}
                      </span>
                    ))}
                  </div>
                  {pinWrong && <p className="pos-wrong-hint">{words.forgotHint}</p>}
                </div>
              )}

              {step === 'processing' && (
                <div className="pos-display-step">
                  <span className="pos-mode-pill">{modeLabel}</span>
                  <p className="pos-display-prompt">{words.processing}</p>
                  <p className="pos-display-sub">{words.connectingNupay}</p>
                </div>
              )}

              {step === 'refused' && (
                <div className="pos-display-step">
                  <p className="pos-display-prompt err">{words.refused}</p>
                  <p className="pos-display-sub">{refusal}</p>
                </div>
              )}

              {step === 'approved' && (
                <div className="pos-display-step pos-approved-box">
                  <div className="pos-approved-title">
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4Z" />
                    </svg>
                    <span>{words.approvedTitle}</span>
                  </div>
                  <p className="pos-receipt-ask">{words.askReceipt}</p>
                  <div className="pos-receipt-choices">
                    <button
                      type="button"
                      className="pos-choice-yes"
                      onClick={() => {
                        playPosPrint()
                        setStep('receipt')
                      }}
                    >
                      {words.yesReceipt}
                    </button>
                    <button
                      type="button"
                      className="pos-choice-no"
                      onClick={() => {
                        playPosKey()
                        completePayment()
                      }}
                    >
                      {words.noReceipt}
                    </button>
                  </div>
                </div>
              )}
            </div>
          </section>
        </div>

        {/* Authentic 4x4 Brazilian POS physical keypad: 3 digit columns + red/yellow/tall-green column */}
        <section className="pos-keypad" aria-label={words.keypadAria}>
          {/* Row 1 */}
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('1')}>
            <b>1</b>
            <span>QZ.</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('2')}>
            <b>2</b>
            <span>ABC</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('3')}>
            <b>3</b>
            <span>DEF</span>
          </button>
          <button type="button" className="pos-key pos-key-red" onClick={cancelBill} aria-label={words.keyCancel}>
            <b>×</b>
          </button>

          {/* Row 2 */}
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('4')}>
            <b>4</b>
            <span>GHI</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('5')}>
            <b>5</b>
            <span>JKL</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('6')}>
            <b>6</b>
            <span>MNO</span>
          </button>
          <button
            type="button"
            className="pos-key pos-key-yellow"
            disabled={keysLocked || step === 'approved'}
            onClick={pressClear}
            aria-label={words.keyClear}
          >
            <b>←</b>
          </button>

          {/* Row 3 */}
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('7')}>
            <b>7</b>
            <span>PRS</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('8')}>
            <b>8</b>
            <span>TUV</span>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('9')}>
            <b>9</b>
            <span>WXY</span>
          </button>
          {/* Tall green Enter key spanning rows 3 and 4 */}
          <button
            type="button"
            className="pos-key pos-key-green"
            disabled={keysLocked || step === 'method' || (step === 'pin' && pin.length < 4)}
            onClick={pressEnter}
            aria-label={words.keyEnter}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="7" fill="none" stroke="currentColor" strokeWidth="2.4" />
            </svg>
          </button>

          {/* Row 4 */}
          <button
            type="button"
            className="pos-key pos-key-aux"
            disabled={step !== 'approved'}
            onClick={() => {
              if (step === 'approved') {
                playPosPrint()
                setStep('receipt')
              }
            }}
            aria-label={words.yesReceipt}
          >
            <svg viewBox="0 0 20 20" aria-hidden="true">
              <path d="M5 3h10v4H5V3Zm-2 5h14v6h-2v3H5v-3H3V8Zm4 5v2h6v-2H7Z" />
            </svg>
          </button>
          <button type="button" className="pos-key" disabled={keysLocked} onClick={() => pressDigit('0')}>
            <b>0</b>
            <span>,*</span>
          </button>
          <button
            type="button"
            className="pos-key pos-key-aux"
            disabled={keysLocked || step === 'approved'}
            onClick={() => {
              if (step !== 'method') {
                playPosClear()
                setPin('')
                setPinWrong(false)
                setStep('method')
              }
            }}
          >
            <span className="pos-menu-txt">MENU #</span>
          </button>
        </section>

        {/* Bottom chip-card icon & slot */}
        <div className="pos-chin">
          <div className="pos-chin-icon" aria-hidden="true">
            <span />
            <small>CHIP</small>
          </div>
          <div className="pos-card-slot" aria-hidden="true" />
        </div>
      </article>

      {/* Interactive Nupay card sticking into the bottom slot */}
      {step === 'insert' && (
        <button type="button" className="pos-card-insert-btn" onClick={insertCard}>
          <CardGraphic card={card} language={language} compact />
          <span className="pos-card-insert-cta">{words.clickToInsert}</span>
        </button>
      )}
      {cardInserted && (
        <div className="pos-card-docked" aria-hidden="true">
          <span className="pos-card-docked-chip" />
          <span className="pos-card-docked-label">NUPAY •••• {card.last4}</span>
        </div>
      )}
    </div>
  )
}

/** Crisp SVG thermal barcode derived deterministically from the bill id. */
function ReceiptBarcode({ seed }: { seed: number }) {
  const bars: { x: number; w: number }[] = []
  let x = 2
  let state = (seed * 1103515245 + 12345) >>> 0
  while (x < 196) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    const w = (state % 3) + 1
    bars.push({ x, w })
    x += w + ((state >>> 8) % 2) + 1
  }
  return (
    <svg viewBox="0 0 200 28" preserveAspectRatio="none">
      {bars.map((bar) => (
        <rect key={bar.x} x={bar.x} y={0} width={bar.w} height={28} fill="#1f1d1a" />
      ))}
    </svg>
  )
}

const WORDS = {
  en: {
    close: 'Cancel',
    diesel: 'Diesel',
    litres: 'L',
    gallons: 'gal',
    total: 'Total',
    attendantSays: 'Fuel attendant',
    noCardSpeech:
      "You don't have a card yet! Open your phone and create your Nupay card in the Card tab so you can pay here.",
    step1: 'Press Alt+4 to open your phone',
    step2: 'Open Nupay and tap the Card tab',
    step3: 'Create your card with a 4-digit PIN and come back',
    understood: 'Got it, I will create my card',
    chooseMethod: 'Select payment type',
    debitShort: 'DEBIT',
    creditShort: 'CREDIT',
    debitLabel: 'DEBIT',
    creditLabel: 'CREDIT',
    insertCardPrompt: 'Insert your card',
    readingChip: 'Reading chip...',
    doNotRemove: 'Do not remove the card',
    tapCardBelow: 'Click the Nupay card below',
    enterPin: 'Enter 4-digit PIN',
    wrongPin: 'Incorrect PIN',
    forgotHint: 'Forgot it? Reset your PIN in Nupay > Card.',
    pinAria: '4-digit card PIN',
    processing: 'Authorizing...',
    connectingNupay: 'Connecting to Nupay',
    refused: 'NOT APPROVED',
    approvedTitle: 'APPROVED!',
    askReceipt: 'Print customer receipt?',
    yesReceipt: 'YES · PRINT',
    noReceipt: 'NO · FINISH',
    keypadAria: 'Card machine keypad',
    keyCancel: 'Cancel',
    keyClear: 'Clear',
    keyEnter: 'Confirm',
    clickToInsert: 'Click to insert card ▲',
    receiptAria: 'Customer payment receipt',
    customerCopy: 'CUSTOMER COPY',
    saleSlip: 'PAYMENT RECEIPT',
    stationName: 'HIGHWAY FUEL STATION',
    stationDoc: 'TAX ID 42.819.305/0001-74',
    dieselItem: 'DIESEL S10',
    totalUpper: 'TOTAL PAID',
    approvedShort: 'APPROVED',
    cardMask: 'CARD',
    holderShort: 'HOLDER',
    pinVerified: 'VERIFIED BY 4-DIGIT PIN',
    thanks: 'THANK YOU — SAFE TRAVELS!',
    keepReceipt: 'Take receipt & finish',
  },
  pt: {
    close: 'Cancelar',
    diesel: 'Diesel',
    litres: 'L',
    gallons: 'gal',
    total: 'Total',
    attendantSays: 'Frentista',
    noCardSpeech:
      'Opa! Você ainda não tem cartão. Abra o celular e crie o seu na aba Cartão do Nupay para pagar aqui na maquininha.',
    step1: 'Aperte Alt+4 para abrir o celular',
    step2: 'Entre no Nupay e toque na aba Cartão',
    step3: 'Crie seu cartão com senha de 4 dígitos e volte aqui',
    understood: 'Entendi, vou criar no Nupay',
    chooseMethod: 'Selecione a forma de pagamento',
    debitShort: 'DÉBITO',
    creditShort: 'CRÉDITO',
    debitLabel: 'DÉBITO',
    creditLabel: 'CRÉDITO À VISTA',
    insertCardPrompt: 'Insira o cartão',
    readingChip: 'Lendo o chip...',
    doNotRemove: 'Não retire o cartão',
    tapCardBelow: 'Clique no cartão Nupay abaixo',
    enterPin: 'Digite sua senha',
    wrongPin: 'Senha incorreta',
    forgotHint: 'Esqueceu? Redefina no Nupay › Cartão.',
    pinAria: 'Senha de 4 dígitos',
    processing: 'Processando...',
    connectingNupay: 'Autorizando no Nupay',
    refused: 'NÃO AUTORIZADO',
    approvedTitle: 'APROVADO!',
    askReceipt: 'Deseja imprimir a via do cliente?',
    yesReceipt: 'SIM · IMPRIMIR',
    noReceipt: 'NÃO · CONCLUIR',
    keypadAria: 'Teclado da maquininha',
    keyCancel: 'Anular',
    keyClear: 'Corrigir',
    keyEnter: 'Confirmar',
    clickToInsert: 'Clique para inserir o cartão ▲',
    receiptAria: 'Cupom fiscal via do cliente',
    customerCopy: 'VIA DO CLIENTE',
    saleSlip: 'COMPROVANTE DE VENDA',
    stationName: 'AUTO POSTO RODOVIA LTDA',
    stationDoc: 'CNPJ 42.819.305/0001-74',
    dieselItem: 'DIESEL S10',
    totalUpper: 'TOTAL PAGO',
    approvedShort: 'AUTORIZADO',
    cardMask: 'CARTAO',
    holderShort: 'TITULAR',
    pinVerified: 'TRANSACAO APROVADA MEDIANTE SENHA',
    thanks: 'OBRIGADO E BOA VIAGEM!',
    keepReceipt: 'Guardar cupom e concluir',
  },
} as const
