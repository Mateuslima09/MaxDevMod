import { type PointerEvent, useEffect, useMemo, useRef, useState } from 'react'
import { useLive } from '../cabin/state/store'
import { formatGameTime } from '../shared/format'
import { cabClock, postToHost } from '../shared/host'
import type { InvoiceSnapshot } from './backpack/items'
import { useBackpack } from './backpack/store'
import { isSigned, PAPER_WORDS, paperNumber, tonnes } from './paperWords'
import { distance, formatMoney, type Prefs } from './prefs'
import './danfe.css'

/** Where the driver's signature is kept from the pick-up, for the delivery's paper (this device's own). */
const SIGNATURE_KEY = 'westplay-handset-signature'
/** How long the recipient takes to sign, and the stamp to come down after a signature (ms). */
const RECIPIENT_SIGNS_FOR = 1700
const STAMPED_AFTER = 450

let audio: AudioContext | null = null

/** The stamp coming down on the paper: a short, dull knock. */
function thump(): void {
  try {
    audio ??= new AudioContext()
    const context = audio
    if (context.state === 'suspended') void context.resume()
    const at = context.currentTime + 0.01
    const oscillator = context.createOscillator()
    const gain = context.createGain()
    oscillator.type = 'triangle'
    oscillator.frequency.setValueAtTime(150, at)
    oscillator.frequency.exponentialRampToValueAtTime(48, at + 0.14)
    gain.gain.setValueAtTime(0.0001, at)
    gain.gain.exponentialRampToValueAtTime(0.5, at + 0.008)
    gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.22)
    oscillator.connect(gain).connect(context.destination)
    oscillator.start(at)
    oscillator.stop(at + 0.25)
  } catch {
    // No sound here: the stamp still shows.
  }
}

/** Deterministic 44-digit NF-e access key formatted in 11 groups of 4 digits. */
function buildAccessKey(num: string): string {
  let s = Number.parseInt(num, 10) || 123456
  let digits = `352612074281930500017455001000${num.padStart(6, '0')}1`
  while (digits.length < 44) {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0
    digits += String(s % 10)
  }
  return digits.slice(0, 44).replace(/(\d{4})(?=\d)/g, '$1 ')
}

/** Formats 6-digit number as 000.123.456 style NF-e number. */
function formatNfeNumber(num: string): string {
  const padded = num.padStart(9, '0')
  return `${padded.slice(0, 3)}.${padded.slice(3, 6)}.${padded.slice(6, 9)}`
}

/**
 * Realistic Brazilian DANFE (Documento Auxiliar da Nota Fiscal Eletrônica) clipped onto a wooden clipboard
 * (owner 2026-12-07):
 * - At pick-up (`pickup`): driver signs with the mouse in blue ink, the clerk stamps CONFERIDO / LIBERADO,
 *   and the driver collects the DANFE to couple the trailer.
 * - At delivery (`delivery`): displays the driver's saved signature and the detachable canhoto (receipt stub);
 *   handing it over lets the recipient sign, stamps RECEBIDO, and collects the signed stub.
 */
export function Paper({
  stage,
  language,
  prefs,
}: {
  stage: 'pickup' | 'delivery'
  language: 'en' | 'pt'
  prefs: Prefs
}) {
  const words = PAPER_WORDS[language]
  const danfe = DANFE_LABELS[language]
  const job = useLive((state) => state.job)
  const truck = useLive((state) => state.truck)
  const gameCurrency = useLive((state) => state.wallet?.currency ?? 'USD')
  const time = useLive((state) => (state.telemetry ? cabClock(state.telemetry, state.clockShift) : null))

  const [signed, setSigned] = useState(false)
  const [stamped, setStamped] = useState(false)
  const [signing, setSigning] = useState(false)
  const [driverSigData, setDriverSigData] = useState<string | null>(null)

  const pickup = stage === 'pickup'

  useEffect(() => {
    if (!signed) return
    // Stamp with sound only on pick-up (company confirms & releases); delivery needs only the recipient's signature.
    if (!pickup) {
      setStamped(true)
      return
    }
    const timer = setTimeout(() => {
      setStamped(true)
      thump()
    }, STAMPED_AFTER)
    return () => clearTimeout(timer)
  }, [signed, pickup])

  const issued = time === null ? '—' : formatGameTime(time)
  const rawNum = job ? paperNumber(job) : '000142'
  const nfeNum = formatNfeNumber(rawNum)
  const accessKey = useMemo(() => buildAccessKey(rawNum), [rawNum])

  const shipperName = (job?.special ? job.sourceCity : job?.sourceCompany) || '—'
  const shipperCity = job?.sourceCity || '—'
  const recipientName = (job?.special ? job.destinationCity : job?.destinationCompany) || '—'
  const recipientCity = job?.destinationCity || '—'
  const cargoName = job?.cargo || '—'
  const weightText = job ? tonnes(job.cargoMass, language) : '—'
  const distText = job ? distance(job.plannedDistanceKm * 1000, prefs.units) : '—'
  const moneyText = job ? formatMoney(job.income, gameCurrency, prefs.currency, language) : '—'
  const vehicleText = [truck?.brand, truck?.name].filter(Boolean).join(' ') || '—'

  const done = (collected: boolean) => {
    if (collected) {
      if (pickup) {
        let keptSig = driverSigData
        if (!keptSig) {
          try {
            keptSig = localStorage.getItem(SIGNATURE_KEY)
          } catch {
            keptSig = null
          }
        }
        useBackpack.getState().collectInvoice({
          rawNum,
          nfeNum,
          accessKey,
          issued,
          shipperName,
          shipperCity,
          recipientName,
          recipientCity,
          cargoName,
          weightText,
          distText,
          moneyText,
          vehicleText,
          driverSignature: keptSig,
          collectedAt: Date.now(),
        })
      } else {
        // Delivery signature collected: remove the Nota Fiscal from the backpack/cabin automatically.
        useBackpack.getState().clearInvoice()
      }
    }
    postToHost({ type: 'paperDone', collected })
  }

  return (
    <article className="danfe-board">
      {/* Metallic clipboard clip at top center */}
      <div className="danfe-clip" aria-hidden="true">
        <div className="danfe-clip-loop" />
        <div className="danfe-clip-bar">
          <span className="danfe-rivet" />
          <span className="danfe-clip-brand">MAXDEVMOD</span>
          <span className="danfe-rivet" />
        </div>
      </div>

      <button type="button" className="danfe-close" aria-label={words.close} onClick={() => done(false)}>
        ×
      </button>

      {/* Crisp white DANFE A4 sheet held by the clipboard */}
      <div className="danfe-sheet">
        {/* 1. Detachable Canhoto (Receipt Stub) */}
        <section className="danfe-canhoto">
          <div className="danfe-canhoto-main">
            <div className="danfe-canhoto-text">
              {danfe.canhotoPrefix} <b>{shipperName.toUpperCase()}</b> {danfe.canhotoSuffix}
            </div>
            <div className="danfe-canhoto-row">
              <div className="danfe-cell danfe-canhoto-date">
                <label>{danfe.receiptDate}</label>
                <span>{!pickup && (signing || signed) ? issued : ''}</span>
              </div>
              <div className="danfe-cell danfe-canhoto-sig">
                <label>{danfe.recipientIdent}</label>
                {!pickup && (signing || signed) && (
                  <div className="danfe-canhoto-mini-sig">
                    <RecipientSignature />
                  </div>
                )}
              </div>
            </div>
          </div>
          <div className="danfe-canhoto-nfe">
            <strong>NF-e</strong>
            <span>Nº {nfeNum}</span>
            <small>{danfe.series}</small>
          </div>
        </section>

        <div className="danfe-perforation" aria-hidden="true" />

        {/* 2. Official 3-Column DANFE Header */}
        <header className="danfe-header">
          <div className="danfe-emitente">
            <span className="danfe-emitente-tag">{danfe.shipperTag}</span>
            <strong>{shipperName}</strong>
            <span>{shipperCity}</span>
            <small>CNPJ 42.819.305/0001-74</small>
          </div>

          <div className="danfe-center-box">
            <h1>DANFE</h1>
            <p>{danfe.danfeFull}</p>
            <div className="danfe-io-row">
              <div>
                <span>{danfe.entry}</span>
                <span>{danfe.exit}</span>
              </div>
              <b className="danfe-io-flag">1</b>
            </div>
            <div className="danfe-num-meta">
              <b>Nº {nfeNum}</b>
              <span>
                {danfe.series} · {danfe.page}
              </span>
            </div>
          </div>

          <div className="danfe-barcode-box">
            <div className="danfe-barcode-bars" aria-hidden="true">
              <DanfeBarcode seed={Number.parseInt(rawNum, 10) || 142} />
            </div>
            <div className="danfe-key-block">
              <label>{danfe.accessKey}</label>
              <code>{accessKey}</code>
            </div>
          </div>
        </header>

        {/* 3. Operation Nature & Authorization */}
        <div className="danfe-grid danfe-grid-2">
          <div className="danfe-cell">
            <label>{danfe.nature}</label>
            <span>{danfe.natureValue}</span>
          </div>
          <div className="danfe-cell">
            <label>{danfe.protocol}</label>
            <span>13526{rawNum} · {issued}</span>
          </div>
        </div>

        {/* 4. Recipient / Destination */}
        <div className="danfe-sec-title">{danfe.recipientSection}</div>
        <div className="danfe-grid danfe-grid-recipient">
          <div className="danfe-cell">
            <label>{words.recipient}</label>
            <b>{recipientName}</b>
          </div>
          <div className="danfe-cell">
            <label>{danfe.city}</label>
            <span>{recipientCity}</span>
          </div>
          <div className="danfe-cell">
            <label>{words.issued}</label>
            <span>{issued}</span>
          </div>
        </div>

        {/* 5. Carrier / Transported Volumes */}
        <div className="danfe-sec-title">{danfe.carrierSection}</div>
        <div className="danfe-grid danfe-grid-carrier">
          <div className="danfe-cell">
            <label>{words.vehicle}</label>
            <b>{vehicleText}</b>
          </div>
          <div className="danfe-cell">
            <label>{words.distance}</label>
            <span>{distText}</span>
          </div>
          <div className="danfe-cell">
            <label>{words.weight}</label>
            <span>{weightText}</span>
          </div>
          <div className="danfe-cell">
            <label>{words.freight}</label>
            <b>{moneyText}</b>
          </div>
        </div>

        {/* 6. Products / Cargo Table */}
        <div className="danfe-sec-title">{danfe.itemsSection}</div>
        <table className="danfe-table">
          <thead>
            <tr>
              <th>{danfe.colCode}</th>
              <th>{danfe.colDesc}</th>
              <th>CFOP</th>
              <th>{danfe.colQty}</th>
              <th>{danfe.colTotal}</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>0001</td>
              <td className="danfe-td-cargo">{cargoName}</td>
              <td>5353</td>
              <td>{weightText}</td>
              <td className="danfe-td-val">{moneyText}</td>
            </tr>
          </tbody>
        </table>

        {/* 7. Signature & Stamp Section (Pickup vs Delivery) */}
        {pickup ? (
          <section className="danfe-sign-area">
            <div className="danfe-sec-title">{words.driverSigns}</div>
            <SignaturePad
              hint={words.signHere}
              clear={words.clear}
              sign={words.sign}
              locked={signed}
              onSigned={(picture) => {
                setDriverSigData(picture)
                try {
                  localStorage.setItem(SIGNATURE_KEY, picture)
                } catch {
                  // Not kept: the delivery's paper shows no driver's signature.
                }
                setSigned(true)
              }}
            />
            {stamped && (
              <Stamp top={words.stampChecked} bottom={words.stampReleased} who={job?.sourceCompany} when={issued} />
            )}
          </section>
        ) : (
          <section className="danfe-sign-area">
            <div className="danfe-sec-title">{danfe.deliveryConfirm}</div>
            <p className="danfe-declares">{words.received}</p>
            <div className="danfe-signatures">
              <div className="danfe-sig-box">
                <div className="danfe-kept">
                  <KeptSignature />
                </div>
                <span>{words.driver}</span>
              </div>
              <div className="danfe-sig-box">
                <div className="danfe-kept">{(signing || signed) && <RecipientSignature />}</div>
                <span>{words.recipientSigns}</span>
              </div>
            </div>
          </section>
        )}

        {/* 8. Action Footer */}
        <footer className="danfe-foot">
          {stamped ? (
            <>
              <p>{pickup ? words.collectHint : words.collectReceiptHint}</p>
              <button type="button" className="danfe-btn main" onClick={() => done(true)}>
                {pickup ? words.collect : words.collectReceipt}
              </button>
            </>
          ) : (
            !pickup && (
              <button
                type="button"
                className="danfe-btn main"
                disabled={signing}
                onClick={() => {
                  setSigning(true)
                  setTimeout(() => setSigned(true), RECIPIENT_SIGNS_FOR)
                }}
              >
                {words.handOver}
              </button>
            )
          )}
        </footer>
      </div>
    </article>
  )
}

/** Crisp SVG NF-e barcode derived deterministically from the document number. */
function DanfeBarcode({ seed }: { seed: number }) {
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
    <svg viewBox="0 0 200 26" preserveAspectRatio="none">
      {bars.map((bar) => (
        <rect key={bar.x} x={bar.x} y={0} width={bar.w} height={26} fill="#111" />
      ))}
    </svg>
  )
}

/** The clerk's stamp, come down askew on the paper. */
function Stamp({ top, bottom, who, when }: { top: string; bottom?: string; who?: string; when: string }) {
  return (
    <div className="danfe-stamp" aria-hidden="true">
      <b>{top}</b>
      {bottom && <b>{bottom}</b>}
      <span>{[who, when].filter(Boolean).join(' · ')}</span>
    </div>
  )
}

/**
 * The box the driver signs in, with the mouse held down: its blue-ink line drawn as the mouse goes.
 */
function SignaturePad({
  hint,
  clear,
  sign,
  locked,
  onSigned,
}: {
  hint: string
  clear: string
  sign: string
  locked: boolean
  onSigned: (picture: string) => void
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const last = useRef<{ x: number; y: number } | null>(null)
  const [ink, setInk] = useState(0)

  const syncCanvasSize = () => {
    const element = canvas.current
    if (!element) return
    const scale = 3
    const wantW = Math.max(1, Math.round(element.clientWidth * scale))
    const wantH = Math.max(1, Math.round(element.clientHeight * scale))
    if (element.width !== wantW || element.height !== wantH) {
      element.width = wantW
      element.height = wantH
    }
    const context = element.getContext('2d')
    if (!context) return
    context.setTransform(scale, 0, 0, scale, 0, 0)
    context.lineCap = 'round'
    context.lineJoin = 'round'
    context.lineWidth = 2.0
    context.strokeStyle = '#14227a'
  }

  useEffect(() => {
    const element = canvas.current
    if (!element) return
    syncCanvasSize()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(() => {
      if (ink === 0) syncCanvasSize()
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [ink])

  const at = (event: PointerEvent<HTMLCanvasElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    return { x: event.clientX - box.left, y: event.clientY - box.top }
  }
  const down = (event: PointerEvent<HTMLCanvasElement>) => {
    if (locked) return
    if (ink === 0) syncCanvasSize()
    event.currentTarget.setPointerCapture?.(event.pointerId)
    last.current = at(event)
  }
  const move = (event: PointerEvent<HTMLCanvasElement>) => {
    const from = last.current
    const context = canvas.current?.getContext('2d')
    if (locked || !from || !context) return
    const to = at(event)
    context.beginPath()
    context.moveTo(from.x, from.y)
    context.lineTo(to.x, to.y)
    context.stroke()
    last.current = to
    setInk((drawn) => drawn + Math.hypot(to.x - from.x, to.y - from.y))
  }
  const up = () => {
    last.current = null
  }
  const wipe = () => {
    const element = canvas.current
    element?.getContext('2d')?.clearRect(0, 0, element.width, element.height)
    setInk(0)
  }

  return (
    <div className="danfe-pad-wrap">
      <div className="danfe-pad">
        <canvas
          ref={canvas}
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
          onPointerLeave={up}
          onPointerCancel={up}
        />
        {ink === 0 && <span className="danfe-pad-hint">{hint}</span>}
      </div>
      {!locked && (
        <div className="danfe-pad-buttons">
          <button type="button" className="danfe-btn" disabled={ink === 0} onClick={wipe}>
            {clear}
          </button>
          <button
            type="button"
            className="danfe-btn main"
            disabled={!isSigned(ink)}
            onClick={() => onSigned(canvas.current?.toDataURL('image/png') ?? '')}
          >
            {sign}
          </button>
        </div>
      )}
    </div>
  )
}

/** The driver's signature as they made it at the pick-up, if this device kept it. */
function KeptSignature() {
  const [picture] = useState(() => {
    try {
      return localStorage.getItem(SIGNATURE_KEY)
    } catch {
      return null
    }
  })
  return picture?.startsWith('data:image/png') ? <img src={picture} alt="" draggable={false} /> : null
}

/** The recipient signing: their hand's line, drawn as they go. */
function RecipientSignature() {
  return (
    <svg className="danfe-recipient-sig" viewBox="0 0 150 56" aria-hidden="true">
      <path
        pathLength={1}
        d="M8 40c6-14 12-30 17-29s-4 30 1 31 9-21 14-20 0 18 5 18 8-14 12-13 1 11 5 11 7-10 11-9 2 8 6 8c9 0 14-22 22-24s3 26 9 25 9-9 14-12 12-3 18-1M30 47c28-6 62-8 104-6"
      />
    </svg>
  )
}

const DANFE_LABELS = {
  en: {
    canhotoPrefix: 'RECEIVED FROM',
    canhotoSuffix: 'THE GOODS LISTED ON THE ELECTRONIC FREIGHT BILL BELOW',
    receiptDate: 'DATE RECEIVED',
    recipientIdent: 'RECIPIENT IDENTIFICATION & SIGNATURE',
    series: 'SERIES 001',
    page: 'PAGE 1/1',
    shipperTag: 'ISSUER / SHIPPER',
    danfeFull: 'Electronic Freight Bill Auxiliary Document',
    entry: '0 - IN',
    exit: '1 - OUT',
    accessKey: 'ACCESS KEY',
    nature: 'OPERATION NATURE',
    natureValue: 'ROAD FREIGHT TRANSPORT',
    protocol: 'AUTHORIZATION PROTOCOL',
    recipientSection: 'RECIPIENT / DESTINATION',
    city: 'CITY',
    carrierSection: 'CARRIER / TRANSPORTED CARGO',
    itemsSection: 'GOODS / SERVICES',
    colCode: 'CODE',
    colDesc: 'CARGO DESCRIPTION',
    colQty: 'WEIGHT',
    colTotal: 'FREIGHT',
    deliveryConfirm: 'DELIVERY CONFIRMATION',
  },
  pt: {
    canhotoPrefix: 'RECEBEMOS DE',
    canhotoSuffix: 'OS PRODUTOS CONSTANTES DA NOTA FISCAL ELETRÔNICA INDICADA ABAIXO',
    receiptDate: 'DATA DE RECEBIMENTO',
    recipientIdent: 'IDENTIFICAÇÃO E ASSINATURA DO RECEBEDOR',
    series: 'SÉRIE 001',
    page: 'FOLHA 1/1',
    shipperTag: 'EMITENTE / REMETENTE',
    danfeFull: 'Documento Auxiliar da Nota Fiscal Eletrônica',
    entry: '0 - ENTRADA',
    exit: '1 - SAÍDA',
    accessKey: 'CHAVE DE ACESSO',
    nature: 'NATUREZA DA OPERAÇÃO',
    natureValue: 'TRANSPORTE RODOVIÁRIO DE CARGA',
    protocol: 'PROTOCOLO DE AUTORIZAÇÃO',
    recipientSection: 'DESTINATÁRIO / REMETENTE',
    city: 'MUNICÍPIO',
    carrierSection: 'TRANSPORTADOR / VOLUMES TRANSPORTADOS',
    itemsSection: 'DADOS DOS PRODUTOS / SERVIÇOS',
    colCode: 'CÓD.',
    colDesc: 'DESCRIÇÃO DO PRODUTO / CARGA',
    colQty: 'PESO',
    colTotal: 'VALOR FRETE',
    deliveryConfirm: 'CONFIRMAÇÃO DE RECEBIMENTO',
  },
} as const


/**
 * Read-only DANFE / Nota Fiscal viewer opened when the player selects Nota Fiscal
 * in the Mochila and clicks "Ver".
 */
export function DanfePreview({
  invoice,
  language = 'pt',
}: {
  invoice: InvoiceSnapshot
  language?: 'en' | 'pt'
}) {
  const words = PAPER_WORDS[language]
  const danfe = DANFE_LABELS[language]
  return (
    <div className="danfe-sheet">
      <header className="danfe-header">
        <div className="danfe-emitente">
          <span className="danfe-emitente-tag">{danfe.shipperTag}</span>
          <strong>{invoice.shipperName}</strong>
          <span>{invoice.shipperCity}</span>
          <small>CNPJ 42.819.305/0001-74</small>
        </div>

        <div className="danfe-center-box">
          <h1>DANFE</h1>
          <p>{danfe.danfeFull}</p>
          <div className="danfe-io-row">
            <div>
              <span>{danfe.entry}</span>
              <span>{danfe.exit}</span>
            </div>
            <b className="danfe-io-flag">1</b>
          </div>
          <div className="danfe-num-meta">
            <b>Nº {invoice.nfeNum}</b>
            <span>
              {danfe.series} · {danfe.page}
            </span>
          </div>
        </div>

        <div className="danfe-barcode-box">
          <div className="danfe-barcode-bars" aria-hidden="true">
            <DanfeBarcode seed={Number.parseInt(invoice.rawNum, 10) || 142} />
          </div>
          <div className="danfe-key-block">
            <label>{danfe.accessKey}</label>
            <code>{invoice.accessKey}</code>
          </div>
        </div>
      </header>

      <div className="danfe-grid danfe-grid-2">
        <div className="danfe-cell">
          <label>{danfe.nature}</label>
          <span>{danfe.natureValue}</span>
        </div>
        <div className="danfe-cell">
          <label>{danfe.protocol}</label>
          <span>
            13526{invoice.rawNum} · {invoice.issued}
          </span>
        </div>
      </div>

      <div className="danfe-sec-title">{danfe.recipientSection}</div>
      <div className="danfe-grid danfe-grid-recipient">
        <div className="danfe-cell">
          <label>{words.recipient}</label>
          <b>{invoice.recipientName}</b>
        </div>
        <div className="danfe-cell">
          <label>{danfe.city}</label>
          <span>{invoice.recipientCity}</span>
        </div>
        <div className="danfe-cell">
          <label>{words.issued}</label>
          <span>{invoice.issued}</span>
        </div>
      </div>

      <div className="danfe-sec-title">{danfe.carrierSection}</div>
      <div className="danfe-grid danfe-grid-carrier">
        <div className="danfe-cell">
          <label>{words.vehicle}</label>
          <b>{invoice.vehicleText}</b>
        </div>
        <div className="danfe-cell">
          <label>{words.distance}</label>
          <span>{invoice.distText}</span>
        </div>
        <div className="danfe-cell">
          <label>{words.weight}</label>
          <span>{invoice.weightText}</span>
        </div>
        <div className="danfe-cell">
          <label>{words.freight}</label>
          <b>{invoice.moneyText}</b>
        </div>
      </div>

      <div className="danfe-sec-title">{danfe.itemsSection}</div>
      <table className="danfe-table">
        <thead>
          <tr>
            <th>{danfe.colCode}</th>
            <th>{danfe.colDesc}</th>
            <th>CFOP</th>
            <th>{danfe.colQty}</th>
            <th>{danfe.colTotal}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>0001</td>
            <td className="danfe-td-cargo">{invoice.cargoName}</td>
            <td>5353</td>
            <td>{invoice.weightText}</td>
            <td className="danfe-td-val">{invoice.moneyText}</td>
          </tr>
        </tbody>
      </table>

      <section className="danfe-sign-area">
        <div className="danfe-sec-title">{words.driver}</div>
        <div className="danfe-sig-box">
          <div className="danfe-kept">
            {invoice.driverSignature?.startsWith('data:image/') ? (
              <img src={invoice.driverSignature} alt="" draggable={false} />
            ) : null}
          </div>
          <span>{words.driver}</span>
        </div>
        <Stamp top={words.stampChecked} bottom={words.stampReleased} who={invoice.shipperName} when={invoice.issued} />
      </section>
    </div>
  )
}
