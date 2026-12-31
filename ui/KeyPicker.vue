<script setup lang="ts">
import { computed } from 'vue'
import { backupStatus, shortId, type Key } from './bridge'
import { useKeySearch } from './composables/useKeySearch'
import { sourceLabel } from './composables/useOpenRings'
import KeyBadge from './KeyBadge.vue'
import Icon from './Icon.vue'
const props = defineProps<{
  keys: Key[]
  choice: string[]
  disabled: boolean
  several?: boolean
  expanded?: boolean
}>()
const emit = defineEmits<{ change: [ids: string[]] }>()
const { term, searchable, visible, remaining, more } = useKeySearch(() => props.keys)
const picked = computed(() =>
  props.choice.map((id) => ({
    id,
    name: props.keys.find((k) => k.id === id)?.name,
  })),
)
function toggle(id: string, event: Event) {
  // Until the parent accepts the request, keep the same checkmark as its list.
  const input = event.target as HTMLInputElement
  const checked = props.choice.includes(id)
  input.checked = checked
  const next = checked ? props.choice.filter((k) => k !== id) : [...props.choice, id]
  if (!props.disabled && next.length <= 8) emit('change', next)
}
</script>
<template>
  <div class="picker">
    <div class="line">
      <small role="status" aria-label="Clés sélectionnées"
        >Sélection <b>{{ choice.length }} / 8</b></small
      >
      <button
        type="button"
        class="text-button"
        :disabled="disabled || !choice.length"
        @click="emit('change', [])"
      >
        Désélectionner
      </button>
    </div>
    <input
      v-if="searchable || (expanded && several)"
      type="search"
      class="field"
      :placeholder="several ? 'Clé, trousseau ou identifiant' : 'Nom ou identifiant'"
      aria-label="Rechercher une clé"
      autocomplete="off"
      spellcheck="false"
      v-model="term"
    />
    <div v-if="choice.length && searchable" class="picked" aria-label="Clés sélectionnées">
      <button
        v-for="{ id, name } in picked"
        type="button"
        :disabled="disabled"
        :key="id"
        :aria-label="'Désélectionner ' + shortId(id)"
        :aria-description="name"
        :title="name"
        @click="
          emit(
            'change',
            choice.filter((k) => k !== id),
          )
        "
      >
        <KeyBadge :fingerprint="id" dot />
        <bdi>{{ name }}</bdi>
        <code>{{ shortId(id) }}</code>
        <Icon name="X" :size="14" />
      </button>
    </div>
    <div class="options">
      <label v-for="k in visible" :key="k.id" :class="{ checked: choice.includes(k.id) }">
        <input
          type="checkbox"
          :checked="choice.includes(k.id)"
          :disabled="disabled || (!choice.includes(k.id) && choice.length >= 8)"
          @change="toggle(k.id, $event)"
          :aria-label="k.name + ' · ' + shortId(k.id)"
          :aria-description="k.bytes + ' octets. ' + backupStatus(k) + ' · ' + sourceLabel(k)"
        />
        <KeyBadge :fingerprint="k.id" :size="34" />
        <span class="grow">
          <b dir="auto" :title="k.name">{{ k.name }}</b>
          <span v-if="expanded && several && k.origins?.length" class="key-aliases">
            <span v-for="o in k.origins" :key="o.code + o.label"
              ><bdi>{{ o.label }}</bdi
              >{{ o.alias === k.name ? '' : ' · ' + o.alias }}</span
            >
          </span>
          <span
            class="key-source"
            v-else-if="several && k.origins?.length"
            :title="k.origins.map((o) => o.label + ' · ' + o.alias).join(' / ')"
          >
            <Icon name="unlock" :size="12" /><bdi>{{ k.origins[0].label }}</bdi
            ><span v-if="k.origins.length > 1">+{{ k.origins.length - 1 }}</span>
          </span>
          <small :title="k.bytes + ' octets · ' + shortId(k.id)"
            ><code>{{ shortId(k.id) }}</code
            ><span>{{ k.bytes }} o</span></small
          >
        </span>
        <span
          :class="k.covered ? 'saved' : k.saved && !k.tracked ? 'pending' : 'warning'"
          :title="backupStatus(k)"
          :aria-label="backupStatus(k)"
          role="img"
          ><Icon :name="k.covered ? 'ShieldCheck' : k.saved ? 'clock' : 'CircleAlert'" :size="16"
        /></span>
      </label>
      <small v-if="!visible.length" role="status">Aucune clé correspondante.</small>
      <button type="button" class="text-button" v-if="remaining" @click="more">
        Afficher plus ({{ remaining }})
      </button>
    </div>
    <small v-if="choice.length > 1" class="rule">{{
      choice.length === 8
        ? 'Limite de 8 clés, toutes nécessaires.'
        : 'Les ' + choice.length + ' clés seront toutes nécessaires.'
    }}</small>
    <small v-else-if="choice.length === 0" class="rule">Cochez les clés à utiliser.</small>
  </div>
</template>
<style lang="scss">
.picker {
  min-width: 0;
  .line {
    gap: 4px;
    small {
      font-size: 12.5px;
      color: #b6cbe2;
    }
    b {
      font-weight: 680;
      color: var(--fg);
    }
    button {
      font-size: 13px;
      min-height: 32px;
      padding: 0 3px;
    }
  }
  input[type='search'] {
    width: 100%;
    margin-bottom: 8px;
    min-height: 36px;
    font-size: 14px;
  }
  .picked {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 8px;
    max-height: 106px;
    overflow: auto;
    button {
      font-size: 13px;
      padding: 4px 8px;
      background: #1a304a;
      border-radius: 8px;
      color: #ceebff;
      display: flex;
      gap: 6px;
      align-items: center;
      min-height: 30px;
      text-align: left;
      &:enabled:hover {
        background: #294361;
      }
      &:focus-visible {
        outline-offset: -2px;
      }
    }
    bdi {
      flex: 1;
    }
  }
  code {
    font:
      12px/1.35 ui-monospace,
      monospace;
    color: #c7d9ee;
    white-space: nowrap;
  }
  .options {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 5px;
    max-height: 210px;
    overflow: auto;
    padding: 3px;
    margin: 0 -3px;
    overscroll-behavior: contain;
    label {
      display: flex;
      align-items: center;
      gap: 8px;
      min-width: 0;
      padding: 7px;
      border: 1px solid var(--line);
      border-radius: 13px;
      background: #0a1422a8;
      cursor: pointer;
      margin: 0;
      &:hover {
        background: #1b2e46;
      }
      &.checked {
        border-color: #79bdee9c;
        background: #1a344f;
      }
      &:has(input:focus-visible) {
        outline: 2px solid var(--color-accent);
        outline-offset: 1px;
      }
      &:has(input:disabled) {
        cursor: default;
      }
    }
    .grow {
      container-type: inline-size;
    }
    @container (max-width: 144px) {
      small span {
        display: none;
      }
    }
    b {
      display: block;
      font-size: 14px;
      line-height: 1.3;
      font-weight: 630;
    }
    small {
      display: flex;
      gap: 5px;
      align-items: center;
      line-height: 1.35;
      span {
        font-size: 12px;
        color: #b3c9df;
        padding-left: 6px;
        border-left: 1px solid #8bb9e45c;
        flex: none;
        white-space: nowrap;
      }
    }
    .key-aliases {
      span {
        display: block;
        color: #a6d9ff;
        font-size: 13px;
        overflow-wrap: anywhere;
        line-height: 1.55;
      }
    }
    .key-source {
      display: flex;
      align-items: center;
      gap: 4px;
      color: #a6d9ff;
      font-size: 12px;
      line-height: 1.55;
      bdi {
        overflow: hidden;
        white-space: nowrap;
        text-overflow: ellipsis;
      }
      svg,
      span {
        flex: none;
      }
      span {
        font-weight: 680;
      }
    }
    .saved {
      color: #86e4c4;
    }
  }
  .picked bdi,
  .options b,
  .options code {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  input[type='checkbox'] {
    accent-color: var(--color-accent);
    margin: 0;
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }
  .rule {
    display: block;
    margin-top: 7px;
    color: #c2d5eb;
  }
}
</style>
