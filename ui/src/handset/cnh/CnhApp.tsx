import { useEffect, useMemo, useRef, useState } from 'react'
import { TextField } from '../../cabin/keyboard/TextField'
import { useKeyboard } from '../../cabin/keyboard/store'
import { aimCamera, askGallery, useGallery } from '../../cabin/state/gallery'
import { useCharacterSwitches, useLive } from '../../cabin/state/store'
import { type FleetSnapshot, postToHost } from '../../shared/host'
import { refreshFleet } from '../bankFleetBridge'
import { offenceName } from '../offences'
import { formatMoney, type Prefs } from '../prefs'
import { BUILTIN_AVATARS, CnhCard, DriverAvatar } from './CnhCard'
import { CrvCard, type CrvDocument } from './CrvCard'
import { PhotoCropper } from './PhotoCropper'
import {
  CNH_MAX_POINTS,
  EXAM_PASS_SCORE,
  EXAM_QUESTION_COUNT,
  type ExamQuestion,
  type ExamResult,
  classifyFine,
  fallbackMercosulPlate,
  generateExam,
  generateRenavam,
  generateVin,
  gradeExam,
} from './questions'
import { SignatureCapture } from './SignatureCapture'
import { type CnhCategory, DEFAULT_PHOTO_CROP, type PhotoCrop, useCnh } from './store'
import './cnh.css'

type MainTab = 'cnh' | 'crv' | 'fines' | 'services'
type FlowView = 'dashboard' | 'collect' | 'exam' | 'result' | 'editProfile'

const UFS = [
  'AC', 'AL', 'AP', 'AM', 'BA', 'CE', 'DF', 'ES', 'GO', 'MA', 'MT', 'MS', 'MG',
  'PA', 'PB', 'PR', 'PE', 'PI', 'RJ', 'RN', 'RS', 'RO', 'RR', 'SC', 'SP', 'SE', 'TO',
] as const

const CATEGORIES: readonly { id: CnhCategory; descPt: string; descEn: string }[] = [
  { id: 'E', descPt: 'Cat. E — Caminhão + Carreta (Recomendado)', descEn: 'Cat. E — Semi-truck + Trailer (Recommended)' },
  { id: 'AE', descPt: 'Cat. AE — Moto + Carreta / Articulado', descEn: 'Cat. AE — Motorcycle + Heavy Articulated' },
  { id: 'C', descPt: 'Cat. C — Caminhão Toco / Truck', descEn: 'Cat. C — Rigid Truck' },
  { id: 'D', descPt: 'Cat. D — Ônibus / Passageiros', descEn: 'Cat. D — Bus / Passengers' },
]

function maskBirthDate(raw: string): string {
  const digits = raw.replace(/\D/g, '').slice(0, 8)
  if (digits.length <= 2) return digits
  if (digits.length <= 4) return `${digits.slice(0, 2)}/${digits.slice(2)}`
  return `${digits.slice(0, 2)}/${digits.slice(2, 4)}/${digits.slice(4)}`
}

function maskCpf(raw: string): string {
  const d = raw.replace(/\D/g, '').slice(0, 11)
  if (d.length <= 3) return d
  if (d.length <= 6) return `${d.slice(0, 3)}.${d.slice(3)}`
  if (d.length <= 9) return `${d.slice(0, 3)}.${d.slice(3, 6)}.${d.slice(6)}`
  return `${d.slice(0, 3)}.${d.slice(3, 6)}.${d.slice(6, 9)}-${d.slice(9)}`
}

export function CnhApp({
  language = 'pt',
  currency,
}: {
  language?: 'pt' | 'en'
  currency: Prefs['currency']
}) {
  const pt = language === 'pt'
  const status = useCnh((s) => s.status)
  const draft = useCnh((s) => s.draft)
  const license = useCnh((s) => s.license)
  const savedCrv = useCnh((s) => s.crv)
  const policeFines = useCnh((s) => s.policeFines)
  const inspectionEnabled = useCharacterSwitches((s) => s.policeInspection)
  const pointsClearedAt = useCnh((s) => s.pointsClearedAt)
  const finesClearedAt = useCnh((s) => s.finesClearedAt)
  const lastQuestionIds = useCnh((s) => s.lastQuestionIds)
  const updateDraft = useCnh((s) => s.updateDraft)
  const recordAttempt = useCnh((s) => s.recordAttempt)
  const issueLicense = useCnh((s) => s.issueLicense)
  const issueCrv = useCnh((s) => s.issueCrv)
  const clearPoints = useCnh((s) => s.clearPoints)
  const clearFines = useCnh((s) => s.clearFines)
  const continueWithoutCnh = useCnh((s) => s.continueWithoutCnh)
  const updateLicenseMedia = useCnh((s) => s.updateLicenseMedia)
  const resetCnh = useCnh((s) => s.resetCnh)

  const wallet = useLive((s) => s.wallet)
  const truck = useLive((s) => s.truck)
  const telemetry = useLive((s) => s.telemetry)
  const [fleet, setFleet] = useState<FleetSnapshot | null>(null)
  const { photos, captures, camera, taken } = useGallery()
  const awaitingCameraRef = useRef(false)

  const [view, setView] = useState<FlowView>(() => (status === 'onboarding' ? 'collect' : 'dashboard'))
  const [tab, setTab] = useState<MainTab>('cnh')
  const [exam, setExam] = useState<ExamQuestion[]>([])
  const [qIndex, setQIndex] = useState(0)
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const [result, setResult] = useState<ExamResult | null>(null)
  const [selectedTruckPtr, setSelectedTruckPtr] = useState<string | null>(null)
  const [showPhotoPicker, setShowPhotoPicker] = useState(false)
  const [showUfPicker, setShowUfPicker] = useState(false)
  const [croppingUrl, setCroppingUrl] = useState<string | null>(null)
  const [confirmReset, setConfirmReset] = useState(false)
  const [formError, setFormError] = useState<string | null>(null)
  const [toast, setToast] = useState<string | null>(null)

  useEffect(() => {
    if (!toast) return
    const timer = window.setTimeout(() => setToast(null), 3600)
    return () => window.clearTimeout(timer)
  }, [toast])

  useEffect(() => {
    let alive = true
    askGallery()
    void refreshFleet().then((res) => {
      if (alive && res.answer === 'ok' && res.data) setFleet(res.data)
    })
    return () => {
      alive = false
    }
  }, [])

  // Live fines extracted from the game wallet + PRF weigh-station fines.
  const allGameFines = useMemo(() => {
    const entries = wallet?.entries ?? []
    const gameList = entries
      .filter((e) => e.kind === 'fined')
      .map((entry, idx) => {
        const cls = classifyFine(entry.detail)
        return {
          key: `game-${entry.at}-${idx}`,
          at: entry.at,
          amount: Math.abs(entry.amount),
          isBrlDirect: false,
          name: offenceName(entry.detail, language),
          ...cls,
        }
      })
    const prfList = (policeFines ?? []).map((pf) => ({
      key: `prf-${pf.id}`,
      at: pf.at,
      amount: pf.amountBrl,
      isBrlDirect: true,
      name: pf.reason,
      gravity: 'grave' as const,
      points: pf.points,
      label: { pt: 'Grave (PRF)', en: 'Serious (PRF)' },
    }))
    return [...prfList, ...gameList].sort((a, b) => b.at - a.at)
  }, [wallet?.entries, policeFines, language])

  const latestFineAt = useMemo(
    () => allGameFines.reduce((max, f) => Math.max(max, f.at), Date.now()),
    [allGameFines],
  )

  const fines = useMemo(
    () => allGameFines.filter((f) => f.at > finesClearedAt),
    [allGameFines, finesClearedAt],
  )

  const activePointFines = useMemo(
    () => fines.filter((f) => f.at > pointsClearedAt),
    [fines, pointsClearedAt],
  )

  const totalPoints = useMemo(() => activePointFines.reduce((sum, f) => sum + f.points, 0), [activePointFines])
  const totalFinesAmount = useMemo(
    () => fines.filter((f) => !f.isBrlDirect).reduce((sum, f) => sum + f.amount, 0),
    [fines],
  )
  const gameCurrency = wallet?.currency ?? 'USD'

  const handleZeroPoints = () => {
    clearPoints(latestFineAt + 1)
    setToast(pt ? '✓ Pontuação na CNH zerada! Carteira regularizada.' : '✓ License points cleared!')
  }

  const handleClearFines = () => {
    clearFines(latestFineAt + 1)
    setToast(pt ? '✓ Histórico de multas e pontuação limpos!' : '✓ Fines history and points cleared!')
  }

  const startExam = () => {
    const nextExam = generateExam(lastQuestionIds, Math.random, EXAM_QUESTION_COUNT)
    setExam(nextExam)
    setQIndex(0)
    setAnswers({})
    setResult(null)
    setView('exam')
  }

  const handleStartFromForm = () => {
    if (!draft.fullName.trim()) {
      setFormError(pt ? 'Informe seu nome completo antes de iniciar a prova.' : 'Enter your full name before starting.')
      return
    }
    if (draft.birthDate.trim().length < 8) {
      setFormError(pt ? 'Informe sua data de nascimento (DD/MM/AAAA).' : 'Enter your birth date (DD/MM/YYYY).')
      return
    }
    setFormError(null)
    startExam()
  }

  const handleFinishExam = () => {
    const graded = gradeExam(exam, answers, EXAM_PASS_SCORE)
    recordAttempt(exam.map((q) => q.id))
    setResult(graded)
    if (graded.passed) {
      issueLicense(graded.correct, graded.total)
    }
    setView('result')
  }

  // Auto-open the 3x4 face cropper as soon as a new in-game camera photo is taken.
  useEffect(() => {
    if (!awaitingCameraRef.current || !taken) return
    const shot = photos.find((p) => p.id === taken)
    if (!shot) return
    awaitingCameraRef.current = false
    setShowPhotoPicker(false)
    setCroppingUrl(shot.url)
  }, [taken, photos])

  const handleShootPhoto = () => {
    awaitingCameraRef.current = true
    aimCamera()
  }

  const handleApplyCrop = (crop: PhotoCrop) => {
    if (!croppingUrl) return
    if (view === 'editProfile') {
      updateLicenseMedia({ photoUrl: croppingUrl, photoCrop: crop })
    } else {
      updateDraft({ photoUrl: croppingUrl, photoCrop: crop })
    }
    setCroppingUrl(null)
  }

  const isRealPhoto = (url: string | null) => Boolean(url && !url.startsWith('avatar:'))

  const allGalleryPhotos = useMemo(() => [...photos, ...captures].slice(0, 12), [photos, captures])

  // -------------------- VIEW 1: PRE-EXAM DATA COLLECTION --------------------
  if (view === 'collect') {
    return (
      <div className="cnh-app">
        <header className="cnh-top-banner">
          <div className="cnh-top-brand">
            <span className="cnh-gov-pill">gov.br</span>
            <strong>{pt ? 'CNH Digital — 1ª Habilitação' : 'CNH Digital — Registration'}</strong>
          </div>
          <p>
            {pt
              ? 'Preencha seus dados, escolha sua foto 3x4 e colete sua assinatura antes da prova teórica (7 perguntas).'
              : 'Fill in your details, pick a photo, and sign before taking the 7-question theory exam.'}
          </p>
        </header>

        <div className="cnh-form-card">
          <div className="cnh-section-title">{pt ? '1. Dados do Motorista' : '1. Driver Details'}</div>

          <div className="cnh-input-group">
            <span>{pt ? 'Nome completo *' : 'Full name *'}</span>
            <TextField
              id="cnh-fullname"
              value={draft.fullName}
              onChange={(v) => updateDraft({ fullName: v })}
              hint={pt ? 'Ex: João Carlos da Silva' : 'e.g. John Doe'}
              label={pt ? 'Nome completo' : 'Full name'}
            />
          </div>

          <div className="cnh-input-row">
            <div className="cnh-input-group">
              <span>{pt ? 'Data de nascimento *' : 'Birth date *'}</span>
              <TextField
                id="cnh-birthdate"
                value={draft.birthDate}
                onChange={(v) => updateDraft({ birthDate: maskBirthDate(v) })}
                hint="DD/MM/AAAA"
                label={pt ? 'Data de nascimento' : 'Birth date'}
              />
            </div>
            <div className="cnh-input-group">
              <span>CPF ({pt ? 'opcional' : 'optional'})</span>
              <TextField
                id="cnh-cpf"
                value={draft.cpf}
                onChange={(v) => updateDraft({ cpf: maskCpf(v) })}
                hint="000.000.000-00"
                label="CPF"
              />
            </div>
          </div>

          <div className="cnh-input-row">
            <div className="cnh-input-group">
              <span>{pt ? 'Cidade' : 'City'}</span>
              <TextField
                id="cnh-city"
                value={draft.city}
                onChange={(v) => updateDraft({ city: v })}
                hint="São Paulo"
                label={pt ? 'Cidade' : 'City'}
              />
            </div>
            <div className="cnh-input-group is-uf">
              <span>UF</span>
              <button
                type="button"
                className={`cnh-select-btn${showUfPicker ? ' is-open' : ''}`}
                onClick={() => {
                  useKeyboard.getState().detach('cnh-fullname')
                  useKeyboard.getState().detach('cnh-birthdate')
                  useKeyboard.getState().detach('cnh-cpf')
                  useKeyboard.getState().detach('cnh-city')
                  setShowUfPicker((v) => !v)
                }}
              >
                <span>{draft.uf}</span>
                <span className="cnh-caret">{showUfPicker ? '▴' : '▾'}</span>
              </button>
            </div>
          </div>

          {showUfPicker && (
            <div className="cnh-uf-grid">
              {UFS.map((uf) => (
                <button
                  key={uf}
                  type="button"
                  className={`cnh-uf-pill${draft.uf === uf ? ' active' : ''}`}
                  onClick={() => {
                    updateDraft({ uf })
                    setShowUfPicker(false)
                  }}
                >
                  {uf}
                </button>
              ))}
            </div>
          )}

          <div className="cnh-input-group">
            <span>{pt ? 'Categoria pretendida' : 'License category'}</span>
            <div className="cnh-cat-grid">
              {CATEGORIES.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className={`cnh-cat-pill${draft.category === c.id ? ' active' : ''}`}
                  onClick={() => updateDraft({ category: c.id })}
                >
                  <strong>{c.id}</strong>
                  <small>{c.id === 'E' ? (pt ? 'Carreta' : 'Semi') : c.id === 'AE' ? (pt ? 'Moto+Carr.' : 'Moto+Semi') : c.id === 'C' ? 'Truck' : (pt ? 'Ônibus' : 'Bus')}</small>
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="cnh-form-card">
          <div className="cnh-section-title">{pt ? '2. Foto 3x4 do Condutor' : '2. Driver Photo'}</div>
          {croppingUrl ? (
            <PhotoCropper
              photoUrl={croppingUrl}
              initialCrop={croppingUrl === draft.photoUrl ? draft.photoCrop : { zoom: 2.2, x: 0, y: 0 }}
              language={language}
              onSave={handleApplyCrop}
              onCancel={() => setCroppingUrl(null)}
            />
          ) : (
            <>
              <div className="cnh-photo-row">
                <div className="cnh-photo-preview">
                  <DriverAvatar photoUrl={draft.photoUrl} crop={draft.photoCrop} />
                </div>
                <div className="cnh-photo-controls">
                  <button
                    type="button"
                    className="cnh-btn is-outline"
                    onClick={() => {
                      askGallery()
                      setShowPhotoPicker((v) => !v)
                    }}
                  >
                    {showPhotoPicker
                      ? pt
                        ? 'Fechar galeria / avatares'
                        : 'Close gallery / avatars'
                      : pt
                        ? 'Escolher da galeria / avatares'
                        : 'Choose from gallery / avatars'}
                  </button>
                  {telemetry && (
                    <button
                      type="button"
                      className="cnh-btn is-outline"
                      disabled={camera === 'aiming' || camera === 'developing'}
                      onClick={handleShootPhoto}
                    >
                      {camera === 'aiming'
                        ? pt
                          ? 'Enquadre e clique no jogo…'
                          : 'Frame & click in-game…'
                        : camera === 'developing'
                          ? pt
                            ? 'Revelando foto…'
                            : 'Developing photo…'
                          : pt
                            ? '📷 Tirar foto no jogo'
                            : '📷 Take in-game photo'}
                    </button>
                  )}
                  {isRealPhoto(draft.photoUrl) && (
                    <button
                      type="button"
                      className="cnh-btn is-outline"
                      onClick={() => setCroppingUrl(draft.photoUrl)}
                    >
                      {pt ? '✂️ Cortar / Zoom no rosto' : '✂️ Crop / Zoom face'}
                    </button>
                  )}
                </div>
              </div>

              {showPhotoPicker && (
                <div className="cnh-picker-drawer">
                  <div className="cnh-picker-sub">{pt ? 'Avatares rápidos' : 'Quick avatars'}</div>
                  <div className="cnh-avatar-grid">
                    {BUILTIN_AVATARS.map((av) => (
                      <button
                        key={av.id}
                        type="button"
                        className={`cnh-avatar-pick${draft.photoUrl === av.id ? ' active' : ''}`}
                        onClick={() => {
                          updateDraft({ photoUrl: av.id, photoCrop: DEFAULT_PHOTO_CROP })
                          setShowPhotoPicker(false)
                        }}
                      >
                        <DriverAvatar photoUrl={av.id} />
                      </button>
                    ))}
                  </div>
                  {allGalleryPhotos.length > 0 && (
                    <>
                      <div className="cnh-picker-sub">{pt ? 'Galeria do jogo (toque para recortar o rosto)' : 'Game Gallery (tap to crop face)'}</div>
                      <div className="cnh-avatar-grid">
                        {allGalleryPhotos.map((p) => (
                          <button
                            key={p.id}
                            type="button"
                            className={`cnh-avatar-pick${draft.photoUrl === p.url ? ' active' : ''}`}
                            onClick={() => {
                              setShowPhotoPicker(false)
                              setCroppingUrl(p.url)
                            }}
                          >
                            <img src={p.url} alt="" draggable={false} />
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                </div>
              )}
            </>
          )}
        </div>

        <div className="cnh-form-card">
          <div className="cnh-section-title">{pt ? '3. Coleta de Assinatura' : '3. Signature Capture'}</div>
          <SignatureCapture
            initialValue={draft.signatureDataUrl}
            language={language}
            onChange={(url) => updateDraft({ signatureDataUrl: url })}
          />
        </div>

        {formError && <div className="cnh-alert is-danger">{formError}</div>}

        <div className="cnh-flow-actions">
          <button type="button" className="cnh-btn is-primary" onClick={handleStartFromForm}>
            {pt
              ? `Iniciar Prova Teórica (${EXAM_QUESTION_COUNT} perguntas)`
              : `Start Theory Exam (${EXAM_QUESTION_COUNT} questions)`}
          </button>
          <button
            type="button"
            className="cnh-btn is-ghost"
            onClick={() => {
              continueWithoutCnh()
              setView('dashboard')
            }}
          >
            {pt ? 'Seguir sem CNH (sujeito a multas)' : 'Continue without license (fine risk)'}
          </button>
        </div>
      </div>
    )
  }

  // -------------------- VIEW 2: 7-QUESTION RANDOMIZED EXAM --------------------
  if (view === 'exam' && exam.length > 0) {
    const current = exam[qIndex]
    const chosen = answers[current.id]
    const answeredCount = Object.keys(answers).length
    const isLast = qIndex === exam.length - 1
    const letters = ['A', 'B', 'C', 'D'] as const

    return (
      <div className="cnh-app">
        <header className="cnh-top-banner is-exam">
          <div className="cnh-top-brand">
            <span className="cnh-gov-pill">DETRAN</span>
            <strong>{pt ? 'Avaliação Teórica' : 'Theory Exam'}</strong>
            <span className="cnh-exam-counter">
              {qIndex + 1} / {exam.length}
            </span>
          </div>
          <div className="cnh-progress-track">
            <div
              className="cnh-progress-fill"
              style={{ width: `${((qIndex + 1) / exam.length) * 100}%` }}
            />
          </div>
          <small>
            {pt
              ? `Acerte pelo menos ${EXAM_PASS_SCORE} de ${exam.length} perguntas para emitir sua CNH.`
              : `Score at least ${EXAM_PASS_SCORE} out of ${exam.length} to earn your license.`}
          </small>
        </header>

        <div className="cnh-question-card">
          <span className="cnh-topic-tag">{topicLabel(current.topic, language)}</span>
          <h2 className="cnh-question-prompt">{current.prompt}</h2>

          <div className="cnh-options-list">
            {current.options.map((opt, idx) => {
              const selected = chosen === opt.id
              return (
                <button
                  key={opt.id}
                  type="button"
                  className={`cnh-option-btn${selected ? ' is-selected' : ''}`}
                  onClick={() => setAnswers((prev) => ({ ...prev, [current.id]: opt.id }))}
                >
                  <span className="cnh-option-letter">{letters[idx]}</span>
                  <span className="cnh-option-text">{opt.text}</span>
                </button>
              )
            })}
          </div>
        </div>

        <div className="cnh-exam-nav">
          <button
            type="button"
            className="cnh-btn is-outline"
            disabled={qIndex === 0}
            onClick={() => setQIndex((i) => Math.max(0, i - 1))}
          >
            {pt ? '← Anterior' : '← Back'}
          </button>

          {!isLast ? (
            <button
              type="button"
              className="cnh-btn is-primary"
              disabled={!chosen}
              onClick={() => setQIndex((i) => Math.min(exam.length - 1, i + 1))}
            >
              {pt ? 'Próxima →' : 'Next →'}
            </button>
          ) : (
            <button
              type="button"
              className="cnh-btn is-success"
              disabled={answeredCount < exam.length}
              onClick={handleFinishExam}
            >
              {pt ? 'Finalizar Prova ✓' : 'Submit Exam ✓'}
            </button>
          )}
        </div>
      </div>
    )
  }

  // -------------------- VIEW 3: EXAM RESULT (APPROVED OR FAILED) --------------------
  if (view === 'result' && result) {
    return (
      <div className="cnh-app">
        {result.passed && license ? (
          <div className="cnh-result-box is-pass">
            <div className="cnh-result-badge">✓</div>
            <h2>{pt ? 'Parabéns! Você foi aprovado!' : 'Congratulations! You passed!'}</h2>
            <p className="cnh-result-score">
              {pt
                ? `Você acertou ${result.correct} de ${result.total} perguntas. Sua CNH Digital foi emitida e adicionada à sua Mochila!`
                : `You scored ${result.correct} of ${result.total}. Your CNH Digital has been issued and added to your Backpack!`}
            </p>
            <CnhCard doc={license} language={language} compact />
            <div className="cnh-flow-actions">
              <button
                type="button"
                className="cnh-btn is-primary"
                onClick={() => {
                  setTab('cnh')
                  setView('dashboard')
                }}
              >
                {pt ? 'Abrir CNH Digital' : 'Open CNH Digital'}
              </button>
            </div>
          </div>
        ) : (
          <div className="cnh-result-box is-fail">
            <div className="cnh-result-badge">!</div>
            <h2>{pt ? 'Não foi dessa vez!' : 'Not this time!'}</h2>
            <p className="cnh-result-score">
              {pt
                ? `Você acertou ${result.correct} de ${result.total} perguntas (mínimo necessário: ${EXAM_PASS_SCORE} acertos).`
                : `You scored ${result.correct} of ${result.total} (minimum required: ${EXAM_PASS_SCORE}).`}
            </p>
            <div className="cnh-alert is-warn">
              {pt
                ? '⚠️ Atenção: dirigir sem CNH é infração gravíssima (Art. 162 I CTB) e pode gerar multas pesadas futuramente.'
                : '⚠️ Warning: driving without a license is a severe infraction and may result in heavy fines.'}
            </div>
            <div className="cnh-flow-actions">
              <button type="button" className="cnh-btn is-primary" onClick={startExam}>
                {pt ? 'Tentar outra vez (novas perguntas)' : 'Try again (new questions)'}
              </button>
              <button type="button" className="cnh-btn is-outline" onClick={() => setView('collect')}>
                {pt ? 'Revisar meus dados / foto' : 'Edit my details / photo'}
              </button>
              <button
                type="button"
                className="cnh-btn is-ghost"
                onClick={() => {
                  continueWithoutCnh()
                  setTab('cnh')
                  setView('dashboard')
                }}
              >
                {pt ? 'Seguir sem CNH' : 'Continue without CNH'}
              </button>
            </div>
          </div>
        )}
      </div>
    )
  }

  // -------------------- VIEW 4: EDIT PHOTO / SIGNATURE / PROFILE --------------------
  if (view === 'editProfile') {
    const currentPhoto = license?.photoUrl ?? draft.photoUrl
    const currentCrop = license?.photoCrop ?? draft.photoCrop ?? DEFAULT_PHOTO_CROP
    const currentSig = license?.signatureDataUrl ?? draft.signatureDataUrl
    return (
      <div className="cnh-app">
        <header className="cnh-top-banner">
          <div className="cnh-top-brand">
            <strong>{pt ? 'Atualizar Foto e Assinatura' : 'Update Photo & Signature'}</strong>
          </div>
        </header>

        <div className="cnh-form-card">
          <div className="cnh-section-title">{pt ? 'Foto 3x4' : 'Driver Photo'}</div>
          {croppingUrl ? (
            <PhotoCropper
              photoUrl={croppingUrl}
              initialCrop={croppingUrl === currentPhoto ? currentCrop : { zoom: 2.2, x: 0, y: 0 }}
              language={language}
              onSave={handleApplyCrop}
              onCancel={() => setCroppingUrl(null)}
            />
          ) : (
            <div className="cnh-photo-row">
              <div className="cnh-photo-preview">
                <DriverAvatar photoUrl={currentPhoto} crop={currentCrop} />
              </div>
              <div className="cnh-photo-controls">
                <div className="cnh-avatar-grid is-inline">
                  {BUILTIN_AVATARS.map((av) => (
                    <button
                      key={av.id}
                      type="button"
                      className={`cnh-avatar-pick${currentPhoto === av.id ? ' active' : ''}`}
                      onClick={() => updateLicenseMedia({ photoUrl: av.id, photoCrop: DEFAULT_PHOTO_CROP })}
                    >
                      <DriverAvatar photoUrl={av.id} />
                    </button>
                  ))}
                </div>
                {allGalleryPhotos.length > 0 && (
                  <div className="cnh-avatar-grid is-inline">
                    {allGalleryPhotos.slice(0, 4).map((p) => (
                      <button
                        key={p.id}
                        type="button"
                        className={`cnh-avatar-pick${currentPhoto === p.url ? ' active' : ''}`}
                        onClick={() => setCroppingUrl(p.url)}
                      >
                        <img src={p.url} alt="" draggable={false} />
                      </button>
                    ))}
                  </div>
                )}
                {telemetry && (
                  <button
                    type="button"
                    className="cnh-btn is-outline"
                    disabled={camera === 'aiming' || camera === 'developing'}
                    onClick={handleShootPhoto}
                  >
                    {camera === 'aiming'
                      ? pt
                        ? 'Enquadre e clique no jogo…'
                        : 'Frame & click in-game…'
                      : camera === 'developing'
                        ? pt
                          ? 'Revelando foto…'
                          : 'Developing photo…'
                        : pt
                          ? '📷 Tirar foto no jogo'
                          : '📷 Take in-game photo'}
                  </button>
                )}
                {isRealPhoto(currentPhoto) && (
                  <button
                    type="button"
                    className="cnh-btn is-outline"
                    onClick={() => setCroppingUrl(currentPhoto)}
                  >
                    {pt ? '✂️ Cortar / Zoom no rosto' : '✂️ Crop / Zoom face'}
                  </button>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="cnh-form-card">
          <div className="cnh-section-title">{pt ? 'Assinatura' : 'Signature'}</div>
          <SignatureCapture
            initialValue={currentSig}
            language={language}
            onChange={(url) => updateLicenseMedia({ signatureDataUrl: url })}
          />
        </div>

        <button type="button" className="cnh-btn is-primary" onClick={() => setView('dashboard')}>
          {pt ? 'Salvar e voltar' : 'Save & back'}
        </button>
      </div>
    )
  }

  // -------------------- VIEW 5: MAIN CNH DIGITAL DASHBOARD --------------------
  const cnhStatusTone = !license
    ? 'unlicensed'
    : totalPoints >= CNH_MAX_POINTS
      ? 'suspended'
      : totalPoints >= 20
        ? 'warning'
        : 'active'

  const cnhStatusText = !license
    ? pt
      ? 'SEM CNH'
      : 'UNLICENSED'
    : totalPoints >= CNH_MAX_POINTS
      ? pt
        ? 'SUSPENSA'
        : 'SUSPENDED'
      : totalPoints >= 20
        ? pt
          ? 'ATENÇÃO'
          : 'WARNING'
        : pt
          ? 'REGULAR'
          : 'ACTIVE'

  // Pick the active truck for the CRV tab.
  const fleetTrucks = fleet?.trucks ?? []
  const activeFleetTruck =
    fleetTrucks.find((t) => (selectedTruckPtr ? t.truckPtr === selectedTruckPtr : t.isPlayer)) ??
    fleetTrucks[0] ??
    null
  const attachedTrailer = fleet?.trailers.find((tr) => tr.isAttached) ?? null

  const crvBrand = activeFleetTruck?.brand || truck?.brand || (pt ? 'Nenhum caminhão detectado' : 'No truck detected')
  const crvModel = activeFleetTruck?.model || truck?.name || ''
  const crvSeed = activeFleetTruck?.truckPtr || truck?.id || 'maxdev-default-truck'
  const crvPlate = (activeFleetTruck?.plate || fallbackMercosulPlate(crvSeed)).toUpperCase()
  const crvPlateCountry = (activeFleetTruck?.plateCountry || license?.uf || 'BR').toUpperCase()
  const crvRenavam = generateRenavam(crvSeed)
  const crvVin = generateVin(truck?.brandId || crvBrand, crvSeed)
  const crvOwner = license?.fullName || (pt ? 'MOTORISTA MAXDEVMOD' : 'MAXDEVMOD DRIVER')

  const crvDoc: CrvDocument = {
    brand: crvBrand,
    model: crvModel,
    plate: crvPlate,
    plateCountry: crvPlateCountry,
    renavam: crvRenavam,
    vin: crvVin,
    engine: activeFleetTruck?.engine || '—',
    chassis: activeFleetTruck?.chassis || '4x2 / 6x2',
    odometerKm: activeFleetTruck ? activeFleetTruck.odometerKm : null,
    conditionPct: activeFleetTruck ? Math.max(0, 100 - Math.round(activeFleetTruck.wearPct)) : 100,
    owner: crvOwner,
    garageCity: activeFleetTruck?.garageCity || `${license?.city || 'SÃO PAULO'} / ${license?.uf || 'SP'}`,
    year: 2026,
    trailer: attachedTrailer
      ? {
          brand: attachedTrailer.brand,
          model: attachedTrailer.model,
          body: attachedTrailer.body,
          plate: attachedTrailer.plate || '—',
          axles: attachedTrailer.axles,
          grossWeight: attachedTrailer.grossWeight,
        }
      : null,
    issuedAt: Date.now(),
  }

  const handleGenerateCrv = () => {
    issueCrv(crvDoc)
    setToast(
      pt
        ? '✓ CRV gerado e enviado para a sua Mochila! Aperte I → Ver.'
        : '✓ CRV generated and added to your Backpack! Press I → View.',
    )
  }

  return (
    <div className="cnh-app">
      <header className="cnh-dash-head">
        <div className="cnh-dash-title-row">
          <div>
            <span className="cnh-gov-pill">CDT • gov.br</span>
            <h1>{pt ? 'Carteira Digital' : 'Digital License'}</h1>
          </div>
          <span className={`cnh-status-pill is-${cnhStatusTone}`}>{cnhStatusText}</span>
        </div>

        <nav className="cnh-tabs" role="tablist">
          {(
            [
              ['cnh', pt ? 'CNH' : 'CNH'],
              ['crv', 'CRV'],
              ['fines', pt ? 'Multas' : 'Fines'],
              ['services', pt ? 'Serviços' : 'More'],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`cnh-tab${tab === id ? ' active' : ''}`}
              onClick={() => setTab(id)}
            >
              <span>{label}</span>
              {id === 'fines' && fines.length > 0 && (
                <span className="cnh-tab-badge">{fines.length > 99 ? '99+' : fines.length}</span>
              )}
            </button>
          ))}
        </nav>
      </header>

      {toast && <div className="cnh-toast">{toast}</div>}

      {/* TAB 1: CNH */}
      {tab === 'cnh' && (
        <div className="cnh-tab-pane">
          {license ? (
            <>
              <CnhCard doc={license} language={language} />
              <div className="cnh-points-card">
                <div className="cnh-points-head">
                  <span>{pt ? 'Pontuação na CNH (EAR)' : 'License Points (EAR)'}</span>
                  <strong>
                    {totalPoints} / {CNH_MAX_POINTS} pts
                  </strong>
                </div>
                <div className="cnh-progress-track">
                  <div
                    className={`cnh-progress-fill is-${cnhStatusTone}`}
                    style={{ width: `${Math.min(100, (totalPoints / CNH_MAX_POINTS) * 100)}%` }}
                  />
                </div>
                <small>
                  {totalPoints === 0
                    ? pt
                      ? 'Excelente! Nenhuma pontuação ativa na sua carteira.'
                      : 'Great! No active points on your license.'
                    : pt
                      ? `${activePointFines.length} infração(ões) pontuando na carteira. Limite profissional: 40 pontos.`
                      : `${activePointFines.length} infraction(s) counting on license. Professional limit: 40 pts.`}
                </small>
                {totalPoints > 0 && (
                  <button
                    type="button"
                    className="cnh-btn is-success cnh-mt-8"
                    onClick={handleZeroPoints}
                  >
                    {pt ? '🔄 Zerar pontos na CNH' : '🔄 Reset CNH points to 0'}
                  </button>
                )}
              </div>
            </>
          ) : (
            <div className="cnh-unlicensed-card">
              <div className="cnh-unlicensed-icon">⚠️</div>
              <h2>{pt ? 'Você está dirigindo sem CNH' : 'Driving without a License'}</h2>
              <p>
                {pt
                  ? 'Conduzir caminhão sem habilitação é infração gravíssima (Art. 162 I CTB) e pode gerar multas pesadas e retenção do veículo futuramente.'
                  : 'Operating a commercial truck without a license is a severe violation and may trigger heavy fines.'}
              </p>
              <button type="button" className="cnh-btn is-primary" onClick={() => setView('collect')}>
                {pt ? 'Tirar minha CNH agora' : 'Take CNH exam now'}
              </button>
            </div>
          )}
        </div>
      )}

      {/* TAB 2: CRV / CRLV-e DO CAMINHÃO */}
      {tab === 'crv' && (
        <div className="cnh-tab-pane">
          {fleetTrucks.length > 1 && (
            <div className="cnh-fleet-chips">
              {fleetTrucks.map((t) => (
                <button
                  key={t.truckPtr}
                  type="button"
                  className={`cnh-fleet-chip${activeFleetTruck?.truckPtr === t.truckPtr ? ' active' : ''}`}
                  onClick={() => setSelectedTruckPtr(t.truckPtr)}
                >
                  {t.brand} {t.model} {t.isPlayer ? '★' : ''}
                </button>
              ))}
            </div>
          )}

          <CrvCard doc={crvDoc} language={language} />

          <button type="button" className="cnh-btn is-success" onClick={handleGenerateCrv}>
            {savedCrv
              ? pt
                ? '📄 Atualizar CRV na Mochila'
                : '📄 Update CRV in Backpack'
              : pt
                ? '📄 Gerar CRV e enviar para a Mochila'
                : '📄 Generate CRV & send to Backpack'}
          </button>
        </div>
      )}

      {/* TAB 3: MULTAS / INFRAÇÕES */}
      {tab === 'fines' && (
        <div className="cnh-tab-pane">
          {!license && (
            <div className="cnh-alert is-danger">
              {pt
                ? '⚠️ Condutor sem CNH: risco de autuação gravíssima (Art. 162 I CTB) em fiscalizações.'
                : '⚠️ Unlicensed driver: risk of severe fine at checkpoints.'}
            </div>
          )}

          <div className="cnh-fines-summary">
            <div className="cnh-stat">
              <span>{pt ? 'Infrações' : 'Fines'}</span>
              <strong>{fines.length}</strong>
            </div>
            <div className="cnh-stat">
              <span>{pt ? 'Pontos' : 'Points'}</span>
              <strong>{totalPoints}</strong>
            </div>
            <div className="cnh-stat">
              <span>{pt ? 'Total pago' : 'Total paid'}</span>
              <strong>{formatMoney(totalFinesAmount, gameCurrency, currency, language)}</strong>
            </div>
          </div>

          {fines.length > 0 && (
            <div className="cnh-fines-actions">
              {totalPoints > 0 && (
                <button type="button" className="cnh-btn is-outline" onClick={handleZeroPoints}>
                  {pt ? '🔄 Zerar pontos' : '🔄 Zero points'}
                </button>
              )}
              <button type="button" className="cnh-btn is-danger-outline" onClick={handleClearFines}>
                {pt ? '🧹 Limpar multas' : '🧹 Clear fines'}
              </button>
            </div>
          )}

          {fines.length === 0 ? (
            <div className="cnh-empty-card">
              <strong>{pt ? 'Nenhuma multa registrada!' : 'No fines recorded!'}</strong>
              <p>
                {pt
                  ? 'Todas as multas que você receber nas rodovias do jogo aparecerão aqui automaticamente com pontuação CTB.'
                  : 'Traffic fines you receive in-game will appear here automatically with penalty points.'}
              </p>
            </div>
          ) : (
            <div className="cnh-fines-list">
              {fines.map((f) => (
                <article key={f.key} className="cnh-fine-item">
                  <div className="cnh-fine-top">
                    <strong>{f.name}</strong>
                    <span className={`cnh-grav-pill is-${f.gravity}`}>
                      {f.label[language]} • +{f.points} pts
                    </span>
                  </div>
                  <div className="cnh-fine-meta">
                    <span>
                      {f.isBrlDirect
                        ? `R$ ${f.amount.toLocaleString('pt-BR')},00`
                        : formatMoney(f.amount, gameCurrency, currency, language)}
                    </span>
                    <span>{new Date(f.at).toLocaleDateString(pt ? 'pt-BR' : 'en-US')}</span>
                  </div>
                </article>
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 4: SERVIÇOS */}
      {tab === 'services' && (
        <div className="cnh-tab-pane">
          <div className="cnh-services-list">
            <button
              type="button"
              className="cnh-service-row"
              onClick={() => {
                const next = !inspectionEnabled
                useCharacterSwitches.setState({ policeInspection: next })
                postToHost({ type: 'policeInspection', on: next })
                setToast(
                  next
                    ? pt
                      ? '✓ Fiscalização na Balança (PRF) ATIVADA!'
                      : '✓ Weigh-station Police Inspection ENABLED!'
                    : pt
                      ? 'Fiscalização na Balança (PRF) desativada.'
                      : 'Weigh-station Police Inspection disabled.',
                )
              }}
            >
              <div>
                <strong>
                  {pt ? 'Fiscalização na Balança (PRF)' : 'Weigh-Station Police Check'}{' '}
                  {inspectionEnabled ? '• ON' : '• OFF'}
                </strong>
                <span>
                  {pt
                    ? 'Ao parar na balança, bloqueia o caminhão e chama o policial para conferir CNH, CRV, Nota e peso.'
                    : 'Stops at weigh stations spawn a police officer to inspect CNH, CRV, Invoice, and weight.'}
                </span>
              </div>
              <span>{inspectionEnabled ? '✓' : '○'}</span>
            </button>

            <button
              type="button"
              className="cnh-service-row"
              onClick={() => {
                useCharacterSwitches.setState({ policeInspection: true })
                postToHost({ type: 'policeTrigger' })
                setToast(
                  pt
                    ? '🚔 Policial PRF acionado! Desça do caminhão (F8) e fale com ele.'
                    : '🚔 Police Officer spawned! Step out (F8) and talk to them.',
                )
              }}
            >
              <div>
                <strong>{pt ? '🚔 Iniciar Fiscalização PRF agora (Teste)' : '🚔 Start Police Inspection Now (Test)'}</strong>
                <span>
                  {pt
                    ? 'Bloqueia o caminhão e chama o policial na sua frente para testar CNH, CRV, Nota e Balança.'
                    : 'Locks the truck and spawns the officer in front to test CNH, CRV, Invoice & Scale.'}
                </span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={handleGenerateCrv}>
              <div>
                <strong>{pt ? 'Gerar CRV do Caminhão' : 'Generate Truck CRV'}</strong>
                <span>{pt ? 'Emite o documento CRLV-e do caminhão atual e envia para sua Mochila.' : 'Issues the current truck CRV and adds it to your Backpack.'}</span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={handleZeroPoints}>
              <div>
                <strong>{pt ? 'Zerar Pontos da CNH' : 'Reset CNH Points'}</strong>
                <span>{pt ? 'Zera a pontuação ativa na carteira e regulariza sua CNH.' : 'Clears active penalty points and restores license status.'}</span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={handleClearFines}>
              <div>
                <strong>{pt ? 'Limpar Histórico de Multas' : 'Clear Fines History'}</strong>
                <span>{pt ? 'Remove as multas listadas e zera a pontuação acumulada.' : 'Clears all listed fines and accumulated points.'}</span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={() => setView('editProfile')}>
              <div>
                <strong>{pt ? 'Atualizar Foto e Assinatura' : 'Update Photo & Signature'}</strong>
                <span>{pt ? 'Troque sua foto 3x4 da galeria ou refaça a assinatura da CNH.' : 'Change your 3x4 photo or redraw your signature.'}</span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={startExam}>
              <div>
                <strong>{pt ? 'Fazer Simulado / Nova Prova' : 'Take Practice / Retake Exam'}</strong>
                <span>{pt ? '7 novas perguntas aleatórias com alternativas embaralhadas.' : '7 new random questions with shuffled options.'}</span>
              </div>
              <span>›</span>
            </button>

            <button type="button" className="cnh-service-row" onClick={() => setView('collect')}>
              <div>
                <strong>{pt ? 'Editar Dados Cadastrais' : 'Edit Driver Details'}</strong>
                <span>{pt ? 'Alterar nome, data de nascimento, CPF ou categoria.' : 'Update name, birth date, CPF, or category.'}</span>
              </div>
              <span>›</span>
            </button>

            {license && (
              <div className="cnh-reset-box">
                {!confirmReset ? (
                  <button
                    type="button"
                    className="cnh-btn is-danger-outline"
                    onClick={() => setConfirmReset(true)}
                  >
                    {pt ? 'Recomeçar CNH do zero' : 'Reset CNH from scratch'}
                  </button>
                ) : (
                  <div className="cnh-confirm-row">
                    <span>{pt ? 'Apagar CNH atual e remover da Mochila?' : 'Delete current CNH and remove from Backpack?'}</span>
                    <div>
                      <button type="button" className="cnh-btn-sm" onClick={() => setConfirmReset(false)}>
                        {pt ? 'Cancelar' : 'Cancel'}
                      </button>
                      <button
                        type="button"
                        className="cnh-btn-sm is-danger"
                        onClick={() => {
                          resetCnh()
                          setConfirmReset(false)
                          setView('collect')
                        }}
                      >
                        {pt ? 'Apagar' : 'Delete'}
                      </button>
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  )
}

function topicLabel(topic: ExamQuestion['topic'], language: 'pt' | 'en'): string {
  const map: Record<ExamQuestion['topic'], { pt: string; en: string }> = {
    legislacao: { pt: 'Legislação de Trânsito', en: 'Traffic Law' },
    defensiva: { pt: 'Direção Defensiva', en: 'Defensive Driving' },
    sinalizacao: { pt: 'Sinalização Viária', en: 'Road Signs' },
    carga: { pt: 'Transporte de Cargas', en: 'Freight Transport' },
    mecanica: { pt: 'Mecânica & Segurança', en: 'Mechanics & Safety' },
  }
  return map[topic][language]
}
