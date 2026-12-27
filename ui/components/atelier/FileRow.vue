<script setup lang="ts">
import { bytes } from '../../bridge'
import type { WorkFile, WorkState } from '../../bridge'
import Icon from '../../Icon.vue'
import KeyBadge from '../../KeyBadge.vue'
defineProps<{
  f: WorkFile
  selected: boolean
  disabled: boolean
  group: string
  ids: string[]
  status: string
  match?: WorkState['matches'][string]
  result?: string
}>()
defineEmits<{ toggle: []; inspect: []; remove: []; relink: [] }>()
</script>
<template>
  <div class="entry" :class="{ marked: selected }">
    <label class="filelabel">
      <input
        type="checkbox"
        :aria-label="'Sélectionner ' + f.name"
        :checked="selected"
        :disabled="disabled"
        @change="$emit('toggle')"
      />
      <Icon :name="f.encrypted ? 'LockKeyhole' : 'File'" :size="18" />
      <span class="grow"
        ><b dir="auto" :title="f.name">{{ f.name }}</b>
        <small :title="group">{{ group }} · {{ bytes(f.size) }}</small>
      </span>
    </label>
    <button
      class="tags"
      :class="{
        ok: match?.state === 'ready',
        attention: f.linked === false || ['missing', 'error'].includes(match?.state || ''),
      }"
      :aria-label="'Clés de ' + f.name + ' · ' + status"
      :disabled="disabled"
      @click="$emit('inspect')"
    >
      <span v-if="ids.length" class="dots"
        ><KeyBadge v-for="k in ids.slice(0, 4)" :key="k" :fingerprint="k" dot /><small v-if="ids.length > 4"
          >+{{ ids.length - 4 }}</small
        ></span
      >
      <Icon v-else name="KeyRound" :size="14" />
      {{ status }}
    </button>
    <button
      v-if="f.group !== undefined"
      class="icon-button"
      :aria-label="'Relier ' + f.name"
      :disabled="disabled || (!!f.recovery && f.recovery.state !== 'unavailable')"
      :title="f.recovery ? 'Relier la copie chiffrée déplacée' : 'Relier ce fichier'"
      @click="$emit('relink')"
    >
      <Icon name="link" :size="16" />
    </button>
    <button
      v-else
      class="icon-button"
      :aria-label="'Retirer ' + f.name"
      :disabled="disabled"
      @click="$emit('remove')"
    >
      <Icon name="X" :size="16" />
    </button>
    <small v-if="result || match?.state === 'error'" class="result">{{
      match?.state === 'error' ? match.detail : result
    }}</small>
  </div>
</template>
