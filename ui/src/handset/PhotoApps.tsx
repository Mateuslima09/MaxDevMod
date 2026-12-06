import { useEffect, useState } from 'react'
import type { FleetSnapshot, GalleryPhoto } from '../shared/host'
import {
  aimCamera,
  askGallery,
  deletePhoto,
  forgetPhotoOf,
  type PhotoFor,
  photoTime,
  useGallery,
  givePhotoTo,
} from '../cabin/state/gallery'
import { useLive } from '../cabin/state/store'
import { refreshFleet } from './bankFleetBridge'
import { Segmented } from './ios'

type Language = 'pt' | 'en'

const WORDS = {
  pt: {
    shoot: 'Tirar foto',
    aimHow:
      'Ao tocar, o celular abaixa: enquadre com o mouse e clique com o botão esquerdo para fotografar. O botão direito volta sem foto.',
    noGame: 'Abra o jogo para tirar fotos.',
    aiming: 'Enquadre no jogo e clique…',
    developing: 'Revelando a foto…',
    cancelled: 'Nenhuma foto tirada.',
    failed: 'Não deu para tirar a foto. Tente de novo.',
    last: 'Última foto',
    savedIn: 'Fica salva no app Fotos.',
    mine: 'Minhas fotos',
    captures: 'Capturas do jogo',
    noPhotos: 'Nenhuma foto ainda. Tire uma no app Câmera.',
    noCaptures: 'Nenhuma captura do jogo ainda (a tecla de captura de tela do jogo salva aqui).',
    loading: 'Carregando…',
    back: 'Voltar',
    delete: 'Apagar',
    confirmDelete: 'Apagar esta foto? Não dá para desfazer.',
    yesDelete: 'Apagar',
    cancel: 'Cancelar',
    useFor: 'Usar no caminhão ou carreta',
    pickVehicle: 'Usar esta foto em…',
    trucks: 'Caminhões',
    trailers: 'Carretas',
    noFleet: 'A frota não respondeu (o jogo está aberto?).',
    used: 'Foto colocada! Veja no app Minha Empresa.',
    notUsed: 'Não deu para usar esta foto.',
    noPlate: 'sem placa',
  },
  en: {
    shoot: 'Take photo',
    aimHow:
      'Tap and the phone goes down: frame the shot with the mouse and left-click to take it. Right-click goes back without one.',
    noGame: 'Open the game to take photos.',
    aiming: 'Frame it in the game and click…',
    developing: 'Developing the photo…',
    cancelled: 'No photo taken.',
    failed: "The photo couldn't be taken. Try again.",
    last: 'Last photo',
    savedIn: 'Kept in the Photos app.',
    mine: 'My photos',
    captures: 'Game screenshots',
    noPhotos: 'No photos yet. Take one with the Camera app.',
    noCaptures: "No game screenshots yet (the game's screenshot key saves them here).",
    loading: 'Loading…',
    back: 'Back',
    delete: 'Delete',
    confirmDelete: "Delete this photo? It can't be undone.",
    yesDelete: 'Delete',
    cancel: 'Cancel',
    useFor: 'Use for a truck or trailer',
    pickVehicle: 'Use this photo for…',
    trucks: 'Trucks',
    trailers: 'Trailers',
    noFleet: "The fleet didn't answer (is the game open?).",
    used: 'Photo set! See it in the My Company app.',
    notUsed: "This photo couldn't be used.",
    noPlate: 'no plate',
  },
}

/** The phone's Câmera (owner 2026-12-06): the phone goes down, the player frames the game's view and clicks. */
export function PhotoCameraApp({ language }: { language: Language }) {
  const w = WORDS[language]
  const playing = useLive((state) => state.telemetry !== null)
  const { camera, taken, photos } = useGallery()
  useEffect(askGallery, [])
  const last = photos.find((p) => p.id === taken) ?? photos[0]
  const status =
    camera === 'aiming'
      ? w.aiming
      : camera === 'developing'
        ? w.developing
        : camera === 'cancelled'
          ? w.cancelled
          : camera === 'failed'
            ? w.failed
            : null
  return (
    <div className="photo-app">
      <div className="photo-viewfinder">
        {last ? <img src={last.url} alt={w.last} /> : <div className="photo-viewfinder-empty" />}
        <span className="photo-corner tl" />
        <span className="photo-corner tr" />
        <span className="photo-corner bl" />
        <span className="photo-corner br" />
        {last && <span className="photo-viewfinder-label">{w.last}</span>}
      </div>
      {status && <p className="photo-status">{status}</p>}
      <button
        type="button"
        className="photo-shutter"
        aria-label={w.shoot}
        disabled={!playing || camera === 'aiming' || camera === 'developing'}
        onClick={() => aimCamera()}
      >
        <span />
      </button>
      <p className="photo-help">{playing ? w.aimHow : w.noGame}</p>
      <p className="photo-help small">{w.savedIn}</p>
    </div>
  )
}

/** The phone's Fotos (owner 2026-12-06): its own photos and the game's screenshots; one opened, deleted, or used
 * as a truck's or trailer's picture in the garage app. */
export function GalleryApp({ language }: { language: Language }) {
  const w = WORDS[language]
  const { photos, captures, known } = useGallery()
  const [tab, setTab] = useState<'mine' | 'captures'>('mine')
  const [open, setOpen] = useState<GalleryPhoto | null>(null)
  useEffect(askGallery, [])
  if (open) return <PhotoViewer photo={open} language={language} close={() => setOpen(null)} />
  const list = tab === 'mine' ? photos : captures
  return (
    <div className="photo-app">
      <div className="photo-tabs">
        <Segmented
          options={[
            ['mine', w.mine],
            ['captures', w.captures],
          ]}
          chosen={tab}
          choose={(v) => setTab(v as 'mine' | 'captures')}
        />
      </div>
      {!known ? (
        <p className="photo-help">{w.loading}</p>
      ) : list.length === 0 ? (
        <p className="photo-help">{tab === 'mine' ? w.noPhotos : w.noCaptures}</p>
      ) : (
        <PhotoGrid photos={list} pick={setOpen} />
      )}
    </div>
  )
}

/** The photos as a grid of squares, newest first. */
export function PhotoGrid({ photos, pick }: { photos: GalleryPhoto[]; pick: (photo: GalleryPhoto) => void }) {
  return (
    <div className="photo-grid">
      {photos.map((photo) => (
        <button type="button" key={photo.id} className="photo-thumb" onClick={() => pick(photo)}>
          <img src={photo.url} alt="" loading="lazy" draggable={false} />
        </button>
      ))}
    </div>
  )
}

/** One photo, large: deleted (the phone's own), or used for a vehicle of the fleet. */
function PhotoViewer({ photo, language, close }: { photo: GalleryPhoto; language: Language; close: () => void }) {
  const w = WORDS[language]
  const [asking, setAsking] = useState(false)
  const [picking, setPicking] = useState(false)
  const own = photo.id.startsWith('galeria/')
  if (picking) return <VehiclePicker photo={photo} language={language} close={() => setPicking(false)} />
  return (
    <div className="photo-app">
      <button type="button" className="photo-back" onClick={close}>
        <span aria-hidden>‹</span> {w.back}
      </button>
      <img className="photo-large" src={photo.url} alt="" draggable={false} />
      <p className="photo-help small">{photoTime(photo.at, language)}</p>
      <div className="photo-actions">
        <button type="button" className="photo-button primary" onClick={() => setPicking(true)}>
          {w.useFor}
        </button>
        {own && !asking && (
          <button type="button" className="photo-button danger" onClick={() => setAsking(true)}>
            {w.delete}
          </button>
        )}
      </div>
      {asking && (
        <div className="photo-confirm">
          <p>{w.confirmDelete}</p>
          <div className="photo-actions">
            <button type="button" className="photo-button" onClick={() => setAsking(false)}>
              {w.cancel}
            </button>
            <button
              type="button"
              className="photo-button danger"
              onClick={() => {
                deletePhoto(photo.id)
                close()
              }}
            >
              {w.yesDelete}
            </button>
          </div>
        </div>
      )}
    </div>
  )
}

/** The fleet's trucks and trailers to give the photo to. */
function VehiclePicker({ photo, language, close }: { photo: GalleryPhoto; language: Language; close: () => void }) {
  const w = WORDS[language]
  const [fleet, setFleet] = useState<FleetSnapshot | null | 'failed'>(null)
  const [sent, setSent] = useState<string | null>(null)
  const used = useGallery((state) => state.used)
  const [seenCount] = useState(() => used?.count ?? 0)
  useEffect(() => {
    let live = true
    void refreshFleet().then((res) => {
      if (live) setFleet(res.answer === 'ok' && res.data ? res.data : 'failed')
    })
    return () => {
      live = false
    }
  }, [])
  const answered = used && used.count > seenCount && used.plate === sent ? used.answer : null
  const give = (vehicle: PhotoFor) => {
    setSent(vehicle.plate)
    givePhotoTo(photo.id, vehicle)
  }
  const row = (key: string, title: string, country: string, plate: string) => (
    <button
      type="button"
      key={key}
      className="photo-vehicle"
      disabled={!plate}
      onClick={() => give({ country, plate })}
    >
      <b>{title || '—'}</b>
      <span>{plate ? `${plate}${country ? ` (${country.toUpperCase()})` : ''}` : w.noPlate}</span>
    </button>
  )
  return (
    <div className="photo-app">
      <button type="button" className="photo-back" onClick={close}>
        <span aria-hidden>‹</span> {w.back}
      </button>
      <img className="photo-large small" src={photo.url} alt="" draggable={false} />
      <h3 className="photo-heading">{w.pickVehicle}</h3>
      {answered && <p className={`photo-status ${answered}`}>{answered === 'ok' ? w.used : w.notUsed}</p>}
      {fleet === null ? (
        <p className="photo-help">{w.loading}</p>
      ) : fleet === 'failed' ? (
        <p className="photo-help">{w.noFleet}</p>
      ) : (
        <>
          <h4 className="photo-subheading">{w.trucks}</h4>
          {fleet.trucks.map((t) =>
            row(`t-${t.truckPtr}`, `${t.brand} ${t.model}`.trim(), t.plateCountry ?? '', t.plate ?? ''),
          )}
          <h4 className="photo-subheading">{w.trailers}</h4>
          {fleet.trailers.map((t) =>
            row(
              `r-${t.trailerPtr}`,
              [t.brand, t.model].filter(Boolean).join(' '),
              t.plateCountry ?? '',
              t.plate ?? '',
            ),
          )}
        </>
      )}
    </div>
  )
}

const CHOOSER_WORDS = {
  pt: {
    change: 'Trocar foto',
    fromGallery: 'Escolher da galeria',
    takeNow: 'Tirar foto agora',
    standard: 'Voltar à imagem padrão',
    close: 'Fechar',
    mine: 'Minhas fotos',
    captures: 'Capturas do jogo',
    none: 'Nenhuma foto na galeria ainda. Use "Tirar foto agora".',
    aiming: 'Enquadre no jogo e clique com o botão esquerdo…',
    saving: 'Colocando a foto…',
    done: 'Foto trocada!',
    failed: 'Não deu para trocar a foto.',
  },
  en: {
    change: 'Change photo',
    fromGallery: 'Choose from gallery',
    takeNow: 'Take a photo now',
    standard: 'Back to the stock picture',
    close: 'Close',
    mine: 'My photos',
    captures: 'Game screenshots',
    none: 'No photos in the gallery yet. Use "Take a photo now".',
    aiming: 'Frame it in the game and left-click…',
    saving: 'Setting the photo…',
    done: 'Photo changed!',
    failed: "The photo couldn't be changed.",
  },
}

/**
 * The garage's "Trocar foto" (owner 2026-12-06): a truck's or trailer's picture from the gallery, taken now with the
 * Câmera, or back to the stock one. `changed` once the host says it's done (the fleet then read again).
 */
export function PhotoChooser({
  vehicle,
  own,
  language,
  changed,
}: {
  vehicle: PhotoFor
  own: boolean
  language: Language
  changed: () => void
}) {
  const w = CHOOSER_WORDS[language]
  const { photos, captures, camera, used } = useGallery()
  const [open, setOpen] = useState<'closed' | 'menu' | 'gallery'>('closed')
  const [tab, setTab] = useState<'mine' | 'captures'>('mine')
  const [waiting, setWaiting] = useState(false)
  const [seen, setSeen] = useState(() => used?.count ?? 0)
  useEffect(() => {
    if (!used || used.count <= seen || used.plate !== vehicle.plate) return
    setSeen(used.count)
    setWaiting(false)
    if (used.answer === 'ok') {
      setOpen('closed')
      changed()
    }
  }, [used, seen, vehicle.plate, changed])
  useEffect(() => {
    if (camera === 'cancelled' || camera === 'failed') setWaiting(false)
  }, [camera])
  if (!vehicle.plate) return null
  const result = used && used.plate === vehicle.plate && used.count === seen && seen > 0 ? used.answer : null
  const status = waiting
    ? camera === 'aiming'
      ? w.aiming
      : w.saving
    : result === 'ok'
      ? w.done
      : result === 'failed'
        ? w.failed
        : null
  if (open === 'closed') {
    return (
      <div className="photo-chooser">
        <button type="button" className="photo-button primary" onClick={() => setOpen('menu')}>
          <span aria-hidden>📷</span> {w.change}
        </button>
        {status && <p className="photo-status">{status}</p>}
      </div>
    )
  }
  if (open === 'gallery') {
    const list = tab === 'mine' ? photos : captures
    return (
      <div className="photo-chooser">
        <div className="photo-tabs">
          <Segmented
            options={[
              ['mine', w.mine],
              ['captures', w.captures],
            ]}
            chosen={tab}
            choose={(v) => setTab(v as 'mine' | 'captures')}
          />
        </div>
        {list.length === 0 ? (
          <p className="photo-help">{w.none}</p>
        ) : (
          <PhotoGrid
            photos={list}
            pick={(photo) => {
              setWaiting(true)
              givePhotoTo(photo.id, vehicle)
            }}
          />
        )}
        {status && <p className="photo-status">{status}</p>}
        <button type="button" className="photo-button" onClick={() => setOpen('menu')}>
          {w.close}
        </button>
      </div>
    )
  }
  return (
    <div className="photo-chooser">
      <div className="photo-actions column">
        <button
          type="button"
          className="photo-button primary"
          onClick={() => {
            askGallery()
            setOpen('gallery')
          }}
        >
          {w.fromGallery}
        </button>
        <button
          type="button"
          className="photo-button"
          onClick={() => {
            setWaiting(true)
            aimCamera(vehicle)
          }}
        >
          {w.takeNow}
        </button>
        {own && (
          <button
            type="button"
            className="photo-button"
            onClick={() => {
              setWaiting(true)
              forgetPhotoOf(vehicle)
            }}
          >
            {w.standard}
          </button>
        )}
        <button type="button" className="photo-button" onClick={() => setOpen('closed')}>
          {w.close}
        </button>
      </div>
      {status && <p className="photo-status">{status}</p>}
    </div>
  )
}
