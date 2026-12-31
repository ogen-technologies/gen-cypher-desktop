<script setup lang="ts">
import { ref, onBeforeUnmount } from 'vue'
import type { Key } from '../../bridge'
import Icon from '../../Icon.vue'
import KeyPicker from '../../KeyPicker.vue'

const props = defineProps<{ keys: Key[]; choice: string[]; several: boolean; disabled: boolean }>()
const emit = defineEmits<{ apply: [ids: string[]] }>()
const dialog = ref<HTMLDialogElement>()
const draft = ref<string[] | null>(null)
function show() {
  if (!dialog.value || props.disabled) return
  draft.value = [...props.choice]
  dialog.value.showModal()
}
function apply() {
  if (props.disabled || !draft.value) return
  emit('apply', draft.value)
  dialog.value?.close()
}
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <button
    type="button"
    class="icon-button expand-keys"
    aria-haspopup="dialog"
    aria-label="Agrandir la liste des clés"
    :title="'Choisir parmi ' + keys.length + ' clés'"
    :disabled="disabled"
    @click="show"
  >
    <Icon name="expand" :size="17" />
  </button>
  <dialog
    ref="dialog"
    class="app-dialog batch-keys"
    aria-label="Sélection des clés du lot"
    @close="draft = null"
  >
    <div v-if="draft" class="dialog-content">
      <h2>Clés du lot</h2>
      <button class="icon-button dialog-close" aria-label="Fermer" @click="dialog?.close()">
        <Icon name="X" />
      </button>
      <p class="dialog-description">Le choix commun s’applique aux fichiers sans sélection personnalisée.</p>
      <KeyPicker
        expanded
        :keys="keys"
        :several="several"
        :choice="draft"
        :disabled="disabled"
        @change="draft = $event"
      />
      <div class="dialog-actions">
        <button class="small-button" @click="dialog?.close()">Annuler</button>
        <button class="primary-button" :disabled="disabled" @click="apply">Appliquer au lot</button>
      </div>
    </div>
  </dialog>
</template>
<style lang="scss">
.atelier {
  .expand-keys {
    margin-left: auto;
  }
  .app-dialog.batch-keys {
    width: min(660px, 94vw);
    text-align: left;
    .dialog-content {
      display: flex;
      flex-direction: column;
      max-height: 90vh;
    }
    .picker {
      display: flex;
      flex-direction: column;
      min-height: 180px;
      margin-top: 8px;
      > :not(.options) {
        flex-shrink: 0;
      }
      .options {
        max-height: 50vh;
        min-height: 85px;
      }
    }
    .dialog-actions {
      margin-top: 15px;
    }
  }
}
</style>
