<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import Icon from './Icon.vue'
import LibraryView from './LibraryView.vue'
import FileArt from './FileArt.vue'
import KeyBadge from './KeyBadge.vue'
import KeyList from './KeyList.vue'
import { bytes, shortId, useEngine, type KeySize } from './bridge'
const { state: s, network, send, key, busy, progress, temporary, notice, error, fatal, message } = useEngine()
const marks = { checking: '○', isolated: '●', partial: '▲', unavailable: '✕' }
const networkTip = computed(() =>
  [network.value.label, ...network.value.lines, network.value.scope].join('\n'),
)
const nativeNavigation = window.webkit?.messageHandlers?.navigation
const tabs = [
  ['Fichiers', 'files'],
  ['Trousseaux', 'KeyRound'],
  ['Sécurité', 'ShieldCheck'],
  ['Bibliothèque', 'folder'],
] as const
const desktop = ref(false)
const tpmInfo = computed(
  () =>
    ({
      ready: 'Accès matériel disponible.',
      checking: 'Vérification en cours…',
      permission: 'TPM 2.0 détecté. Linux refuse l’accès à votre compte.',
      hidden: 'TPM détecté, mais /dev/tpmrm0 n’est pas exposé à cette application.',
      absent: 'Aucun périphérique TPM 2.0 disponible sur ce système.',
      busy: 'Le périphérique TPM est occupé. Réessayez dans quelques instants.',
      error: 'Le périphérique TPM ne répond pas. Vérifiez le pilote et les permissions.',
    })[s.value.tpmStatus],
)
const unlocked = computed(() => !!s.value.profile || !!s.value.ring)
const organize = ref(false)
function openOrganizer() {
  organize.value = true
  go(3)
}
const size = ref<KeySize>(64)
const sizes = [32, 64] as const
const tab = ref(0),
  decrypt = ref(false),
  copy = ref(false),
  preview = ref(true)
const active = computed(() => s.value.files.filter((f) => f.encrypted === decrypt.value))
const todo = computed(() => active.value.filter((f) => f.status !== 'done'))
const total = computed(() => active.value.reduce((sum, f) => sum + f.size, 0))
const mode = computed(() =>
  decrypt.value ? (preview.value ? 'preview' : 'restore') : copy.value ? 'copy' : 'replace',
)
const label = computed(
  () => ({ preview: 'Consulter', restore: 'Déchiffrer', copy: 'Chiffrer', replace: 'Chiffrer' })[mode.value],
)
const chosen = ref('')
const phases: Record<string, string> = {
  encrypt: 'Chiffrement',
  decrypt: 'Déchiffrement',
  index: 'Lecture de la structure du fichier',
  verify: 'Vérification',
  preview: 'Préparation de l’aperçu',
  view: 'Consultation en cours',
  commit: 'Finalisation',
}
const rate = computed(() => {
  const p = progress.value
  if (!p || p.phase === 'index' || p.ms < 500 || p.done <= 0 || p.done >= p.total) return ''
  const speed = (p.done * 1000) / p.ms,
    seconds = Math.ceil((p.total - p.done) / speed)
  return (
    bytes(speed) + '/s · ' + (seconds < 60 ? seconds + ' s' : Math.ceil(seconds / 60) + ' min') + ' environ'
  )
})
const dialog = ref<HTMLDialogElement>(),
  nameInput = ref<HTMLInputElement>(),
  draft = ref(''),
  editing = ref('')
const naming = ref<'new' | 'generate' | 'rename'>('generate')
const dialogTitle = computed(
  () => ({ new: 'Créer un trousseau', generate: 'Créer une clé', rename: 'Renommer' })[naming.value],
)
const ring = computed(() => s.value.ring)
const filePicked = computed(() => active.value.find((f) => f.id === chosen.value) ?? active.value[0])
const ongoing = computed(() => ['replace', 'copy', 'preview', 'restore'].includes(busy.value))
const workText = computed(
  () =>
    (
      ({
        export: 'Vérification de la sauvegarde…',
        import: 'Vérification de l’export…',
        open: 'Déverrouillage…',
        new: 'Protection du trousseau…',
        lock: 'Verrouillage…',
        libraryPreview: 'Consultation en cours…',
        profileRemove: 'Suppression du profil…',
        profileOpen: 'Déverrouillage du profil…',
        profileNew: 'Protection du profil…',
        profileBackup: 'Vérification de la bibliothèque…',
        profileImport: 'Restauration du profil…',
        profilePattern: 'Modification du schéma…',
        newDesktop: 'Protection du trousseau Linux…',
        openDesktop: 'Ouverture du trousseau Linux…',
      }) as Record<string, string>
    )[busy.value] || 'Opération en cours…',
)
const canRun = computed(
  () =>
    !!key.value &&
    (mode.value === 'preview' ? !!filePicked.value : !!todo.value.length) &&
    !busy.value &&
    !fatal.value,
)
function run() {
  if (!canRun.value) return
  send(mode.value, mode.value === 'preview' ? filePicked.value?.id : '')
}
function go(i: number) {
  if (!busy.value && !fatal.value && !document.querySelector('dialog[open]') && i >= 0 && i < tabs.length) {
    tab.value = i
    message('')
  }
}
function nameDialog(op: typeof naming.value, id = '', text = '') {
  desktop.value = !s.value.tpm
  size.value = 64
  naming.value = op
  editing.value = id
  draft.value = text
  dialog.value?.showModal()
  nextTick(() => nameInput.value?.focus())
}
function save() {
  if (!draft.value.trim()) return
  const name = draft.value.trim(),
    id = editing.value
  dialog.value?.close()
  send(
    naming.value === 'new' && desktop.value ? 'newDesktop' : naming.value,
    id,
    name,
    naming.value === 'generate' ? size.value : undefined,
  )
}
function changeKey(ev: Event) {
  send('select', (ev.target as HTMLSelectElement).value)
}
function shortcuts(e: KeyboardEvent) {
  if (e.ctrlKey && e.key.toLowerCase() === 'l') {
    e.preventDefault()
    send('lock')
  }
  if (document.querySelector('dialog[open]') || busy.value) return
  if (e.ctrlKey && e.key.toLowerCase() === 'o') {
    e.preventDefault()
    go(0)
    send('add')
  }
  if (e.ctrlKey && e.key === 'Enter' && tab.value === 0) {
    e.preventDefault()
    run()
  }
}
onMounted(() => {
  document.addEventListener('keydown', shortcuts)
  window.genCypherDesktopNavigate = go
})
onUnmounted(() => {
  document.removeEventListener('keydown', shortcuts)
  delete window.genCypherDesktopNavigate
})
watch(
  tab,
  (value) => {
    if (value !== 3) organize.value = false
    nativeNavigation?.postMessage(value)
  },
  { immediate: true },
)
watch(
  () => s.value.files,
  (now, old) => {
    const added = now.filter((n) => !old.some((o) => o.id === n.id))
    if (
      added.length ||
      (now.length &&
        !now.some((f) => f.encrypted === decrypt.value) &&
        old.some((f) => f.encrypted === decrypt.value))
    ) {
      tab.value = 0
      if (!now.some((f) => f.encrypted === decrypt.value)) decrypt.value = (added[0] ?? now[0]).encrypted
    }
  },
)
watch(busy, (v) => {
  if (v === 'lock') {
    dialog.value?.close()
    draft.value = ''
    chosen.value = ''
    tab.value = 0
  }
})
const status = computed(
  () =>
    [
      ['chip', 'TPM 2.0', tpmInfo.value, s.value.tpm],
      [
        'eye',
        'Prérequis de la visionneuse',
        s.value.landlock >= 8
          ? 'Landlock ABI ' + s.value.landlock + ' · Vérification avant chaque aperçu'
          : 'Indisponible. Landlock ABI 8 est requis.',
        s.value.landlock >= 8,
      ],
      ['Fingerprint', 'Mots de passe et schémas', 'Argon2id · 256 Mio · 3 passes', true],
      [
        'clock',
        'Verrouillage automatique',
        'Après 5 minutes d’inactivité ou à la mise en veille. La lecture active maintient la session.',
        true,
      ],
      [
        'Shield',
        'Mémoire virtuelle',
        s.value.swap ? 'Échange disque désactivé' : 'Échange disque possible. Utilisez le lanceur sécurisé.',
        s.value.swap,
      ],
      ['Settings2', 'Traitement local', 'XGEN 7.0.0 · ' + s.value.workers + ' tâches parallèles', true],
    ] as const,
)
</script>
<template>
  <header v-if="!nativeNavigation">
    <div class="top">
      <div class="brand"><img src="./logo.svg" alt="" width="34" /><strong>Gen-Cypher</strong></div>
      <nav aria-label="Navigation principale">
        <button
          v-for="([title, icon], i) in tabs"
          :key="title"
          :aria-current="tab === i ? 'page' : undefined"
          :disabled="!!busy"
          @click="go(i)"
        >
          <Icon :name="icon" :size="18" />{{ title }}
        </button>
      </nav>
      <div class="local">
        <button
          class="network-toggle"
          :data-level="network.level"
          :aria-label="network.label"
          :title="networkTip"
          aria-describedby="network-summary"
          popovertarget="network-details"
        >
          <span class="network-mark" aria-hidden="true">{{ marks[network.level] }}</span>
          <span class="network-label">{{ network.label }}</span>
        </button>
        <div id="network-details" popover="auto" :data-level="network.level">
          <strong>{{ network.label }}</strong>
          <span v-for="line in network.lines" :key="line">{{ line }}</span>
          <p id="network-summary">{{ network.scope }}</p>
        </div>
        <span class="divider"></span>
        <button
          class="icon-button"
          :title="unlocked ? 'Verrouiller (Ctrl + L)' : 'Trousseaux verrouillés'"
          :aria-label="unlocked ? 'Verrouiller' : 'Trousseaux verrouillés'"
          @click="unlocked ? send('lock') : go(1)"
        >
          <Icon :name="unlocked ? 'unlock' : 'LockKeyhole'" />
        </button>
      </div>
    </div>
  </header>
  <main>
    <div v-if="notice" role="status" class="notice" :class="{ issue: error }">
      <Icon :name="error ? 'CircleAlert' : 'Check'" /><span>{{ notice }}</span
      ><button v-if="!fatal" class="icon-button" aria-label="Fermer" @click="message('')">
        <Icon name="X" :size="16" />
      </button>
    </div>
    <section v-if="tab === 0">
      <div class="heading">
        <div>
          <h1>Mes fichiers</h1>
          <p>
            {{
              decrypt
                ? 'Consultez vos fichiers ou enregistrez une copie en clair.'
                : 'Protégez vos fichiers avec une clé de votre trousseau.'
            }}
          </p>
        </div>
        <div class="segmented-control" aria-label="Mode de traitement" role="group">
          <button
            v-for="(item, i) in ['Chiffrer', 'Déchiffrer']"
            :key="item"
            :aria-pressed="decrypt === !!i"
            :disabled="!!busy"
            class="segmented-option"
            :class="{ 'is-selected': decrypt === !!i }"
            @click="decrypt = !!i"
          >
            <Icon :name="i ? 'unlock' : 'LockKeyhole'" :size="17" />{{ item
            }}<span v-if="s.files.some((f) => f.encrypted === !!i)" class="count">{{
              s.files.filter((f) => f.encrypted === !!i).length
            }}</span>
          </button>
        </div>
      </div>
      <div class="workspace">
        <div class="panel selection">
          <div class="line">
            <h2>
              <Icon name="files" />Sélection <span class="count">{{ active.length }}</span>
            </h2>
            <button v-if="s.files.length" class="text-button" :disabled="!!busy" @click="send('clear')">
              Tout retirer
            </button>
            <kbd v-else>Ctrl + O</kbd>
          </div>
          <div v-if="!active.length" class="drop" @dragover.prevent @drop.prevent>
            <FileArt :open="decrypt" />
            <h3>Déposez vos fichiers ici</h3>
            <p>{{ decrypt ? 'Fichiers .gcypher et .krypted' : 'Tous les formats sont acceptés' }}</p>
            <button class="small-button browse" :disabled="!!busy" @click="send('add')">
              <Icon name="folder" />Parcourir les fichiers
            </button>
          </div>
          <template v-else>
            <div class="scroll-list">
              <div
                v-for="file in active"
                :key="file.id"
                class="file row"
                :class="{ current: mode === 'preview' && filePicked?.id === file.id }"
              >
                <button class="pick" :disabled="mode !== 'preview' || !!busy" @click="chosen = file.id">
                  <span class="tile"><Icon :name="file.encrypted ? 'LockKeyhole' : 'File'" /></span>
                  <span class="cut"
                    ><b :title="file.name" dir="auto">{{ file.name }}</b
                    ><small :class="{ issueText: file.status === 'error' }"
                      >{{ bytes(file.size) }} {{ file.detail ? ' · ' + file.detail : '' }}</small
                    ></span
                  >
                </button>
                <Icon v-if="file.status === 'done'" name="Check" class="success" />
                <button
                  v-if="decrypt"
                  class="icon-button"
                  :disabled="!!busy || !key"
                  :aria-label="'Consulter ' + file.name"
                  @click="send('preview', file.id)"
                >
                  <Icon name="eye" />
                </button>
                <button
                  class="icon-button"
                  :aria-label="'Retirer ' + file.name"
                  :disabled="!!busy"
                  @click="send('remove', file.id)"
                >
                  <Icon name="X" :size="17" />
                </button>
              </div>
            </div>
            <div class="line">
              <button class="small-button" :disabled="!!busy" @click="send('add')">
                <Icon name="Plus" :size="16" />Ajouter
              </button>
              <button class="text-button" :disabled="!!busy" @click="openOrganizer">
                <Icon name="folder" :size="17" />Organiser
              </button>
              <small>{{ bytes(total) }} au total</small>
            </div>
          </template>
        </div>
        <aside class="panel choices">
          <div class="line">
            <h2><Icon name="KeyRound" />Clé de chiffrement</h2>
            <button
              class="icon-button"
              :disabled="!!busy"
              aria-label="Gérer les trousseaux"
              title="Gérer les trousseaux"
              @click="go(1)"
            >
              <Icon name="Settings2" :size="18" />
            </button>
          </div>
          <div class="field current-key" v-if="ring && key">
            <KeyBadge :fingerprint="key.id" :size="38" />
            <span class="cut grow" aria-hidden="true"
              ><b>{{ key.name }}</b
              ><small>{{ key.bytes }} octets · {{ shortId(key.id) }}</small></span
            >
            <Icon name="ChevronDown" :size="16" />
            <select :value="s.key" :disabled="!!busy" aria-label="Clé active" @change="changeKey">
              <option v-for="k in ring.keys" :key="k.id" :value="k.id">
                {{ k.name }} · {{ k.bytes }} octets · {{ shortId(k.id) }}
              </option>
            </select>
          </div>
          <button v-else class="field" :disabled="!!busy" @click="go(1)">
            <span>{{ ring ? 'Aucune clé disponible' : 'Choisir un trousseau' }}</span
            ><Icon name="ChevronDown" :size="16" />
          </button>
          <div v-if="key" class="key-info">
            <span>{{ ring?.name }}</span
            ><button class="text-button" :disabled="!!busy" @click="send('export', key.id)">
              <Icon name="Download" :size="16" />Exporter
            </button>
          </div>
          <div v-else class="key-actions">
            <button class="text-button" :disabled="!!busy" @click="nameDialog('generate')">
              <Icon name="Plus" :size="16" />Créer une clé
            </button>
            <span></span
            ><button class="text-button" :disabled="!!busy" @click="send('import')">
              <Icon name="upload" :size="16" />Importer
            </button>
          </div>
          <hr />
          <h2><Icon :name="decrypt ? 'eye' : 'folder'" />{{ decrypt ? 'Ouverture' : 'Destination' }}</h2>
          <div class="radios" role="radiogroup" :aria-label="decrypt ? 'Ouverture' : 'Destination'">
            <label
              v-for="(option, i) in decrypt
                ? [
                    ['Consultation temporaire', 'Sans créer de fichier en clair'],
                    ['Enregistrer une copie', 'Choisir un dossier de sortie'],
                  ]
                : [
                    ['Remplacer les originaux', 'Après vérification du chiffrement'],
                    ['Enregistrer ailleurs', 'Conserver les fichiers originaux'],
                  ]"
              :key="option[0]"
            >
              <input
                type="radio"
                name="destination"
                :checked="decrypt ? preview === !i : copy === !!i"
                :disabled="!!busy"
                @change="decrypt ? (preview = !i) : (copy = !!i)"
              />
              <span
                ><b>{{ option[0] }}</b
                ><small>{{ option[1] }}</small></span
              >
            </label>
          </div>
        </aside>
      </div>
      <div class="foot">
        <div v-if="ongoing" class="progress" aria-live="polite">
          <b
            >{{ progress ? phases[progress.phase] : workText }}
            <span v-if="progress?.total">{{ Math.floor((100 * progress.done) / progress.total) }} %</span></b
          >
          <progress :max="progress?.total || 1" :value="progress?.done"></progress>
          <small>{{ s.files.find((f) => f.id === progress?.id)?.name }} {{ rate }}</small>
        </div>
        <div v-else class="hint">
          <Icon :name="temporary ? 'clock' : 'ShieldCheck'" :size="21" />
          <span :class="{ warning: temporary && key && !key.saved }">{{
            busy
              ? workText
              : temporary && key && !key.saved
                ? 'Clé temporaire. Exportez-la avant le verrouillage.'
                : decrypt
                  ? 'La copie chiffrée reste intacte.'
                  : temporary
                    ? 'Session temporaire. Les clés restent en mémoire jusqu’au verrouillage.'
                    : 'Vos fichiers restent sur cet appareil.'
          }}</span>
        </div>
        <button v-if="ongoing" class="small-button" @click="send('cancel')">
          <Icon name="X" />{{ progress?.phase === 'view' ? 'Fermer l’aperçu' : 'Annuler' }}
        </button>
        <button v-else class="primary-button action" :disabled="!canRun" @click="run">
          <Icon :name="decrypt ? (preview ? 'eye' : 'unlock') : 'LockKeyhole'" /> {{ label }}
          {{ mode === 'preview' ? 'le fichier' : todo.length === 1 ? 'le fichier' : 'les fichiers'
          }}<Icon name="ArrowRight" />
        </button>
      </div>
    </section>
    <section v-else-if="tab === 1">
      <div class="heading">
        <div>
          <h1>Mes trousseaux</h1>
          <p>
            {{
              ring
                ? 'Gérez vos clés et leurs sauvegardes.'
                : 'Choisissez un trousseau local ou ouvrez une session temporaire.'
            }}
          </p>
        </div>
        <button v-if="!ring" class="primary-button" :disabled="!!busy" @click="nameDialog('new')">
          <Icon name="Plus" />Créer un trousseau
        </button>
        <button v-else class="small-button" :disabled="!!busy" @click="send('lock')">
          <Icon name="LockKeyhole" />Verrouiller
        </button>
      </div>
      <div class="panel padded">
        <template v-if="!ring">
          <h2><Icon name="ShieldCheck" />Trousseaux locaux</h2>
          <div v-if="!s.tpm" class="device-info">
            <Icon name="chip" :size="21" />
            <div class="grow">
              <b>{{ tpmInfo }}</b>
              <small
                >Créez un trousseau avec votre mot de passe et le trousseau de connexion Linux. Les trousseaux
                TPM existants restent liés au matériel.</small
              >
              <div class="device-actions">
                <button
                  v-if="s.tpmStatus === 'permission'"
                  class="text-button"
                  :disabled="!!busy"
                  @click="send('tpmAccess')"
                >
                  Autoriser l’accès au TPM
                </button>
                <button class="text-button" :disabled="!!busy" @click="send('init')">Revérifier</button>
              </div>
            </div>
          </div>
          <p v-else-if="!s.rings.length && !s.desktopRings.length">
            Créez un trousseau protégé par votre mot de passe et le TPM ou le trousseau de connexion Linux.
          </p>
          <div v-for="id in s.desktopRings" :key="id" class="row">
            <Icon name="LockKeyhole" /><b class="grow">Linux · {{ id.slice(0, 8) }}</b>
            <button class="small-button" :disabled="!!busy" @click="send('openDesktop', id)">Ouvrir</button>
          </div>
          <div v-for="id in s.rings" :key="id" class="row">
            <Icon name="LockKeyhole" /><b class="grow">TPM · {{ id.slice(0, 8) }}</b>
            <button class="small-button" :disabled="!!busy || !s.tpm" @click="send('open', id)">
              Ouvrir
            </button>
          </div>
          <hr />
          <h2><Icon name="clock" />Session temporaire</h2>
          <p>
            Les clés créées ou importées en mémoire disparaissent au verrouillage. Exportez-les pour les
            réutiliser.
          </p>
          <div class="buttons">
            <button class="small-button" :disabled="!!busy" @click="send('session')">
              Ouvrir une session</button
            ><button class="text-button" :disabled="!!busy" @click="send('import')">
              <Icon name="upload" />Importer une sauvegarde
            </button>
          </div>
        </template>
        <template v-else>
          <div class="line wrap">
            <h2>
              <Icon name="KeyRound" />{{ ring.name }}
              <small v-if="!temporary"
                >· {{ ring.desktop ? 'Linux' : 'TPM' }} · {{ ring.id.slice(0, 8) }}</small
              ><button
                v-if="!temporary"
                class="icon-button"
                :disabled="!!busy"
                aria-label="Renommer le trousseau"
                @click="nameDialog('rename', '', ring.name)"
              >
                <Icon name="Pencil" :size="16" />
              </button>
            </h2>
            <button class="small-button" :disabled="!!busy || !ring.keys.length" @click="send('export')">
              <Icon name="Download" />Exporter le trousseau
            </button>
          </div>
          <p v-if="temporary" class="warning">
            Les clés non exportées seront perdues à la fermeture de cette session.
          </p>
          <div v-if="!ring.keys.length" class="empty">
            Créez une clé ou importez une sauvegarde .kkey ou .kring.
          </div>
          <KeyList
            v-if="ring.keys.length"
            :keys="ring.keys"
            :selected="s.key"
            :disabled="!!busy"
            @select="send('select', $event)"
            @rename="(k) => nameDialog('rename', k.id, k.name)"
            @export="send('export', $event)"
            @delete="send('delete', $event)"
          />
          <div class="buttons">
            <button class="primary-button" :disabled="!!busy" @click="nameDialog('generate')">
              <Icon name="Plus" />Créer une clé
            </button>
            <button class="small-button" :disabled="!!busy" @click="send('import')">
              <Icon name="upload" />Importer
            </button>
            <button v-if="key" class="text-button" @click="go(0)">
              Utiliser la clé <Icon name="ArrowRight" />
            </button>
          </div>
        </template>
        <p v-if="busy" role="status">{{ workText }}</p>
      </div>
    </section>
    <LibraryView
      v-else-if="tab === 3"
      :state="s"
      :busy="!!busy"
      :send="send"
      :organize="organize"
      :previewing="busy === 'libraryPreview'"
      :activity="workText"
      @organized="organize = false"
      @files="go(0)"
    />
    <section v-else>
      <div class="heading">
        <div>
          <h1>Sécurité</h1>
          <p>Protections actives sur cet appareil</p>
        </div>
      </div>
      <div class="panel padded">
        <section class="network-report" :data-level="network.level" aria-labelledby="network-label">
          <h2 id="network-label" role="status">
            <span class="network-mark" aria-hidden="true">{{ marks[network.level] }}</span
            >{{ network.label }}
          </h2>
          <p>{{ network.scope }}</p>
          <ul v-if="network.lines.length">
            <li v-for="line in network.lines" :key="line">{{ line }}</li>
          </ul>
        </section>
        <div v-for="[icon, title, value, ok] in status" :key="title" class="row diagnostic">
          <span class="tile"><Icon :name="icon" /></span
          ><span class="grow"
            ><b>{{ title }}</b
            ><small>{{ value }}</small></span
          >
          <Icon :name="ok ? 'Check' : 'CircleAlert'" :class="ok ? 'success' : 'warning'" />
        </div>
        <hr />
        <h2>Sauvegarde et récupération</h2>
        <p>
          Sauvegardez séparément vos clés, votre classement et vos documents. Conservez les mots de passe à
          part. Le fichier .kprofile contient les noms et les groupes. Il exclut les clés et les documents.
        </p>
        <p>
          Réinitialiser le TPM peut bloquer ses trousseaux. Réinitialiser le trousseau de connexion Linux peut
          bloquer vos profils et vos trousseaux Linux.
        </p>
        <p>
          Le remplacement supprime l’original après vérification. Des copies peuvent subsister sur le support,
          dans les sauvegardes ou les instantanés.
        </p>
      </div>
    </section>
  </main>
  <dialog class="app-dialog" ref="dialog" aria-labelledby="naming-title" @close="draft = ''">
    <form class="dialog-content" @submit.prevent="save">
      <button type="button" class="icon-button dialog-close" aria-label="Fermer" @click="dialog?.close()">
        <Icon name="X" />
      </button>
      <h2 id="naming-title">{{ dialogTitle }}</h2>
      <p class="dialog-description" v-if="naming === 'generate'">
        {{
          !ring || temporary
            ? 'Cette clé sera temporaire. Exportez-la avant de fermer ou de verrouiller Gen-Cypher Desktop.'
            : 'La clé sera générée dans le trousseau actif.'
        }}
      </p>
      <label
        >Nom<input
          class="field"
          v-model="draft"
          maxlength="64"
          required
          ref="nameInput"
          autocomplete="off"
          spellcheck="false"
      /></label>
      <fieldset v-if="naming === 'new'" class="sizes">
        <legend>Protection locale</legend>
        <label :class="{ unavailable: !s.tpm }"
          ><input type="radio" name="protection" v-model="desktop" :value="false" :disabled="!s.tpm" /><span
            ><b>TPM 2.0</b><small>{{ s.tpm ? 'Matériel' : 'Indisponible' }}</small></span
          ></label
        >
        <label
          ><input type="radio" name="protection" v-model="desktop" :value="true" /><span
            ><b>Linux</b><small>Secret Service</small></span
          ></label
        >
      </fieldset>
      <p v-if="naming === 'new'" class="dialog-description">
        {{
          desktop
            ? 'Votre mot de passe et le trousseau de connexion Linux seront nécessaires. Ce mode fonctionne sans TPM.'
            : 'Votre mot de passe et le TPM de cet ordinateur seront nécessaires.'
        }}
      </p>
      <fieldset v-if="naming === 'generate'" class="sizes">
        <legend>Taille de la clé XGEN v7</legend>
        <label v-for="n in sizes" :key="n">
          <input type="radio" name="keyBytes" :value="n" v-model="size" />
          <span
            ><b>{{ n }} octets</b><small>{{ n * 8 }} bits</small></span
          >
        </label>
      </fieldset>
      <div class="dialog-actions">
        <button class="small-button" type="button" @click="dialog?.close()">Annuler</button
        ><button class="primary-button" :disabled="!draft.trim()">
          {{ naming === 'rename' ? 'Enregistrer' : 'Créer' }}
        </button>
      </div>
    </form>
  </dialog>
</template>
