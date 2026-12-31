<script setup lang="ts">
// Independent of the chosen color, the bow of a key matches its small file marker.
import { computed } from 'vue'
import { badgeShape, badgeTone, digit as readDigit, palette, useKeyColors } from './badgeColors'
import type { BadgeColor } from './bridge'
const props = defineProps<{
  fingerprint: string
  size?: number
  ring?: boolean
  dot?: boolean
  color?: BadgeColor
}>()
const keys = useKeyColors()
const digit = (index: number) => readDigit(props.fingerprint, index)
const tone = computed(() =>
  badgeTone(
    props.fingerprint,
    props.ring,
    props.color ?? (props.ring ? 'auto' : keys?.value.get(props.fingerprint)),
  ),
)
const colors = computed(() => palette[tone.value].shades)

const bow = computed(() => badgeShape(props.fingerprint))
</script>
<template>
  <svg
    v-if="dot"
    :data-color="tone"
    :data-shape="bow.shape"
    width="14"
    height="14"
    viewBox="-12 -12 24 24"
    aria-hidden="true"
  >
    <path :d="bow.path" :fill="colors[2]" :stroke="colors[1]" stroke-width="1.5" stroke-linejoin="round" />
  </svg>
  <svg
    v-else
    :data-color="tone"
    :data-shape="bow.shape"
    :width="size ?? 46"
    :height="size ?? 46"
    viewBox="0 0 48 48"
    fill="none"
    aria-hidden="true"
  >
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
        <path :d="bow.path" transform="translate(20 20) scale(.8)" :fill="colors[1]" />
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
      </g>
      <path :d="bow.path" transform="translate(30 18)" :fill="colors[1]" />
      <ellipse
        cx="31.5"
        cy="16.5"
        :rx="digit(4) % 2 ? 5 : 3.7"
        :ry="digit(4) % 2 ? 2.4 : 3.7"
        transform="rotate(45 31.5 16.5)"
        :fill="colors[0]"
      />
    </template>
  </svg>
</template>
