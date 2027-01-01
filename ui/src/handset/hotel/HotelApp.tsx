import { useLive, useNeeds } from '../../cabin/state/store'
import { postToHost } from '../../shared/host'
import { MarkKey } from '../fuel/FuelApp'
import { List, Row } from '../ios'
import { keyName } from '../needs/levels'
import { formatMoney, shownCurrency, usePrefs } from '../prefs'
import { NIGHT, timeLeft } from './night'
import '../needs/needs.css'
import '../fuel/fuel.css'

/** Hotel (owner 2026-12-31): the room rented and till when, the key that marks a hotel, how to use it. */
export function HotelApp({ pt }: { pt: boolean }) {
  const live = useNeeds()
  const wallet = useLive((state) => state.wallet)
  const prefs = usePrefs()
  const markKey = keyName(live.hotelKey, live.hotelInteractionKey, pt)
  const game = wallet?.currency ?? 'EUR'
  const price = formatMoney(NIGHT, game, shownCurrency(prefs.currency, game), pt ? 'pt' : 'en')
  const left = live.hotelLeft

  if (left === null) {
    return (
      <div className="needs-app">
        <List header="Hotel">
          <Row
            label={
              <p className="fuel-warning" role="note">
                {pt
                  ? 'O hotel ainda está em teste e está desligado. Para usar, ligue "Hotel (em teste)" na tela de administrador do Launcher.'
                  : 'The hotel is still being tested and is off. To use it, turn on "Hotel (em teste)" on the Launcher\'s admin screen.'}
              </p>
            }
          />
        </List>
      </div>
    )
  }

  const steps = pt
    ? [
        `Vá a pé até a porta de um hotel e aperte ${markKey ?? 'a tecla de marcar'}. Só precisa uma vez por hotel.`,
        'Aperte E na porta para entrar.',
        'Na recepção, aperte E e pague a diária na maquininha, com o dinheiro do jogo.',
        'Siga pelo corredor até o quarto 101 e aperte E para abrir a porta.',
        'Na cama, E dorme e recupera o sono. No banheiro, E toma banho e Q usa o vaso.',
      ]
    : [
        `Walk to a hotel's door and press ${markKey ?? 'the key that marks it'}. Only once for each hotel.`,
        'Press E at the door to go in.',
        "At the reception, press E and pay the night on the card machine, with the game's money.",
        'Go down the corridor to room 101 and press E to open the door.',
        "At the bed, E sleeps till you're rested. In the bathroom, E showers and Q uses the toilet.",
      ]

  return (
    <div className="needs-app">
      <List
        header={pt ? 'Seu quarto' : 'Your room'}
        footer={
          pt
            ? 'A diária vale 24 horas do jogo, no hotel em que você pagou.'
            : "A night lasts 24 hours of the game's, at the hotel you paid at."
        }
      >
        <Row label={pt ? 'Quarto' : 'Room'} value={left > 0 ? '101' : pt ? 'Nenhum' : 'None'} />
        {left > 0 && <Row label={pt ? 'Ainda vale por' : 'Yours for'} value={timeLeft(left)} />}
        <Row label={pt ? 'Diária' : 'A night'} value={price} />
      </List>

      <List
        header={pt ? 'Marcar o hotel' : 'Marking a hotel'}
        footer={
          pt
            ? 'Aperte de novo no mesmo lugar para apagar a marca.'
            : 'Press it again on the same spot to remove the mark.'
        }
      >
        <MarkKey
          pt={pt}
          name={markKey}
          code={live.hotelKey}
          taken={[live.shopKey, live.pumpKey]}
          choose={(key) => postToHost({ type: 'hotelKey', key })}
        />
      </List>

      <List header={pt ? 'Como usar o hotel' : 'How to use the hotel'}>
        <Row
          label={
            <ol className="fuel-steps">
              {steps.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ol>
          }
        />
      </List>
    </div>
  )
}
