import { useState } from 'react'
import { List, Row, Segmented } from '../ios'
import { type Nudge, NUDGE_MOST, SEATS, type SeatId, useSeats } from './store'

/**
 * The Personagem app's camera place on each seat (owner 2026-12-12): up and down, forward and back, to the sides,
 * a centimetre at a time (or 5), seen in the cab as it changes. Sit on the seat to see it.
 */
const AXES: [keyof Nudge, string, string, string][] = [
  ['up', 'Altura', 'Descer', 'Subir'],
  ['forward', 'Frente e trás', 'Para trás', 'Para frente'],
  ['side', 'Para os lados', 'Esquerda', 'Direita'],
]

export function SeatAdjust() {
  const [seat, setSeat] = useState<SeatId>('bed')
  const nudge = useSeats((s) => s.nudges[seat])
  const set = useSeats((s) => s.set)
  const reset = useSeats((s) => s.reset)
  const [big, setBig] = useState(false)
  const by = big ? 5 : 1
  return (
    <List
      header="Câmera nos assentos"
      footer="Sente no lugar (tecla de trocar de assento, na câmera de dentro da cabine) e ajuste vendo a câmera mudar. Vale para todos os caminhões. O campo de visão é o do próprio jogo (Opções › Câmera)."
    >
      <div className="seat-adjust-pick">
        <Segmented<SeatId> options={SEATS} chosen={seat} choose={setSeat} />
      </div>
      {AXES.map(([axis, label, less, more]) => (
        <Row key={axis} label={label} detail={`${nudge[axis] > 0 ? '+' : ''}${nudge[axis]} cm`}>
          <div className="seat-adjust-step">
            <button
              type="button"
              aria-label={less}
              disabled={nudge[axis] <= -NUDGE_MOST}
              onClick={() => set(seat, { [axis]: nudge[axis] - by })}
            >
              {less}
            </button>
            <button
              type="button"
              aria-label={more}
              disabled={nudge[axis] >= NUDGE_MOST}
              onClick={() => set(seat, { [axis]: nudge[axis] + by })}
            >
              {more}
            </button>
          </div>
        </Row>
      ))}
      <Row label="Passo">
        <Segmented<'1' | '5'>
          options={[
            ['1', '1 cm'],
            ['5', '5 cm'],
          ]}
          chosen={big ? '5' : '1'}
          choose={(c) => setBig(c === '5')}
        />
      </Row>
      <Row
        label={<span className="seat-adjust-reset">Voltar ao padrão deste lugar</span>}
        onClick={() => reset(seat)}
      />
    </List>
  )
}
