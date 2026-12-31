<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import Icon from './Icon.vue'
import BackupResult from './components/atelier/BackupResult.vue'
import Atelier from './Atelier.vue'
import BadgeButton from './BadgeButton.vue'
import BadgeColorDialog from './BadgeColorDialog.vue'
import { provideKeyColors, type BadgeTarget } from './badgeColors'
import KeyList from './KeyList.vue'
import KeyringActions from './KeyringActions.vue'
import SecurityStatus from './components/security/SecurityStatus.vue'
import PausedSession from './components/security/PausedSession.vue'
import SessionPolicy from './components/security/SessionPolicy.vue'
import RingList from './RingList.vue'
import OpenRings from './OpenRings.vue'
import { useOpenRings, ringIdentity } from './composables/useOpenRings'
import type { OpenRing } from './bridge'
import { needsBackup, ringCode, useEngine, type KeySize, type BadgeColor } from './bridge'
const {
  state: s,
  network,
  tpmStatus,
  send,
  busy,
  progress,
  temporary,
  notice,
  error,
  fatal,
  message,
} = useEngine()
const marks = { checking: '○', isolated: '●', partial: '▲', unavailable: '✕' }
const networkTip = computed(() =>
  [network.value.label, ...network.value.lines, network.value.scope].join('\n'),
)
const nativeNavigation = window.webkit?.messageHandlers?.navigation
const tabs = [
  ['Atelier', 'files'],
  ['Trousseaux', 'KeyRound'],
  ['Sécurité', 'ShieldCheck'],
] as const
const desktop = ref(false)
const tpmReady = computed(() => tpmStatus.value === 'ready' && s.value.tpm)
const canOpenRing = computed(
  () => !!s.value.desktopRings.length || (tpmReady.value && !!s.value.rings.length),
)
const tpmNotice = ref<HTMLElement>()
const authorizeButton = ref<HTMLButtonElement>()
watch(tpmStatus, async () => {
  if (!authorizeButton.value || document.activeElement !== authorizeButton.value) return
  await nextTick()
  if (!authorizeButton.value) tpmNotice.value?.focus({ preventScroll: true })
})
const tpmInfo = computed(
  () =>
    ({
      ready: {
        title: 'Accès disponible',
        detail: 'Vous pouvez choisir la protection matérielle à la création d’un trousseau.',
      },
      checking: { title: 'Vérification en cours…', detail: 'Lecture des droits de la session Linux.' },
      permission: {
        title: 'Autorisation nécessaire',
        detail:
          'Linux doit ajouter votre compte au groupe tss. Une reconnexion à votre session sera ensuite nécessaire.',
      },
      authorizing: {
        title: 'Autorisation en cours',
        detail: 'Confirmez la demande dans la fenêtre d’authentification de Linux.',
      },
      relogin: {
        title: 'Reconnexion nécessaire',
        detail:
          'Autorisation enregistrée. Exportez vos éventuelles clés temporaires, puis déconnectez-vous de Linux et reconnectez-vous. Inutile de redémarrer l’ordinateur.',
      },
      blocked: {
        title: 'Accès toujours refusé',
        detail:
          'Le groupe tss est actif dans cette session. Faites vérifier les droits sur /dev/tpmrm0 et les restrictions de l’application.',
      },
      restricted: {
        title: 'Accès restreint',
        detail:
          'L’autorisation automatique est indisponible. Faites vérifier les droits sur /dev/tpmrm0 et la configuration de Linux.',
      },
      hidden: {
        title: 'Périphérique inaccessible',
        detail: 'Le TPM est détecté, mais /dev/tpmrm0 n’est pas visible depuis l’application.',
      },
      absent: {
        title: 'Périphérique non détecté',
        detail:
          'Vous pouvez créer un trousseau Linux. Un trousseau TPM existant nécessite son matériel d’origine.',
      },
      busy: { title: 'Périphérique occupé', detail: 'Réessayez dans quelques instants.' },
      error: { title: 'Périphérique indisponible', detail: 'Vérifiez le pilote et les permissions.' },
    })[tpmStatus.value],
)
const suspended = computed(() => s.value.sessionPhase === 'suspended')
const unlocked = computed(() => suspended.value || !!s.value.clipboardMs || !!s.value.profile || !!s.value.ring || !!s.value.files.length)
function openRing(op: 'openDesktop' | 'open', id: string, resumable: boolean) {
  if (resumable && s.value.profile && !temporaryRing.value)
    send({ op: 'openResumable', id, desktop: op === 'openDesktop' })
  else if (!resumable) send({ op, id })
}
const atelier = ref<InstanceType<typeof Atelier>>()
const size = ref<KeySize>(64)
const sizes = [32, 64] as const
const tab = ref(0)
const lockedNotice = computed(() =>
  !!notice.value && !error.value && s.value.lockAck && s.value.sessionPhase === 'locked' && tab.value === 0,
)
const dialog = ref<HTMLDialogElement>(),
  nameInput = ref<HTMLInputElement>(),
  draft = ref(''),
  editing = ref('')
const naming = ref<'new' | 'generate' | 'rename'>('generate')
const dialogTitle = computed(
  () => ({ new: 'Créer un trousseau', generate: 'Créer une clé', rename: 'Renommer' })[naming.value],
)
const ring = computed(() => s.value.ring)
const { opened, temporaryRing, workshopKeys, closed } = useOpenRings(s)
const browsing = ref(false)
const ringListHeading = ref<HTMLElement>()
function showCatalog() {
  go(1)
  browsing.value = !!ring.value
  nextTick(() => ringListHeading.value?.focus({ preventScroll: true }))
}
function manage(target?: OpenRing) {
  go(1)
  browsing.value = false
  if (target && ring.value && ringIdentity(target) !== ringIdentity(ring.value))
    send({ op: 'focusRing', id: target.id, desktop: target.desktop })
}
watch(
  () => ring.value && ringIdentity(ring.value),
  () => {
    browsing.value = false
    draft.value = ''
    editing.value = ''
    dialog.value?.close()
    if (tab.value === 1) window.scrollTo(0, 0)
  },
)
watch(tab, (t) => {
  if (t !== 1) browsing.value = false
})
watch(
  busy,
  (current, before) => {
    if (!current && before === 'commitRingRemoval' && !ring.value) ringListHeading.value?.focus()
  },
  { flush: 'post' },
)
provideKeyColors(workshopKeys)
const colorTarget = ref<BadgeTarget>()
// A new snapshot, native operation or lock invalidates any open draft.
watch(
  [ring, busy, fatal, () => s.value.revision],
  () => {
    colorTarget.value = undefined
  },
  { flush: 'sync' },
)
function saveColor(color: BadgeColor) {
  const target = colorTarget.value
  colorTarget.value = undefined
  if (target && ring.value && !busy.value) {
    send({ op: target.kind === 'key' ? 'setKeyColor' : 'setRingColor', id: target.id, color })
  }
}
const workText = computed(
  () =>
    (
      ({
        focusRing: 'Sélection du trousseau…',
        testOpenBackups: 'Vérification des clés des trousseaux ouverts…',
        testBackup: 'Restauration de contrôle en mémoire…',
        recover: 'Vérification de la copie et du profil…',
        export: 'Vérification de la sauvegarde…',
        updateBundle: 'Mise à jour et vérification de la sauvegarde…',
        import: 'Vérification de l’export…',
        open: 'Déverrouillage…',
        new: 'Protection du trousseau…',
        lock: 'Verrouillage…',
        authorizeResume: 'Autorisation de la reprise…',
        confirmRing: 'Vérification du mot de passe…',
        openResumable: 'Ouverture avec reprise par schéma…',
        assignKeys: 'Mise à jour des clés…',
        resolveKeys: 'Identification des clés…',
        copyText: 'Vérification et préparation de la copie…',
        prepareBatch: 'Vérification de la sélection…',
        prepareRingRemoval: 'Vérification du trousseau…',
        commitRingRemoval: 'Suppression du trousseau…',
        prepareProfileRemoval: 'Vérification des profils…',
        commitProfileRemoval: 'Suppression des profils…',
        profileRemove: 'Suppression du profil…',
        profileOpen: 'Déverrouillage du profil…',
        profileNew: 'Protection du profil…',
        profileBackup: 'Export et vérification du profil…',
        librarySave: 'Enregistrement dans le profil…',
        libraryMove: 'Mise à jour du classement…',
        profileImport: 'Restauration du profil…',
        profilePattern: 'Modification du schéma…',
        newDesktop: 'Protection du trousseau Linux…',
        openDesktop: 'Ouverture du trousseau Linux…',
      }) as Record<string, string>
    )[busy.value] || 'Opération en cours…',
)
function navigate(i: number) {
  if (busy.value || fatal.value || suspended.value || document.querySelector('dialog[open]')) return
  if (i !== 3) return go(i)
  go(0)
  nextTick(() => {
    if (!busy.value && tab.value === 0 && !document.querySelector('dialog[open]')) atelier.value?.profiles()
  })
}
function byKey(id: string) {
  go(0)
  nextTick(() => atelier.value?.filterBy(id))
}
function go(i: number) {
  if (suspended.value) return
  if (!busy.value && !fatal.value && !document.querySelector('dialog[open]') && i >= 0 && i < tabs.length) {
    tab.value = i
    message('')
  }
}
function nameDialog(op: typeof naming.value, id = '', text = '') {
  desktop.value = !tpmReady.value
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
  if (naming.value === 'generate') send({ op: 'generate', name, keyBytes: size.value })
  else if (naming.value === 'rename') send({ op: 'rename', name, id })
  else send({ op: desktop.value ? 'newDesktop' : 'new', name })
}
function shortcuts(e: KeyboardEvent) {
  if (e.ctrlKey && e.key.toLowerCase() === 'l') {
    e.preventDefault()
    send({ op: 'lock' })
  }
  if (document.querySelector('dialog[open]') || busy.value || suspended.value) return
  if (e.ctrlKey && /^[1-4]$/.test(e.key)) {
    e.preventDefault()
    navigate(Number(e.key) - 1)
    return
  }
  if (e.ctrlKey && e.key.toLowerCase() === 'o') {
    e.preventDefault()
    go(0)
    send({ op: 'add' })
  }
  if (e.ctrlKey && e.key === 'Enter' && tab.value === 0) {
    e.preventDefault()
    atelier.value?.run()
  }
}
onMounted(() => {
  document.addEventListener('keydown', shortcuts)
  window.genCypherDesktopNavigate = navigate
})
onUnmounted(() => {
  document.removeEventListener('keydown', shortcuts)
  delete window.genCypherDesktopNavigate
})
watch(
  tab,
  (value) => {
    nativeNavigation?.postMessage(value)
    window.scrollTo(0, 0)
  },
  { immediate: true },
)
watch(
  () => s.value.work.added,
  (ids) => {
    if (ids.length) tab.value = 0
  },
)
watch([busy, fatal, () => s.value.lockAck], ([v, stopped, locked]) => {
  if (v === 'lock' || stopped || locked) {
    dialog.value?.close()
    draft.value = ''
    editing.value = ''
    atelier.value?.reset()
    tab.value = 0
  }
})
const advice: Record<string, string> = {
  tpm: 'L’accès au périphérique ne suffit pas à déverrouiller un trousseau.',
  colors: 'Rouvrez le trousseau et vérifiez les droits du stockage local. Les clés restent inchangées.',
  copy: 'Choisissez « Créer une copie chiffrée » pour garder l’original.',
  destination: 'Choisissez un autre dossier ou libérez de l’espace.',
  organize: 'Retirez des références ou utilisez un autre profil.',
  relink: 'Vérifiez la source puis utilisez Relier.',
  backup: 'Testez une sauvegarde ou exportez vos clés.',
  import: 'Importez les clés ou ouvrez un autre trousseau.',
  unlock: 'Ouvrez le trousseau et le profil concernés.',
  security: 'Consultez les prérequis sous Sécurité.',
  repair: 'Examinez la récupération dans l’Atelier.',
  review: 'Vérifiez la sélection et les résultats avant de relancer.',
  check: 'Vérifiez les identifiants et la sauvegarde.',
  newBackup: 'Créez un fichier .kring dans un dossier personnel.',
  mergeBackup: 'Importez les clés manquantes ou choisissez un autre nom pour l’export.',
  backupPassword:
    'Utilisez le mot de passe de cet export ou créez une nouvelle sauvegarde sous un autre nom.',
}
</script>
<template>
  <header v-if="!nativeNavigation">
    <div class="top">
      <div class="brand"><img src="./gen-cypher.svg" alt="" width="34" /><strong>Gen-Cypher</strong></div>
      <nav aria-label="Navigation principale">
        <button
          v-for="([title, icon], i) in tabs"
          :key="title"
          :aria-current="tab === i ? 'page' : undefined"
          :disabled="!!busy || fatal || suspended"
          :title="title + ' (Ctrl + ' + (i + 1) + ')'"
          @click="go(i)"
        >
          <Icon :name="icon" :size="18" />{{ title }}
        </button>
        <button
          class="profiles-access"
          aria-haspopup="dialog"
          title="Profils (Ctrl + 4)"
          aria-keyshortcuts="Control+4"
          :disabled="!!busy || fatal || suspended"
          @click="navigate(3)"
        >
          <Icon name="pattern" :size="18" />Profils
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
          :disabled="fatal"
          :title="unlocked ? 'Verrouiller (Ctrl + L)' : 'Trousseaux verrouillés'"
          :aria-label="unlocked ? 'Verrouiller' : 'Trousseaux verrouillés'"
          @click="unlocked ? send({ op: 'lock' }) : go(1)"
        >
          <Icon :name="unlocked && !suspended ? 'unlock' : 'LockKeyhole'" :class="{ warning: suspended }" />
        </button>
      </div>
    </div>
  </header>
  <main v-if="fatal" class="session-ended">
    <section class="panel padded" role="alert">
      <Icon name="CircleAlert" class="issueText" :size="40" />
      <h1>Session interrompue</h1>
      <p>{{ notice }}</p>
      <p>Fermez la fenêtre avec <kbd>Ctrl + Q</kbd> puis relancez Gen-Cypher Desktop.</p>
      <p>
        Avant de recommencer, vérifiez les fichiers de destination et rouvrez le profil pour examiner les
        opérations interrompues. Conservez les deux versions si elles existent.
      </p>
    </section>
  </main>
  <main v-else-if="busy === 'lock'" class="session-ended" role="status">
    <section class="panel padded"><Icon name="LockKeyhole" /> Protection de la session…</section>
  </main>
  <PausedSession v-else-if="suspended" :state="s" :busy="!!busy" :error="error ? notice : ''" @send="send" />
  <main v-else :class="{ working: tab === 0 }">
    <div
      v-if="!lockedNotice && notice && (error || !s.backupTest)"
      :role="error ? 'alert' : 'status'"
      class="notice"
      :class="{ issue: error }"
    >
      <Icon :name="error ? 'CircleAlert' : s.lockAck ? 'LockKeyhole' : 'Check'" /><span
        >{{ notice
        }}<small v-if="error && s.fault" class="advice"
          >{{ advice[s.fault.action] }} · {{ s.fault.code }}</small
        ></span
      ><button v-if="error && s.fault?.action === 'confirm'" class="small-button" @click="go(2)">Sécurité</button>
      <button class="icon-button" aria-label="Fermer" @click="message('')">
        <Icon name="X" :size="16" />
      </button>
    </div>
    <BackupResult v-if="s.backupTest && tab !== 0" :result="s.backupTest" :open="!!s.ring" />
    <Atelier
      v-show="tab === 0"
      ref="atelier"
      :state="s"
      :busy="busy"
      :send="send"
      :progress="progress"
      :activity="workText"
      :active="tab === 0"
      :workshop-keys="workshopKeys"
      :opened="opened"
      :temporary-ring="temporaryRing"
      @rings="manage"
      @catalog="showCatalog"
      @security="go(2)"
      @create="nameDialog('generate')"
    >
      <template #lock-feedback>
        <div v-if="lockedNotice" class="session-note lock-feedback" role="status">
          <Icon name="LockKeyhole" />
          <span>{{ notice }}</span>
          <button v-if="s.profiles.length" class="small-button" :disabled="!!busy" @click="navigate(3)">
            Voir les profils
          </button>
          <button class="icon-button" aria-label="Fermer" @click="message('')">
            <Icon name="X" :size="16" />
          </button>
        </div>
      </template>
    </Atelier>
    <section v-if="tab === 1" class="keyring-page">
      <div class="heading">
        <div>
          <h1>Mes trousseaux</h1>
          <p>
            {{
              ring
                ? 'Toutes les clés ouvertes sont disponibles dans l’Atelier. Choisissez ici le trousseau à gérer.'
                : s.profile ? 'Repérez votre trousseau par son icône et son code. Son nom apparaît après ouverture.'
                : 'Pour reprendre par schéma, ouvrez d’abord un profil.'
            }}
            <button v-if="!s.profile" class="text-button" :disabled="!!busy" @click="navigate(3)">Voir les profils</button>
          </p>
        </div>
        <button
          v-if="!ring || browsing"
          :class="canOpenRing ? 'small-button' : 'primary-button'"
          :disabled="!!busy"
          @click="nameDialog('new')"
        >
          <Icon name="Plus" />Créer un trousseau
        </button>
        <button v-else class="small-button accent" :disabled="!!busy" @click="showCatalog">
          <Icon name="Plus" />Ouvrir un autre trousseau
        </button>
      </div>
      <OpenRings
        v-if="ring"
        :rings="opened"
        :managed="ring"
        :busy="!!busy"
        :browsing="browsing"
        @focus="manage"
        @close="send({ op: 'closeRing' })"
      />
      <div class="panel padded">
        <template v-if="!ring || browsing">
          <h2 ref="ringListHeading" tabindex="-1">
            <Icon name="LockKeyhole" />{{ ring ? 'Trousseaux verrouillés' : 'Trousseaux locaux' }}
            <span v-if="closed.linux.length + closed.tpm.length" class="count">{{
              closed.linux.length + closed.tpm.length
            }}</span>
          </h2>
          <p v-if="!s.desktopRings.length && !s.rings.length && tpmStatus !== 'checking' && !s.error">
            Aucun trousseau local pour ce compte. Créez-en un pour y conserver vos clés.
          </p>
          <p v-else-if="ring && !closed.linux.length && !closed.tpm.length && !s.error">
            Tous les trousseaux locaux sont ouverts. Vous pouvez en créer un autre.
          </p>
          <div v-if="s.profile && (closed.linux.length || closed.tpm.length)" class="resume-choice">
            <Icon :name="temporaryRing ? 'LockKeyhole' : 'pattern'" />
            <span v-if="temporaryRing">
              Mode strict · Fermez le trousseau temporaire pour permettre la reprise par schéma.
            </span>
            <span v-else>
              Reprise avec le schéma de « <bdi>{{ s.profile.name }}</bdi> » après 5 min sans activité
              <small>Choisissez la reprise pour chaque trousseau. Un seul en mode strict verrouille toute la session.</small>
            </span>
          </div>
          <RingList
            :resume="!!s.profile && !temporaryRing"
            :linux="closed.linux"
            :colors="s.ringColors"
            :hardware="closed.tpm"
            :tpm-issue="tpmReady ? '' : tpmInfo.title"
            :disabled="!!busy"
            @open="openRing"
            @remove="
              (id, desktop) =>
                send({ op: ring ? 'prepareLockedRingRemoval' : 'prepareRingRemoval', id, desktop })
            "
          />
          <div class="device-info" :data-state="tpmStatus">
            <Icon :name="['relogin', 'authorizing'].includes(tpmStatus) ? 'clock' : 'chip'" :size="21" />
            <div class="grow">
              <div role="status" aria-atomic="true" ref="tpmNotice" tabindex="-1">
                <b>TPM 2.0 · {{ tpmReady ? 'Accès disponible au périphérique' : tpmInfo.title }}</b>
                <small v-if="tpmReady && closed.tpm.length"
                  >Chaque trousseau TPM reste verrouillé jusqu’à la validation de son mot de passe sur cet
                  ordinateur.</small
                >
                <small v-else>{{ tpmInfo.detail }}</small>
              </div>
              <div v-if="!['authorizing', 'checking'].includes(tpmStatus)" class="device-actions">
                <button
                  v-if="tpmStatus === 'permission'"
                  ref="authorizeButton"
                  class="small-button accent"
                  :disabled="!!busy"
                  @click="send({ op: 'tpmAccess' })"
                >
                  Autoriser l’accès au TPM
                </button>
                <button class="text-button" :disabled="!!busy" @click="send({ op: 'init' })">
                  Revérifier
                </button>
              </div>
            </div>
          </div>
          <template v-if="!temporaryRing">
            <hr />
            <h2><Icon name="clock" />Session temporaire</h2>
            <p>
              Les clés en mémoire disparaissent au verrouillage. Exportez toute nouvelle clé avant de fermer
              la session.
            </p>
            <div class="buttons">
              <button class="small-button" :disabled="!!busy" @click="send({ op: 'session' })">
                <Icon name="clock" :size="17" />Ouvrir une session
              </button>
              <button v-if="!ring" class="small-button" :disabled="!!busy" @click="send({ op: 'import' })">
                <Icon name="upload" />Importer une sauvegarde
              </button>
            </div>
          </template>
        </template>
        <template v-else>
          <div class="line wrap ring-heading">
            <h2 class="open-ring">
              <BadgeButton
                ring
                :id="ring.id"
                :name="ring.name"
                :color="ring.color"
                :disabled="!!busy"
                @edit="colorTarget = $event"
              />
              <span class="ring-identity">
                <bdi>{{ ring.name }}</bdi>
                <small v-if="!temporary">
                  <span class="unlocked"><Icon name="unlock" :size="14" />Déverrouillé</span>
                  <span>{{ ring.desktop ? 'Linux' : 'TPM 2.0' }}</span>
                  <code>{{ ringCode(ring.id) }}</code>
                </small>
                <small v-else class="warning"><Icon name="clock" :size="15" />En mémoire uniquement</small>
              </span>
              <button
                v-if="!temporary"
                class="icon-button"
                :disabled="!!busy"
                title="Renommer le trousseau"
                aria-label="Renommer le trousseau"
                @click="nameDialog('rename', '', ring.name)"
              >
                <Icon name="Pencil" :size="16" />
              </button>
            </h2>
            <button
              v-if="s.profile && !temporary"
              class="text-button ring-resume"
              :disabled="!!busy"
              :title="ring.resumeApproved ? 'Voir les réglages de la session' : 'Autoriser ce trousseau pour ce profil avec son mot de passe'"
              @click="ring.resumeApproved
                ? go(2)
                : send({ op: 'authorizeResume', id: ring.id, desktop: ring.desktop })"
            >
              <Icon name="pattern" :size="16" />{{ ring.resumeApproved ? 'Reprise autorisée' : 'Autoriser la reprise' }}
            </button>
            <button
              v-if="ring.keys.length"
              :class="
                ring.keys.every((k) => k.covered || (k.saved && !k.tracked))
                  ? 'primary-button'
                  : 'small-button accent'
              "
              :disabled="!!busy"
              @click="go(0)"
            >
              Retour à l’atelier <Icon name="ArrowRight" :size="17" />
            </button>
          </div>
          <p v-if="temporary && ring.keys.some(needsBackup)" class="warning">
            Au verrouillage, vous perdrez les clés qui n’ont jamais été sauvegardées.
          </p>
          <p v-else-if="temporary">
            Au verrouillage, les clés en mémoire sont effacées. Vos fichiers de sauvegarde sont conservés.
          </p>
          <p v-if="ring.checksMemoryOnly" role="status" class="warning">
            Impossible de mémoriser les vérifications sur ce poste. Les contrôles restent valables pendant
            cette session.
          </p>
          <KeyringActions
            @refresh="send({ op: 'init' })"
            :keys="ring.keys"
            :busy="!!busy"
            :temporary="temporary"
            @create="nameDialog('generate')"
            @import="send({ op: 'import' })"
            @test="send({ op: 'testBackup' })"
            @export="send({ op: 'export' })"
          />
        </template>
        <div v-if="!browsing && !ring?.keys.length" class="backup-tools">
          <button class="small-button" :disabled="!!busy" @click="send({ op: 'testBackup' })">
            <Icon name="ShieldCheck" :size="17" />Tester ma sauvegarde
          </button>
          <small>Vérifiez un export .kkey ou .kring en mémoire, sans ajouter ni modifier de clé.</small>
        </div>
        <KeyList
          v-if="!browsing && ring && ring.keys.length"
          :key="ringIdentity(ring)"
          :keys="ring.keys"
          :selected="s.key"
          :files="s.profile?.files ?? []"
          @filter="byKey"
          @color="colorTarget = $event"
          :disabled="!!busy"
          @rename="(k) => nameDialog('rename', k.id, k.name)"
          @export="send({ op: 'export', id: $event })"
          @delete="send({ op: 'delete', id: $event })"
        />
        <div v-if="!browsing && ring && !temporary" class="ring-retirement">
          <small id="removal-hint">
            {{
              ring.keys.some((k) => !k.covered)
                ? 'Pour supprimer ce trousseau, testez ou exportez une sauvegarde de toutes ses clés.'
                : 'La suppression retire les clés locales. Vos fichiers, profils et sauvegardes sont conservés.'
            }}
          </small>
          <button
            type="button"
            class="small-button delete-ring"
            aria-describedby="removal-hint"
            :disabled="!!busy || ring.keys.some((k) => !k.covered)"
            @click="send({ op: 'prepareRingRemoval', id: ring.id, desktop: ring.desktop })"
          >
            <Icon name="Trash2" :size="17" />Supprimer le trousseau…
          </button>
        </div>
        <p v-if="busy" role="status">{{ workText }}</p>
      </div>
    </section>
    <section v-if="tab === 2">
      <div class="heading">
        <div>
          <h1>Sécurité</h1>
          <p>État des contrôles et paramètres de protection</p>
        </div>
      </div>
      <SessionPolicy :state="s" :rings="opened" :busy="!!busy" @send="send"
        @profiles="navigate(3)" @rings="showCatalog" />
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
        <SecurityStatus
          :state="s"
          :network="network"
          :tpm-ready="tpmReady"
          :tpm-title="tpmInfo.title"
          :tpm-detail="tpmInfo.detail"
        />
        <hr />
        <h2>Sauvegarde et récupération</h2>
        <p>
          Sauvegardez séparément vos clés, votre classement et vos documents. Conservez les mots de passe à
          part. Le fichier .kprofile protège les noms, les groupes et les identifiants des clés associées avec
          son propre schéma. Les documents et les clés secrètes restent à sauvegarder séparément.
        </p>
        <p>
          Un trousseau local conserve jusqu’à deux emplacements de sauvegarde par clé dans un index chiffré.
          L’application vérifie leurs copies à l’ouverture sans retenir la phrase secrète de l’export.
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
  <BadgeColorDialog
    v-if="colorTarget && ring && !fatal"
    :target="colorTarget"
    :temporary="temporary"
    @close="colorTarget = undefined"
    @apply="saveColor"
  />
  <dialog
    v-if="!fatal"
    class="app-dialog naming-dialog"
    ref="dialog"
    aria-labelledby="naming-title"
    @close="draft = ''"
  >
    <form class="dialog-content" @submit.prevent="save">
      <button type="button" class="icon-button dialog-close" aria-label="Fermer" @click="dialog?.close()">
        <Icon name="X" />
      </button>
      <h2 id="naming-title">
        <Icon :name="naming === 'rename' ? 'Pencil' : naming === 'generate' ? 'KeyRound' : 'LockKeyhole'" />{{
          dialogTitle
        }}
      </h2>
      <p class="dialog-description" v-if="naming === 'generate'">
        {{
          !ring || temporary
            ? 'Cette clé sera temporaire. Exportez-la avant de fermer ou de verrouiller Gen-Cypher Desktop.'
            : 'La clé sera générée dans le trousseau « ' + ring.name + ' ».'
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
        <label :class="{ unavailable: !tpmReady }"
          ><input
            type="radio"
            name="protection"
            v-model="desktop"
            :value="false"
            :disabled="!tpmReady"
          /><span
            ><b>TPM 2.0</b
            ><small>{{
              tpmReady ? 'Matériel' : tpmStatus === 'relogin' ? 'Après reconnexion' : 'Indisponible'
            }}</small></span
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
