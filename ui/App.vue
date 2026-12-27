<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import Icon from './Icon.vue'
import Atelier from './Atelier.vue'
import KeyBadge from './KeyBadge.vue'
import KeyList from './KeyList.vue'
import SecurityStatus from './components/security/SecurityStatus.vue'
import RingList from './RingList.vue'
import { ringCode, useEngine, type KeySize } from './bridge'
const {
  state: s,
  network,
  tpmStatus,
  send,
  key,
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
const unlocked = computed(() => !!s.value.profile || !!s.value.ring || !!s.value.files.length)
const atelier = ref<InstanceType<typeof Atelier>>()
const size = ref<KeySize>(64)
const sizes = [32, 64] as const
const tab = ref(0)
const dialog = ref<HTMLDialogElement>(),
  nameInput = ref<HTMLInputElement>(),
  draft = ref(''),
  editing = ref('')
const naming = ref<'new' | 'generate' | 'rename'>('generate')
const dialogTitle = computed(
  () => ({ new: 'Créer un trousseau', generate: 'Créer une clé', rename: 'Renommer' })[naming.value],
)
const ring = computed(() => s.value.ring)
const workText = computed(
  () =>
    (
      ({
        testBackup: 'Restauration de contrôle en mémoire…',
        recover: 'Vérification de la copie et du profil…',
        export: 'Vérification de la sauvegarde…',
        import: 'Vérification de l’export…',
        open: 'Déverrouillage…',
        new: 'Protection du trousseau…',
        lock: 'Verrouillage…',
        assignKeys: 'Mise à jour des clés…',
        resolveKeys: 'Identification des clés…',
        prepareBatch: 'Vérification de la sélection…',
        profileRemove: 'Suppression du profil…',
        profileOpen: 'Déverrouillage du profil…',
        profileNew: 'Protection du profil…',
        profileBackup: 'Vérification du profil…',
        profileImport: 'Restauration du profil…',
        profilePattern: 'Modification du schéma…',
        newDesktop: 'Protection du trousseau Linux…',
        openDesktop: 'Ouverture du trousseau Linux…',
      }) as Record<string, string>
    )[busy.value] || 'Opération en cours…',
)
function byKey(id: string) {
  go(0)
  nextTick(() => atelier.value?.filterBy(id))
}
function go(i: number) {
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
  if (document.querySelector('dialog[open]') || busy.value) return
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
  window.genCypherDesktopNavigate = (i) => {
    if (i === 3) {
      go(0)
      nextTick(() => atelier.value?.profiles())
    } else go(i)
  }
})
onUnmounted(() => {
  document.removeEventListener('keydown', shortcuts)
  delete window.genCypherDesktopNavigate
})
watch(
  tab,
  (value) => {
    nativeNavigation?.postMessage(value)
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
  copy: 'Choisissez « Créer une copie chiffrée » pour garder l’original.',
  destination: 'Choisissez un autre dossier ou libérez de l’espace.',
  organize: 'Retirez des références ou utilisez un autre profil.',
  relink: 'Vérifiez la source puis utilisez Relier.',
  backup: 'Testez une sauvegarde ou exportez vos clés.',
  import: 'Importez les clés ou changez de trousseau.',
  unlock: 'Ouvrez le trousseau et le profil concernés.',
  security: 'Consultez les prérequis sous Sécurité.',
  repair: 'Examinez la récupération dans l’Atelier.',
  review: 'Vérifiez la sélection et les résultats avant de relancer.',
  check: 'Vérifiez les identifiants et la sauvegarde.',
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
          :disabled="!!busy || fatal"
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
          :disabled="fatal"
          :title="unlocked ? 'Verrouiller (Ctrl + L)' : 'Trousseaux verrouillés'"
          :aria-label="unlocked ? 'Verrouiller' : 'Trousseaux verrouillés'"
          @click="unlocked ? send({ op: 'lock' }) : go(1)"
        >
          <Icon :name="unlocked ? 'unlock' : 'LockKeyhole'" />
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
  <main v-else :class="{ working: tab === 0 }">
    <div v-if="notice" role="status" class="notice" :class="{ issue: error }">
      <Icon :name="error ? 'CircleAlert' : 'Check'" /><span
        >{{ notice
        }}<small v-if="error && s.fault" class="advice"
          >{{ advice[s.fault.action] }} · {{ s.fault.code }}</small
        ></span
      ><button class="icon-button" aria-label="Fermer" @click="message('')">
        <Icon name="X" :size="16" />
      </button>
    </div>
    <div v-if="s.backupTest" class="panel test-result" role="status">
      <Icon name="ShieldCheck" class="success" />
      <div>
        <b>Test de récupération réussi</b>
        <small
          >{{ s.backupTest.recovered }}
          {{ s.backupTest.recovered === 1 ? 'clé récupérée' : 'clés récupérées' }} en mémoire.
          {{
            s.ring
              ? s.backupTest.matching + ' dans le trousseau actif.'
              : 'Aucun trousseau ouvert pour la comparaison.'
          }}
          Aucune clé ajoutée.</small
        >
      </div>
    </div>
    <Atelier
      v-show="tab === 0"
      ref="atelier"
      :state="s"
      :busy="busy"
      :send="send"
      :progress="progress"
      :activity="workText"
      :active="tab === 0"
      @rings="go(1)"
      @create="nameDialog('generate')"
    />
    <section v-if="tab === 1">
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
        <button v-else class="small-button" :disabled="!!busy" @click="send({ op: 'closeRing' })">
          <Icon name="replace" />Changer de trousseau
        </button>
      </div>
      <div class="panel padded">
        <template v-if="!ring">
          <h2><Icon name="ShieldCheck" />Trousseaux locaux</h2>
          <div class="device-info" :data-state="tpmStatus">
            <Icon
              :name="tpmReady ? 'Check' : ['relogin', 'authorizing'].includes(tpmStatus) ? 'clock' : 'chip'"
              :size="21"
            />
            <div class="grow">
              <div role="status" aria-atomic="true" ref="tpmNotice" tabindex="-1">
                <b>TPM 2.0 · {{ tpmInfo.title }}</b>
                <small>{{ tpmInfo.detail }}</small>
              </div>
              <div v-if="!['authorizing', 'checking'].includes(tpmStatus)" class="device-actions">
                <button
                  v-if="tpmStatus === 'permission'"
                  ref="authorizeButton"
                  class="text-button"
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
          <RingList
            :linux="s.desktopRings"
            :hardware="s.rings"
            :tpm-issue="tpmReady ? '' : tpmInfo.title"
            :disabled="!!busy"
            @open="(op, id) => send({ op, id })"
          />
          <hr />
          <h2><Icon name="clock" />Session temporaire</h2>
          <p>
            Les clés créées ou importées en mémoire disparaissent au verrouillage. Exportez-les pour les
            réutiliser.
          </p>
          <div class="buttons">
            <button class="small-button" :disabled="!!busy" @click="send({ op: 'session' })">
              Ouvrir une session</button
            ><button class="text-button" :disabled="!!busy" @click="send({ op: 'import' })">
              <Icon name="upload" />Importer une sauvegarde
            </button>
          </div>
        </template>
        <template v-else>
          <div class="line wrap">
            <h2 v-if="temporary"><Icon name="clock" />{{ ring.name }}</h2>
            <h2 v-else class="open-ring">
              <KeyBadge ring :fingerprint="ring.id" :size="48" />
              <span>
                {{ ring.name }}
                <small
                  >{{ ring.desktop ? 'Linux' : 'TPM 2.0' }} · <code>{{ ringCode(ring.id) }}</code></small
                >
              </span>
              <button
                class="icon-button"
                :disabled="!!busy"
                aria-label="Renommer le trousseau"
                @click="nameDialog('rename', '', ring.name)"
              >
                <Icon name="Pencil" :size="16" />
              </button>
            </h2>
            <button
              class="small-button"
              :disabled="!!busy || !ring.keys.length"
              @click="send({ op: 'export' })"
            >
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
            :files="s.profile?.files ?? []"
            @filter="byKey"
            :disabled="!!busy"
            @select="send({ op: 'select', id: $event })"
            @rename="(k) => nameDialog('rename', k.id, k.name)"
            @export="send({ op: 'export', id: $event })"
            @delete="send({ op: 'delete', id: $event })"
          />
          <div class="buttons">
            <button class="primary-button" :disabled="!!busy" @click="nameDialog('generate')">
              <Icon name="Plus" />Créer une clé
            </button>
            <button class="small-button" :disabled="!!busy" @click="send({ op: 'import' })">
              <Icon name="upload" />Importer
            </button>
            <button v-if="key" class="text-button" :disabled="!!busy" @click="go(0)">
              Retour à l’atelier <Icon name="ArrowRight" />
            </button>
          </div>
        </template>
        <div class="backup-tools">
          <button class="small-button" :disabled="!!busy" @click="send({ op: 'testBackup' })">
            Tester ma sauvegarde
          </button>
          <small
            >Test en mémoire d’un export .kkey ou .kring, sans modifier vos clés. Requis après réouverture
            avant un remplacement.</small
          >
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
          part. Le fichier .kprofile contient les noms, les groupes et les identifiants des clés associées. Il
          exclut les clés et les documents.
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
  <dialog v-if="!fatal" class="app-dialog" ref="dialog" aria-labelledby="naming-title" @close="draft = ''">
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
