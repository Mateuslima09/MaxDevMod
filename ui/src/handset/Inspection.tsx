import { useMemo, useState } from 'react'
import { useLive } from '../cabin/state/store'
import { postToHost } from '../shared/host'
import { ItemIcon } from './backpack/icons'
import { ITEM_CATALOG, isSnack, type ItemId } from './backpack/items'
import { useBackpack } from './backpack/store'
import { type PoliceFineRecord, useCnh } from './cnh/store'
import './inspection.css'

type Step = 'cnh' | 'crv' | 'danfe' | 'weigh' | 'blocked_cnh' | 'blocked_crv' | 'released' | 'fined'

/** Legal gross weight limit (tractor + trailer + cargo) on the weigh scale (kg). */
const MAX_LEGAL_GROSS_KG = 38_000
const TRACTOR_TARE_KG = 8_500
const TRAILER_TARE_KG = 6_500

const ANGRY_LINES = {
  pt: [
    '😠 Ô motorista, presta atenção! Eu pedi {wanted}, não {given}! Abra a mochila e entregue o documento certo!',
    '😡 Tá de brincadeira comigo, cidadão?! Eu quero ver {wanted} agora! Não aceito {given}!',
    '🤬 Último aviso, motorista! Para de enrolar e me entrega {wanted} da sua mochila!',
  ],
  en: [
    '😠 Pay attention, driver! I asked for {wanted}, not {given}! Pick the right document from your backpack!',
    '😡 Are you joking with me?! I need {wanted} right now, not {given}!',
    '🤬 Last warning, driver! Stop stalling and hand over {wanted}!',
  ],
} as const

export function Inspection({ language = 'pt' }: { language?: 'pt' | 'en' }) {
  const pt = language === 'pt'
  const license = useCnh((s) => s.license)
  const crv = useCnh((s) => s.crv)
  const addPoliceFine = useCnh((s) => s.addPoliceFine)
  const backpack = useBackpack((s) => s.backpack)
  const cabin = useBackpack((s) => s.cabin)
  const activeInvoice = useBackpack((s) => s.activeInvoice)
  const job = useLive((s) => s.job)
  const truck = useLive((s) => s.truck)
  const telemetry = useLive((s) => s.telemetry)

  const [step, setStep] = useState<Step>('cnh')
  const [bagOpen, setBagOpen] = useState(false)
  const [angryMsg, setAngryMsg] = useState<string | null>(null)
  const [angryCount, setAngryCount] = useState(0)
  const [issuedFine, setIssuedFine] = useState<PoliceFineRecord | null>(null)

  // All documents the player currently carries (Backpack + Cabin Glovebox), unique by ItemId.
  const ownedDocs = useMemo<ItemId[]>(() => {
    const ids = new Set<ItemId>()
    for (const e of backpack) ids.add(e.id)
    for (const e of cabin) ids.add(e.id)
    // (Nobody hands the officer a snack.)
    return Array.from(ids).filter((id) => !isSnack(id))
  }, [backpack, cabin])

  const cargoKg = job?.active ? Math.round(job.cargoMass) : 0
  const trailerKg = telemetry?.trailerConnected || job?.active ? TRAILER_TARE_KG : 0
  const grossKg = TRACTOR_TARE_KG + trailerKg + cargoKg
  const excessKg = Math.max(0, grossKg - MAX_LEGAL_GROSS_KG)
  const overweight = excessKg > 0

  const fineAmountBrl = useMemo(() => {
    if (!overweight) return 0
    return Math.round(850 + Math.ceil(excessKg / 500) * 145)
  }, [overweight, excessKg])

  const plate = crv?.plate || 'BRS4E26'
  const vehicleLabel = crv
    ? `${crv.brand} ${crv.model}`.trim()
    : [truck?.brand, truck?.name].filter(Boolean).join(' ') || 'Caminhão'

  const finish = (released: boolean) => {
    postToHost({ type: 'paperDone', collected: released })
  }

  const wantedDocForStep = (s: Step): ItemId | null => {
    if (s === 'cnh') return 'cnh'
    if (s === 'crv') return 'crv'
    if (s === 'danfe' && job?.active) return 'notaFiscal'
    return null
  }

  const docLabel = (id: ItemId) => {
    if (id === 'cnh') return pt ? 'a CNH' : 'your CNH'
    if (id === 'crv') return pt ? 'o CRV do caminhão' : 'the truck CRV'
    return pt ? 'a Nota Fiscal (DANFE)' : 'the Freight Invoice (DANFE)'
  }

  const handleHandDocument = (picked: ItemId) => {
    const wanted = wantedDocForStep(step)
    if (!wanted) return

    // Wrong document shown -> Officer gets ANGRY and refuses!
    if (picked !== wanted) {
      const lines = ANGRY_LINES[language]
      const tpl = lines[angryCount % lines.length]
      setAngryMsg(tpl.replace('{wanted}', docLabel(wanted)).replace('{given}', docLabel(picked)))
      setAngryCount((c) => c + 1)
      return
    }

    // Correct document picked from backpack -> verify actual document exists!
    setAngryMsg(null)
    setBagOpen(false)
    if (wanted === 'cnh') {
      if (!license) {
        setStep('blocked_cnh')
        return
      }
      setStep('crv')
    } else if (wanted === 'crv') {
      if (!crv) {
        setStep('blocked_crv')
        return
      }
      setStep('danfe')
    } else if (wanted === 'notaFiscal') {
      setStep('weigh')
    }
  }

  const handleMissingDoc = () => {
    setAngryMsg(null)
    setBagOpen(false)
    if (step === 'cnh') setStep('blocked_cnh')
    else if (step === 'crv') setStep('blocked_crv')
    else if (step === 'danfe') setStep('weigh')
  }

  const handleCheckWeigh = () => {
    if (!overweight) {
      setStep('released')
      return
    }
    const now = Date.now()
    const num = String(now).slice(-6)
    const record: PoliceFineRecord = {
      id: `AIT-2026-${num}`,
      at: now,
      reason: pt ? 'Excesso de peso na balança (Art. 231 V CTB)' : 'Weigh station overweight (Art. 231 V)',
      plate,
      measuredKg: grossKg,
      limitKg: MAX_LEGAL_GROSS_KG,
      excessKg,
      amountBrl: fineAmountBrl,
      points: 5,
    }
    addPoliceFine(record)
    setIssuedFine(record)
    setStep('fined')
  }

  const fmtKg = (kg: number) => `${kg.toLocaleString(pt ? 'pt-BR' : 'en-US')} kg`
  const needsDocFromBag = step === 'cnh' || step === 'crv' || (step === 'danfe' && Boolean(job?.active))

  const renderBackpackPicker = () => {
    if (!needsDocFromBag) return null
    return (
      <div className="prf-bag-wrap">
        {angryMsg && <div className="prf-angry-box">{angryMsg}</div>}

        {!bagOpen ? (
          <button
            type="button"
            className="prf-btn is-primary"
            onClick={() => setBagOpen(true)}
          >
            {pt ? '🎒 Abrir Mochila e escolher documento' : '🎒 Open Backpack & pick document'}
          </button>
        ) : (
          <div className="prf-bag-drawer">
            <div className="prf-bag-head">
              <strong>{pt ? '🎒 SUA MOCHILA / INVENTÁRIO' : '🎒 YOUR BACKPACK / INVENTORY'}</strong>
              <span>{pt ? 'Toque no documento certo para entregar' : 'Tap the right document to hand over'}</span>
            </div>
            {ownedDocs.length === 0 ? (
              <div className="prf-bag-empty">
                {pt
                  ? 'Sua mochila está vazia! Você ainda não tem documentos no inventário.'
                  : 'Your backpack is empty! You have no documents in inventory.'}
              </div>
            ) : (
              <div className="prf-bag-grid">
                {ownedDocs.map((id) => (
                  <button
                    key={id}
                    type="button"
                    className="prf-bag-tile"
                    onClick={() => handleHandDocument(id)}
                  >
                    <span className="prf-bag-ico">
                      <ItemIcon id={id} />
                    </span>
                    <span className="prf-bag-name">{ITEM_CATALOG[id].shortName[language]}</span>
                  </button>
                ))}
              </div>
            )}
            <button type="button" className="prf-btn is-ghost-dark" onClick={handleMissingDoc}>
              {step === 'cnh'
                ? pt
                  ? 'Não tenho CNH ainda'
                  : "I don't have a CNH yet"
                : step === 'crv'
                  ? pt
                    ? 'Não gerei o CRV ainda'
                    : "I haven't generated the CRV yet"
                  : pt
                    ? 'Sem Nota Fiscal na mochila'
                    : 'No Invoice in backpack'}
            </button>
          </div>
        )}
      </div>
    )
  }

  return (
    <article className="prf-board">
      <header className="prf-head">
        <div className="prf-badge" aria-hidden="true">
          PRF
        </div>
        <div className="prf-head-copy">
          <span>{pt ? 'POLÍCIA RODOVIÁRIA FEDERAL • POSTO DE PESAGEM' : 'HIGHWAY PATROL • WEIGH STATION'}</span>
          <h1>{pt ? 'Fiscalização na Balança' : 'Weigh Station Inspection'}</h1>
        </div>
        <button
          type="button"
          className="prf-close"
          aria-label={pt ? 'Fechar' : 'Close'}
          onClick={() => finish(step === 'released' || step === 'fined')}
        >
          ×
        </button>
      </header>

      {/* Progress steps */}
      <div className="prf-steps">
        <span className={`prf-step${step === 'cnh' ? ' active' : step !== 'blocked_cnh' ? ' done' : ' err'}`}>
          1. CNH
        </span>
        <span
          className={`prf-step${
            step === 'crv'
              ? ' active'
              : ['danfe', 'weigh', 'released', 'fined'].includes(step)
                ? ' done'
                : step === 'blocked_crv'
                  ? ' err'
                  : ''
          }`}
        >
          2. CRV
        </span>
        <span
          className={`prf-step${
            step === 'danfe' ? ' active' : ['weigh', 'released', 'fined'].includes(step) ? ' done' : ''
          }`}
        >
          3. {pt ? 'Nota Fiscal' : 'Invoice'}
        </span>
        <span
          className={`prf-step${
            step === 'weigh' ? ' active' : step === 'released' ? ' done' : step === 'fined' ? ' warn' : ''
          }`}
        >
          4. {pt ? 'Balança' : 'Scale'}
        </span>
      </div>

      {/* STEP 1: CNH */}
      {step === 'cnh' && (
        <section className="prf-body">
          <div className="prf-speech">
            <strong>{pt ? 'Policial Rodoviário:' : 'Police Officer:'}</strong>
            <p>
              {pt
                ? '“Boa viagem, motorista! Parada obrigatória na balança. Abra sua mochila e me mostre a sua CNH.”'
                : '“Mandatory weigh-station check, driver. Open your backpack and show me your CNH.”'}
            </p>
          </div>
          {renderBackpackPicker()}
        </section>
      )}

      {/* BLOCKED: NO CNH */}
      {step === 'blocked_cnh' && (
        <section className="prf-body">
          <div className="prf-alert is-danger">
            <strong>{pt ? '🚫 CAMINHÃO RETIDO PELA POLÍCIA' : '🚫 TRUCK IMPOUNDED BY POLICE'}</strong>
            <p>
              {pt
                ? '“Você não possui CNH válida! Seu caminhão está retido e bloqueado. Abra o app CNH Digital no celular, faça a prova para tirar sua CNH e volte falar comigo.”'
                : '“You do not have a valid CNH! Your truck is impounded. Open the CNH Digital app, pass the exam, and come back to me.”'}
            </p>
          </div>
          <button type="button" className="prf-btn is-danger" onClick={() => finish(false)}>
            {pt ? 'Fechar e ir tirar CNH no app' : 'Close & get CNH in app'}
          </button>
        </section>
      )}

      {/* STEP 2: CRV */}
      {step === 'crv' && (
        <section className="prf-body">
          <div className="prf-ok-strip">
            ✓ {pt ? `CNH Regular (${license?.fullName} • Cat. ${license?.category})` : `Valid CNH (${license?.fullName})`}
          </div>
          <div className="prf-speech">
            <strong>{pt ? 'Policial Rodoviário:' : 'Police Officer:'}</strong>
            <p>
              {pt
                ? '“CNH conferida! Agora abra a mochila e me mostre o CRV (documento do caminhão).”'
                : '“License checked! Now open your backpack and show me your truck CRV.”'}
            </p>
          </div>
          {renderBackpackPicker()}
        </section>
      )}

      {/* BLOCKED: NO CRV */}
      {step === 'blocked_crv' && (
        <section className="prf-body">
          <div className="prf-alert is-danger">
            <strong>{pt ? '🚫 DOCUMENTO DO VEÍCULO PENDENTE — RETIDO' : '🚫 VEHICLE CRV MISSING — IMPOUNDED'}</strong>
            <p>
              {pt
                ? '“Você ainda não gerou o CRV do seu caminhão! Abra o app CNH Digital → aba CRV, clique em Gerar CRV e volte falar comigo.”'
                : '“You haven’t generated your truck’s CRV yet! Open CNH Digital → CRV tab, generate it, and talk to me again.”'}
            </p>
          </div>
          <button type="button" className="prf-btn is-danger" onClick={() => finish(false)}>
            {pt ? 'Fechar e ir gerar CRV no app' : 'Close & generate CRV in app'}
          </button>
        </section>
      )}

      {/* STEP 3: NOTA FISCAL (DANFE) */}
      {step === 'danfe' && (
        <section className="prf-body">
          <div className="prf-ok-strip">
            ✓ {pt ? `CNH e CRV aprovados (Placa ${plate})` : `CNH & CRV approved (Plate ${plate})`}
          </div>
          <div className="prf-speech">
            <strong>{pt ? 'Policial Rodoviário:' : 'Police Officer:'}</strong>
            <p>
              {job?.active
                ? pt
                  ? '“Documento do veículo em dia! Agora abra a mochila e me mostre a Nota Fiscal (DANFE) da carga.”'
                  : '“Vehicle registration valid! Now open your backpack and show me the cargo DANFE invoice.”'
                : pt
                  ? '“Veículo sem carga acoplada — dispensado de Nota Fiscal. Vamos conferir a balança.”'
                  : '“No active cargo — invoice not required. Let’s check the weigh scale.”'}
            </p>
          </div>
          {job?.active ? (
            renderBackpackPicker()
          ) : (
            <button type="button" className="prf-btn is-primary" onClick={() => setStep('weigh')}>
              {pt ? '⚖️ Conferir peso na Balança' : '⚖️ Check weight on Scale'}
            </button>
          )}
        </section>
      )}

      {/* STEP 4: WEIGH SCALE CHECK */}
      {step === 'weigh' && (
        <section className="prf-body">
          <div className="prf-ok-strip">
            ✓{' '}
            {activeInvoice
              ? pt
                ? `CNH, CRV e NF-e Nº ${activeInvoice.nfeNum} conferidos`
                : `CNH, CRV & Invoice #${activeInvoice.nfeNum} verified`
              : pt
                ? 'CNH, CRV e Nota Fiscal conferidos'
                : 'CNH, CRV & Invoice verified'}
          </div>
          <div className="prf-scale-box">
            <div className="prf-scale-row">
              <span>{pt ? 'Veículo' : 'Vehicle'}</span>
              <strong>{vehicleLabel}</strong>
            </div>
            <div className="prf-scale-row">
              <span>{pt ? 'Peso da carga' : 'Cargo mass'}</span>
              <strong>{fmtKg(cargoKg)}</strong>
            </div>
            <div className="prf-scale-row">
              <span>{pt ? 'Peso bruto total (PBT)' : 'Gross vehicle weight'}</span>
              <strong className={overweight ? 'is-err' : 'is-ok'}>{fmtKg(grossKg)}</strong>
            </div>
            <div className="prf-scale-row">
              <span>{pt ? 'Limite regulamentar' : 'Legal limit'}</span>
              <strong>{fmtKg(MAX_LEGAL_GROSS_KG)}</strong>
            </div>
          </div>
          <button type="button" className="prf-btn is-primary" onClick={handleCheckWeigh}>
            {pt ? '⚖️ Concluir verificação da Balança' : '⚖️ Complete Scale Verification'}
          </button>
        </section>
      )}

      {/* OUTCOME A: CLEAN RELEASE */}
      {step === 'released' && (
        <section className="prf-body">
          <div className="prf-alert is-ok">
            <strong>{pt ? '✓ TUDO REGULAR — CAMINHÃO LIBERADO' : '✓ ALL CLEAR — TRUCK RELEASED'}</strong>
            <p>
              {pt
                ? '“CNH, CRV, Nota Fiscal e pesagem aprovados dentro das normas! Pode voltar para o caminhão. Boa viagem, motorista!”'
                : '“License, registration, invoice, and weight all passed! You are cleared to return to your truck. Safe travels!”'}
            </p>
          </div>
          <button type="button" className="prf-btn is-success" onClick={() => finish(true)}>
            {pt ? 'Voltar ao caminhão (Liberado ✓)' : 'Return to truck (Released ✓)'}
          </button>
        </section>
      )}

      {/* OUTCOME B: OVERWEIGHT FINE RECEIPT + RELEASE */}
      {step === 'fined' && issuedFine && (
        <section className="prf-body">
          <div className="prf-ticket">
            <div className="prf-ticket-head">
              <strong>{pt ? 'AUTO DE INFRAÇÃO DE TRÂNSITO — PRF' : 'TRAFFIC INFRACTION RECEIPT — PRF'}</strong>
              <span>{issuedFine.id}</span>
            </div>
            <div className="prf-ticket-grid">
              <div>
                <label>{pt ? 'DATA / HORA' : 'DATE / TIME'}</label>
                <b>{new Date(issuedFine.at).toLocaleString(pt ? 'pt-BR' : 'en-US')}</b>
              </div>
              <div>
                <label>{pt ? 'PLACA' : 'PLATE'}</label>
                <b>{issuedFine.plate}</b>
              </div>
              <div>
                <label>{pt ? 'PESO AFERIDO' : 'MEASURED'}</label>
                <b>{fmtKg(issuedFine.measuredKg)}</b>
              </div>
              <div>
                <label>{pt ? 'EXCESSO' : 'OVERWEIGHT'}</label>
                <b className="is-err">+{fmtKg(issuedFine.excessKg)}</b>
              </div>
              <div>
                <label>{pt ? 'PONTUAÇÃO' : 'POINTS'}</label>
                <b className="is-err">+{issuedFine.points} pts (Grave)</b>
              </div>
              <div>
                <label>{pt ? 'VALOR DA MULTA' : 'FINE AMOUNT'}</label>
                <b className="is-err">R$ {issuedFine.amountBrl.toLocaleString('pt-BR')},00</b>
              </div>
            </div>
            <p className="prf-ticket-note">
              {pt
                ? 'Multa registrada automaticamente no app CNH Digital. Caminhão liberado para seguir viagem.'
                : 'Fine automatically recorded in CNH Digital app. Truck released to continue trip.'}
            </p>
          </div>
          <button type="button" className="prf-btn is-warn" onClick={() => finish(true)}>
            {pt ? 'Receber comprovante e seguir viagem' : 'Take receipt & continue trip'}
          </button>
        </section>
      )}
    </article>
  )
}
