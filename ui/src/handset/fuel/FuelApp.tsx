import { type ReactNode, useState } from 'react'
import { useCharacterSwitches, useLive, useNeeds } from '../../cabin/state/store'
import { type NeedsSettings, postToHost } from '../../shared/host'
import { StepSlider } from '../GearsApp'
import { List, Row, Segmented } from '../ios'
import { keyName } from '../needs/levels'
import '../needs/needs.css'
import './fuel.css'

/** What may mark a place, with the key held for the screen (W hands the screen to the truck). */
const LETTERS = [...'ABCDEFGHIJKLMNOPQRSTUVXYZ']

function change(patch: Partial<NeedsSettings>) {
  useCharacterSwitches.setState((s) => ({ needs: { ...s.needs, ...patch } }))
  postToHost({ type: 'needsConfig', patch })
}

/** The key that marks a place, and the letters to choose another from; `taken`, the other places', aren't offered. */
export function MarkKey({
  pt,
  name,
  code,
  taken,
  choose,
}: {
  pt: boolean
  name: string | null
  code: number
  taken: number[]
  choose: (code: number) => void
}) {
  const [choosing, setChoosing] = useState(false)
  return (
    <>
      <Row label={pt ? 'Tecla para marcar' : 'Key that marks it'}>
        <button
          type="button"
          className="need-key need-key-change"
          aria-expanded={choosing}
          onClick={() => setChoosing(!choosing)}
        >
          {name ?? (pt ? 'veja no Launcher' : 'see the Launcher')}
        </button>
      </Row>
      {choosing && (
        <Row
          label={
            <div className="need-letters" role="radiogroup" aria-label={pt ? 'Letra, com o Alt' : 'Letter, with Alt'}>
              {LETTERS.filter((letter) => !taken.includes(letter.charCodeAt(0))).map((letter) => (
                <button
                  key={letter}
                  type="button"
                  role="radio"
                  aria-checked={code === letter.charCodeAt(0)}
                  className={code === letter.charCodeAt(0) ? 'on' : undefined}
                  onClick={() => {
                    choose(letter.charCodeAt(0))
                    setChoosing(false)
                  }}
                >
                  {letter}
                </button>
              ))}
            </div>
          }
        />
      )}
    </>
  )
}

/** Abastecimento (owner 2026-12-30: "one app with everything about refuelling"): the tank, filling it on foot, where the
 * pump and the convenience store are, and the keys that mark them. */
export function FuelApp({
  pt,
  gallons,
  distance,
}: {
  pt: boolean
  gallons: boolean
  distance: (metres: number) => string
}) {
  const switches = useCharacterSwitches()
  const cfg = switches.needs
  const live = useNeeds()
  const telemetry = useLive((state) => state.telemetry)
  const pumpKey = keyName(live.pumpKey, live.pumpInteractionKey, pt)
  const shopKey = keyName(live.shopKey, live.shopInteractionKey, pt)
  const toggle = (label: ReactNode, on: boolean, set: (on: boolean) => void) => (
    <Row label={label}>
      <Segmented
        options={[
          ['on', pt ? 'Sim' : 'On'],
          ['off', pt ? 'Não' : 'Off'],
        ]}
        chosen={on ? 'on' : 'off'}
        choose={(v) => set(v === 'on')}
      />
    </Row>
  )
  const where = (label: string, auto: boolean, wrong: string, set: (auto: boolean) => void) => (
    <>
      <Row label={label}>
        <Segmented
          options={[
            ['mine', pt ? 'Eu marco' : 'I mark it'],
            ['auto', pt ? 'Automático' : 'Automatic'],
          ]}
          chosen={auto ? 'auto' : 'mine'}
          choose={(v) => set(v === 'auto')}
        />
      </Row>
      {auto && (
        <Row
          label={
            <p className="fuel-warning" role="note">
              {wrong}
            </p>
          }
        />
      )}
    </>
  )
  const byHand = switches.manualRefuel
  const steps = (header: string, lines: string[]) => (
    <List header={header}>
      <Row
        label={
          <ol className="fuel-steps">
            {lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ol>
        }
      />
    </List>
  )

  return (
    <div className="needs-app">
      {telemetry && (
        <List header={pt ? 'Tanque' : 'Tank'}>
          <Row
            label={pt ? 'Diesel' : 'Fuel'}
            value={gallons ? `${Math.round(telemetry.fuel / 3.785411784)} gal` : `${Math.round(telemetry.fuel)} L`}
          />
          <Row label={pt ? 'Autonomia' : 'Range'} value={distance(telemetry.fuelRange * 1000)} />
        </List>
      )}

      <List
        header={pt ? 'Abastecer' : 'Refuelling'}
        footer={
          pt
            ? 'A pé: Enter na bomba pega a mangueira, E no tanque liga a mira, o botão direito encaixa o bico e o esquerdo abastece. Devolva a mangueira e pague ao frentista. Precisa do Modo Personagem.'
            : 'On foot: Enter at the pump takes the hose, E at the tank aims, the right button puts the nozzle in and the left one fills. Put the hose back and pay the attendant. Needs the Modo Personagem.'
        }
      >
        {toggle(pt ? 'Abastecer a pé' : 'Refuel on foot', byHand, (on) => postToHost({ type: 'manualRefuel', on }))}
        {byHand &&
          toggle(pt ? 'Pagar ao frentista' : 'Pay the attendant', switches.payAttendant, (on) =>
            postToHost({ type: 'payAttendant', on }),
          )}
      </List>

      {byHand && (
        <List
          header={pt ? 'Preço e velocidade' : 'Price & speed'}
          footer={
            pt
              ? 'Define o preço por litro cobrado na bomba e na maquininha do frentista, e a velocidade em que o diesel entra no tanque. Padrão realista: R$ 6,20/L a 2,0 L/s.'
              : 'Sets the price charged at the pump and on the card machine, and how fast fuel fills the tank. Realistic default: 2.0 L/s.'
          }
        >
          <Row label={pt ? 'Preço do diesel' : 'Diesel price'}>
            <Segmented
              options={[
                ['custom', pt ? 'Personalizado' : 'Custom'],
                ['game', pt ? 'Do jogo' : 'Game'],
              ]}
              chosen={(cfg.fuelPriceCents ?? 620) > 0 ? 'custom' : 'game'}
              choose={(mode) => change({ fuelPriceCents: mode === 'game' ? 0 : 620 })}
            />
          </Row>
          {(cfg.fuelPriceCents ?? 620) > 0 && (
            <>
              <StepSlider
                label={gallons ? (pt ? 'Valor por galão' : 'Price per gallon') : pt ? 'Valor por litro' : 'Price per litre'}
                valueText={`${gallons ? '$' : pt ? 'R$' : '€'} ${((cfg.fuelPriceCents ?? 620) / 100).toLocaleString(pt ? 'pt-BR' : 'en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}/${gallons ? 'gal' : 'L'}`}
                value={cfg.fuelPriceCents ?? 620}
                min={100}
                max={2000}
                step={10}
                onChange={(v) => change({ fuelPriceCents: Math.max(100, Math.min(2000, Math.round(v / 5) * 5)) })}
              />
              <Row label={pt ? 'Atalhos' : 'Presets'}>
                <Segmented
                  options={
                    gallons
                      ? [
                          ['350', '$3.50'],
                          ['390', '$3.90'],
                          ['450', '$4.50'],
                        ]
                      : pt
                        ? [
                            ['580', 'R$ 5,80'],
                            ['620', 'R$ 6,20'],
                            ['680', 'R$ 6,80'],
                          ]
                        : [
                            ['165', '€1.65'],
                            ['185', '€1.85'],
                            ['210', '€2.10'],
                          ]
                  }
                  chosen={String(cfg.fuelPriceCents ?? 620)}
                  choose={(v) => change({ fuelPriceCents: Number(v) })}
                />
              </Row>
            </>
          )}
          <Row label={pt ? 'Velocidade' : 'Fill speed'}>
            <Segmented
              options={[
                ['10', pt ? 'Lento' : 'Slow'],
                ['20', pt ? 'Real' : 'Real'],
                ['60', pt ? 'Rápido' : 'Fast'],
                ['255', pt ? 'Máx' : 'Max'],
              ]}
              chosen={String(cfg.fuelSpeed ?? 20)}
              choose={(v) => change({ fuelSpeed: Number(v) })}
            />
          </Row>
          <StepSlider
            label={pt ? 'Vazão da bomba' : 'Pump flow rate'}
            valueText={
              (cfg.fuelSpeed ?? 20) === 255
                ? pt
                  ? 'Máxima (jogo)'
                  : 'Maximum (game)'
                : `${((cfg.fuelSpeed ?? 20) / 10).toLocaleString(pt ? 'pt-BR' : 'en-US', { minimumFractionDigits: 1, maximumFractionDigits: 1 })} L/s`
            }
            value={(cfg.fuelSpeed ?? 20) === 255 ? 200 : (cfg.fuelSpeed ?? 20)}
            min={5}
            max={200}
            step={5}
            onChange={(v) => change({ fuelSpeed: Math.max(5, Math.min(200, Math.round(v / 5) * 5)) })}
          />
        </List>
      )}

      {byHand && (
        <List
          header={pt ? 'Bomba' : 'Pump'}
          footer={
            pt
              ? `Errou a bomba? Com o caminhão parado nela, vá a pé até a bomba certa, olhe para ela e aperte ${pumpKey ?? 'a tecla'}. Ela fica guardada. Aperte de novo no mesmo lugar para apagar. A que você marcou vale mais que a automática.`
              : `Wrong pump? With the truck stopped at it, walk to the right one, look at it and press ${pumpKey ?? 'the key'}. It's kept. Press again on the spot to remove it. One you marked comes before the automatic one.`
          }
        >
          {where(
            pt ? 'Lugar da bomba' : 'Where it is',
            cfg.pumpFound,
            pt
              ? 'No automático o mod procura a bomba sozinho e pode errar o lugar, principalmente em mapas modificados. Se errar, marque você mesmo.'
              : 'On automatic the mod looks for the pump by itself and may get the place wrong, above all on modded maps. If it does, mark it yourself.',
            (pumpFound) => change({ pumpFound }),
          )}
          <MarkKey
            pt={pt}
            name={pumpKey}
            code={live.pumpKey}
            taken={[live.shopKey, live.hotelKey]}
            choose={(key) => postToHost({ type: 'pumpKey', key })}
          />
        </List>
      )}

      <List
        header={pt ? 'Conveniência' : 'Convenience store'}
        footer={
          pt
            ? `Para marcar a loja, vá a pé até a porta e aperte ${shopKey ?? 'a tecla'}. Aperte de novo no mesmo lugar para apagar. A que você marcou vale mais que a automática.`
            : `To mark the store, walk to its door and press ${shopKey ?? 'the key'}. Press again on the spot to remove it. One you marked comes before the automatic one.`
        }
      >
        {toggle(pt ? 'Ter conveniência' : 'Have a store', cfg.shop, (shop) => change({ shop }))}
        {cfg.shop &&
          where(
            pt ? 'Lugar da loja' : 'Where it is',
            cfg.shopFound,
            pt
              ? 'No automático o mod procura a loja sozinho e pode achar o prédio errado ou demorar. Se errar, marque você mesmo.'
              : 'On automatic the mod looks for the store by itself and may pick the wrong building or take long. If it does, mark it yourself.',
            (shopFound) => change({ shopFound }),
          )}
        {cfg.shop && (
          <MarkKey
            pt={pt}
            name={shopKey}
            code={live.shopKey}
            taken={[live.pumpKey, live.hotelKey]}
            choose={(key) => postToHost({ type: 'shopKey', key })}
          />
        )}
      </List>

      {byHand &&
        steps(
          pt ? 'Como marcar a bomba' : 'How to mark the pump',
          pt
            ? [
                'Pare o caminhão do lado da bomba, com o tanque perto dela, e desça.',
                `Chegue na bomba, olhe para ela e aperte ${pumpKey ?? 'a tecla de marcar'}.`,
                'O balão aparece ali. Aperte Enter para pegar a mangueira.',
                'Só precisa marcar uma vez: na próxima parada ela já está lá.',
              ]
            : [
                'Stop the truck beside the pump, its tank near it, and get out.',
                `Walk up to the pump, look at it and press ${pumpKey ?? 'the key that marks it'}.`,
                'The balloon shows there. Press Enter to take the hose.',
                "You only mark it once: next time you stop it's already there.",
              ],
        )}
      {cfg.shop &&
        steps(
          pt ? 'Como usar a lojinha' : 'How to use the store',
          pt
            ? [
                `No posto, vá a pé até a porta da loja e aperte ${shopKey ?? 'a tecla de marcar'}. Só precisa uma vez por loja.`,
                'Aperte E na porta para entrar.',
                'Escolha o que quer e pague na maquininha, com o dinheiro do jogo.',
                'A compra vai para a mochila (tecla I), que aguenta 6 kg. Encheu? Guarde coisas no porta-luvas do caminhão.',
                'Cada loja tem o seu estoque. O que acabou volta depois de 6 horas do jogo, ou procure em outra loja.',
              ]
            : [
                `At the station, walk to the store's door and press ${shopKey ?? 'the key that marks it'}. Only once for each store.`,
                'Press E at the door to go in.',
                "Choose what you want and pay on the card machine, with the game's money.",
                "It goes in your backpack (I key), which takes 6 kg. Full? Keep things in the truck's glovebox.",
                'Each store has its own stock. What ran out is back after 6 hours of the game, or try another store.',
              ],
        )}
    </div>
  )
}
