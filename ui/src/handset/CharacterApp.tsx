import { useCharacter } from '../cabin/state/store'
import { postToHost } from '../shared/host'
import { SeatAdjust } from './seats/SeatAdjust'
import './seats/seats.css'

/**
 * Who walks in the Modo Personagem, chosen in the game (owner 2026-11-07: "WestPlay in front, to change the person,
 * without leaving the game"): the phone taken out on it by its keybind (the interaction key with 5 at first), each
 * person's picture to tap. The choice is the app's settings' (the companion's Personagem page shows it too), and it's
 * who gets out the next time.
 */
export function CharacterApp({ words }: { words: CharacterWords }) {
  const chosen = useCharacter((state) => state.person)
  return (
    <>
      <div className="handset-people">
        {PEOPLE.map((person, place) => {
          if ('off' in person && person.off) return null
          const here = chosen === place
          return (
            <button
              key={person.picture}
              type="button"
              className="handset-person"
              data-chosen={here || undefined}
              aria-pressed={here}
              onClick={() => {
                if (here) return
                // Shown chosen at once; the settings coming back say so too.
                useCharacter.setState({ person: place })
                postToHost({ type: 'characterPerson', person: place })
              }}
            >
              {here && (
                <span className="handset-person-check" aria-hidden="true">
                  <svg viewBox="0 0 16 16" width="11" height="11" fill="none">
                    <path
                      d="M3.2 8.4 6.4 11.6 12.8 4.8"
                      stroke="currentColor"
                      strokeWidth="2.3"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                    />
                  </svg>
                </span>
              )}
              <div className="handset-person-stage">
                <img src={person.picture} alt="" draggable={false} />
              </div>
              <span className="handset-person-name">{name(words, place)}</span>
            </button>
          )
        })}
      </div>
      <p className="handset-people-note">{words.note}</p>
      <SeatAdjust />
    </>
  )
}

export interface CharacterWords {
  man: string
  woman: string
  note: string
}

export const CHARACTER_WORDS: Record<'en' | 'pt', CharacterWords> = {
  en: {
    man: 'Man {n}',
    woman: 'Woman {n}',
    note: 'The one chosen gets out the next time you leave the truck.',
  },
  pt: {
    man: 'Homem {n}',
    woman: 'Mulher {n}',
    note: 'O escolhido desce na próxima vez que você sair do caminhão.',
  },
}

/** WestPlay's own people, in the bridge's `CHARACTER_PEOPLE` order (as the companion's `CHARACTER_PEOPLE`). */
const PEOPLE: readonly { picture: string; kind: 'man' | 'woman'; off?: boolean; label?: string }[] = [
  { picture: '/characters/wt.png', kind: 'man' },
  { picture: '/characters/wm.png', kind: 'woman' },
  { picture: '/characters/wc.png', kind: 'man' },
  // The man in black with the hat and the stout man (owner 2026-11-19: only three showed in the game's phone).
  { picture: '/characters/wh.png', kind: 'man' },
  // Off for now (owner 2026-11-19: his animation to be polished): not offered (the app's PEOPLE_OFF).
  { picture: '/characters/wg.png', kind: 'man', off: true },
  // The woman in the hard hat and safety vest (owner 2026-11-20).
  { picture: '/characters/wo.png', kind: 'woman' },
  // The MaxDevMod branded man (owner 2026-11-29).
  { picture: '/characters/wx.png', kind: 'man', label: 'MaxDevMod' },
  // The base man whose clothes will change, a test (owner 2026-12-25).
  { picture: '/characters/wb.png', kind: 'man', label: 'Novo (teste)' },
]

/** "Man 1", "Woman 1"… each kind numbered from 1 (or the person's own brand label if set). */
function name(words: CharacterWords, place: number): string {
  const chosen = PEOPLE[place]
  if (chosen?.label) return chosen.label
  const kind = chosen?.kind ?? 'man'
  const n = PEOPLE.slice(0, place + 1).filter((person) => person.kind === kind && !person.off).length
  return (kind === 'man' ? words.man : words.woman).replaceAll('{n}', String(n))
}
