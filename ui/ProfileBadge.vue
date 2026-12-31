<script setup lang="ts">
import { computed } from 'vue'
import { digit, palette } from './badgeColors'

const props = defineProps<{ id?: string; size?: number }>()
// This avatar is derived from the public profile code only. Neither its shape
// nor its colors represent any point of the secret unlock pattern.
const avatar = computed(() => {
  const code = props.id ?? ''
  const tones = Object.values(palette)
  const tone = code
    ? tones[(digit(code, 1) + 3 * digit(code, 4) + digit(code, 7)) % tones.length]
    : palette.violet
  return {
    shades: tone.shades,
    notch: 11 + (digit(code, 3) % 6),
    angle: (digit(code, 6) % 8) * 45,
  }
})
</script>
<template>
  <svg :width="size || 40" :height="size || 40" viewBox="0 0 48 48" fill="none" aria-hidden="true">
    <rect
      x="1"
      y="1"
      width="46"
      height="46"
      rx="14"
      :fill="avatar.shades[0]"
      :stroke="avatar.shades[1]"
      stroke-opacity=".28"
    />
    <g :transform="'rotate(' + avatar.angle + ' 24 24)'">
      <path d="M6 24 24 6 42 24 24 42Z" :fill="avatar.shades[2]" opacity=".18" />
      <path d="M6 24 24 6 42 24" :stroke="avatar.shades[2]" stroke-width="2.5" stroke-linecap="round" />
      <circle :cx="avatar.notch" :cy="36" r="2" :fill="avatar.shades[1]" />
    </g>
    <circle cx="24" cy="19" r="5.6" :fill="avatar.shades[1]" :stroke="avatar.shades[0]" stroke-width="1.5" />
    <path
      d="M14 33C14 23 34 23 34 33Q24 39 14 33Z"
      :fill="avatar.shades[1]"
      :stroke="avatar.shades[0]"
      stroke-width="1.5"
    />
  </svg>
</template>
