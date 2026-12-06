import { describe, expect, it } from 'vitest'
import { BRAND_LOGO, brandLogo, fleetTruckVisual, photoCandidates } from './fleetPhotos'

describe('brand logos', () => {
  it('finds the logo by the brand, or the model when the brand is a mod name', () => {
    expect(brandLogo('Mercedes-Benz', 'Actros')).toBe('mercedes-benz')
    expect(brandLogo('MAN', 'TGX')).toBe('man')
    expect(brandLogo('Volkswagen', 'Constellation')).toBe('volkswagen')
    expect(brandLogo('BR Mods', 'Scania 113H')).toBe('scania')
    expect(brandLogo('Romano', 'Truck')).toBeUndefined()
    expect(brandLogo('Renault', 'T')).toBeUndefined()
    // Mod trucks with a made-up brand (the owner's garage): by the model or the engine.
    expect(brandLogo('Pisc', 'Fh23', 'AED13 460')).toBe('volvo')
    expect(brandLogo('Tcd', 'S 2016', 'DC16 770')).toBe('scania')
    expect(brandLogo('Fazcerrado', 'Xd', 'MX11 330')).toBe('daf')
    expect(brandLogo('Scania113', '6x2', '143H700 1')).toBe('scania')
  })

  it('shows the logo before the drawn truck, after the player own photo', () => {
    expect(photoCandidates(fleetTruckVisual({ brand: 'DAF', model: 'XF', chassis: '' } as never)).at(-1)).toBe(BRAND_LOGO)
    expect(photoCandidates(fleetTruckVisual({ brand: 'DAF', model: 'XF', chassis: '', photo: 'x.jpg' } as never))[0]).toBe(
      'x.jpg',
    )
  })
})
