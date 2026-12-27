<script setup lang="ts">
import { computed, ref } from 'vue'
import { shortId, type Key } from './bridge'
import KeyBadge from './KeyBadge.vue'
import Icon from './Icon.vue'
const props = defineProps<{ keys: Key[]; choice: string[]; disabled: boolean }>()
const emit = defineEmits<{ change: [ids: string[]] }>()
const term = ref('')
const limit = ref(36)
const matches = computed(() => {
  const q = term.value.trim().toLocaleLowerCase()
  return props.keys.filter(
    (k) => k.name.toLocaleLowerCase().includes(q) || k.id.includes(q.replaceAll(' ', '')),
  )
})
function toggle(id: string, event: Event) {
  // Until the parent accepts the request, keep the same checkmark as its list.
  const input = event.target as HTMLInputElement
  input.checked = props.choice.includes(id)
  const next = props.choice.includes(id) ? props.choice.filter((k) => k !== id) : [...props.choice, id]
  if (next.length <= 8) emit('change', next)
}
</script>
<template>
  <div class="picker">
    <div class="line">
      <small>{{ choice.length }} / 8 sélectionnées</small>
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
      v-if="keys.length > 5"
      type="search"
      class="field"
      placeholder="Nom ou identifiant"
      aria-label="Rechercher une clé"
      autocomplete="off"
      spellcheck="false"
      v-model="term"
      @input="limit = 36"
    />
    <div v-if="choice.length && keys.length > 5" class="picked" aria-label="Clés sélectionnées">
      <button
        v-for="id in choice"
        type="button"
        :disabled="disabled"
        :key="id"
        :aria-label="'Désélectionner ' + shortId(id)"
        @click="
          emit(
            'change',
            choice.filter((k) => k !== id),
          )
        "
      >
        <KeyBadge :fingerprint="id" dot /><span
          >{{ keys.find((k) => k.id === id)?.name }} · {{ shortId(id) }}</span
        ><Icon name="X" :size="14" />
      </button>
    </div>
    <div class="options">
      <label v-for="k in matches.slice(0, limit)" :key="k.id" :class="{ checked: choice.includes(k.id) }">
        <input
          type="checkbox"
          :checked="choice.includes(k.id)"
          :disabled="disabled || (!choice.includes(k.id) && choice.length >= 8)"
          @change="toggle(k.id, $event)"
          :aria-label="k.name + ' · ' + shortId(k.id)"
        />
        <KeyBadge :fingerprint="k.id" :size="34" />
        <span class="grow"
          ><b dir="auto" :title="k.name">{{ k.name }}</b
          ><small>{{ k.bytes }} o · {{ shortId(k.id) }}</small></span
        >
        <span
          v-if="!k.covered"
          class="warning"
          title="Sans sauvegarde vérifiée"
          aria-label="Sans sauvegarde vérifiée"
          ><Icon name="CircleAlert" :size="15"
        /></span>
      </label>
      <small v-if="!matches.length">Aucune clé correspondante.</small>
      <button type="button" class="text-button" v-if="matches.length > limit" @click="limit += 36">
        Afficher plus
      </button>
    </div>
    <small v-if="choice.length > 1" class="rule"
      >Les {{ choice.length }} clés seront toutes nécessaires.</small
    >
    <small v-else-if="choice.length === 0" class="rule">Cochez les clés à utiliser.</small>
  </div>
</template>
<style scoped>
.picked {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 8px;
  max-height: 106px;
  overflow: auto;
}
.picked button {
  font-size: 12px;
  padding: 4px 8px;
  background: #1a304a;
  border-radius: 8px;
  color: #ceebff;
  display: flex;
  gap: 6px;
  align-items: center;
  min-height: 30px;
}
.picked span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
}
.picked svg {
  flex-shrink: 0;
}
.picker .line button {
  font-size: 12px;
  min-height: 32px;
  padding: 0 3px;
}
input[type='search'] {
  width: 100%;
  margin-bottom: 8px;
  min-height: 36px;
  font-size: 13px;
}
.options {
  display: grid;
  gap: 5px;
  max-height: 210px;
  overflow: auto;
  padding: 3px;
  margin: 0 -3px;
}
label {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  padding: 9px;
  border: 1px solid var(--line);
  border-radius: 13px;
  background: #0a1422a8;
  cursor: pointer;
  margin: 0;
}
label:hover {
  background: #1b2e46;
}
label.checked {
  border-color: #68bafa6b;
  background: #19304a;
}
label:has(input:disabled) {
  cursor: default;
}
input[type='checkbox'] {
  accent-color: #7fcaff;
  margin: 0;
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}
b,
small {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
b {
  font-size: 14px;
}
label small {
  font-size: 11.5px;
  line-height: 1.55;
}
.rule {
  margin-top: 7px;
  white-space: normal;
  color: #b8cce5;
}
</style>
