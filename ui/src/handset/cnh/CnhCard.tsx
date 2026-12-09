import { type CSSProperties, useMemo, useState } from 'react'
import { hashString } from './questions'
import type { CnhDocument, PhotoCrop } from './store'
import './cnh.css'

/** Built-in stylized driver avatars when the user doesn't pick a game photo. */
export const BUILTIN_AVATARS = [
  { id: 'avatar:1', label: 'Motorista 1', bg: '#dbeafe', shirt: '#1d4ed8', skin: '#f1c27d', hair: '#2c1b18' },
  { id: 'avatar:2', label: 'Motorista 2', bg: '#dcfce7', shirt: '#15803d', skin: '#c68642', hair: '#1c1917' },
  { id: 'avatar:3', label: 'Motorista 3', bg: '#fef3c7', shirt: '#b45309', skin: '#e0ac69', hair: '#451a03' },
  { id: 'avatar:4', label: 'Motorista 4', bg: '#f3e8ff', shirt: '#7e22ce', skin: '#8d5524', hair: '#0f172a' },
] as const

export function DriverAvatar({
  photoUrl,
  crop,
  className = '',
}: {
  photoUrl: string | null
  crop?: PhotoCrop | null
  className?: string
}) {
  const builtin = BUILTIN_AVATARS.find((a) => a.id === photoUrl)
  if (photoUrl && !builtin) {
    const style: CSSProperties | undefined =
      crop && (crop.zoom !== 1 || crop.x !== 0 || crop.y !== 0)
        ? {
            transform: `translate(${crop.x}%, ${crop.y}%) scale(${crop.zoom})`,
            transformOrigin: 'center center',
          }
        : undefined
    return <img className={`cnh-photo-img ${className}`} src={photoUrl} style={style} alt="" draggable={false} />
  }
  const a = builtin ?? BUILTIN_AVATARS[0]
  return (
    <svg className={`cnh-photo-svg ${className}`} viewBox="0 0 80 100" aria-hidden="true">
      <rect width="80" height="100" fill={a.bg} />
      <path d="M12 100c2-22 14-31 28-31s26 9 28 31Z" fill={a.shirt} />
      <path d="M32 69h16l-2 10H34Z" fill={a.skin} opacity="0.92" />
      <circle cx="40" cy="44" r="17" fill={a.skin} />
      <path d="M23 41c1-13 9-19 17-19s16 6 17 19c-4-6-10-9-17-9s-13 3-17 9Z" fill={a.hair} />
      <circle cx="34" cy="45" r="1.7" fill="#1e293b" />
      <circle cx="46" cy="45" r="1.7" fill="#1e293b" />
      <path d="M35 53c3 2.5 7 2.5 10 0" fill="none" stroke="#7c2d12" strokeWidth="1.8" strokeLinecap="round" />
    </svg>
  )
}

/** Deterministic SVG QR Code rendered on the back of the CNH Digital. */
function CnhQrCode({ seed }: { seed: string }) {
  const cells = useMemo(() => {
    const size = 21
    const grid: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false))
    const finder = (ox: number, oy: number) => {
      for (let y = 0; y < 7; y++) {
        for (let x = 0; x < 7; x++) {
          const border = x === 0 || y === 0 || x === 6 || y === 6
          const core = x >= 2 && x <= 4 && y >= 2 && y <= 4
          grid[oy + y][ox + x] = border || core
        }
      }
    }
    finder(0, 0)
    finder(size - 7, 0)
    finder(0, size - 7)
    let h = hashString(`qr-${seed}`)
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const inFinder =
          (x < 8 && y < 8) || (x >= size - 8 && y < 8) || (x < 8 && y >= size - 8)
        if (inFinder) continue
        h = (Math.imul(h, 1664525) + 1013904223) >>> 0
        grid[y][x] = (h >>> 24) % 2 === 0
      }
    }
    const rects: { x: number; y: number }[] = []
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if (grid[y][x]) rects.push({ x, y })
      }
    }
    return rects
  }, [seed])

  return (
    <svg viewBox="0 0 21 21" className="cnh-qr-svg" aria-hidden="true">
      <rect width="21" height="21" fill="#ffffff" />
      {cells.map((c) => (
        <rect key={`${c.x}-${c.y}`} x={c.x} y={c.y} width={1} height={1} fill="#0f172a" />
      ))}
    </svg>
  )
}

/**
 * Authentic Brazilian CNH Digital card (Front & Back toggle).
 * Used inside the CNH Digital app AND inside the Backpack full-screen viewer.
 */
export function CnhCard({
  doc,
  language = 'pt',
  compact = false,
}: {
  doc: CnhDocument
  language?: 'pt' | 'en'
  compact?: boolean
}) {
  const [back, setBack] = useState(false)
  const pt = language === 'pt'

  return (
    <div className={`cnh-card-wrap${compact ? ' is-compact' : ''}`}>
      <div className={`cnh-card${back ? ' is-back' : ''}`}>
        {!back ? (
          <>
            <div className="cnh-card-banner">
              <div className="cnh-card-crest" aria-hidden="true">
                <svg viewBox="0 0 24 24">
                  <circle cx="12" cy="12" r="10" fill="#15803d" />
                  <polygon points="12,3.5 20.5,12 12,20.5 3.5,12" fill="#facc15" />
                  <circle cx="12" cy="12" r="4.2" fill="#1d4ed8" />
                  <path d="M8.5 11.8c2.2-.8 4.8-.8 7 .3" stroke="#fff" strokeWidth="1" fill="none" />
                </svg>
              </div>
              <div className="cnh-card-header-text">
                <span>REPÚBLICA FEDERATIVA DO BRASIL</span>
                <strong>MINISTÉRIO DOS TRANSPORTES • SENATRAN</strong>
                <small>CARTEIRA NACIONAL DE HABILITAÇÃO</small>
              </div>
              <span className="cnh-card-cat-badge">{doc.category}</span>
            </div>

            <div className="cnh-card-body">
              <div className="cnh-card-left">
                <div className="cnh-photo-frame">
                  <DriverAvatar photoUrl={doc.photoUrl} crop={doc.photoCrop} />
                </div>
                <div className="cnh-sig-box">
                  <span className="cnh-field-lbl">{pt ? 'ASSINATURA' : 'SIGNATURE'}</span>
                  <div className="cnh-sig-area">
                    {doc.signatureDataUrl ? (
                      <img src={doc.signatureDataUrl} alt="" draggable={false} />
                    ) : (
                      <span className="cnh-sig-fallback">{doc.fullName.split(' ')[0]}</span>
                    )}
                  </div>
                </div>
              </div>

              <div className="cnh-card-fields">
                <div className="cnh-field is-full">
                  <span className="cnh-field-lbl">{pt ? 'NOME COMPLETO' : 'FULL NAME'}</span>
                  <strong className="cnh-field-val is-name">{doc.fullName}</strong>
                </div>

                <div className="cnh-field-row">
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'DATA NASCIMENTO' : 'BIRTH DATE'}</span>
                    <strong className="cnh-field-val">{doc.birthDate}</strong>
                  </div>
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">CPF</span>
                    <strong className="cnh-field-val">{doc.cpf}</strong>
                  </div>
                </div>

                <div className="cnh-field-row">
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'Nº REGISTRO' : 'LICENSE NO.'}</span>
                    <strong className="cnh-field-val is-red">{doc.registro}</strong>
                  </div>
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'CAT. HAB.' : 'CATEGORY'}</span>
                    <strong className="cnh-field-val is-cat">{doc.category}</strong>
                  </div>
                </div>

                <div className="cnh-field-row">
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? '1ª HABILITAÇÃO' : 'FIRST ISSUED'}</span>
                    <strong className="cnh-field-val">{doc.firstLicenseDate}</strong>
                  </div>
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'VALIDADE' : 'EXPIRES'}</span>
                    <strong className="cnh-field-val is-red">{doc.expiryDate}</strong>
                  </div>
                </div>

                <div className="cnh-field-row">
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'LOCAL / UF' : 'ISSUED AT'}</span>
                    <strong className="cnh-field-val">
                      {doc.city} / {doc.uf}
                    </strong>
                  </div>
                  <div className="cnh-field">
                    <span className="cnh-field-lbl">{pt ? 'EMISSÃO' : 'ISSUED'}</span>
                    <strong className="cnh-field-val">{doc.issueDate}</strong>
                  </div>
                </div>
              </div>
            </div>

            <div className="cnh-card-footer">
              <span className="cnh-valid-territory">
                {pt ? 'VÁLIDA EM TODO O TERRITÓRIO NACIONAL' : 'VALID NATIONWIDE'}
              </span>
              {doc.ear && <span className="cnh-ear-pill">EAR</span>}
            </div>
          </>
        ) : (
          <div className="cnh-card-back-body">
            <div className="cnh-card-banner is-back">
              <div className="cnh-card-header-text">
                <span>CNH DIGITAL • QR CODE DE VALIDAÇÃO</span>
                <strong>SENATRAN • MAXDEVMOD</strong>
              </div>
              <span className="cnh-card-cat-badge">{doc.uf}</span>
            </div>

            <div className="cnh-back-grid">
              <div className="cnh-qr-box">
                <CnhQrCode seed={`${doc.registro}|${doc.securityCode}`} />
              </div>
              <div className="cnh-back-meta">
                <div className="cnh-field">
                  <span className="cnh-field-lbl">{pt ? 'OBSERVAÇÕES' : 'ENDORSEMENTS'}</span>
                  <strong className="cnh-field-val">
                    {doc.ear ? 'EAR — EXERCE ATIVIDADE REMUNERADA' : '—'}
                  </strong>
                </div>
                <div className="cnh-field">
                  <span className="cnh-field-lbl">{pt ? 'CÓDIGO DE SEGURANÇA' : 'SECURITY CODE'}</span>
                  <strong className="cnh-field-val">{doc.securityCode}</strong>
                </div>
                <div className="cnh-field">
                  <span className="cnh-field-lbl">{pt ? 'PROVA TEÓRICA' : 'THEORY EXAM'}</span>
                  <strong className="cnh-field-val">
                    {pt ? `APROVADO (${doc.examScore}/${doc.examTotal})` : `PASSED (${doc.examScore}/${doc.examTotal})`}
                  </strong>
                </div>
                <div className="cnh-field">
                  <span className="cnh-field-lbl">{pt ? 'ÓRGÃO EMISSOR' : 'ISSUER'}</span>
                  <strong className="cnh-field-val">DETRAN/{doc.uf}</strong>
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      <button
        type="button"
        className="cnh-flip-btn"
        onClick={() => setBack((v) => !v)}
      >
        {back
          ? pt
            ? '↻ Ver frente da CNH'
            : '↻ View front of license'
          : pt
            ? '↻ Ver verso e QR Code'
            : '↻ View back & QR Code'}
      </button>
    </div>
  )
}
