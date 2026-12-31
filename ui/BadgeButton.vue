<script setup lang="ts">
import { computed } from 'vue'
import { badgeTone, palette, type BadgeTarget } from './badgeColors'
import type { BadgeColor } from './bridge'
import KeyBadge from './KeyBadge.vue'

const props = defineProps<{
  id: string
  name: string
  color: BadgeColor
  ring?: boolean
  disabled: boolean
}>()
const emit = defineEmits<{ edit: [target: BadgeTarget] }>()
const label = computed(
  () => (props.ring ? 'Changer la couleur du trousseau ' : 'Changer la couleur de la clé ') + props.name,
)
const tone = computed(() => palette[badgeTone(props.id, props.ring, props.color)].name)
function edit() {
  emit('edit', {
    kind: props.ring ? 'ring' : 'key',
    id: props.id,
    name: props.name,
    color: props.color ?? 'auto',
  })
}
</script>

<template>
  <button
    type="button"
    class="badge-button"
    aria-haspopup="dialog"
    :disabled="disabled"
    :aria-label="label"
    :title="label + ' · ' + tone + (color === 'auto' ? ' (automatique)' : '')"
    @click="edit"
  >
    <KeyBadge :fingerprint="id" :ring="ring" :color="color" :size="ring ? 54 : 46" />
    <svg class="edit-badge" viewBox="0 0 20 20" aria-hidden="true">
      <path
        d="M10 2.4a7.6 7.6 0 1 0 0 15.2c1.4 0 2.3-1.2 1.5-2.6-.9-1.7-.1-3 1.8-3h1.2c2 0 3.1-1.3 3.1-3.1C17.6 5.3 14.3 2.4 10 2.4Z"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
      />
      <circle cx="6" cy="10.8" r="1.2" fill="#81efce" />
      <circle cx="8.1" cy="6.8" r="1.2" fill="#ffdb95" />
      <circle cx="12.8" cy="7.1" r="1.2" fill="#ffb9df" />
    </svg>
  </button>
</template>

<style lang="scss">
.badge-button {
  position: relative;
  flex: none;
  border-radius: 14px;
  .edit-badge {
    position: absolute;
    bottom: -3px;
    right: -4px;
    width: 22px;
    height: 22px;
    padding: 2px;
    border-radius: 50%;
    color: #d3e6fb;
    background: #192b44;
    box-shadow:
      0 0 0 2px #101e30,
      inset 0 0 0 1px #acd1ff40;
  }
  &:is(:hover:enabled, :focus-visible) {
    box-shadow: 0 0 0 2px var(--color-accent);
    .edit-badge {
      color: white;
      background: #295178;
    }
  }
}
</style>
