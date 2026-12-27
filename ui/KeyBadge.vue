<script setup lang="ts">
// Only the public identifier reaches the renderer. The color and cuts are
// recognition aids. They are never used for matching or authorization.
import { computed } from 'vue'
const props = defineProps<{ fingerprint: string; size?: number; ring?: boolean; dot?: boolean }>()
const palette = [
  ['#152e50', '#94d5ff', '#529cff'],
  ['#302853', '#cfbaff', '#9473fa'],
  ['#153c3d', '#81efce', '#38bfac'],
  ['#473523', '#ffdb95', '#fca55f'],
  ['#45253d', '#ffb9df', '#ec76b6'],
  ['#193650', '#83edff', '#43b3e4'],
  ['#283e2e', '#cdf4a1', '#7fcb85'],
  ['#482a30', '#ffc4b4', '#fc8d83'],
] as const
const digit = (i: number) => Number.parseInt(props.fingerprint[i] || '0', 16) || 0
const colors = computed(() => {
  let index = digit(0)
  if (props.ring) {
    for (let i = 1; i < props.fingerprint.length; i++) index = (index * 5 + digit(i)) % palette.length
  }
  return palette[index % palette.length]
})
</script>
<template>
  <svg v-if="dot" width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
    <circle cx="8" cy="8" r="6.5" :fill="colors[2]" :stroke="colors[1]" />
  </svg>
  <svg v-else :width="size ?? 46" :height="size ?? 46" viewBox="0 0 48 48" fill="none" aria-hidden="true">
    <rect x="1" y="1" width="46" height="46" rx="14" :fill="colors[0]" />
    <rect x="1" y="1" width="46" height="46" rx="14" :stroke="colors[1]" stroke-opacity=".22" />
    <g v-if="ring">
      <circle cx="24" cy="14" r="7" :stroke="colors[1]" stroke-width="2.6" />
      <g :transform="'rotate(' + (-24 - (digit(1) % 12)) + ' 28 20)'">
        <path d="M25 21H31V30H34V34H31V38L28 41L25 38Z" :fill="colors[2]" />
        <rect x="21" y="13" width="14" height="14" :rx="3 + (digit(2) % 5)" :fill="colors[2]" />
        <circle cx="28" cy="17" r="2" :fill="colors[0]" />
      </g>
      <g :transform="'rotate(' + (22 + (digit(3) % 14)) + ' 20 20)'">
        <path d="M17 23H23V38L20 41L17 38Z" :fill="colors[1]" />
        <rect
          v-for="i in 2"
          :key="i"
          x="22"
          :y="25 + i * 5"
          :width="2 + (digit(i + 3) % 3)"
          height="3"
          rx=".7"
          :fill="colors[1]"
        />
        <rect x="12" y="13" width="16" height="14" :rx="4 + (digit(6) % 4)" :fill="colors[1]" />
        <rect x="17" y="16" width="6" height="3.5" rx="1.75" :fill="colors[0]" />
      </g>
      <path
        d="M18 11Q16.5 14 19 17M30 11Q31.5 14 29 17"
        stroke-linecap="round"
        :stroke="colors[1]"
        stroke-width="2"
      />
    </g>
    <template v-else>
      <g transform="rotate(-45 24 24)">
        <path d="M7 21H27V27H7L4 24Z" :fill="colors[2]" />
        <path d="M7 21H27V24H4Z" :fill="colors[1]" />
        <rect
          v-for="i in 3"
          :key="i"
          :x="7 + 5 * (i - 1)"
          y="26"
          width="3.3"
          :height="2 + (digit(i) % 5)"
          rx=".7"
          :fill="colors[2]"
        />
        <rect x="23" y="14" width="20" height="20" :rx="5 + (digit(5) % 6)" :fill="colors[1]" />
        <circle cx="35" cy="24" r="4" :fill="colors[0]" />
      </g>
      <circle
        v-for="i in 3"
        :key="i"
        :cx="29 + i * 3.5"
        cy="38"
        r="1.1"
        :fill="colors[1]"
        :opacity="0.3 + 0.7 * (digit(i + 6) % 2)"
      />
    </template>
  </svg>
</template>
