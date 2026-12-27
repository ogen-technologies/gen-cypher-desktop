<script setup lang="ts">
import { computed } from 'vue'
import { ringCode } from './bridge'
import Icon from './Icon.vue'
import KeyBadge from './KeyBadge.vue'

const props = defineProps<{
  linux: string[]
  hardware: string[]
  tpmIssue: string
  disabled: boolean
}>()
defineEmits<{ open: [op: 'openDesktop' | 'open', id: string] }>()

// Only the public catalog IDs are known until the native password prompt succeeds.
const rings = computed(() => [
  ...props.linux.map((id) => ({ id, type: 'Linux', op: 'openDesktop' as const, issue: '' })),
  ...props.hardware.map((id) => ({ id, type: 'TPM 2.0', op: 'open' as const, issue: props.tpmIssue })),
])
</script>
<template>
  <ul v-if="rings.length" class="ring-list" aria-label="Trousseaux locaux">
    <li v-for="ring in rings" :key="ring.op + ring.id" :class="{ limited: ring.issue }">
      <KeyBadge ring :fingerprint="ring.id" :size="48" />
      <div class="summary">
        <b>Trousseau {{ ring.type }}</b>
        <code :title="ring.id.toUpperCase()">{{ ringCode(ring.id) }}</code>
      </div>
      <span class="state" :id="'state-' + ring.op + ring.id">
        <Icon :name="ring.issue ? 'CircleAlert' : 'LockKeyhole'" :size="15" />
        {{ ring.issue || 'Verrouillé' }}
      </span>
      <button
        class="small-button"
        :disabled="disabled || !!ring.issue"
        :aria-label="'Ouvrir le trousseau ' + ring.type + ' ' + ringCode(ring.id)"
        :aria-describedby="'state-' + ring.op + ring.id"
        @click="$emit('open', ring.op, ring.id)"
      >
        Ouvrir <Icon name="ArrowRight" :size="16" />
      </button>
    </li>
  </ul>
</template>
<style scoped>
.ring-list {
  list-style: none;
  padding: 0;
  display: grid;
  gap: 10px;
  margin: 18px 0 0;
}
li {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto auto;
  align-items: center;
  column-gap: 16px;
  padding: 14px 18px;
  border-radius: 18px;
  border: 1px solid var(--line);
  background: linear-gradient(110deg, #16253a, #0d1929 65%);
}
li:focus-within,
li:has(button:enabled:hover) {
  border-color: #6099cbb3;
}
.summary {
  display: grid;
  gap: 4px;
  min-width: 0;
}
b {
  font: 660 15px/1.35 var(--font-display);
  letter-spacing: -0.3px;
}
code {
  color: #adc2db;
  font:
    12.5px/1.4 ui-monospace,
    monospace;
  letter-spacing: 0.045em;
  user-select: all;
}
.state {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--muted);
  font-size: 13px;
  margin-right: 10px;
}
.limited .state {
  color: #efc586;
}
button:enabled {
  background: #71bbff0d;
  border-color: #71bbff40;
  color: #a4d6ff;
}
button:enabled:hover {
  background: #71bbff20;
  color: #d7ecff;
}
@media (max-width: 760px) {
  li {
    grid-template-columns: auto minmax(0, 1fr) auto;
    padding: 14px;
    gap: 6px 12px;
  }
  li > svg {
    grid-row: 1 / 3;
  }
  .state {
    grid-column: 2;
  }
  button {
    grid-column: 3;
    grid-row: 1 / 3;
  }
}
@media (max-width: 530px) {
  li {
    grid-template-columns: auto minmax(0, 1fr);
    gap: 10px 12px;
  }
  li > svg {
    grid-row: 1;
  }
  .state,
  button {
    grid-area: auto / 1 / auto / -1;
  }
}
</style>
