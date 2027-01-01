import type { ItemId } from './items'
import agua from './pictures/agua.png'
import batata from './pictures/batata.png'
import cafe from './pictures/cafe.png'
import cervejaGarrafa from './pictures/cervejaGarrafa.png'
import cervejaLata from './pictures/cervejaLata.png'
import chocolate from './pictures/chocolate.png'
import cigarro from './pictures/cigarro.png'
import cnh from './pictures/cnh.png'
import coxinha from './pictures/coxinha.png'
import crv from './pictures/crv.png'
import energetico from './pictures/energetico.png'
import notaFiscal from './pictures/notaFiscal.png'
import paoDeQueijo from './pictures/paoDeQueijo.png'
import refrigerante from './pictures/refrigerante.png'
import sanduiche from './pictures/sanduiche.png'
import suco from './pictures/suco.png'
import tecladoCentral from './pictures/tecladoCentral.png'

/** Each thing's picture in the backpack (tools/conveniencia/loja.py makes them, and the shop's shelves). */
export const ITEM_PICTURES: Record<ItemId, string> = {
  agua,
  batata,
  cafe,
  cervejaGarrafa,
  cervejaLata,
  chocolate,
  cigarro,
  cnh,
  coxinha,
  crv,
  energetico,
  notaFiscal,
  paoDeQueijo,
  refrigerante,
  sanduiche,
  suco,
  tecladoCentral,
}
