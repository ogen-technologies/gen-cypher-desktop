<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { shortId, type Key } from '../../bridge'
import { matchesKey, sourceLabel } from '../../composables/useOpenRings'
import Icon from '../../Icon.vue'
import KeyBadge from '../../KeyBadge.vue'

const props = defineProps<{
  counts: Map<string, number>
  keys: Map<string, Key>
  disabled: boolean
  epoch: string
}>()
const filter = defineModel<string>({ required: true })
const dialog = ref<HTMLDialogElement>()
const query = ref('')
const expanded = ref(false)
const name = (id: string) => props.keys.get(id)?.name ?? 'Clé mémorisée'
const current = computed(() =>
  filter.value ? (props.keys.get(filter.value)?.name ?? shortId(filter.value)) : 'Toutes les clés',
)
const options = computed(() => {
  const term = query.value.trim().toLocaleLowerCase()
  const match = term.replace(/\s/g, '')
  return Array.from(props.counts.keys()).filter((id) => {
    const key = props.keys.get(id)
    return (
      !match ||
      (key && matchesKey(key, term)) ||
      (name(id) + id).toLocaleLowerCase().replace(/\s/g, '').includes(match)
    )
  })
})
function reset() {
  query.value = ''
  expanded.value = false
}
function show() {
  if (!dialog.value || props.disabled) return
  expanded.value = true
  dialog.value.showModal()
  dialog.value.querySelector<HTMLElement>('input[type=search], [aria-pressed=true]')?.focus()
}
function choose(id: string) {
  if (props.disabled || (id && !props.counts.has(id))) return
  filter.value = id
  dialog.value?.close()
}
watch(
  () => props.epoch,
  () => dialog.value?.close(),
)
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <div class="key-filter" :class="{ active: filter }">
    <button
      class="trigger"
      aria-label="Filtrer par clé"
      aria-haspopup="dialog"
      :aria-expanded="expanded"
      :disabled="disabled || (!counts.size && !filter)"
      @click="show"
      :title="
        counts.size || filter
          ? 'Filtrer par clé · ' + current
          : 'Le filtre devient disponible quand des clés sont associées aux fichiers chiffrés.'
      "
    >
      <KeyBadge v-if="filter" :fingerprint="filter" dot />
      <Icon v-else name="KeyRound" :size="16" /><span dir="auto">{{ current }}</span>
      <Icon v-if="!filter" name="ChevronDown" :size="15" />
    </button>
    <button
      v-if="filter"
      class="reset-filter"
      aria-label="Effacer le filtre par clé"
      :disabled="disabled"
      @click="choose('')"
    >
      <Icon name="X" :size="15" />
    </button>
    <dialog ref="dialog" class="app-dialog" aria-labelledby="filter-title" @close="reset">
      <div class="dialog-content">
        <h2 id="filter-title"><Icon name="KeyRound" />Filtrer par clé</h2>
        <button type="button" class="icon-button dialog-close" aria-label="Fermer" @click="dialog?.close()">
          <Icon name="X" />
        </button>
        <p class="dialog-description">
          Retrouvez les fichiers chiffrés associés à une clé dans ce classement.
        </p>
        <input
          v-if="counts.size > 6"
          v-model="query"
          type="search"
          class="field"
          placeholder="Clé, trousseau ou identifiant"
          aria-label="Rechercher une clé du filtre"
          autocomplete="off"
          spellcheck="false"
        />
        <div class="filter-options">
          <button :disabled="disabled" :aria-pressed="!filter" @click="choose('')">
            <Icon name="files" /><b>Toutes les clés</b><Icon v-if="!filter" name="Check" />
          </button>
          <button
            v-for="id in options"
            :key="id"
            :data-key-id="id"
            :aria-pressed="filter === id"
            :disabled="disabled"
            @click="choose(id)"
          >
            <KeyBadge :fingerprint="id" :size="38" />
            <span
              ><b dir="auto">{{ name(id) }}</b
              ><small v-if="keys.has(id)"> · {{ sourceLabel(keys.get(id)) }}</small
              ><code>{{ shortId(id) }}</code></span
            >
            <span class="count">{{ counts.get(id) }}</span>
            <Icon v-if="filter === id" name="Check" />
          </button>
          <p v-if="!options.length">Aucune clé correspondante.</p>
        </div>
      </div>
    </dialog>
  </div>
</template>

<style lang="scss">
.key-filter {
  display: flex;
  align-items: center;
  flex: 0 1 173px;
  min-width: 0;
  background: #0b1525;
  border: 1px solid var(--line);
  border-radius: 11px;
  color: #bed1e9;
  &.active {
    background: #162e48;
    border-color: #4c85b9;
  }
  .trigger,
  .reset-filter {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 38px;
    font-size: 13px;
    border-radius: 10px;
    padding: 0 11px;
    &:enabled:hover {
      background: #ffffff09;
      color: white;
    }
  }
  .trigger {
    flex: 1;
    min-width: 0;
    span {
      flex: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      text-align: start;
    }
  }
  .reset-filter {
    padding: 0 8px;
  }
  .field {
    margin-top: 16px;
    min-height: 44px;
  }
  .filter-options {
    display: grid;
    gap: 6px;
    margin: 14px -5px -5px;
    padding: 5px;
    max-height: min(50vh, 420px);
    overflow: auto;
    button {
      text-align: left;
      padding: 10px 12px;
      display: flex;
      align-items: center;
      gap: 10px;
      border-radius: 13px;
      border: 1px solid var(--line);
      background: #101a2b;
      font-size: 14px;
      overflow-wrap: anywhere;
      &[aria-pressed='true'] {
        border-color: #5c91bd;
        background: #1a3350;
      }
      &:enabled:hover {
        background: #203752;
      }
      > b,
      > span:first-of-type {
        flex: 1;
      }
    }
    code {
      display: block;
      font-size: 12px;
      color: #bcd3ec;
      margin-top: 3px;
    }
    svg {
      color: var(--color-accent);
    }
  }
  @media (max-width: 540px) {
    flex: 1 1 100%;
  }
}
</style>
