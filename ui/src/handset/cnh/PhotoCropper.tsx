import { type PointerEvent, useRef, useState } from 'react'
import { DEFAULT_PHOTO_CROP, type PhotoCrop } from './store'

const MIN_ZOOM = 1
const MAX_ZOOM = 5

function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v))
}

/**
 * Interactive 3x4 CNH portrait cropper:
 * - Drag the photo with the mouse to center the character's face.
 * - Use the zoom slider or - / + buttons (up to 5x) to zoom right onto the face
 *   even on wide in-game camera shots.
 */
export function PhotoCropper({
  photoUrl,
  initialCrop = DEFAULT_PHOTO_CROP,
  language = 'pt',
  onSave,
  onCancel,
}: {
  photoUrl: string
  initialCrop?: PhotoCrop
  language?: 'pt' | 'en'
  onSave: (crop: PhotoCrop) => void
  onCancel: () => void
}) {
  const pt = language === 'pt'
  const [zoom, setZoom] = useState(clamp(initialCrop.zoom || 1, MIN_ZOOM, MAX_ZOOM))
  const [x, setX] = useState(clamp(initialCrop.x || 0, -65, 65))
  const [y, setY] = useState(clamp(initialCrop.y || 0, -65, 65))
  const dragRef = useRef<{ startX: number; startY: number; origX: number; origY: number } | null>(null)
  const stageRef = useRef<HTMLDivElement>(null)

  const maxOffset = (z: number) => Math.min(65, Math.max(12, Math.round((z - 1) * 32 + 12)))

  const handleDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture?.(e.pointerId)
    dragRef.current = { startX: e.clientX, startY: e.clientY, origX: x, origY: y }
  }

  const handleMove = (e: PointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current
    const box = stageRef.current?.getBoundingClientRect()
    if (!drag || !box) return
    const dxPct = ((e.clientX - drag.startX) / box.width) * 100
    const dyPct = ((e.clientY - drag.startY) / box.height) * 100
    const lim = maxOffset(zoom)
    setX(clamp(Math.round((drag.origX + dxPct) * 10) / 10, -lim, lim))
    setY(clamp(Math.round((drag.origY + dyPct) * 10) / 10, -lim, lim))
  }

  const handleUp = () => {
    dragRef.current = null
  }

  const applyZoom = (next: number) => {
    const clamped = clamp(Math.round(next * 10) / 10, MIN_ZOOM, MAX_ZOOM)
    const lim = maxOffset(clamped)
    setZoom(clamped)
    setX((prev) => clamp(prev, -lim, lim))
    setY((prev) => clamp(prev, -lim, lim))
  }

  return (
    <div className="cnh-cropper-card">
      <div className="cnh-section-title">
        {pt ? '✂️ Enquadrar Rosto (Foto 3x4)' : '✂️ Crop Face (3x4 Portrait)'}
      </div>
      <p className="cnh-cropper-hint">
        {pt
          ? 'Arraste a foto com o mouse e aumente o zoom para deixar só o rosto do personagem.'
          : 'Drag the photo and zoom in to frame only the character’s face.'}
      </p>

      <div
        ref={stageRef}
        className="cnh-cropper-stage"
        onPointerDown={handleDown}
        onPointerMove={handleMove}
        onPointerUp={handleUp}
        onPointerLeave={handleUp}
        onPointerCancel={handleUp}
      >
        <img
          src={photoUrl}
          alt=""
          draggable={false}
          style={{
            transform: `translate(${x}%, ${y}%) scale(${zoom})`,
            transformOrigin: 'center center',
          }}
        />
        {/* Subtle 3x4 face alignment guide */}
        <svg className="cnh-cropper-guide" viewBox="0 0 120 160" aria-hidden="true">
          <ellipse
            cx="60"
            cy="64"
            rx="32"
            ry="42"
            fill="none"
            stroke="rgba(255,255,255,0.75)"
            strokeWidth="1.6"
            strokeDasharray="4 3"
          />
          <path
            d="M20 156c6-26 22-36 40-36s34 10 40 36"
            fill="none"
            stroke="rgba(255,255,255,0.55)"
            strokeWidth="1.4"
            strokeDasharray="4 3"
          />
        </svg>
      </div>

      <div className="cnh-cropper-zoom">
        <button type="button" className="cnh-btn-sm" onClick={() => applyZoom(zoom - 0.3)}>
          −
        </button>
        <input
          type="range"
          min={MIN_ZOOM}
          max={MAX_ZOOM}
          step={0.1}
          value={zoom}
          onChange={(e) => applyZoom(Number(e.target.value))}
          aria-label="Zoom"
        />
        <button type="button" className="cnh-btn-sm" onClick={() => applyZoom(zoom + 0.3)}>
          +
        </button>
        <span className="cnh-cropper-zoom-val">{zoom.toFixed(1)}x</span>
      </div>

      <div className="cnh-cropper-actions">
        <button
          type="button"
          className="cnh-btn-sm"
          onClick={() => {
            setZoom(1)
            setX(0)
            setY(0)
          }}
        >
          {pt ? 'Centralizar' : 'Reset'}
        </button>
        <button type="button" className="cnh-btn-sm" onClick={onCancel}>
          {pt ? 'Cancelar' : 'Cancel'}
        </button>
        <button
          type="button"
          className="cnh-btn-sm is-save"
          onClick={() => onSave({ zoom, x, y })}
        >
          {pt ? 'Usar recorte ✓' : 'Apply crop ✓'}
        </button>
      </div>
    </div>
  )
}
