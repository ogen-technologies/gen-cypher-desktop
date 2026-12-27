<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import { bytes, type Op, type Progress, type State, type WorkFile, type useEngine } from './bridge'
import Icon from './Icon.vue'
import { useBatch } from './composables/useBatch'
import { useFileSelection } from './composables/useFileSelection'
import FileList from './components/atelier/FileList.vue'
import { useKeySelection } from './composables/useKeySelection'
import BatchSummary from './components/atelier/BatchSummary.vue'
import BatchProgress from './components/atelier/BatchProgress.vue'
import RecoveryStatus from './components/security/RecoveryStatus.vue'
import DestinationPicker from './components/atelier/DestinationPicker.vue'
import FileArt from './FileArt.vue'
import ProfileNav from './ProfileNav.vue'
import KeyBadge from './KeyBadge.vue'
import KeyPicker from './KeyPicker.vue'

const props = defineProps<{
  state: State
  busy: Op | ''
  send: ReturnType<typeof useEngine>['send']
  progress: Progress | null
  activity: string
  active: boolean
}>()
const emit = defineEmits<{ rings: []; create: [] }>()
const nav = ref<InstanceType<typeof ProfileNav>>()
const detail = ref<HTMLDialogElement>()
const focus = ref('')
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
const { keys, keyMap, label, choice, match, assigned, status } = useKeySelection(ring, work)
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
const unresolved = computed(() =>
  eligible.value.filter((f) => f.linked !== false && !match(f)).map((f) => f.id),
)
const job = computed(() =>
  ['resolveKeys', 'prepareBatch', 'copy', 'replace', 'restore', 'preview', 'executeBatch'].includes(
    props.busy,
  ),
)
const summary = computed(
  () =>
    eligible.value.length +
    ' / ' +
    selected.value.length +
    ' dans ce mode · ' +
    bytes(eligible.value.reduce((sum, f) => sum + f.size, 0)),
)
const mobileFolders = ref(false),
  mobileKeys = ref(false)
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
  focus.value = f.id
  draft.value = [...choice(f.id)]
  await nextTick()
  detail.value?.showModal()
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
function profiles() {
  mobileFolders.value = true
  nextTick(() => nav.value?.profiles())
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
    filter.value = ''
  },
)
watch(
  () => props.state.profile?.id,
  () => {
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
watch(files, (now) => {
  const present = new Set(now.map((f) => f.id))
  const ids = checked.value.map((id) => work.value.savedIds?.[id] ?? id)
  checked.value = [...new Set(ids.filter((id) => present.has(id)))]
  if (selected.value.length && !eligible.value.length) decrypt.value = selected.value[0].encrypted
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
  <section class="atelier">
    <div class="heading">
      <div>
        <h1>Atelier</h1>
        <p>Classez, protégez et consultez vos fichiers.</p>
      </div>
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
        :aria-expanded="mobileKeys"
        @click="mobileKeys = !mobileKeys"
      >
        <Icon name="KeyRound" />Traitement
      </button>
    </div>
    <div v-if="ring?.id === 'temp'" class="session-note" role="status">
      <Icon name="clock" /><span
        ><b>Session temporaire</b> Vos clés disparaîtront au verrouillage. Sauvegardez-les pour conserver
        l’accès à vos fichiers.</span
      >
      <button class="small-button" :disabled="!!busy || !keys.length" @click="send({ op: 'export' })">
        Sauvegarder maintenant
      </button>
    </div>
    <RecoveryStatus
      :files="profile?.files ?? []"
      :disabled="!!busy"
      @recover="send({ op: 'recover', id: $event })"
    />
    <BatchSummary
      v-if="work.summary && !job"
      :summary="work.summary"
      :files="files"
      :disabled="!!busy"
      @retry="retry"
    />
    <div class="desk">
      <ProfileNav
        ref="nav"
        :class="{ reveal: mobileFolders }"
        :state="state"
        :busy="!!busy"
        :send="send"
        :section="section"
        @section="chooseSection"
      />
      <div class="panel center">
        <div class="line">
          <h2>
            <Icon name="files" />Fichiers <span class="count">{{ listed.length }}</span>
          </h2>
          <button
            v-if="files.length"
            class="small-button add"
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
          <button class="small-button browse" :disabled="!!busy" @click="send({ op: 'add' })">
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
            <label class="filter">
              <KeyBadge v-if="filter" :fingerprint="filter" dot /><Icon v-else name="KeyRound" :size="16" />
              <select aria-label="Filtrer par clé" :disabled="!!busy" v-model="filter">
                <option value="">Toutes les clés</option>
                <option v-if="filter && !availableFilters.includes(filter)" :value="filter">
                  {{ label(filter) }}
                </option>
                <option v-for="id in availableFilters" :key="id" :value="id">{{ label(id) }}</option>
              </select>
            </label>
          </div>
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
            @select-all="selectAll"
            @toggle="toggle"
            @inspect="inspect"
            @relink="send({ op: 'libraryLink', id: $event })"
            @remove="send({ op: 'remove', id: $event })"
          />
          <div class="bottom">
            <button
              v-if="temporaryIds.length"
              class="text-button"
              :disabled="!!busy || temporaryIds.length > 256"
              @click="
                () => {
                  mobileFolders = true
                  nav?.save(temporaryIds)
                }
              "
            >
              <Icon name="folder" :size="16" />Organiser ({{ temporaryIds.length }})
            </button>
            <button
              v-if="storedIds.length"
              class="text-button"
              :disabled="!!busy"
              @click="
                () => {
                  mobileFolders = true
                  nav?.move(storedIds)
                }
              "
            >
              Déplacer ({{ storedIds.length }})
            </button>
            <button
              v-if="storedIds.length"
              class="text-button issueText"
              :disabled="!!busy"
              @click="send({ op: 'libraryForget', ids: storedIds })"
            >
              Retirer du profil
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
      <aside class="panel settings" :class="{ reveal: mobileKeys || job }">
        <div class="line">
          <h2><Icon name="KeyRound" />{{ decrypt ? 'Clés détectées' : 'Clés du lot' }}</h2>
          <button
            class="icon-button"
            aria-label="Gérer les trousseaux"
            :disabled="!!busy"
            @click="emit('rings')"
          >
            <Icon name="Settings2" :size="18" />
          </button>
        </div>
        <button v-if="!ring" :disabled="!!busy" class="field choose" @click="emit('rings')">
          Choisir un trousseau<Icon name="ChevronRight" :size="16" />
        </button>
        <button v-else class="ring-name" :disabled="!!busy" @click="emit('rings')">
          <KeyBadge :fingerprint="ring.id" :size="30" ring /><span dir="auto">{{ ring.name }}</span
          ><Icon name="ChevronRight" :size="16" />
        </button>
        <KeyPicker
          v-if="!decrypt && keys.length"
          :key="work.epoch"
          :keys="keys"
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
              >Clé manquante ou fichier altéré. Importez les clés ou changez de trousseau.</small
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
        <div class="key-tools">
          <button v-if="!decrypt" class="text-button" :disabled="!!busy" @click="emit('create')">
            <Icon name="Plus" :size="16" />Créer une clé
          </button>
          <button v-else-if="ring" class="text-button" :disabled="!!busy" @click="emit('rings')">
            Changer de trousseau
          </button>
          <button class="text-button" :disabled="!!busy" @click="send({ op: 'import' })">
            <Icon name="upload" :size="15" />Importer
          </button>
        </div>
        <DestinationPicker v-model="mode" :disabled="!!busy" :count="targets.length" :decrypt="decrypt" />
        <small v-if="!decrypt && eligible.some((f) => work.overrides[f.id])"
          >Les choix personnalisés priment sur le lot.</small
        >
        <div v-if="mode === 'replace' && missingBackup" class="backup-warning">
          <small>{{ missingBackup }} clé(s) sans sauvegarde vérifiée dans cette session.</small>
          <div class="key-tools">
            <button class="text-button" :disabled="!!busy" @click="send({ op: 'testBackup' })">
              Tester ma sauvegarde
            </button>
            <button class="text-button" :disabled="!!busy" @click="send({ op: 'export' })">Exporter</button>
          </div>
        </div>
        <BatchProgress
          v-if="job"
          :progress="progress"
          :encrypting="!decrypt"
          :file="files.find((f) => f.id === progress?.id)"
          :activity="activity"
          @cancel="send({ op: 'cancel' })"
        />
        <template v-else>
          <small v-if="reason" id="reason" role="status">{{ reason }}</small>
          <button
            class="primary-button action"
            :disabled="!ready"
            :aria-describedby="reason ? 'reason' : undefined"
            @click="run"
          >
            <Icon :name="decrypt ? (mode === 'preview' ? 'eye' : 'unlock') : 'LockKeyhole'" :size="17" />
            {{ actionLabel }}{{ mode && targets.length ? ' (' + targets.length + ')' : '' }}
          </button>
        </template>
      </aside>
    </div>
    <p class="privacy">
      <Icon name="ShieldCheck" :size="16" />{{
        busy && !job ? activity : 'Traitement local · Les clés restent dans le moteur Rust.'
      }}
    </p>
    <details class="help">
      <summary>Aide · Profils, clés et sauvegardes</summary>
      <p>
        Un profil protège votre classement avec un schéma. Les documents restent à leur emplacement. Un
        trousseau contient vos clés de chiffrement. Toutes les clés cochées pour un fichier sont nécessaires.
      </p>
      <p>
        Le profil mémorise les associations. Une détection partielle indique des clés candidates.
        L’authentification vérifie le manifeste. La mention « Contenu vérifié » indique une lecture intégrale
        réussie.
      </p>
      <p>
        Une session temporaire perd ses clés à la fermeture ou au verrouillage. Exportez-les, puis utilisez «
        Tester ma sauvegarde » dans Trousseaux. Conservez les fichiers, les clés exportées et le profil
        séparément.
      </p>
      <p>
        Les filtres masquent les lignes sans les traiter. Changer de groupe efface la sélection. Les noms
        restent visibles sur le disque.
      </p>
    </details>
    <dialog
      ref="detail"
      class="app-dialog"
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
            :choice="draft"
            :disabled="!!busy"
            @change="draft = $event"
          />
          <button
            v-else
            class="small-button"
            @click="
              () => {
                detail?.close()
                emit('rings')
              }
            "
          >
            Ouvrir un trousseau
          </button>
          <div class="dialog-actions">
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
              >{{ label(id)
              }}<small
                >{{ keyMap.get(id)?.bytes ?? item.recorded?.find((k) => k.id === id)?.bytes }} octets ·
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
            <button
              v-if="ring"
              class="small-button"
              :disabled="!!busy || item.linked === false"
              @click="send({ op: 'resolveKeys', ids: [item.id] })"
            >
              Vérifier
            </button>
            <button
              class="primary-button"
              :disabled="
                !!busy || !ring || item.linked === false || (!!match(item) && match(item).state !== 'ready')
              "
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
