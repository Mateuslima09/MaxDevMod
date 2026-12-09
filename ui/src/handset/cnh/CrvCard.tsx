import './cnh.css'

export interface CrvTrailerSnapshot {
  brand: string
  model: string
  body: string
  plate: string
  axles: number
  grossWeight: number
}

export interface CrvDocument {
  brand: string
  model: string
  plate: string
  plateCountry: string
  renavam: string
  vin: string
  engine: string
  chassis: string
  odometerKm: number | null
  conditionPct: number
  owner: string
  garageCity: string
  year: number
  trailer: CrvTrailerSnapshot | null
  issuedAt: number
}

/**
 * Reusable Brazilian CRLV-e / CRV Digital document card.
 * Rendered inside the CNH Digital app (CRV tab) AND inside the Backpack viewer when "Ver" is pressed.
 */
export function CrvCard({
  doc,
  language = 'pt',
}: {
  doc: CrvDocument
  language?: 'pt' | 'en'
}) {
  const pt = language === 'pt'
  return (
    <div className="crv-sheet">
      <div className="crv-head">
        <div className="crv-head-copy">
          <span>REPÚBLICA FEDERATIVA DO BRASIL • SENATRAN</span>
          <strong>CRLV-e / CRV DIGITAL</strong>
          <small>
            {pt ? 'CERTIFICADO DE REGISTRO E LICENCIAMENTO DE VEÍCULO' : 'VEHICLE REGISTRATION CERTIFICATE'}
          </small>
        </div>
        <span className="crv-year-badge">{doc.year}</span>
      </div>

      {/* Mercosul License Plate */}
      <div className="crv-plate">
        <div className="crv-plate-top">
          <span>MERCOSUL</span>
          <strong>BRASIL</strong>
          <span>{doc.plateCountry}</span>
        </div>
        <div className="crv-plate-num">{doc.plate}</div>
      </div>

      <div className="crv-grid">
        <div className="crv-cell is-full">
          <label>{pt ? 'MARCA / MODELO / VERSÃO' : 'MAKE / MODEL'}</label>
          <strong>
            {doc.brand} {doc.model}
          </strong>
        </div>
        <div className="crv-cell">
          <label>RENAVAM</label>
          <strong>{doc.renavam}</strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'EXERCÍCIO' : 'LICENSING'}</label>
          <strong className="is-ok">{pt ? `${doc.year} • EM DIA` : `${doc.year} • VALID`}</strong>
        </div>
        <div className="crv-cell is-full">
          <label>{pt ? 'CHASSI (VIN)' : 'CHASSIS (VIN)'}</label>
          <code>{doc.vin}</code>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'MOTORIZAÇÃO' : 'ENGINE'}</label>
          <strong>{doc.engine || '—'}</strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'CONFIG. CHASSI' : 'CHASSIS TYPE'}</label>
          <strong>{doc.chassis || '4x2 / 6x2'}</strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'ODÔMETRO' : 'ODOMETER'}</label>
          <strong>
            {doc.odometerKm !== null ? `${Math.round(doc.odometerKm).toLocaleString()} km` : '—'}
          </strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'CONSERVAÇÃO' : 'CONDITION'}</label>
          <strong>{doc.conditionPct}%</strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'ESPÉCIE / TIPO' : 'VEHICLE CLASS'}</label>
          <strong>{pt ? 'TRAT / CAMINHÃO TRATOR' : 'HEAVY TRACTOR'}</strong>
        </div>
        <div className="crv-cell">
          <label>{pt ? 'COMBUSTÍVEL' : 'FUEL'}</label>
          <strong>DIESEL S10</strong>
        </div>
        <div className="crv-cell is-full">
          <label>{pt ? 'PROPRIETÁRIO' : 'OWNER'}</label>
          <strong>{doc.owner}</strong>
        </div>
        <div className="crv-cell is-full">
          <label>{pt ? 'BASE / GARAGEM' : 'GARAGE / BASE'}</label>
          <strong>{doc.garageCity}</strong>
        </div>
      </div>

      {doc.trailer && (
        <div className="crv-trailer-box">
          <div className="crv-trailer-title">
            {pt ? 'CARRETA / SEMIRREBOQUE ENGATADO' : 'COUPLED TRAILER'}
          </div>
          <div className="crv-grid">
            <div className="crv-cell is-full">
              <label>{pt ? 'MODELO / CARROCERIA' : 'MODEL / BODY'}</label>
              <strong>
                {doc.trailer.brand} {doc.trailer.model} • {doc.trailer.body}
              </strong>
            </div>
            <div className="crv-cell">
              <label>{pt ? 'PLACA' : 'PLATE'}</label>
              <strong>{doc.trailer.plate || '—'}</strong>
            </div>
            <div className="crv-cell">
              <label>{pt ? 'EIXOS / PBT' : 'AXLES / GVW'}</label>
              <strong>
                {doc.trailer.axles} {pt ? 'eixos' : 'axles'} ·{' '}
                {Math.round(doc.trailer.grossWeight / 1000)} t
              </strong>
            </div>
          </div>
        </div>
      )}
    </div>
  )
}
