import { computed, inject, provide, type ComputedRef, type InjectionKey } from 'vue'
import type { BadgeColor, Key } from './bridge'

export type BadgeTarget = {
  kind: 'ring' | 'key'
  id: string
  name: string
  color: BadgeColor
}

// Preserve the original order and shades for automatic badges.
export const palette = {
  blue: { name: 'Bleu', shades: ['#152e50', '#94d5ff', '#529cff'] },
  violet: { name: 'Violet', shades: ['#302853', '#cfbaff', '#9473fa'] },
  mint: { name: 'Menthe', shades: ['#153c3d', '#81efce', '#38bfac'] },
  amber: { name: 'Ambre', shades: ['#473523', '#ffdb95', '#fca55f'] },
  pink: { name: 'Rose', shades: ['#45253d', '#ffb9df', '#ec76b6'] },
  cyan: { name: 'Cyan', shades: ['#193650', '#83edff', '#43b3e4'] },
  green: { name: 'Vert', shades: ['#283e2e', '#cdf4a1', '#7fcb85'] },
  coral: { name: 'Corail', shades: ['#482a30', '#ffc4b4', '#fc8d83'] },
} as const satisfies Record<
  Exclude<BadgeColor, 'auto'>,
  { name: string; shades: readonly [string, string, string] }
>
const automatic = Object.keys(palette) as (keyof typeof palette)[]

export const digit = (id: string, index: number) => Number.parseInt(id[index] || '0', 16) || 0
export function badgeTone(id: string, ring: boolean, color: BadgeColor = 'auto') {
  if (color !== 'auto' && Object.hasOwn(palette, color)) return color
  let index = digit(id, 0)
  if (ring) {
    for (let i = 1; i < id.length; i++) index = (index * 5 + digit(id, i)) % automatic.length
  }
  return automatic[index % automatic.length]
}

// Only public digits enter the geometry. The full ID remains available in the
// key details because neither the silhouette nor the color uniquely identifies a key.
const bows = [
  { shape: 'round', path: 'M-10 0a10 10 0 1 0 20 0a10 10 0 1 0-20 0' },
  { shape: 'diamond', path: 'M-2-10Q0-12 2-10L10-2Q12 0 10 2L2 10Q0 12-2 10L-10 2Q-12 0-10-2Z' },
  { shape: 'square', path: 'M-6-10H6Q10-10 10-6V6Q10 10 6 10H-6Q-10 10-10 6V-6Q-10-10-6-10Z' },
  { shape: 'hexagon', path: 'M0-11L9.6-5.5V5.5L0 11L-9.6 5.5V-5.5Z' },
] as const
export function badgeShape(id: string) {
  return bows[(digit(id, 15) + digit(id, 23) + digit(id, 31)) % bows.length]
}

// Use the same representative as the Atelier for keys present in multiple rings.
const colors: InjectionKey<ComputedRef<ReadonlyMap<string, BadgeColor>>> = Symbol('keyColors')
export function provideKeyColors(keys: ComputedRef<Key[]>) {
  provide(
    colors,
    computed(() => new Map(keys.value.map((k) => [k.id, k.color]))),
  )
}
export function useKeyColors() {
  return inject(colors)
}
