import { useEffect, useState } from 'react'
import { postToHost } from '../shared/host'
import { List, Row, Segmented } from './ios'

/** A virtual key's name. */
export function keyLabel(vk: number, pt: boolean): string {
  if (vk === 0x01) return pt ? 'Mouse Esq' : 'LMB'
  if (vk === 0x02) return pt ? 'Mouse Dir' : 'RMB'
  if (vk === 0x04) return pt ? 'Mouse Meio' : 'MMB'
  if (vk === 0x20) return pt ? 'Espaço' : 'Space'
  if (vk === 0x09) return 'Tab'
  if (vk === 0x0d) return 'Enter'
  if (vk >= 0x41 && vk <= 0x5a) return String.fromCharCode(vk)
  if (vk >= 0x30 && vk <= 0x39) return String.fromCharCode(vk)
  if (vk >= 0x70 && vk <= 0x7b) return `F${vk - 0x6f}`
  if (vk >= 0x60 && vk <= 0x69) return `Num ${vk - 0x60}`
  const names: Record<number, string> = {
    0x10: 'Shift',
    0x11: 'Ctrl',
    0x12: 'Alt',
    0x14: 'CapsLock',
    0x21: 'PageUp',
    0x22: 'PageDown',
    0x23: 'End',
    0x24: 'Home',
    0x25: '←',
    0x26: '↑',
    0x27: '→',
    0x28: '↓',
    0x2d: 'Insert',
    0x2e: 'Delete',
    0xba: 'Ç',
    0xbb: '+',
    0xbc: ',',
    0xbd: '-',
    0xbe: '.',
  }
  return names[vk] ?? `VK 0x${vk.toString(16).toUpperCase()}`
}

function PairRow({
  name,
  less,
  more,
}: {
  name: string
  less: { label: string; press: () => void }
  more: { label: string; press: () => void }
}) {
  return (
    <div className="ios-row ios-camera-row">
      <span className="ios-camera-name">{name}</span>
      <span className="ios-camera-buttons">
        <button type="button" onClick={less.press}>
          {less.label}
        </button>
        <button type="button" onClick={more.press}>
          {more.label}
        </button>
      </span>
    </div>
  )
}

export function AirHoseApp({ language }: { language: 'en' | 'pt' }) {
  const pt = language === 'pt'
  const [on, setOn] = useState(false)
  const [hud, setHud] = useState(true)
  const [grabVk, setGrabVk] = useState(0x45)
  const [blowVk, setBlowVk] = useState(0x01)
  const [aimVk, setAimVk] = useState(0x02)
  const [listening, setListening] = useState<'grab' | 'blow' | 'aim' | null>(null)

  const send = (action: string, value?: number) => {
    postToHost({ type: 'airHose', action, value })
  }

  useEffect(() => {
    if (!listening) return
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopPropagation()
      const vk = e.keyCode
      if (vk === 27) {
        setListening(null)
        return
      }
      if (vk > 0) {
        if (listening === 'grab') {
          setGrabVk(vk)
          send('keyGrab', vk)
        } else if (listening === 'blow') {
          setBlowVk(vk)
          send('keyBlow', vk)
        } else if (listening === 'aim') {
          setAimVk(vk)
          send('keyAim', vk)
        }
        setListening(null)
      }
    }
    window.addEventListener('keydown', onKeyDown, true)
    return () => window.removeEventListener('keydown', onKeyDown, true)
  }, [listening])

  return (
    <>
      <List
        header={pt ? 'Mangueira de Ar 3D' : '3D Cabin Air Hose'}
        footer={
          pt
            ? 'A base fica fixa em 3D na cabine. Segure o botão de assoprar para jatear ar e o botão de mover bico para mirar sem girar a câmera.'
            : 'Base stays anchored in 3D cab space. Hold blow button to spray air and aim button to move only the nozzle.'
        }
      >
        <Row label={pt ? 'Ativar' : 'Power'}>
          <Segmented
            options={[
              ['on', pt ? 'Ligada' : 'On'],
              ['off', pt ? 'Desligada' : 'Off'],
            ]}
            chosen={on ? 'on' : 'off'}
            choose={(v) => {
              const next = v === 'on'
              setOn(next)
              send(next ? 'on' : 'off')
            }}
          />
        </Row>
        <Row label={pt ? 'Mostrar na HUD' : 'Show on HUD'}>
          <Segmented
            options={[
              ['on', pt ? 'Sim' : 'Show'],
              ['off', pt ? 'Ocultar' : 'Hide'],
            ]}
            chosen={hud ? 'on' : 'off'}
            choose={(v) => {
              const next = v === 'on'
              setHud(next)
              send(next ? 'hudOn' : 'hudOff')
            }}
          />
        </Row>
      </List>

      {on && (
        <>
          <List
            header={pt ? 'Lugar' : 'Place'}
            footer={
              pt
                ? 'Com o mouse: feche o celular, segure o botão esquerdo para pôr a base ou a pistola no painel, o direito para mover solto. A rodinha gira o bico.'
                : 'With the mouse: close the phone, hold the left button to put the base or the gun on the panel, the right one to move it freely. The wheel turns the nozzle.'
            }
          >
            <button type="button" className="ios-row ios-row-action" onClick={() => send('edit')}>
              {pt ? 'Mover com o mouse' : 'Move with the mouse'}
            </button>
            <button type="button" className="ios-row ios-row-action" onClick={() => send('panel')}>
              {pt ? 'Encostar no painel' : 'Put against the panel'}
            </button>
          </List>

          <List header={pt ? 'Posição da Base (fixa na cabine)' : 'Base Mount Position (fixed in cab)'}>
            <PairRow
              name={pt ? 'Lado' : 'Across'}
              less={{ label: pt ? '◀ Esq' : '◀ Left', press: () => send('baseLeft') }}
              more={{ label: pt ? 'Dir ▶' : 'Right ▶', press: () => send('baseRight') }}
            />
            <PairRow
              name={pt ? 'Altura' : 'Height'}
              less={{ label: pt ? '▼ Descer' : '▼ Down', press: () => send('baseDown') }}
              more={{ label: pt ? '▲ Subir' : '▲ Up', press: () => send('baseUp') }}
            />
            <PairRow
              name={pt ? 'Profundidade' : 'Depth'}
              less={{ label: pt ? 'Trás' : 'Back', press: () => send('baseBack') }}
              more={{ label: pt ? 'Frente' : 'Forward', press: () => send('baseForward') }}
            />
          </List>

          <List header={pt ? 'Posição e Ângulo do Bico (separado da base)' : 'Nozzle Rest Position & Angle'}>
            <PairRow
              name={pt ? 'Lado' : 'Across'}
              less={{ label: pt ? '◀ Esq' : '◀ Left', press: () => send('gunLeft') }}
              more={{ label: pt ? 'Dir ▶' : 'Right ▶', press: () => send('gunRight') }}
            />
            <PairRow
              name={pt ? 'Altura' : 'Height'}
              less={{ label: pt ? '▼ Descer' : '▼ Down', press: () => send('gunDown') }}
              more={{ label: pt ? '▲ Subir' : '▲ Up', press: () => send('gunUp') }}
            />
            <PairRow
              name={pt ? 'Profundidade' : 'Depth'}
              less={{ label: pt ? 'Trás' : 'Back', press: () => send('gunBack') }}
              more={{ label: pt ? 'Frente' : 'Forward', press: () => send('gunForward') }}
            />
            <PairRow
              name={pt ? 'Girar Bico' : 'Turn Nozzle'}
              less={{ label: '↺ Esq', press: () => send('gunYawLeft') }}
              more={{ label: 'Dir ↻', press: () => send('gunYawRight') }}
            />
            <PairRow
              name={pt ? 'Inclinar Bico' : 'Tilt Nozzle'}
              less={{ label: pt ? '▼ Baixo' : '▼ Down', press: () => send('gunPitchDown') }}
              more={{ label: pt ? '▲ Cima' : '▲ Up', press: () => send('gunPitchUp') }}
            />
            <PairRow
              name={pt ? 'Tamanho' : 'Size'}
              less={{ label: pt ? 'Menor' : 'Smaller', press: () => send('smaller') }}
              more={{ label: pt ? 'Maior' : 'Bigger', press: () => send('bigger') }}
            />
          </List>

          <List
            header={pt ? 'Teclas (qualquer tecla do PC)' : 'Keys (any PC key)'}
            footer={
              listening
                ? pt
                  ? 'Aperte qualquer tecla no teclado agora (ou Esc para cancelar).'
                  : 'Press any keyboard key now (or Esc to cancel).'
                : pt
                  ? 'Toque em "Definir tecla" e aperte qualquer tecla do seu teclado.'
                  : 'Tap "Bind key" and press any key on your keyboard.'
            }
          >
            <div className="ios-row ios-camera-row">
              <span className="ios-camera-name">
                {pt ? 'Pegar / Guardar' : 'Grab / Holster'} <b>{keyLabel(grabVk, pt)}</b>
              </span>
              <span className="ios-camera-buttons">
                <button
                  type="button"
                  onClick={() => {
                    const next = listening === 'grab' ? null : 'grab'
                    setListening(next)
                    send(next ? 'listenGrab' : 'listenCancel')
                  }}
                >
                  {listening === 'grab' ? (pt ? 'Aperte...' : 'Press...') : pt ? 'Definir tecla' : 'Bind key'}
                </button>
              </span>
            </div>
            <div className="ios-row ios-camera-row">
              <span className="ios-camera-name">
                {pt ? 'Assoprar ar' : 'Blow air'} <b>{keyLabel(blowVk, pt)}</b>
              </span>
              <span className="ios-camera-buttons">
                <button
                  type="button"
                  onClick={() => {
                    const next = listening === 'blow' ? null : 'blow'
                    setListening(next)
                    send(next ? 'listenBlow' : 'listenCancel')
                  }}
                >
                  {listening === 'blow' ? (pt ? 'Aperte...' : 'Press...') : pt ? 'Tecla' : 'Key'}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setListening(null)
                    setBlowVk(0x01)
                    send('keyBlow', 0x01)
                  }}
                >
                  {pt ? 'Mouse Esq' : 'LMB'}
                </button>
              </span>
            </div>
            <div className="ios-row ios-camera-row">
              <span className="ios-camera-name">
                {pt ? 'Mover só bico' : 'Aim nozzle'} <b>{keyLabel(aimVk, pt)}</b>
              </span>
              <span className="ios-camera-buttons">
                <button
                  type="button"
                  onClick={() => {
                    const next = listening === 'aim' ? null : 'aim'
                    setListening(next)
                    send(next ? 'listenAim' : 'listenCancel')
                  }}
                >
                  {listening === 'aim' ? (pt ? 'Aperte...' : 'Press...') : pt ? 'Tecla' : 'Key'}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setListening(null)
                    setAimVk(0x02)
                    send('keyAim', 0x02)
                  }}
                >
                  {pt ? 'Mouse Dir' : 'RMB'}
                </button>
              </span>
            </div>
            <button type="button" className="ios-row ios-row-action" onClick={() => send('flip')}>
              {pt ? 'Inverter Lado' : 'Flip Side'}
            </button>
            <button
              type="button"
              className="ios-row ios-row-action"
              onClick={() => {
                setListening(null)
                setOn(true)
                setHud(true)
                setGrabVk(0x45)
                setBlowVk(0x01)
                setAimVk(0x02)
                send('reset')
              }}
            >
              {pt ? 'Resetar Padrão' : 'Reset Defaults'}
            </button>
          </List>
        </>
      )}
    </>
  )
}
