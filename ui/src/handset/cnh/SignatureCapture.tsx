import { type PointerEvent, useEffect, useRef, useState } from 'react'

/**
 * Interactive mouse/touch signature pad for the pre-exam CNH registration & profile editing.
 * Draws smooth dark-blue ink and emits a crisp PNG data URL.
 */
export function SignatureCapture({
  initialValue,
  language = 'pt',
  onChange,
}: {
  initialValue: string | null
  language?: 'pt' | 'en'
  onChange: (dataUrl: string | null) => void
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const lastRef = useRef<{ x: number; y: number } | null>(null)
  const [ink, setInk] = useState(0)
  const [editing, setEditing] = useState(!initialValue)
  const pt = language === 'pt'

  const syncSize = () => {
    const el = canvasRef.current
    if (!el) return
    const scale = 2
    const w = Math.max(1, Math.round(el.clientWidth * scale))
    const h = Math.max(1, Math.round(el.clientHeight * scale))
    if (el.width !== w || el.height !== h) {
      el.width = w
      el.height = h
    }
    const ctx = el.getContext('2d')
    if (!ctx) return
    ctx.setTransform(scale, 0, 0, scale, 0, 0)
    ctx.lineCap = 'round'
    ctx.lineJoin = 'round'
    ctx.lineWidth = 2.1
    ctx.strokeStyle = '#112266'
  }

  useEffect(() => {
    if (!editing) return
    syncSize()
  }, [editing])

  const pointOf = (e: PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect()
    return { x: e.clientX - rect.left, y: e.clientY - rect.top }
  }

  const handleDown = (e: PointerEvent<HTMLCanvasElement>) => {
    if (ink === 0) syncSize()
    e.currentTarget.setPointerCapture?.(e.pointerId)
    lastRef.current = pointOf(e)
  }

  const handleMove = (e: PointerEvent<HTMLCanvasElement>) => {
    const from = lastRef.current
    const ctx = canvasRef.current?.getContext('2d')
    if (!from || !ctx) return
    const to = pointOf(e)
    ctx.beginPath()
    ctx.moveTo(from.x, from.y)
    ctx.lineTo(to.x, to.y)
    ctx.stroke()
    lastRef.current = to
    setInk((v) => v + Math.hypot(to.x - from.x, to.y - from.y))
  }

  const handleUp = () => {
    if (!lastRef.current) return
    lastRef.current = null
    if (canvasRef.current && ink > 12) {
      onChange(canvasRef.current.toDataURL('image/png'))
    }
  }

  const handleClear = () => {
    const el = canvasRef.current
    el?.getContext('2d')?.clearRect(0, 0, el.width, el.height)
    setInk(0)
    setEditing(true)
    onChange(null)
  }

  if (!editing && initialValue) {
    return (
      <div className="cnh-sig-capture">
        <div className="cnh-sig-saved">
          <img src={initialValue} alt="" draggable={false} />
        </div>
        <div className="cnh-sig-actions">
          <button type="button" className="cnh-btn-sm" onClick={handleClear}>
            {pt ? 'Refazer assinatura' : 'Redraw signature'}
          </button>
        </div>
      </div>
    )
  }

  return (
    <div className="cnh-sig-capture">
      <div className="cnh-sig-pad">
        <canvas
          ref={canvasRef}
          onPointerDown={handleDown}
          onPointerMove={handleMove}
          onPointerUp={handleUp}
          onPointerLeave={handleUp}
          onPointerCancel={handleUp}
        />
        {ink === 0 && (
          <span className="cnh-sig-hint">
            {pt ? 'Desenhe sua assinatura aqui com o mouse' : 'Draw your signature here'}
          </span>
        )}
      </div>
      <div className="cnh-sig-actions">
        <button type="button" className="cnh-btn-sm" disabled={ink === 0} onClick={handleClear}>
          {pt ? 'Limpar' : 'Clear'}
        </button>
        {ink > 12 && (
          <span className="cnh-sig-ok">{pt ? '✓ Assinatura capturada' : '✓ Signature captured'}</span>
        )}
      </div>
    </div>
  )
}
