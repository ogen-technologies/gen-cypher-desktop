<script setup lang="ts">
import { computed, ref } from 'vue'
import { ringCode, type State } from './bridge'
import Icon from './Icon.vue'
import KeyBadge from './KeyBadge.vue'

const props = defineProps<{
  colors: State['ringColors']
  linux: string[]
  hardware: string[]
  tpmIssue: string
  disabled: boolean
  resume: boolean
}>()
const emit = defineEmits<{
  open: [op: 'openDesktop' | 'open', id: string, resumable: boolean]
  remove: [id: string, desktop: boolean]
}>()

// Public hints are scoped to both the type of catalog and its public ID.
const hints = computed(
  () => new Map(props.colors.map((h) => [(h.desktop ? 'openDesktop' : 'open') + h.id, h.color])),
)
const rings = computed(() => [
  ...props.linux.map((id) => ({ id, type: 'Linux', op: 'openDesktop' as const, issue: '' })),
  ...props.hardware.map((id) => ({ id, type: 'TPM 2.0', op: 'open' as const, issue: props.tpmIssue })),
])
const term = ref('')
const matches = computed(() => {
  const q = term.value.toLocaleLowerCase().trim()
  return q
    ? rings.value.filter((r) => r.type.toLocaleLowerCase().includes(q) || r.id.includes(q.replace(/\s/g, '')))
    : rings.value
})
function openMatch(event: KeyboardEvent) {
  const match = matches.value[0]
  if (
    !event.isComposing &&
    term.value.trim() &&
    matches.value.length === 1 &&
    match &&
    !match.issue &&
    !props.disabled
  ) {
    // Filtering must never opt in to a new authentication mode.
    if (props.resume) document.getElementById('open-' + match.op + match.id)?.focus()
    else emit('open', match.op, match.id, false)
  }
}
</script>
<template>
  <div class="ring-catalog" v-if="rings.length">
    <div v-if="rings.length > 5 || term" class="catalog-filter">
      <input
        v-model="term"
        type="search"
        class="field"
        placeholder="Code public, Linux ou TPM"
        aria-label="Rechercher un trousseau"
        autocomplete="off"
        spellcheck="false"
        @keydown.enter.prevent="openMatch"
      />
      <small role="status">{{ matches.length }} sur {{ rings.length }}</small>
    </div>
    <ul class="ring-list" aria-label="Trousseaux locaux">
      <li v-for="ring in matches" :key="ring.op + ring.id">
        <button
          type="button"
          class="ring-row"
          :id="'open-' + ring.op + ring.id"
          :class="{ limited: ring.issue }"
          :disabled="disabled || !!ring.issue"
          :aria-label="(resume ? 'Ouvrir avec reprise le trousseau ' : 'Ouvrir le trousseau ') + ring.type + ' ' + ringCode(ring.id)"
          :aria-describedby="'state-' + ring.op + ring.id"
          @click="emit('open', ring.op, ring.id, resume)"
        >
          <KeyBadge ring :fingerprint="ring.id" :color="hints.get(ring.op + ring.id)" :size="52" />
          <span class="summary">
            <b>Trousseau {{ ring.type }}</b>
            <code :title="ring.id.toUpperCase()">{{ ringCode(ring.id) }}</code>
          </span>
          <span class="state" :id="'state-' + ring.op + ring.id">
            <Icon :name="ring.issue ? 'CircleAlert' : 'LockKeyhole'" :size="16" />
            {{ ring.issue || 'Verrouillé' }}
          </span>
          <span class="open-cue">{{ resume ? 'Ouvrir avec reprise' : 'Ouvrir' }} <Icon name="ArrowRight" :size="17" /></span>
        </button>
        <button
          v-if="resume"
          type="button"
          class="small-button strict"
          :aria-label="'Ouvrir en mode strict le trousseau ' + ring.type + ' ' + ringCode(ring.id)"
          :disabled="disabled || !!ring.issue"
          @click="emit('open', ring.op, ring.id, false)"
        >
          Mode strict
        </button>
        <button
          type="button"
          class="small-button delete-ring"
          :aria-label="'Supprimer le trousseau ' + ring.type + ' ' + ringCode(ring.id)"
          :title="'Supprimer le trousseau ' + ring.type + ' ' + ringCode(ring.id) + '…'"
          :disabled="disabled"
          @click="emit('remove', ring.id, ring.op === 'openDesktop')"
        >
          <Icon name="Trash2" :size="17" /><span>Supprimer…</span>
        </button>
      </li>
    </ul>
    <p v-if="!matches.length" role="status">Aucun trousseau correspondant.</p>
  </div>
</template>
<style lang="scss">
.ring-catalog {
  margin-top: 16px;
  .catalog-filter {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
    input {
      width: min(100%, 400px);
      min-width: 0;
    }
    small {
      flex: none;
    }
  }
  .ring-list {
    list-style: none;
    padding: 5px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    margin: -5px;
    &:has(li:nth-child(6)) {
      max-height: max(300px, 52vh);
      overflow: auto;
    }
  }
  .ring-list li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    padding-right: 16px;
    border-radius: 17px;
    border: 1px solid #80b4f036;
    background: linear-gradient(110deg, #16283f, #0d1929 65%);
    &:has(.ring-row:enabled:is(:hover, :focus-visible)) {
      border-color: #75baf6;
      background: linear-gradient(110deg, #203e5c, #12253e 74%);
    }
    &:has(.strict) {
      @media (min-width: 821px) {
        grid-template-columns: minmax(0, 1fr) auto auto;
        .strict { margin-right: 12px; }
      }
      @media (max-width: 820px) {
        .strict {
          grid-area: 2 / 1;
          margin: 0 14px 14px;
          justify-content: center;
        }
        .delete-ring { grid-area: 1 / 2; }
      }
      @media (max-width: 530px) {
        .delete-ring { grid-area: auto; }
      }
    }
    &:has(.limited) {
      background: #0e1929;
    }
    @media (max-width: 980px) {
      padding-right: 12px;
      .delete-ring {
        padding: 0;
        width: 42px;
        justify-content: center;
      }
      .delete-ring span {
        display: none;
      }
    }
    @media (max-width: 530px) {
      grid-template-columns: minmax(0, 1fr);
      padding: 0;
      position: relative;
      .delete-ring {
        position: absolute;
        top: 12px;
        right: 12px;
      }
      .summary {
        padding-right: 48px;
      }
    }
  }
  .ring-row {
    display: grid;
    width: 100%;
    text-align: left;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    column-gap: 18px;
    padding: 14px 18px;
    border-radius: 17px;
    min-width: 0;
    border: 0;
    background: transparent;
    &:enabled:active {
      background: #10233b;
    }
    .open-cue {
      min-height: 42px;
      min-width: 118px;
    }
    &.limited {
      opacity: 1;
      cursor: not-allowed;
      background: #0e1929;
      .state {
        color: #ffd399;
      }
    }
  }
  .summary {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  b {
    font: 680 16px/1.35 var(--font-display);
    letter-spacing: -0.3px;
    overflow-wrap: anywhere;
  }
  code {
    color: #c5dcf5;
    font:
      14px/1.35 ui-monospace,
      monospace;
    letter-spacing: 0.045em;
    overflow-wrap: anywhere;
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    color: #c2d5ee;
    font-size: 13px;
    font-weight: 560;
    overflow-wrap: anywhere;
    max-width: 18em;
  }
  @media (max-width: 820px) {
    .ring-row {
      grid-template-columns: auto minmax(0, 1fr) auto;
      padding: 14px;
      gap: 6px 12px;
      > svg {
        grid-row: 1 / 3;
      }
    }
    .state {
      grid-column: 2;
    }
    .ring-row .open-cue {
      grid-column: 3;
      grid-row: 1 / 3;
      min-width: 104px;
    }
  }
  @media (max-width: 530px) {
    .ring-row {
      grid-template-columns: auto minmax(0, 1fr);
      gap: 10px 12px;
      > svg {
        grid-row: 1;
      }
    }
    code {
      font-size: 12.5px;
    }
    .state {
      grid-column: 1 / -1;
    }
    .ring-row .open-cue {
      grid-area: auto / 1 / auto / -1;
    }
  }
}
</style>
