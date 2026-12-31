<script setup lang="ts">
defineProps<{ name: string; size?: number }>()
const paths: Record<string, string> = {
  expand: 'M9 4H4v5M4 4l6 6M15 20h5v-5M20 20l-6-6M15 4h5v5M4 15v5h5',
  copy: 'M8 10a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2ZM15 5V4a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h.5',
  search: 'M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0ZM16 16l6 6',
  link: 'M10 13a5 5 0 0 0 7 0l4-4a5 5 0 0 0-7-7l-2 2M14 11a5 5 0 0 0-7 0l-4 4a5 5 0 0 0 7 7l2-2',
  pattern:
    'M5 5h14l-7 7-7 7h14M7 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM21 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM7 19a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM21 19a2 2 0 1 1-4 0 2 2 0 1 1 4 0Z',
  files: 'M9 2h7l5 5v11a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2ZM15 2v6h6M3 6v14a2 2 0 0 0 2 2h11',
  folder: 'M3 7V5a1 1 0 0 1 1-1h5l3 3h8a1 1 0 0 1 1 1v10q0 2-2 2H5q-2 0-2-2ZM3 10h18',
  unlock: 'M7 10V7a5 5 0 0 1 9.7-1.8M6 10h12q2 0 2 2v8q0 2-2 2H6q-2 0-2-2v-8q0-2 2-2ZM12 15v2',
  replace: 'M3 7h17l-4-4M21 17H4l4 4M20 7l-4 4M4 17l4-4',
  upload: 'M4 15v4q0 2 2 2h12q2 0 2-2v-4M12 16V3M7 8l5-5 5 5',
  eye: 'M2 12Q12-4 22 12 12 28 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z',
  clock: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
  chip: 'M5 5h14v14H5zM9 9h6v6H9zM3 9h2M3 15h2M19 9h2M19 15h2M9 3v2M15 3v2M9 19v2M15 19v2',
}
import { icons } from './assets/icons'
</script>
<template>
  <svg
    aria-hidden="true"
    :width="size || 19"
    :height="size || 19"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <path v-if="paths[name]" :d="paths[name]" />
    <template v-else>
      <component v-for="([tag, attrs], i) in icons[name]" :is="tag" :key="i" v-bind="attrs" />
    </template>
  </svg>
</template>
