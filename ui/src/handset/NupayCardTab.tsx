import { useEffect, useState } from 'react'
import { createNupayCard, isValidPin, type NupayCard, resetNupayCardPin } from './nupayCard'
import { playPosApproved, playPosClear, playPosError, playPosKey } from './posSounds'
import { setPrefs, usePrefs } from './prefs'

type Flow = 'idle' | 'create-pin' | 'create-confirm' | 'reset-pin' | 'reset-confirm'

/**
 * Nupay's "Card" tab (owner 2026-12-07):
 * - Players start without a card by default.
 * - Here they create their Nupay Debit/Credit card and pick a 4-digit PIN.
 * - If they forget the PIN later, they can reset it here at any time.
 */
export function NupayCardTab({
  language,
  onNotify,
}: {
  language: 'en' | 'pt'
  onNotify: (toast: { kind: 'ok' | 'err'; text: string }) => void
}) {
  const card = usePrefs().nupayCard
  const words = WORDS[language]
  const [flow, setFlow] = useState<Flow>('idle')
  const [holder, setHolder] = useState(language === 'pt' ? 'MOTORISTA' : 'DRIVER')
  const [firstPin, setFirstPin] = useState('')
  const [pinInput, setPinInput] = useState('')
  const [pinError, setPinError] = useState<string | null>(null)

  const inPinFlow = flow !== 'idle'
  const isConfirmStep = flow === 'create-confirm' || flow === 'reset-confirm'

  const startCreate = () => {
    setHolder(language === 'pt' ? 'MOTORISTA' : 'DRIVER')
    setFirstPin('')
    setPinInput('')
    setPinError(null)
    setFlow('create-pin')
    playPosKey()
  }

  const startReset = () => {
    setFirstPin('')
    setPinInput('')
    setPinError(null)
    setFlow('reset-pin')
    playPosKey()
  }

  const cancelFlow = () => {
    setFirstPin('')
    setPinInput('')
    setPinError(null)
    setFlow('idle')
    playPosClear()
  }

  const submitPin = (digits: string) => {
    if (!isValidPin(digits)) return
    if (flow === 'create-pin') {
      setFirstPin(digits)
      setPinInput('')
      setPinError(null)
      setFlow('create-confirm')
      playPosKey()
      return
    }
    if (flow === 'reset-pin') {
      setFirstPin(digits)
      setPinInput('')
      setPinError(null)
      setFlow('reset-confirm')
      playPosKey()
      return
    }
    if (digits !== firstPin) {
      playPosError()
      setPinError(words.pinMismatch)
      setPinInput('')
      return
    }
    if (flow === 'create-confirm') {
      const created = createNupayCard(digits, holder)
      setPrefs({ nupayCard: created })
      playPosApproved()
      setFlow('idle')
      setPinInput('')
      setFirstPin('')
      setPinError(null)
      onNotify({ kind: 'ok', text: words.createdToast })
      return
    }
    if (flow === 'reset-confirm' && card) {
      setPrefs({ nupayCard: resetNupayCardPin(card, digits) })
      playPosApproved()
      setFlow('idle')
      setPinInput('')
      setFirstPin('')
      setPinError(null)
      onNotify({ kind: 'ok', text: words.resetToast })
    }
  }

  const pushDigit = (digit: string) => {
    if (!inPinFlow || pinInput.length >= 4) return
    setPinError(null)
    const next = pinInput + digit
    setPinInput(next)
    playPosKey()
    if (next.length === 4) {
      submitPin(next)
    }
  }

  const backspace = () => {
    if (!inPinFlow || pinInput.length === 0) return
    setPinInput((prev) => prev.slice(0, -1))
    setPinError(null)
    playPosClear()
  }

  // Allow typing digits with the physical keyboard when in PIN entry.
  useEffect(() => {
    if (!inPinFlow) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (document.activeElement?.tagName === 'INPUT') return
      if (event.key >= '0' && event.key <= '9') {
        event.preventDefault()
        pushDigit(event.key)
      } else if (event.key === 'Backspace') {
        event.preventDefault()
        backspace()
      } else if (event.key === 'Escape') {
        event.preventDefault()
        cancelFlow()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  })

  if (inPinFlow) {
    return (
      <div className="nupay-section nupay-card-flow">
        <div className="nupay-card-flow-head">
          <h2 className="nupay-title">
            {flow === 'create-pin' || flow === 'create-confirm' ? words.createTitle : words.resetTitle}
          </h2>
          <p className="nupay-card-flow-sub">
            {isConfirmStep ? words.confirmPinHint : words.choosePinHint}
          </p>
        </div>

        {flow === 'create-pin' && (
          <label className="nupay-card-holder-field">
            <span>{words.holderLabel}</span>
            <input
              type="text"
              className="nupay-card-holder-input"
              maxLength={22}
              value={holder}
              onChange={(event) => setHolder(event.target.value.toUpperCase())}
              placeholder={words.holderPlaceholder}
            />
          </label>
        )}

        <div className="nupay-card-dots" aria-label={words.pinAria}>
          {[0, 1, 2, 3].map((slot) => (
            <span
              key={slot}
              className={`nupay-card-dot${slot < pinInput.length ? ' filled' : ''}${pinError ? ' err' : ''}`}
            />
          ))}
        </div>

        {pinError && (
          <p className="nupay-card-error" role="alert">
            {pinError}
          </p>
        )}

        <div className="nupay-card-pad">
          {['1', '2', '3', '4', '5', '6', '7', '8', '9'].map((digit) => (
            <button key={digit} type="button" className="nupay-card-key" onClick={() => pushDigit(digit)}>
              {digit}
            </button>
          ))}
          <button type="button" className="nupay-card-key ghost" onClick={cancelFlow}>
            {words.cancel}
          </button>
          <button type="button" className="nupay-card-key" onClick={() => pushDigit('0')}>
            0
          </button>
          <button type="button" className="nupay-card-key ghost" onClick={backspace} aria-label={words.erase}>
            ⌫
          </button>
        </div>
      </div>
    )
  }

  if (!card) {
    return (
      <div className="nupay-section nupay-card-empty">
        <div className="nupay-card-visual is-locked" aria-hidden="true">
          <div className="nupay-card-top">
            <span className="nupay-card-brand">Nupay</span>
            <span className="nupay-card-badge">{words.noCardBadge}</span>
          </div>
          <div className="nupay-card-chip" />
          <div className="nupay-card-number">•••• •••• •••• ••••</div>
          <div className="nupay-card-foot">
            <span>{words.holderPlaceholder}</span>
            <span>--/--</span>
          </div>
        </div>

        <div className="nupay-card-info">
          <strong>{words.emptyTitle}</strong>
          <p>{words.emptyDesc}</p>
        </div>

        <button type="button" className="nupay-card-primary" onClick={startCreate}>
          {words.createBtn}
        </button>
      </div>
    )
  }

  return (
    <div className="nupay-section nupay-card-active">
      <CardGraphic card={card} language={language} />

      <div className="nupay-card-meta">
        <div className="nupay-card-meta-row">
          <span>{words.statusLabel}</span>
          <strong className="nupay-card-status-ok">{words.statusActive}</strong>
        </div>
        <div className="nupay-card-meta-row">
          <span>{words.modesLabel}</span>
          <strong>{words.modesValue}</strong>
        </div>
        <div className="nupay-card-meta-row">
          <span>{words.pinLabel}</span>
          <strong>••••</strong>
        </div>
      </div>

      <p className="nupay-card-tip">{words.activeTip}</p>

      <button type="button" className="nupay-card-secondary" onClick={startReset}>
        {words.resetBtn}
      </button>
    </div>
  )
}

/** Shared Nupay card artwork used in Nupay's Card tab and on the POS machine. */
export function CardGraphic({
  card,
  language,
  compact = false,
}: {
  card: NupayCard
  language: 'en' | 'pt'
  compact?: boolean
}) {
  return (
    <div className={`nupay-card-visual${compact ? ' is-compact' : ''}`}>
      <div className="nupay-card-top">
        <span className="nupay-card-brand">Nupay</span>
        <span className="nupay-card-badge">{language === 'pt' ? 'DÉBITO · CRÉDITO' : 'DEBIT · CREDIT'}</span>
      </div>
      <div className="nupay-card-mid">
        <div className="nupay-card-chip" />
        <svg className="nupay-card-wave" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M8.5 8.5a5 5 0 0 1 0 7M12 6a8.5 8.5 0 0 1 0 12M15.5 3.5a12 12 0 0 1 0 17" />
        </svg>
      </div>
      <div className="nupay-card-number">•••• •••• •••• {card.last4}</div>
      <div className="nupay-card-foot">
        <span className="nupay-card-holder">{card.holder}</span>
        <span>{card.expiry}</span>
      </div>
    </div>
  )
}

const WORDS = {
  en: {
    noCardBadge: 'NO CARD',
    emptyTitle: 'You do not have a card yet',
    emptyDesc: 'Create your Nupay Debit & Credit card with a 4-digit PIN to pay at the fuel station card machine.',
    createBtn: 'Create Nupay card',
    createTitle: 'Create Nupay card',
    resetTitle: 'Reset card PIN',
    choosePinHint: 'Choose a 4-digit PIN for the card machine.',
    confirmPinHint: 'Enter the same 4-digit PIN again to confirm.',
    holderLabel: 'Name on card',
    holderPlaceholder: 'DRIVER',
    pinAria: '4-digit PIN',
    pinMismatch: 'PINs do not match. Try again.',
    cancel: 'Cancel',
    erase: 'Erase',
    createdToast: 'Nupay card created! Ready to use at the fuel station.',
    resetToast: 'Card PIN updated successfully!',
    statusLabel: 'Status',
    statusActive: 'Active',
    modesLabel: 'Functions',
    modesValue: 'Debit & Credit',
    pinLabel: 'Card PIN',
    activeTip: 'Insert your card into the MaxDevMod Pay machine at the fuel station and enter your 4-digit PIN.',
    resetBtn: 'Reset card PIN',
  },
  pt: {
    noCardBadge: 'SEM CARTÃO',
    emptyTitle: 'Você ainda não tem um cartão',
    emptyDesc: 'Crie seu cartão Nupay (Débito e Crédito) com senha de 4 dígitos para pagar na maquininha dos postos.',
    createBtn: 'Criar cartão Nupay',
    createTitle: 'Criar cartão Nupay',
    resetTitle: 'Redefinir senha do cartão',
    choosePinHint: 'Escolha uma senha de 4 dígitos para usar na maquininha.',
    confirmPinHint: 'Digite os mesmos 4 dígitos novamente para confirmar.',
    holderLabel: 'Nome no cartão',
    holderPlaceholder: 'MOTORISTA',
    pinAria: 'Senha de 4 dígitos',
    pinMismatch: 'As senhas não conferem. Tente novamente.',
    cancel: 'Cancelar',
    erase: 'Apagar',
    createdToast: 'Cartão Nupay criado! Já pode usar na maquininha do posto.',
    resetToast: 'Senha do cartão redefinida com sucesso!',
    statusLabel: 'Situação',
    statusActive: 'Ativo',
    modesLabel: 'Funções',
    modesValue: 'Débito e Crédito',
    pinLabel: 'Senha do cartão',
    activeTip: 'Use este cartão na maquininha MaxDevMod Pay do posto inserindo o cartão e digitando sua senha.',
    resetBtn: 'Redefinir senha',
  },
} as const
