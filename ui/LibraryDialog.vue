<script setup lang="ts">
import { ref, computed, nextTick } from 'vue'
import { bytes, type State, type useEngine } from './bridge'
import Icon from './Icon.vue'
const props = defineProps<{
  state: State
  send: ReturnType<typeof useEngine>['send']
  section: string
  busy: boolean
}>()
const titles = {
  profileNew: 'Créer un profil',
  profileRename: 'Paramètres du profil',
  groupNew: 'Créer un groupe',
  groupRename: 'Renommer le groupe',
  librarySave: 'Organiser la sélection',
  libraryMove: 'Déplacer vers un groupe',
  libraryLoad: 'Charger dans Fichiers',
}
type Mode = keyof typeof titles
const modal = ref<HTMLDialogElement>(),
  nameInput = ref<HTMLInputElement>()
const mode = ref<Mode>('profileNew')
const name = ref(''),
  destination = ref(''),
  ids = ref<string[]>([])
const chooseGroup = computed(() => mode.value === 'librarySave' || mode.value === 'libraryMove')
const needsName = computed(
  () => mode.value !== 'libraryLoad' && (!chooseGroup.value || destination.value === '+'),
)
const confirm = computed(
  () =>
    (
      ({
        profileNew: 'Définir le schéma',
        libraryLoad: 'Charger',
        libraryMove: 'Déplacer',
        groupNew: 'Créer',
      }) as Partial<Record<Mode, string>>
    )[mode.value] || 'Enregistrer',
)
function reset() {
  ids.value = []
  name.value = ''
}
function close() {
  modal.value?.close()
  reset()
}
function removeProfile() {
  close()
  props.send('profileRemove')
}
async function open(which: Mode, initial = '', selection: string[] = []) {
  mode.value = which
  name.value = initial
  destination.value = props.section === '*' ? '' : props.section
  ids.value = which === 'librarySave' ? props.state.files.map((f) => f.id) : [...selection]
  await nextTick()
  modal.value?.showModal()
  nameInput.value?.focus()
}
function submit() {
  if (props.busy || (needsName.value && !name.value.trim())) return
  const op = mode.value
  const id =
    op === 'groupRename'
      ? props.section
      : chooseGroup.value && destination.value !== '+'
        ? destination.value
        : ''
  props.send(
    op,
    id,
    needsName.value ? name.value.trim() : '',
    undefined,
    ids.value.length ? [...ids.value] : undefined,
  )
  close()
}
defineExpose({ open, close })
</script>
<template>
  <dialog class="app-dialog" ref="modal" aria-labelledby="library-title" @cancel="reset">
    <form class="dialog-content" @submit.prevent="submit">
      <button class="icon-button dialog-close" aria-label="Fermer" type="button" @click="close">
        <Icon name="X" />
      </button>
      <h2 id="library-title">{{ titles[mode] }}</h2>
      <p v-if="mode === 'profileNew'" class="dialog-description">
        Le nom sera masqué au verrouillage. Retenez le code du profil et choisissez un schéma long et
        difficile à deviner. Votre trousseau de connexion Linux sera également requis.
      </p>
      <p v-if="mode === 'libraryLoad'" class="dialog-description">
        Cette action remplace la sélection de travail actuelle. Les fichiers sur le disque et votre classement
        seront conservés.
      </p>
      <template v-if="mode === 'librarySave'">
        <p class="dialog-description">
          Sélectionnez les fichiers à référencer dans le profil « {{ state.profile?.name }} ». Ils resteront
          sur le disque, sans copie ni chiffrement supplémentaire.
        </p>
        <div class="options">
          <label v-for="file in state.files" :key="file.id">
            <input type="checkbox" v-model="ids" :value="file.id" />
            <span :title="file.name" dir="auto">{{ file.name }}</span>
            <small>{{ file.encrypted ? 'Chiffré' : 'En clair' }} · {{ bytes(file.size) }}</small>
          </label>
        </div>
      </template>
      <label v-if="chooseGroup"
        >Groupe
        <select class="field" v-model="destination">
          <option value="">Sans groupe</option>
          <option v-for="g in state.profile?.groups" :key="g.id" :value="g.id">{{ g.name }}</option>
          <option v-if="mode === 'librarySave'" value="+">＋ Nouveau groupe</option>
        </select>
      </label>
      <label v-if="needsName"
        >{{ mode.startsWith('profile') ? 'Nom du profil' : 'Nom du groupe' }}
        <input
          ref="nameInput"
          required
          maxlength="64"
          class="field"
          v-model="name"
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <button
        v-if="mode === 'profileRename'"
        type="button"
        class="text-button issueText"
        :disabled="busy"
        @click="removeProfile"
      >
        <Icon name="Trash2" :size="16" />Supprimer ce profil
      </button>
      <div class="dialog-actions">
        <button type="button" class="small-button" @click="close">Annuler</button>
        <button
          class="primary-button"
          :disabled="busy || (needsName && !name.trim()) || (mode === 'librarySave' && !ids.length)"
        >
          {{ confirm }}
        </button>
      </div>
    </form>
  </dialog>
</template>
<style scoped>
.options {
  max-height: 24vh;
  overflow: auto;
  margin: 0 0 20px;
}
.options label {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 0;
  margin: 0;
  border-bottom: 1px solid var(--line);
  cursor: pointer;
}
.options label span {
  flex: 1;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.options input {
  width: 16px;
  height: 16px;
  accent-color: var(--color-accent);
  margin: 0;
  flex: none;
}
.dialog-description {
  overflow-wrap: anywhere;
}
select.field {
  display: block;
  color: var(--fg);
  width: 100%;
  margin: 7px 0 18px;
  font-size: 14px;
}
option {
  background: #121f32;
}
.dialog-actions {
  flex-wrap: wrap;
}
</style>
