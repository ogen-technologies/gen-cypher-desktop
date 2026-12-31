<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from 'vue'
import Icon from './Icon.vue'
import KeyBadge from './KeyBadge.vue'
import { badgeTone, palette, type BadgeTarget } from './badgeColors'
import { ringCode, shortId, type BadgeColor } from './bridge'

const props = defineProps<{ target: BadgeTarget; temporary: boolean }>()
const emit = defineEmits<{ apply: [value: BadgeColor]; close: [] }>()
const dialog = ref<HTMLDialogElement>()
const draft = ref<BadgeColor>(props.target.color)
const ring = computed(() => props.target.kind === 'ring')
const automatic = computed(() => palette[badgeTone(props.target.id, ring.value)])
const preview = computed(() => palette[badgeTone(props.target.id, ring.value, draft.value)].name)
onMounted(() => {
  dialog.value?.showModal()
  dialog.value?.querySelector<HTMLInputElement>('input:checked')?.focus()
})
onBeforeUnmount(() => dialog.value?.close())
function apply() {
  if (draft.value !== props.target.color) emit('apply', draft.value)
}
</script>

<template>
  <dialog
    ref="dialog"
    class="app-dialog badge-color-dialog"
    aria-labelledby="color-title"
    aria-describedby="color-help"
    @cancel.prevent="emit('close')"
  >
    <form class="dialog-content" @submit.prevent="apply">
      <button type="button" class="icon-button dialog-close" aria-label="Fermer" @click="emit('close')">
        <Icon name="X" />
      </button>
      <h2 id="color-title">{{ ring ? 'Couleur du trousseau' : 'Couleur de la clé' }}</h2>
      <div class="preview">
        <KeyBadge :ring="ring" :fingerprint="target.id" :color="draft" :size="58" />
        <div>
          <b dir="auto">{{ target.name }}</b>
          <code v-if="!ring || !temporary">{{ ring ? ringCode(target.id) : shortId(target.id) }}</code>
        </div>
        <span>{{ preview }}</span>
      </div>
      <fieldset aria-label="Couleur de l’icône">
        <label v-for="(tone, color) in palette" :key="color">
          <input v-model="draft" type="radio" name="color" :value="color" />
          <svg width="26" height="26" viewBox="0 0 28 28" aria-hidden="true">
            <circle cx="14" cy="14" r="12" :fill="tone.shades[2]" :stroke="tone.shades[1]" />
            <path
              v-if="draft === color"
              d="m8.6 14 3.6 3.6 7.3-7.3"
              stroke="#0a1525"
              fill="none"
              stroke-width="2.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
          {{ tone.name }}
        </label>
        <label class="automatic">
          <input v-model="draft" type="radio" name="color" value="auto" />
          <KeyBadge :ring="ring" :fingerprint="target.id" color="auto" dot />
          Automatique <small>{{ automatic.name }}</small>
          <Icon v-if="draft === 'auto'" name="Check" :size="17" />
        </label>
      </fieldset>
      <p class="dialog-description" id="color-help">
        {{
          temporary
            ? 'Cette couleur disparaîtra à la fermeture de la session.'
            : ring
              ? 'La couleur est visible même lorsque le trousseau est verrouillé. Elle reste sur cet appareil.'
              : 'Cette couleur s’applique aussi dans l’Atelier. Elle reste sur cet appareil et ne figure pas dans les exports.'
        }}
      </p>
      <div class="dialog-actions">
        <button class="small-button" type="button" @click="emit('close')">Annuler</button>
        <button class="primary-button" :disabled="draft === target.color">Appliquer</button>
      </div>
    </form>
  </dialog>
</template>

<style lang="scss">
.badge-color-dialog {
  h2 {
    margin-right: 28px;
  }
  .preview {
    display: flex;
    align-items: center;
    gap: 12px;
    background: #0c1829;
    border: 1px solid var(--line);
    border-radius: 18px;
    padding: 13px;
    margin: 20px 0;
    div {
      flex: 1;
      min-width: 0;
    }
    b {
      display: block;
      overflow-wrap: anywhere;
      line-height: 1.3;
    }
    code {
      font:
        12px/1.5 ui-monospace,
        monospace;
      color: #b7cde5;
    }
    span {
      font-size: 13px;
      color: var(--muted);
    }
  }
  fieldset {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    margin: 0;
    padding: 0;
    min-width: 0;
    border: none;
    label {
      position: relative;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 6px;
      padding: 11px 0 9px;
      margin: 0;
      cursor: pointer;
      border-radius: 13px;
      font-size: 13px;
      border: 1px solid var(--line);
      color: #ccdcf3;
      &:hover {
        background: var(--color-hover);
      }
      &:has(:checked) {
        background: #7bc5ff15;
        border-color: var(--color-accent);
        color: var(--fg);
      }
      &:has(:focus-visible) {
        outline: 2px solid var(--color-accent);
        outline-offset: 2px;
      }
    }
    input {
      position: absolute;
      inset: 0;
      margin: 0;
      width: 100%;
      height: 100%;
      cursor: pointer;
      opacity: 0;
    }
    .automatic {
      grid-column: 1 / -1;
      flex-direction: row;
      justify-content: flex-start;
      padding: 11px 14px;
      gap: 10px;
      font-size: 14px;
      small {
        margin-right: auto;
      }
    }
  }
  .dialog-actions {
    margin-top: 20px;
  }
  @media (max-width: 400px) {
    fieldset {
      gap: 6px;
    }
    fieldset label {
      font-size: 12px;
    }
    .preview span {
      display: none;
    }
  }
}
</style>
