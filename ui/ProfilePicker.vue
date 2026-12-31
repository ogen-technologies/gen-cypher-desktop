<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import Icon from './Icon.vue'
import ProfileBadge from './ProfileBadge.vue'

const props = defineProps<{ ids: string[]; busy: boolean; organizing: number }>()
const emit = defineEmits<{
  close: []
  create: []
  restore: []
  open: [id: string]
  remove: [ids: string[]]
}>()
const picker = ref<HTMLDialogElement>()
const filter = ref('')
const visible = computed(() => {
  const term = filter.value.replace(/[\s-]/g, '').toUpperCase()
  return props.ids.filter((id) => id.toUpperCase().startsWith(term))
})
const managing = ref(false)
const selected = ref<string[]>([])
const manageButton = ref<HTMLButtonElement>()
const toggleAll = ref<HTMLInputElement>()
const all = computed(() => visible.value.length > 0 && selected.value.length === visible.value.length)
const canRemove = computed(
  () =>
    managing.value &&
    !props.busy &&
    selected.value.length > 0 &&
    selected.value.length <= 128 &&
    selected.value.every((id) => visible.value.includes(id)),
)
const codes = computed(() => {
  const short = props.ids.map((id) => id.slice(0, 8))
  return new Map(
    props.ids.map((id, i) => [
      id,
      (short.indexOf(short[i]) === short.lastIndexOf(short[i]) ? short[i] : id).toUpperCase(),
    ]),
  )
})
async function manage(value: boolean) {
  if (props.busy) return
  selected.value = []
  managing.value = value
  await nextTick()
  if (value) toggleAll.value?.focus()
  else manageButton.value?.focus()
}
function cancel() {
  if (managing.value) void manage(false)
  else emit('close')
}
function remove() {
  if (canRemove.value) emit('remove', [...selected.value])
}
// A search or a refreshed list must never leave a hidden deletion selected.
watch(
  [filter, () => props.ids],
  () => {
    selected.value = []
  },
  { flush: 'sync' },
)
// Mount only while open. The sidebar can be hidden on compact screens.
onMounted(() => picker.value?.showModal())
onBeforeUnmount(() => picker.value?.close())
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="picker"
      class="app-dialog profile-picker"
      aria-labelledby="picker-title"
      aria-describedby="picker-help"
      @cancel.prevent="cancel"
    >
      <div class="dialog-content">
        <button type="button" class="icon-button dialog-close" aria-label="Fermer" @click="emit('close')">
          <Icon name="X" />
        </button>
        <h2 id="picker-title">
          <ProfileBadge :size="36" />{{ managing ? 'Supprimer des profils' : 'Profils' }}
        </h2>
        <p v-if="managing" id="picker-help" class="dialog-description">
          Sélectionnez les profils verrouillés à supprimer. Une confirmation sera demandée avant de retirer
          leur classement de cet ordinateur.
        </p>
        <p v-else id="picker-help" class="dialog-description">
          {{
            ids.length
              ? 'Choisissez un code puis tracez votre schéma. Les noms restent masqués avant ouverture.'
              : 'Un profil protège par schéma vos groupes de fichiers et leurs associations de clés. Les trousseaux s’ouvrent séparément.'
          }}
        </p>
        <div v-if="organizing && !managing" class="selection-hint">
          <Icon name="folder" :size="17" />
          {{
            organizing === 1
              ? '1 fichier à organiser après ouverture'
              : organizing + ' fichiers à organiser après ouverture'
          }}
        </div>
        <template v-if="ids.length">
          <input
            v-if="ids.length > 6"
            v-model="filter"
            class="field"
            type="search"
            maxlength="32"
            aria-label="Filtrer par code de profil"
            placeholder="Rechercher un code de profil"
            autocomplete="off"
            spellcheck="false"
          />
          <label v-if="managing" class="select-visible">
            <input
              ref="toggleAll"
              type="checkbox"
              :checked="all"
              :indeterminate="!!selected.length && !all"
              :disabled="busy || !visible.length || visible.length > 128"
              @change="selected = all ? [] : [...visible]"
            />
            {{ filter ? 'Sélectionner les résultats' : 'Tout sélectionner' }}
          </label>
          <div class="profile-options" role="group" aria-label="Profils locaux">
            <template v-for="id in visible" :key="id">
              <component
                :is="managing ? 'label' : 'button'"
                class="profile-row"
                :class="{ checked: managing && selected.includes(id) }"
                :type="managing ? undefined : 'button'"
                :disabled="busy"
                @click="!managing && emit('open', id)"
              >
                <ProfileBadge :id="id" />
                <span>
                  <b
                    >Profil · <code>{{ codes.get(id) }}</code></b
                  >
                  <small><Icon name="LockKeyhole" :size="13" />Verrouillé</small>
                </span>
                <input
                  v-if="managing"
                  v-model="selected"
                  type="checkbox"
                  :value="id"
                  :aria-label="'Sélectionner le profil ' + codes.get(id)"
                  :disabled="busy || (selected.length >= 128 && !selected.includes(id))"
                />
                <span v-else class="open-cue">Ouvrir <Icon name="ArrowRight" :size="16" /></span>
              </component>
            </template>
            <p v-if="!visible.length" role="status">Aucun profil ne correspond à ce code.</p>
          </div>
        </template>
        <template v-if="managing">
          <p class="preserved">
            <Icon name="ShieldCheck" :size="18" />Vos fichiers, trousseaux et sauvegardes resteront intacts.
          </p>
          <div class="dialog-actions">
            <button type="button" class="small-button" :disabled="busy" @click="manage(false)">
              Annuler
            </button>
            <button type="button" class="small-button remove" :disabled="!canRemove" @click="remove">
              <Icon name="Trash2" :size="16" />Supprimer ({{ selected.length }})…
            </button>
          </div>
        </template>
        <template v-else>
          <div class="dialog-actions">
            <button
              type="button"
              class="small-button"
              @click="emit('restore')"
              :disabled="busy"
              aria-describedby="restore-help"
            >
              <Icon name="upload" :size="17" />Restaurer
            </button>
            <button
              type="button"
              :class="ids.length ? 'small-button' : 'primary-button'"
              :disabled="busy"
              @click="emit('create')"
            >
              <Icon name="Plus" :size="17" />Créer un profil
            </button>
          </div>
          <p id="restore-help">
            Utilisez le schéma de l’export <code>.kprofile</code>, ou le mot de passe des anciennes
            sauvegardes. Récupérez les documents et les clés séparément.
          </p>
          <button
            v-if="ids.length"
            type="button"
            ref="manageButton"
            class="text-button manage"
            :disabled="busy"
            @click="manage(true)"
          >
            <Icon name="Trash2" :size="15" />Supprimer des profils…
          </button>
        </template>
      </div>
    </dialog>
  </Teleport>
</template>

<style lang="scss" scoped>
.profile-picker {
  width: min(500px, 94vw);
  h2 {
    gap: 12px;
    padding-right: 30px;
    font-size: 20px;
  }
  input[type='search'] {
    margin-top: 16px;
    min-height: 42px;
    font-size: 14px;
  }
  code {
    overflow-wrap: anywhere;
    color: #c4dcff;
    font:
      13px ui-monospace,
      monospace;
  }
}
.selection-hint {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 14px;
  padding: 10px 12px;
  border-radius: 12px;
  font-size: 13px;
  background: #76c1ff12;
  color: #b7dfff;
}
.profile-options {
  display: grid;
  gap: 8px;
  margin: 15px -5px 0;
  padding: 5px;
  max-height: min(39vh, 336px);
  overflow: auto;
  overscroll-behavior: contain;
  .profile-row {
    cursor: pointer;
    width: 100%;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    padding: 12px;
    border-radius: 15px;
    background: #0c192a;
    border: 1px solid #9dbbe63d;
    &.checked {
      background: #422533;
      border-color: #fa9fae99;
    }
    &:enabled:hover,
    &:is(label):hover {
      background: #192f49;
      border-color: #84beff99;
    }
  }
  .profile-row > span:not(.open-cue) {
    min-width: 0;
    flex: 1;
  }
  small {
    display: flex;
    align-items: center;
    gap: 6px;
    color: #b6c6df;
    margin-top: 2px;
  }
  @media (max-width: 465px) {
    .profile-row {
      gap: 8px;
      padding: 10px;
    }
    .open-cue {
      min-height: 36px;
      padding: 0 12px;
    }
    .open-cue svg {
      display: none;
    }
    .profile-row b {
      display: grid;
      font-size: 13px;
    }
  }
  > p {
    text-align: center;
    font-size: 14px;
    padding: 12px;
  }
}
.dialog-actions {
  margin-top: 19px;
  button {
    flex: 1 1 auto;
  }
}
.manage {
  margin: 12px auto 0;
  color: #ffc0c4;
  font-size: 13px;
}
.select-visible,
.preserved {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-top: 15px;
  font-size: 13px;
  line-height: 1.5;
}
.select-visible {
  cursor: pointer;
  padding-left: 5px;
  + .profile-options {
    margin-top: 6px;
  }
}
.preserved {
  color: #bbd5e7;
  svg {
    flex: none;
    color: #92dec8;
  }
}
.dialog-actions .remove {
  background: #a3324a;
  border-color: #e8768896;
  color: white;
  &:enabled:hover {
    background: #ba3a54;
  }
}
#restore-help {
  font-size: 12.5px;
  margin-top: 14px;
}
</style>
