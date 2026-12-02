import { useEffect, useRef } from 'react'
import { ABERTURA_MS, useAbertura } from './escolha'
import { ignicao } from './ignicao'
import { MOLDE_ABERTURA } from './molde'
import './abertura.css'

/**
 * The MaxDevMod Launcher's opening on the truck's screen, the one the player chose there (escolha.ts): the same
 * drawing, the same animation (launcher/ui/js/06-abertura.js, abertura()). It fades out when its time is up; the
 * power sequence's `connecting` lasts just as long, and then the screen comes on.
 */
export function Abertura() {
  const abertura = useAbertura((state) => state.abertura)
  const lugar = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const onde = lugar.current
    if (!onde || abertura === 'nenhuma') return
    // A new #abertura each time: taken off the page, the Ignição canvas stops by itself (it checks isConnected).
    const el = document.createElement('div')
    el.id = 'abertura'
    el.setAttribute('aria-hidden', 'true')
    el.innerHTML = MOLDE_ABERTURA
    el.classList.add(abertura === 'velocimetro' ? 'v-velocimetro' : abertura === 'caminhao' ? 'v-caminhao' : 'v-ignicao')
    onde.replaceChildren(el)
    if (abertura === 'ignicao') ignicao(el)
    // The dial's marks, from -135° to +135°.
    const marcas = el.querySelector('.marcas')
    if (marcas) {
      for (let i = 0; i <= 12; i++) {
        const a = ((-135 + i * 22.5) * Math.PI) / 180
        const r1 = i % 3 === 0 ? 70 : 76
        const l = document.createElementNS('http://www.w3.org/2000/svg', 'line')
        l.setAttribute('x1', String(100 + r1 * Math.sin(a)))
        l.setAttribute('y1', String(100 - r1 * Math.cos(a)))
        l.setAttribute('x2', String(100 + 82 * Math.sin(a)))
        l.setAttribute('y2', String(100 - 82 * Math.cos(a)))
        l.style.animationDelay = `${0.35 + i * 0.05}s`
        if (i >= 10) l.style.stroke = '#e2242b'
        marcas.appendChild(l)
      }
    }
    const sair = setTimeout(() => el.classList.add('saindo'), ABERTURA_MS[abertura])
    return () => {
      clearTimeout(sair)
      el.remove()
    }
  }, [abertura])

  return <div ref={lugar} className="boot-abertura" />
}
