<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  bytes,
  needsBackup,
  shortId,
  type Op,
  type Progress,
  type State,
  type WorkFile,
  type useEngine,
} from './bridge'
import type { OpenRing, Key } from './bridge'
import Icon from './Icon.vue'
import { useGroupDrop } from './composables/useGroupDrop'
import { useBatch } from './composables/useBatch'
import { useFileSelection } from './composables/useFileSelection'
import FileList from './components/atelier/FileList.vue'
import { useKeySelection } from './composables/useKeySelection'
import KeyFilter from './components/atelier/KeyFilter.vue'
import WorkshopHelp from './components/atelier/WorkshopHelp.vue'
import BackupResult from './components/atelier/BackupResult.vue'
import BatchSummary from './components/atelier/BatchSummary.vue'
import BatchKeyDialog from './components/atelier/BatchKeyDialog.vue'
import BatchProgress from './components/atelier/BatchProgress.vue'
import SessionControls from './components/security/SessionControls.vue'
import RecoveryStatus from './components/security/RecoveryStatus.vue'
import DestinationPicker from './components/atelier/DestinationPicker.vue'
import FileArt from './FileArt.vue'
import ProfileNav from './ProfileNav.vue'
import KeyBadge from './KeyBadge.vue'
import KeyPicker from './KeyPicker.vue'

const props = defineProps<{
  state: State
  workshopKeys: Key[]
  opened: OpenRing[]
  temporaryRing?: OpenRing
  busy: Op | ''
  send: ReturnType<typeof useEngine>['send']
  progress: Progress | null
  activity: string
  active: boolean
}>()
const emit = defineEmits<{ rings: [target?: OpenRing]; catalog: []; create: []; security: [] }>()
const nav = ref<InstanceType<typeof ProfileNav>>()
const detail = ref<HTMLDialogElement>()
function copyText(file: WorkFile) {
  if (file.encrypted && !props.state.ring) emit('catalog')
  else props.send({ op: 'copyText', id: file.id })
}
const focus = ref('')
const dialogEpoch = ref(0)
const draft = ref<string[]>([])
const decrypt = ref(false)
const work = computed(() => props.state.work)
const ring = computed(() => props.state.ring)
const profile = computed(() => props.state.profile)
const files = computed(() => [...props.state.files, ...(profile.value?.files ?? [])])
const groupNames = computed(() => new Map(profile.value?.groups.map((g) => [g.id, g.name])))
const groupName = (f: WorkFile) =>
  f.group === undefined ? 'Temporaire' : (groupNames.value.get(f.group) ?? 'Sans groupe')
const item = computed(() => files.value.find((f) => f.id === focus.value))
const { keys, keyMap, label, choice, match, assigned, status } = useKeySelection(
  computed(() => props.workshopKeys),
  work,
)
const keyName = (id: string) => keyMap.value.get(id)?.name ?? shortId(id)
const {
  section,
  term,
  filter,
  checked,
  availableFilters,
  listed,
  selected,
  eligible,
  temporaryIds,
  storedIds,
  toggle,
  selectAll,
  changeSection,
  filterBy,
} = useFileSelection(files, decrypt, assigned)
const {
  mode,
  used,
  targets,
  ready,
  reason,
  missingBackup,
  label: actionLabel,
} = useBatch({ eligible, decrypt, assigned, work, keyMap, busy: () => props.busy, open: () => !!ring.value })
const {
  hint: dropHint,
  start: startDrag,
  stop: stopDrag,
} = useGroupDrop({
  state: () => props.state,
  enabled: () => props.active && !props.busy,
  visibleSelection: () => selected.value,
  send: props.send,
})
const missingExport = computed(() =>
  used.value.some((id) => {
    const k = keyMap.value.get(id)
    return k && needsBackup(k)
  }),
)
const detachedBackup = computed(() =>
  used.value.some((id) => {
    const key = keyMap.value.get(id)
    return key?.tracked && !key.covered
  }),
)
const several = computed(() => props.opened.length > 1)
const tempKeys = computed(() => props.temporaryRing?.keys ?? [])
const temporaryNeedsExport = computed(() => tempKeys.value.some(needsBackup))
const temporarySafe = computed(() => !!tempKeys.value.length && tempKeys.value.every((k) => k.covered))
const temporaryFocused = computed(() => ring.value?.id === 'temp')
function temporaryAction() {
  if (!temporaryFocused.value) emit('rings', props.temporaryRing)
  else props.send({ op: temporaryNeedsExport.value || temporarySafe.value ? 'export' : 'testBackup' })
}
function backupNeeded() {
  const target = props.opened.find((r) =>
    r.keys.some((k) => used.value.includes(k.id) && !keyMap.value.get(k.id)?.covered),
  )
  if (several.value) emit('rings', target)
  else props.send({ op: 'export' })
}
const needsRing = computed(() => !ring.value && eligible.value.length > 0)
const needsKey = computed(() => !!ring.value && !keys.value.length)
const unresolved = computed(() =>
  eligible.value.filter((f) => f.linked !== false && !match(f)).map((f) => f.id),
)
const job = computed(() =>
  [
    'resolveKeys',
    'prepareBatch',
    'copyText',
    'copy',
    'replace',
    'restore',
    'preview',
    'executeBatch',
  ].includes(props.busy),
)
const summary = computed(() => {
  const count = eligible.value.length
  return (
    count +
    (decrypt.value ? ' à déchiffrer' : ' à chiffrer') +
    ' · ' +
    bytes(eligible.value.reduce((sum, f) => sum + f.size, 0))
  )
})
function review(ids: string[]) {
  if (props.busy || !ids.length) return
  changeSection('*')
  checked.value = ids
  decrypt.value = true
}
function keySize(id: string) {
  const size = keyMap.value.get(id)?.bytes ?? item.value?.recorded?.find((k) => k.id === id)?.bytes
  return size ? size + ' octets · ' : ''
}
const mobileFolders = ref(false),
  mobileKeys = ref(false)
const settings = ref<HTMLElement>()
async function toggleSettings() {
  mobileKeys.value = !mobileKeys.value
  await nextTick()
  if (mobileKeys.value && props.active) {
    settings.value?.focus({ preventScroll: true })
    settings.value?.scrollIntoView({ block: 'start' })
  }
}
function retry(ids: string[]) {
  changeSection('*')
  checked.value = ids
  decrypt.value = work.value.summary?.mode === 'restore'
  mode.value = null
}
function chooseSection(id: string) {
  changeSection(id)
  mobileFolders.value = false
}
function reset() {
  stopDrag()
  dialogEpoch.value++
  detail.value?.close()
  attempted.value = ''
  focus.value = ''
  draft.value = []
  nav.value?.reset()
  changeSection('*')
  decrypt.value = false
  mode.value = null
  mobileKeys.value = false
  mobileFolders.value = false
}
function run() {
  if (!ready.value || !mode.value) return
  const destination = mode.value
  if (destination === 'replace' || destination === 'restore') mode.value = null
  props.send({ op: 'prepareBatch', ids: targets.value, mode: destination })
}
function assign(common: string[]) {
  props.send({ op: 'assignKeys', mode: 'common', keyIds: common })
}
async function inspect(f: WorkFile) {
  if (props.busy || !props.active) return
  focus.value = f.id
  draft.value = [...choice(f.id)]
  await nextTick()
  if (focus.value === f.id && item.value && !props.busy && props.active) detail.value?.showModal()
}
function apply(inherit = false) {
  props.send({
    op: 'assignKeys',
    ids: [focus.value],
    mode: inherit ? 'inherit' : 'custom',
    keyIds: inherit ? [] : draft.value,
  })
  detail.value?.close()
}
function manageRings() {
  detail.value?.close()
  emit('rings')
}
function profiles() {
  nav.value?.profiles()
}
function refresh() {
  props.send({ op: 'resolveKeys', ids: eligible.value.filter((f) => f.linked !== false).map((f) => f.id) })
}
watch(
  () => props.state.work.epoch,
  () => {
    detail.value?.close()
    draft.value = []
    focus.value = ''
    if (filter.value && !files.value.some((f) => f.encrypted && assigned(f).includes(filter.value)))
      filter.value = ''
  },
)
watch(
  () => props.state.profile?.id,
  () => {
    detail.value?.close()
    dialogEpoch.value++
    section.value = '*'
    filter.value = ''
  },
)
watch(
  () => props.state.profile?.groups,
  (groups) => {
    if (!['*', 'temp', ''].includes(section.value) && !groups?.some((g) => g.id === section.value))
      changeSection('*')
  },
)
watch(
  // Item progress also updates state.files. Only a new picker event selects files.
  () => work.value.added,
  (additions) => {
    if (!additions.length) return
    const keep = selected.value.map((f) => f.id)
    changeSection('*')
    checked.value = [...new Set([...keep, ...additions])]
    const incoming = files.value.filter((f) => additions.includes(f.id))
    if (incoming.length && incoming.every((f) => f.encrypted === incoming[0].encrypted)) {
      decrypt.value = incoming[0].encrypted
    }
  },
)
watch(files, (now, before) => {
  // A replacement keeps its reference but changes its type. Remove completed
  // originals from the selection without silently changing the next operation.
  const plain = new Set(before.filter((f) => !f.encrypted).map((f) => f.id))
  const present = new Set(now.filter((f) => !f.encrypted || !plain.has(f.id)).map((f) => f.id))
  const ids = checked.value.map((id) => work.value.savedIds?.[id] ?? id)
  checked.value = [...new Set(ids.filter((id) => present.has(id)))]
  if (focus.value && !present.has(focus.value)) detail.value?.close()
})
const attempted = ref('')
watch(
  () => [work.value.epoch, props.active, decrypt.value, unresolved.value.join(','), props.busy] as const,
  ([epoch, active, dec, ids, busy], _, onCleanup) => {
    if (!ids || !dec) {
      attempted.value = ''
      return
    }
    if (!active || !epoch || busy || unresolved.value.length > 256 || attempted.value === epoch + ids) return
    const timer = setTimeout(() => {
      attempted.value = epoch + ids
      props.send({ op: 'resolveKeys', ids: unresolved.value })
    }, 120)
    onCleanup(() => clearTimeout(timer))
  },
)
defineExpose({ profiles, run, reset, filterBy })
</script>
<template>
  <section class="atelier" :class="{ 'show-folders': mobileFolders }">
    <div class="heading">
      <div>
        <h1>Atelier</h1>
        <p>Classez, protégez et consultez vos fichiers.</p>
      </div>
      <button
        v-if="state.clipboardMs"
        type="button"
        class="small-button"
        :disabled="!!busy"
        title="Retirer la copie si elle appartient encore à Gen-Cypher Desktop"
        @click="send({ op: 'clearClipboard' })"
      >
        <Icon name="copy" :size="16" />Effacer la copie
      </button>
      <div class="segmented-control" aria-label="Mode de traitement" role="group">
        <button
          v-for="(title, i) in ['Chiffrer', 'Déchiffrer']"
          :key="title"
          class="segmented-option"
          :aria-pressed="decrypt === !!i"
          :class="{ 'is-selected': decrypt === !!i }"
          :disabled="!!busy"
          @click="decrypt = !!i"
        >
          <Icon :name="i ? 'unlock' : 'LockKeyhole'" :size="17" />{{ title }}
          <span v-if="selected.some((f) => f.encrypted === !!i)" class="count">{{
            selected.filter((f) => f.encrypted === !!i).length
          }}</span>
        </button>
      </div>
    </div>
    <div class="line compact">
      <button class="small-button" :aria-expanded="mobileFolders" @click="mobileFolders = !mobileFolders">
        <Icon name="folder" />Classement
      </button>
      <button
        class="small-button action-toggle"
        :class="{ accent: eligible.length && !mobileKeys }"
        :aria-expanded="mobileKeys"
        aria-controls="settings"
        @click="toggleSettings"
      >
        <Icon name="KeyRound" />Traitement
      </button>
    </div>
    <slot name="lock-feedback" />
    <div v-if="temporaryRing" class="session-note" :class="{ verified: temporarySafe }" role="status">
      <Icon name="clock" /><span
        ><b>Session temporaire</b> Les clés temporaires disparaîtront au verrouillage.
        <template v-if="profile">Fermez ce trousseau pour permettre la reprise par schéma. </template>
        <template v-if="temporarySafe">Vos sauvegardes sont vérifiées.</template>
        <template v-else-if="temporaryNeedsExport">Sauvegardez les nouvelles clés avant de fermer.</template>
        <template v-else-if="tempKeys.length"
          >Vérifiez que vos sauvegardes restent accessibles.</template
        ></span
      >
      <button
        class="small-button"
        v-if="tempKeys.length"
        :class="{ urgent: temporaryNeedsExport }"
        :disabled="!!busy"
        @click="temporaryAction"
      >
        {{
          !temporaryFocused
            ? 'Gérer la session'
            : temporarySafe
              ? 'Exporter une autre copie'
              : temporaryNeedsExport
                ? 'Sauvegarder maintenant'
                : 'Contrôler la copie'
        }}
      </button>
    </div>
    <RecoveryStatus
      :files="profile?.files ?? []"
      :disabled="!!busy"
      @recover="send({ op: 'recover', id: $event })"
    />
    <div class="desk" :class="{ 'can-classify': !!profile && !busy, 'is-dragging': !!dropHint }">
      <Teleport to="body">
        <div
          v-if="dropHint"
          class="group-drag-preview"
          :class="{ over: dropHint.target !== null }"
          role="status"
          :style="{ left: dropHint.left + 'px', top: dropHint.top + 'px' }"
        >
          <Icon name="folder" :size="21" />
          <span
            ><b>{{ dropHint.count }} fichier{{ dropHint.count > 1 ? 's' : '' }}</b>
            <small dir="auto">{{ dropHint.label }}</small></span
          >
        </div>
      </Teleport>
      <ProfileNav
        ref="nav"
        :class="{ reveal: mobileFolders }"
        :state="state"
        :busy="!!busy"
        :send="send"
        :section="section"
        :drop-target="dropHint?.target"
        :dragging="!!dropHint"
        @section="chooseSection"
      />
      <div class="panel center">
        <div class="line">
          <h2>
            <Icon name="files" />Fichiers <span class="count">{{ listed.length }}</span>
          </h2>
          <button
            v-if="files.length"
            class="small-button accent add"
            title="Ajouter des fichiers (Ctrl + O)"
            aria-keyshortcuts="Control+O"
            :disabled="!!busy"
            @click="send({ op: 'add' })"
          >
            <Icon name="Plus" :size="16" />Ajouter
          </button>
          <kbd v-else>Ctrl + O</kbd>
        </div>
        <div v-if="!files.length" class="drop" @dragover.prevent @drop.prevent>
          <FileArt :open="decrypt" />
          <h3>Déposez vos fichiers ici</h3>
          <p>{{ decrypt ? 'Fichiers .gcypher et .krypted' : 'Tous les formats sont acceptés' }}</p>
          <button
            class="primary-button browse"
            aria-keyshortcuts="Control+O"
            :disabled="!!busy"
            @click="send({ op: 'add' })"
          >
            <Icon name="folder" />Parcourir les fichiers
          </button>
        </div>
        <template v-else>
          <div class="tools">
            <label class="search"
              ><Icon name="search" :size="16" /><input
                type="search"
                v-model="term"
                placeholder="Rechercher"
                aria-label="Rechercher un fichier"
                autocomplete="off"
                spellcheck="false"
                :disabled="!!busy"
            /></label>
            <KeyFilter
              :key="dialogEpoch"
              v-model="filter"
              :counts="availableFilters"
              :keys="keyMap"
              :disabled="!!busy"
              :epoch="work.epoch"
            />
          </div>
          <BatchSummary
            v-if="work.summary && !job"
            :summary="work.summary"
            :files="files"
            :disabled="!!busy"
            @retry="retry"
            @review="review"
          />
          <FileList
            :listed="listed"
            :checked="checked"
            :count="selected.length"
            :summary="summary"
            :disabled="!!busy"
            :work="work"
            :group-name="groupName"
            :assigned="assigned"
            :status="status"
            :key-label="label"
            :key-name="keyName"
            @start-drag="startDrag"
            @select-all="selectAll"
            @toggle="toggle"
            @inspect="inspect"
            @copy="copyText"
            @relink="send({ op: 'libraryLink', id: $event })"
            @remove="send({ op: 'remove', id: $event })"
          />
        </template>
        <BackupResult v-if="state.backupTest && active" :result="state.backupTest" :open="!!ring" />
        <template v-if="files.length">
          <div
            v-if="mode === 'replace' && missingBackup"
            class="backup-warning"
            :class="{ 'needs-export': missingExport }"
            role="status"
          >
            <Icon name="CircleAlert" :size="19" />
            <span
              ><b
                >{{ missingBackup }}
                {{ missingBackup > 1 ? 'clés sans sauvegarde vérifiée' : 'clé sans sauvegarde vérifiée' }}</b
              >
              <small v-if="missingExport">Testez une sauvegarde existante ou exportez vos clés.</small>
              <small v-else-if="detachedBackup && temporaryFocused && !several"
                >Rebranchez le support puis testez votre sauvegarde.</small
              >
              <small v-else-if="detachedBackup"
                >Rebranchez le support puis revérifiez. Si la copie a changé de place, testez-la.</small
              >
              <small v-else>Testez l’export existant pour autoriser le remplacement.</small></span
            >
            <div class="key-tools">
              <button
                v-if="detachedBackup && (!temporaryFocused || several)"
                class="small-button"
                :disabled="!!busy"
                @click="send({ op: 'init' })"
              >
                <Icon name="ShieldCheck" :size="16" />Revérifier les copies
              </button>
              <button
                class="small-button"
                :disabled="!!busy"
                @click="send({ op: several ? 'testOpenBackups' : 'testBackup' })"
              >
                <Icon name="ShieldCheck" :size="16" />Tester ma sauvegarde
              </button>
              <button class="small-button" :disabled="!!busy" @click="backupNeeded">
                <Icon name="Download" :size="16" />{{ several ? 'Gérer les sauvegardes' : 'Exporter' }}
              </button>
            </div>
          </div>
          <div v-if="profile && state.files.length" class="pending-note" role="status">
            <Icon name="clock" :size="16" />
            <span
              ><b
                >{{ state.files.length }}
                {{ state.files.length === 1 ? 'fichier temporaire' : 'fichiers temporaires' }}</b
              >
              · <span class="drag-help">Glissez vers un groupe ou utilisez </span
              ><span class="compact-help">Utilisez </span>« Organiser » pour
              {{ state.files.length === 1 ? 'le retrouver' : 'les retrouver' }} après fermeture.</span
            >
          </div>
          <div v-if="temporaryIds.length || storedIds.length || state.files.length" class="bottom">
            <button
              v-if="temporaryIds.length"
              class="small-button organize"
              :disabled="!!busy || selected.length > 512"
              :title="
                profile
                  ? 'Enregistrer la sélection dans le profil ouvert'
                  : 'Choisir un profil pour enregistrer la sélection'
              "
              @click="nav?.save(selected.map((file) => file.id))"
            >
              <Icon name="folder" :size="16" />Organiser ({{ selected.length }})
            </button>
            <button
              v-if="storedIds.length && !temporaryIds.length"
              class="small-button organize"
              :disabled="!!busy"
              @click="nav?.move(storedIds)"
            >
              <Icon name="folder" :size="16" /> Déplacer ({{ storedIds.length }})
            </button>
            <button
              v-if="storedIds.length && !temporaryIds.length"
              class="text-button issueText"
              :disabled="!!busy"
              @click="send({ op: 'libraryForget', ids: storedIds })"
            >
              <Icon name="X" :size="15" /> Retirer du profil
            </button>
            <button
              v-if="state.files.length"
              class="text-button"
              :disabled="!!busy"
              @click="send({ op: 'clear' })"
            >
              Vider les temporaires
            </button>
          </div>
        </template>
      </div>
      <aside
        ref="settings"
        tabindex="-1"
        id="settings"
        aria-label="Traitement"
        class="panel settings"
        :class="{ reveal: mobileKeys || job }"
      >
        <div class="line">
          <h2><Icon name="KeyRound" />{{ decrypt ? 'Clés détectées' : 'Clés du lot' }}</h2>
          <BatchKeyDialog
            v-if="!decrypt && active && keys.length > 1"
            :key="work.epoch + dialogEpoch"
            :keys="keys"
            :choice="work.common"
            :several="several"
            :disabled="!!busy"
            @apply="assign"
          />
          <button
            class="icon-button"
            aria-label="Gérer les trousseaux"
            title="Gérer les trousseaux (Ctrl + 2)"
            :disabled="!!busy"
            @click="emit('rings')"
          >
            <Icon name="Settings2" :size="18" />
          </button>
        </div>
        <div class="settings-body">
          <button
            v-if="!ring"
            :disabled="!!busy"
            class="choose"
            :class="needsRing ? 'primary-button' : 'small-button accent'"
            @click="emit('rings')"
          >
            <Icon name="KeyRound" :size="18" />Choisir un trousseau<Icon name="ArrowRight" :size="16" />
          </button>
          <div v-else class="ring-pool">
            <button
              type="button"
              class="ring-name"
              :title="opened.map((r) => r.name).join(' · ')"
              :disabled="!!busy"
              @click="emit('rings')"
            >
              <span class="ring-stack" aria-hidden="true">
                <KeyBadge
                  v-for="r in opened.slice(0, 3)"
                  :key="String(r.desktop) + r.id"
                  :fingerprint="r.id"
                  :color="r.color"
                  :size="several ? 25 : 30"
                  ring
                />
              </span>
              <span dir="auto">{{
                several
                  ? opened.length + ' trousseaux · ' + keys.length + (keys.length > 1 ? ' clés' : ' clé')
                  : ring.name
              }}</span>
              <Icon name="ChevronRight" :size="16" />
            </button>
            <button
              class="small-button add-ring"
              title="Ouvrir un autre trousseau"
              aria-label="Ouvrir un autre trousseau"
              :disabled="!!busy"
              @click="emit('catalog')"
            >
              <Icon name="Plus" :size="17" />
            </button>
          </div>
          <KeyPicker
            v-if="!decrypt && keys.length"
            :key="work.epoch"
            :keys="keys"
            :several="several"
            :choice="work.common"
            :disabled="!!busy"
            @change="assign"
          />
          <div class="detected" v-if="decrypt">
            <p v-if="!eligible.length">
              Sélectionnez un fichier chiffré. La recherche des clés est automatique.
            </p>
            <template v-else>
              <p>
                {{ eligible.filter((f) => match(f)?.state === 'ready').length }} sur {{ eligible.length }}
                {{ eligible.length > 1 ? 'prêts' : 'prêt' }} à ouvrir
              </p>
              <div v-for="id in used" :key="id" class="identified">
                <KeyBadge :fingerprint="id" :size="27" /><span>{{ label(id) }}</span
                ><Icon :name="keyMap.has(id) ? 'Check' : 'CircleAlert'" :size="14" />
              </div>
              <small class="warning" v-if="eligible.some((f) => match(f)?.state === 'missing')"
                >Clé manquante ou fichier altéré. Importez les clés ou ouvrez un autre trousseau.</small
              >
              <button
                class="text-button"
                v-if="ring"
                :disabled="!!busy || targets.length > 256 || eligible.every((f) => f.linked === false)"
                @click="refresh"
              >
                Revérifier les clés
              </button>
            </template>
          </div>
          <small v-if="several && ring" class="ring-destination" :title="ring.name"
            >Création et import · <bdi>{{ ring.name }}</bdi></small
          >
          <div class="key-tools">
            <button
              v-if="!decrypt"
              :class="needsKey ? 'primary-button' : 'text-button'"
              :disabled="!!busy"
              @click="emit('create')"
            >
              <Icon name="Plus" :size="16" />Créer une clé
            </button>
            <button v-else-if="ring" class="text-button" :disabled="!!busy" @click="emit('catalog')">
              Ouvrir un autre
            </button>
            <button
              :class="
                decrypt && (needsKey || eligible.some((f) => match(f)?.state === 'missing'))
                  ? 'small-button accent'
                  : 'text-button'
              "
              :disabled="!!busy"
              @click="send({ op: 'import' })"
            >
              <Icon name="upload" :size="15" />Importer
            </button>
          </div>
          <small v-if="!ring" class="temporary-hint"
            ><Icon name="clock" :size="15" />Sans trousseau ouvert, les clés créées ou importées sont
            temporaires.</small
          >
          <DestinationPicker v-model="mode" :disabled="!!busy" :count="targets.length" :decrypt="decrypt" />
          <small v-if="!decrypt && eligible.some((f) => work.overrides[f.id])"
            >Les choix personnalisés priment sur le lot.</small
          >
        </div>
        <div class="action-area">
          <BatchProgress
            v-if="job"
            :progress="progress"
            :encrypting="!decrypt"
            :file="files.find((f) => f.id === progress?.id)"
            :activity="activity"
            @cancel="send({ op: 'cancel' })"
          />
          <template v-else>
            <small v-if="reason" id="reason" role="status">
              <Icon :name="needsRing ? 'KeyRound' : !targets.length ? 'files' : 'CircleAlert'" :size="15" />
              {{ !files.length ? 'Ajoutez un fichier pour commencer.' : reason }}
            </small>
            <button
              class="primary-button action"
              aria-keyshortcuts="Control+Enter"
              :disabled="!ready"
              :aria-describedby="reason ? 'reason' : undefined"
              @click="run"
            >
              <Icon :name="decrypt ? (mode === 'preview' ? 'eye' : 'unlock') : 'LockKeyhole'" :size="17" />
              {{ actionLabel }}{{ mode && targets.length ? ' (' + targets.length + ')' : '' }}
            </button>
          </template>
        </div>
      </aside>
    </div>
    <div class="workshop-footer">
      <p class="privacy">
        <Icon name="ShieldCheck" :size="16" />{{
          busy && !job ? activity : 'Traitement local · Les clés restent dans le moteur Rust.'
        }}
      </p>
      <SessionControls
        :state="state"
        :rings="opened"
        :busy="!!busy"
        @profiles="profiles"
        @send="send"
        @security="$emit('security')"
      />
      <WorkshopHelp :key="dialogEpoch" :disabled="!!busy" />
    </div>
    <dialog
      ref="detail"
      class="app-dialog file-keys-dialog"
      aria-label="Clés du fichier"
      @close="
        () => {
          focus = ''
          draft = []
        }
      "
    >
      <div v-if="item" class="dialog-content">
        <button class="icon-button dialog-close" aria-label="Fermer" @click="detail?.close()">
          <Icon name="X" />
        </button>
        <h2>{{ item.encrypted ? 'Clés du fichier' : 'Personnaliser les clés' }}</h2>
        <p class="dialog-description" dir="auto">{{ item.name }}</p>
        <template v-if="!item.encrypted">
          <KeyPicker
            v-if="keys.length"
            :keys="keys"
            :several="several"
            expanded
            :choice="draft"
            :disabled="!!busy"
            @change="draft = $event"
          />
          <button v-else class="primary-button" @click="manageRings">
            {{ ring ? 'Gérer les clés' : 'Ouvrir un trousseau' }}
          </button>
          <div v-if="keys.length" class="dialog-actions">
            <button class="small-button" :disabled="!ring || !!busy" @click="apply(true)">
              Hériter du lot
            </button>
            <button class="primary-button" :disabled="!ring || !!busy" @click="apply()">Appliquer</button>
          </div>
        </template>
        <template v-else>
          <p>
            {{ status(item) }} ·
            {{
              match(item)?.state === 'ready'
                ? 'Manifeste authentifié'
                : 'Vérification nécessaire avant ouverture'
            }}
          </p>
          <div class="identified" v-for="id in assigned(item)" :key="id">
            <KeyBadge :fingerprint="id" :size="36" />
            <span
              >{{ keyName(id) }} · {{ shortId(id) }}
              <small v-for="o in keyMap.get(id)?.origins" :key="o.code + o.label"
                ><bdi>{{ o.label }}</bdi
                >{{ o.alias !== keyName(id) ? ' · ' + o.alias : '' }}</small
              >
              <small v-if="!keyMap.has(id)">Clé absente des trousseaux ouverts</small>
              <small
                >{{ keySize(id) }}
                {{
                  match(item)?.state === 'ready'
                    ? 'Authentifiée'
                    : match(item)?.found.includes(id)
                      ? 'Détectée'
                      : 'Mémorisée'
                }}</small
              ></span
            >
          </div>
          <div class="dialog-actions">
            <button v-if="!ring" class="primary-button" :disabled="!!busy" @click="manageRings">
              Ouvrir un trousseau
            </button>
            <button
              v-if="ring"
              class="small-button"
              :disabled="!!busy || item.linked === false"
              @click="send({ op: 'resolveKeys', ids: [item.id] })"
            >
              Vérifier
            </button>
            <button
              v-if="ring"
              class="primary-button"
              :disabled="!!busy || item.linked === false || (!!match(item) && match(item).state !== 'ready')"
              @click="
                () => {
                  send({ op: 'prepareBatch', ids: [focus], mode: 'preview' })
                  detail?.close()
                }
              "
            >
              Consulter
            </button>
          </div>
        </template>
      </div>
    </dialog>
  </section>
</template>
<style lang="scss" src="./atelier.scss"></style>
