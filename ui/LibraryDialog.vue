<script setup lang="ts">
import { ref, computed, nextTick, onBeforeUnmount, watch } from 'vue'
import { bytes, type State, type useEngine } from './bridge'
import Icon from './Icon.vue'
import ProfileBadge from './ProfileBadge.vue'

const props = defineProps<{
  state: State
  send: ReturnType<typeof useEngine>['send']
  section: string
  busy: boolean
}>()
const titles = {
  profileNew: 'Créer un profil',
  profileRename: 'Paramètres du profil',
  profileBackup: 'Exporter le profil',
  groupNew: 'Créer un groupe',
  groupRename: 'Gérer le groupe',
  librarySave: 'Organiser la sélection',
  libraryMove: 'Déplacer vers un groupe',
}
type Mode = keyof typeof titles
const modal = ref<HTMLDialogElement>()
const nameInput = ref<HTMLInputElement>()
const mode = ref<Mode>()
const name = ref('')
const initialName = ref('')
const destination = ref('')
const files = ref<string[]>([])
const ids = ref<string[]>([])
const profile = computed(() => props.state.profile)
const chooseGroup = computed(() => mode.value === 'librarySave' || mode.value === 'libraryMove')
const rename = computed(() => mode.value === 'profileRename' || mode.value === 'groupRename')
const needsName = computed(
  () => mode.value !== 'profileBackup' && (!chooseGroup.value || destination.value === '+'),
)
const dirty = computed(() => name.value.trim() !== initialName.value)
const choices = computed(() => {
  const available = new Set(files.value)
  return [...props.state.files, ...(profile.value?.files ?? [])].filter((f) => available.has(f.id))
})
const allowed = computed(
  () =>
    !!mode.value &&
    !props.busy &&
    (!needsName.value || !!name.value.trim()) &&
    (!rename.value || dirty.value) &&
    (!chooseGroup.value || ids.value.length > 0) &&
    (mode.value !== 'librarySave' || choices.value.length === files.value.length),
)
const confirm = computed(() => {
  switch (mode.value) {
    case 'profileNew':
      return 'Définir le schéma'
    case 'profileBackup':
      return 'Exporter le classement'
    case 'groupNew':
      return 'Créer'
    case 'libraryMove':
      return 'Déplacer'
    default:
      return 'Enregistrer'
  }
})
// A lock can arrive between mounting a teleported dialog and showModal().
let generation = 0
function close() {
  generation++
  modal.value?.close()
  mode.value = undefined
  files.value = []
  ids.value = []
  name.value = ''
  initialName.value = ''
  destination.value = ''
}
async function open(which: Mode, initial = '', selection: string[] = []) {
  const available = which === 'profileNew' ? !profile.value : !!profile.value
  if (props.busy || mode.value || !available) return
  const token = ++generation
  mode.value = which
  name.value = initial
  initialName.value = initial
  destination.value = props.section === '*' ? '' : props.section
  files.value = [...selection]
  ids.value = [...selection]
  await nextTick()
  if (token !== generation) return
  if (props.busy) return close()
  modal.value?.showModal()
  nameInput.value?.focus()
}
function remove() {
  if (props.busy || dirty.value) return
  if (mode.value === 'profileRename') props.send({ op: 'profileRemove' })
  if (mode.value === 'groupRename') props.send({ op: 'groupRemove', id: props.section })
  close()
}
function manageProfile(op: 'profileBackup' | 'profilePattern') {
  if (props.busy || mode.value !== 'profileRename' || dirty.value) return
  if (op === 'profileBackup') {
    mode.value = op
    return
  }
  close()
  props.send({ op })
}
function reviewTemporary() {
  if (props.busy || mode.value !== 'profileBackup') return
  mode.value = 'librarySave'
  files.value = props.state.files.map((f) => f.id)
  ids.value = [...files.value]
  destination.value = ''
  name.value = ''
}
function submit() {
  if (!allowed.value || !mode.value) return
  const op = mode.value
  const id =
    op === 'groupRename'
      ? props.section
      : chooseGroup.value && destination.value !== '+'
        ? destination.value
        : ''
  const label = needsName.value ? name.value.trim() : ''
  if (op === 'profileBackup') props.send({ op })
  else if (op === 'librarySave') props.send({ op, id, name: label, ids: [...ids.value] })
  else if (op === 'libraryMove') props.send({ op, id, ids: [...ids.value] })
  else if (op === 'groupRename') props.send({ op, id, name: label })
  else props.send({ op, name: label })
  close()
}
watch([() => profile.value?.id, () => props.state.work.epoch, () => props.section], close, { flush: 'sync' })
onBeforeUnmount(close)
defineExpose({ open, close })
</script>
<template>
  <Teleport to="body">
    <dialog
      v-if="mode"
      class="app-dialog library-dialog"
      ref="modal"
      aria-labelledby="library-title"
      @cancel.prevent="close"
    >
      <div class="dialog-content">
        <button class="icon-button dialog-close" aria-label="Fermer" type="button" @click="close">
          <Icon name="X" />
        </button>
        <div class="title-row">
          <ProfileBadge v-if="mode.startsWith('profile')" :id="profile?.id" :size="42" />
          <span v-else class="folder"><Icon name="folder" :size="22" /></span>
          <div>
            <h2 id="library-title">{{ titles[mode] }}</h2>
            <small v-if="mode === 'profileRename' && profile">
              Profil ouvert · <code>{{ profile.id.slice(0, 8).toUpperCase() }}</code>
            </small>
            <small v-else-if="profile" dir="auto">{{ profile.name }}</small>
          </div>
        </div>

        <p v-if="mode === 'profileNew'" class="dialog-description">
          Après création, repérez le code du profil. Son nom sera masqué au verrouillage. L’ouverture
          nécessite votre schéma et le trousseau de connexion Linux.
        </p>
        <div v-else-if="mode === 'profileBackup' && profile" class="export-review">
          <p>
            <b
              >{{ profile.files.length }}
              {{ profile.files.length > 1 ? 'fichiers enregistrés' : 'fichier enregistré' }} ·
              {{ profile.groups.length }} groupe{{ profile.groups.length > 1 ? 's' : '' }}</b
            >
            Le fichier <code>.kprofile</code> conserve le classement et les associations de clés. Les
            documents, leurs chemins et les clés secrètes sont exclus.
          </p>
          <div v-if="state.files.length" class="unsaved">
            <b
              >{{ state.files.length }}
              {{ state.files.length === 1 ? 'fichier temporaire exclu' : 'fichiers temporaires exclus' }}</b
            >
            <span>{{
              profile.files.length
                ? 'Seules les références déjà classées seront exportées.'
                : 'Cet export ne contiendra aucune référence de fichier.'
            }}</span>
            <button type="button" class="small-button" :disabled="busy" @click="reviewTemporary">
              <Icon name="folder" :size="16" />Organiser d’abord
            </button>
          </div>
          <p>
            <b><Icon name="pattern" :size="17" />Schéma de sauvegarde</b>Ce schéma est le seul secret de
            l’export portable. Choisissez un tracé long et différent de celui du profil local.
          </p>
        </div>
        <p v-else-if="mode === 'librarySave'" class="dialog-description">
          Les références cochées seront enregistrées dans le profil et visibles après réouverture. Les
          documents restent à leur emplacement, sans changement de chiffrement.
        </p>
        <p v-else-if="mode === 'libraryMove'" class="dialog-description">
          {{ ids.length === 1 ? '1 fichier à classer.' : ids.length + ' fichiers à classer.' }}
          Seul le classement dans le profil changera.
        </p>
        <p v-else-if="mode === 'groupNew'" class="dialog-description">
          Le groupe sera enregistré dans le profil ouvert.
        </p>

        <form @submit.prevent="submit">
          <template v-if="mode === 'librarySave'">
            <div class="selection-line">
              <small aria-live="polite">{{ ids.length }} sur {{ choices.length }} à enregistrer</small>
              <button
                v-if="choices.length > 1"
                type="button"
                class="text-button"
                :disabled="busy"
                @click="ids = ids.length === choices.length ? [] : [...files]"
              >
                {{ ids.length === choices.length ? 'Tout désélectionner' : 'Tout sélectionner' }}
              </button>
            </div>
            <div class="options" role="group" aria-label="Fichiers à enregistrer">
              <label v-for="file in choices" :key="file.id">
                <input type="checkbox" v-model="ids" :value="file.id" :disabled="busy" />
                <span>
                  <b dir="auto">{{ file.name }}</b>
                  <small>{{ file.encrypted ? 'Chiffré' : 'En clair' }} · {{ bytes(file.size) }}</small>
                </span>
              </label>
            </div>
          </template>
          <label v-if="chooseGroup" class="field-label"
            >Groupe
            <select class="field" v-model="destination" :disabled="busy">
              <option value="">Sans groupe</option>
              <option v-for="g in profile?.groups" :key="g.id" :value="g.id">{{ g.name }}</option>
              <option v-if="mode === 'librarySave'" value="+">＋ Nouveau groupe</option>
            </select>
          </label>
          <label v-if="needsName" class="field-label"
            >{{ mode.startsWith('profile') ? 'Nom du profil' : 'Nom du groupe' }}
            <input
              ref="nameInput"
              required
              maxlength="64"
              class="field"
              v-model="name"
              autocomplete="off"
              spellcheck="false"
              :disabled="busy"
              dir="auto"
            />
          </label>
          <div class="dialog-actions">
            <button type="button" class="small-button" @click="close">Annuler</button>
            <button class="primary-button" :disabled="!allowed">{{ confirm }}</button>
          </div>
        </form>

        <div v-if="mode === 'profileRename'" class="profile-tools">
          <div class="dialog-actions">
            <button
              type="button"
              class="small-button"
              :disabled="busy || dirty"
              @click="manageProfile('profileBackup')"
            >
              <Icon name="Download" :size="16" />Exporter le profil
            </button>
            <button
              type="button"
              class="small-button"
              :disabled="busy || dirty"
              @click="manageProfile('profilePattern')"
            >
              <Icon name="pattern" :size="16" />Changer le schéma
            </button>
          </div>
          <p>
            Le fichier <code>.kprofile</code> conserve le classement et les noms. Sauvegardez les documents et
            les clés séparément.
          </p>
        </div>
        <div v-if="mode === 'profileRename'" class="settings-note">
          <Icon name="Info" :size="16" />
          <span>
            Pour changer de profil, verrouillez l’application.
            <template v-if="state.ring?.id === 'temp'">Exportez d’abord vos clés temporaires.</template>
            <template v-else-if="state.ring">Le trousseau sera aussi fermé.</template>
          </span>
        </div>
        <details v-if="rename && !dirty" class="removal">
          <summary>
            <Icon name="Trash2" :size="16" />{{
              mode === 'profileRename' ? 'Suppression du profil' : 'Retrait du groupe'
            }}
            <Icon name="ChevronDown" :size="16" />
          </summary>
          <template v-if="mode === 'profileRename'">
            <p>
              Sans sauvegarde, le classement sera perdu. Les documents et les clés resteront intacts. Le
              schéma actuel sera demandé.
            </p>
            <div class="dialog-actions">
              <button class="small-button remove" :disabled="busy" @click="remove">
                Supprimer ce profil
              </button>
            </div>
          </template>
          <template v-else>
            <p>Les documents du groupe resteront accessibles dans « Sans groupe ».</p>
            <div class="dialog-actions">
              <button class="small-button remove" :disabled="busy" @click="remove">Retirer le groupe</button>
            </div>
          </template>
        </details>
        <p v-else-if="rename" class="removal">
          Enregistrez ou annulez le changement de nom avant toute autre action.
        </p>
      </div>
    </dialog>
  </Teleport>
</template>
<style lang="scss" scoped>
.library-dialog {
  width: min(476px, 94vw);
  overflow-wrap: anywhere;
  .export-review {
    margin: 18px 0;
    display: grid;
    gap: 14px;
    font-size: 14px;
    line-height: 1.55;
    color: #c0d0e5;
    b {
      display: flex;
      align-items: center;
      gap: 7px;
      margin-bottom: 3px;
      color: var(--fg);
    }
    .unsaved {
      padding: 13px;
      border: 1px solid #97754580;
      border-radius: 12px;
      background: #32281d;
      color: #ffdda5;
    }
    .unsaved b {
      color: #ffd695;
    }
    button {
      display: flex;
      margin-top: 9px;
      min-height: 36px;
      font-size: 13px;
      background: #523d22;
      color: #ffe4b2;
    }
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 32px;
    > div {
      min-width: 0;
    }
    h2 {
      font-size: 18px;
    }
    small {
      display: block;
      margin-top: 2px;
      color: #b6c8de;
    }
  }
  .folder {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 13px;
    background: #87c6ff15;
    color: #98cfff;
  }
  .field-label {
    display: grid;
    gap: 7px;
    margin-top: 18px;
    grid-template-columns: minmax(0, 1fr);
    color: #c7d7eb;
    font-weight: 560;
  }
  .field {
    min-width: 0;
    margin: 0;
    min-height: 46px;
    font-weight: 450;
    color: var(--fg);
  }
  select {
    display: block;
  }
  option {
    background: #121f32;
  }
  .dialog-actions {
    margin-top: 20px;
    button {
      min-width: 0;
    }
  }
}
.selection-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  margin: 14px 0 7px;
  small {
    color: #d3e7ff;
  }
  .text-button {
    font-size: 13px;
    min-height: 34px;
  }
}
.options {
  max-height: min(24vh, 220px);
  overflow: auto;
  background: #08121f91;
  border: 1px solid var(--line);
  border-radius: 13px;
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    margin: 0;
    cursor: pointer;
    + label {
      border-top: 1px solid var(--line);
    }
    &:hover {
      background: var(--color-hover);
    }
  }
  b {
    display: block;
  }
  input {
    width: 17px;
    height: 17px;
    accent-color: var(--color-accent);
    margin: 0;
    flex: none;
  }
}
.profile-tools,
.settings-note {
  color: #b9c9dd;
  font-size: 13px;
  margin-top: 20px;
}
.profile-tools {
  border-top: 1px solid var(--line);
  button {
    flex: 1 1 auto;
    padding: 0 10px;
    font-size: 13px;
  }
  p {
    margin-top: 10px;
  }
}
.settings-note {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  svg {
    margin-top: 2px;
  }
}
.removal {
  margin-top: 20px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
  font-size: 13px;
  summary {
    display: flex;
    align-items: center;
    gap: 9px;
    color: #fbb59e;
    cursor: pointer;
    border-radius: 8px;
    padding: 6px 0;
    list-style: none;
    svg:last-child {
      margin-left: auto;
    }
    &::-webkit-details-marker {
      display: none;
    }
  }
  &[open] summary svg:last-child {
    transform: rotate(180deg);
  }
  p {
    margin-top: 9px;
    color: #d6c6c5;
    font-size: 13px;
  }
  .dialog-actions {
    button {
      font-size: 13px;
    }
    .remove {
      color: var(--color-danger);
      background: #ff836813;
      border-color: #ff836850;
    }
    .remove:hover:enabled {
      color: #ffddcf;
      background: #ff836825;
    }
  }
}
</style>
