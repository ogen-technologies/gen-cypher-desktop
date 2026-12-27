<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import { bytes, type State, type useEngine } from './bridge'
import Icon from './Icon.vue'
import LibraryDialog from './LibraryDialog.vue'

const props = defineProps<{
  state: State
  busy: boolean
  activity: string
  organize: boolean
  previewing: boolean
  send: ReturnType<typeof useEngine>['send']
}>()
const emit = defineEmits<{ organized: []; files: [] }>()
const profile = computed(() => props.state.profile)
const section = ref('*')
const term = ref('')
const chosen = ref<string[]>([])
const dialog = ref<InstanceType<typeof LibraryDialog>>()
const group = computed(() => profile.value?.groups.find((g) => g.id === section.value))
const groups = computed(() => [
  { id: '*', name: 'Tous les fichiers' },
  { id: '', name: 'Sans groupe' },
  ...(profile.value?.groups || []),
])
const listed = computed(() =>
  (profile.value?.files ?? []).filter(
    (file) =>
      (section.value === '*' || file.group === section.value) &&
      file.name.toLocaleLowerCase().includes(term.value.trim().toLocaleLowerCase()),
  ),
)
const all = computed(() => listed.value.length > 0 && chosen.value.length === listed.value.length)
const canLoad = computed(
  () =>
    chosen.value.length > 0 &&
    chosen.value.length <= 256 &&
    listed.value.every((f) => !chosen.value.includes(f.id) || f.linked),
)
const code = (id: string) => id.slice(0, 8).toUpperCase()
const color = (id: string) =>
  ['#86caff', '#b5a3ff', '#61d9c3', '#f1bc72', '#fa9fb8'][parseInt(id[0], 16) % 5] || '#86caff'
function load(ids: string[]) {
  if (props.state.files.length) dialog.value?.open('libraryLoad', '', ids)
  else props.send('libraryLoad', '', '', undefined, ids)
}
function selectGroup(id: string) {
  section.value = id
  term.value = ''
  chosen.value = []
}
watch(term, () => (chosen.value = []))
watch(
  profile,
  async (next, old) => {
    if (!next || next.id !== old?.id) {
      selectGroup('*')
      dialog.value?.close()
    }
    if (!next) return
    if (!groups.value.some((g) => g.id === section.value)) selectGroup('*')
    if (!props.state.error) chosen.value = []
    if (props.organize && props.state.files.length) {
      await nextTick()
      if (profile.value?.id === next.id) {
        dialog.value?.open('librarySave')
        emit('organized')
      }
    }
  },
  { immediate: true, flush: 'post' },
)
</script>

<template>
  <section class="library">
    <div class="heading">
      <div>
        <h1>Bibliothèque</h1>
        <p>
          {{
            profile
              ? 'Classement enregistré automatiquement dans ce profil.'
              : 'Un espace privé pour retrouver vos fichiers par groupe.'
          }}
        </p>
      </div>
      <div class="tools" v-if="!profile">
        <button class="small-button" :disabled="busy" @click="send('profileImport')">
          <Icon name="upload" :size="17" />Restaurer
        </button>
        <button class="primary-button" :disabled="busy" @click="dialog?.open('profileNew')">
          <Icon name="Plus" />Créer un profil
        </button>
      </div>
      <div class="tools" v-else>
        <button
          class="small-button"
          :disabled="busy"
          title="Exporter les noms et groupes chiffrés"
          @click="send('profileBackup')"
        >
          <Icon name="Download" :size="17" />Sauvegarder
        </button>
        <button
          class="small-button"
          :disabled="busy"
          title="Fermer le profil et le trousseau"
          @click="send('lock')"
        >
          <Icon name="LockKeyhole" :size="16" />Tout verrouiller
        </button>
      </div>
    </div>
    <div v-if="busy" class="wait" role="status">
      {{ activity }}
      <button class="text-button" v-if="previewing" @click="send('cancel')">Fermer l’aperçu</button>
    </div>
    <template v-if="!profile">
      <div class="locked panel">
        <div class="illustration" aria-hidden="true">
          <svg width="176" height="176" viewBox="0 0 176 176" fill="none">
            <rect x="1" y="1" width="174" height="174" rx="34" fill="#162940" stroke="#304d6b" />
            <path
              d="M37 37H139L105 71H71L37 105L71 139H139"
              stroke="#5aa9fe"
              stroke-width="3"
              stroke-linejoin="round"
            />
            <g
              v-for="i in 16"
              :key="i"
              :transform="
                'translate(' + (37 + ((i - 1) % 4) * 34) + ' ' + (37 + Math.floor((i - 1) / 4) * 34) + ')'
              "
            >
              <circle r="8" fill="#234262" />
              <circle
                :r="[5, 8, 11, 12, 13].includes(i) ? 3 : 5"
                :fill="[5, 8, 11, 12, 13].includes(i) ? '#6a8eae' : '#9edbff'"
              />
            </g>
          </svg>
        </div>
        <div class="intro">
          <h2>
            {{ state.profiles.length ? 'Choisissez un profil' : 'Votre classement, protégé par schéma' }}
          </h2>
          <p v-if="organize && state.files.length" class="accent">
            Ouvrez ou créez un profil pour y classer votre sélection.
          </p>
          <p>
            Le schéma et le trousseau de connexion Linux protègent les noms, les groupes et les chemins. Vos
            documents restent à leur emplacement.
          </p>
          <p class="muted">
            <Icon name="ShieldCheck" :size="17" />Le chiffrement des fichiers et leurs clés se gèrent
            séparément.
          </p>
        </div>
      </div>
      <div class="profile-list" v-if="state.profiles.length">
        <button
          v-for="id in state.profiles"
          :key="id"
          class="profile-card"
          :disabled="busy"
          @click="send('profileOpen', id)"
        >
          <span class="avatar" :style="{ color: color(id) }"><Icon name="pattern" :size="24" /></span>
          <span
            ><b>Profil · {{ code(id) }}</b
            ><small>Ouvrir par schéma</small></span
          ><Icon name="ArrowRight" :size="18" />
        </button>
      </div>
    </template>
    <div v-else class="shelf">
      <aside class="panel side">
        <div class="person">
          <span class="avatar" :style="{ color: color(profile.id) }"><Icon name="pattern" :size="24" /></span>
          <span
            ><b :title="profile.name">{{ profile.name }}</b
            ><small>Profil · {{ code(profile.id) }}</small></span
          >
          <button
            class="icon-button"
            aria-label="Paramètres du profil"
            title="Paramètres du profil"
            :disabled="busy"
            @click="dialog?.open('profileRename', profile.name)"
          >
            <Icon name="Settings2" :size="16" />
          </button>
        </div>
        <button class="text-button pattern-button" :disabled="busy" @click="send('profilePattern')">
          Changer le schéma
        </button>
        <hr />
        <div class="line">
          <h2>Groupes</h2>
          <button
            class="icon-button"
            title="Créer un groupe"
            aria-label="Créer un groupe"
            :disabled="busy"
            @click="dialog?.open('groupNew')"
          >
            <Icon name="Plus" />
          </button>
        </div>
        <div class="folder-list">
          <button
            v-for="g in groups"
            :key="g.id"
            class="group"
            :title="g.name"
            :aria-pressed="section === g.id"
            :disabled="busy"
            @click="selectGroup(g.id)"
          >
            <Icon :name="g.id === '*' ? 'files' : 'folder'" :size="17" /><span>{{ g.name }}</span>
            <small>{{ profile.files.filter((f) => g.id === '*' || g.id === f.group).length }}</small>
          </button>
        </div>
      </aside>
      <div class="panel content">
        <div class="line wrap">
          <h2>{{ group?.name ?? (section === '' ? 'Sans groupe' : 'Tous les fichiers') }}</h2>
          <div class="tools" v-if="group">
            <button
              class="icon-button"
              aria-label="Renommer le groupe"
              title="Renommer le groupe"
              :disabled="busy"
              @click="dialog?.open('groupRename', group.name)"
            >
              <Icon name="Pencil" :size="16" />
            </button>
            <button
              class="icon-button"
              aria-label="Retirer le groupe"
              title="Retirer le groupe"
              :disabled="busy"
              @click="send('groupRemove', group.id)"
            >
              <Icon name="Trash2" :size="16" />
            </button>
          </div>
        </div>
        <div class="tools search-row">
          <label
            ><Icon name="search" :size="17" /><input
              type="search"
              placeholder="Rechercher un fichier"
              v-model="term"
              aria-label="Rechercher un fichier"
              autocomplete="off"
              spellcheck="false"
          /></label>
          <button
            v-if="state.files.length"
            class="small-button"
            :disabled="busy"
            @click="dialog?.open('librarySave')"
          >
            <Icon name="Plus" :size="17" />Classer la sélection · {{ state.files.length }}
          </button>
          <button
            class="small-button"
            :disabled="busy"
            @click="send('libraryAdd', section === '*' ? '' : section)"
          >
            <Icon name="Plus" :size="17" />Ajouter
          </button>
          <button
            v-if="profile.files.some((f) => !f.linked)"
            class="text-button"
            :disabled="busy"
            @click="send('libraryRelink')"
          >
            <Icon name="link" :size="16" />Relier par nom
          </button>
        </div>
        <div v-if="!listed.length" class="blank">
          <span class="avatar"><Icon :name="term ? 'search' : 'folder'" :size="28" /></span>
          <h3>{{ term ? 'Aucun résultat' : 'Aucun fichier ici' }}</h3>
          <p>
            {{
              term
                ? 'Essayez un autre nom.'
                : 'Ajoutez des fichiers à ce groupe ou classez votre sélection depuis Fichiers.'
            }}
          </p>
          <button v-if="!term" class="text-button" :disabled="busy" @click="emit('files')">
            Aller aux fichiers <Icon name="ArrowRight" :size="16" />
          </button>
        </div>
        <template v-else>
          <div class="line list-label">
            <label
              ><input
                type="checkbox"
                aria-label="Tout sélectionner"
                :checked="all"
                :indeterminate="chosen.length > 0 && !all"
                :disabled="busy"
                @change="chosen = all ? [] : listed.map((f) => f.id)"
              />
              {{
                chosen.length
                  ? chosen.length + (chosen.length === 1 ? ' sélectionné' : ' sélectionnés')
                  : 'Tout sélectionner'
              }}</label
            >
            <small>{{ listed.length }} {{ listed.length === 1 ? 'fichier' : 'fichiers' }}</small>
          </div>
          <div class="entries">
            <div class="entry" v-for="f in listed" :key="f.id" :class="{ marked: chosen.includes(f.id) }">
              <label>
                <input
                  type="checkbox"
                  v-model="chosen"
                  :value="f.id"
                  :disabled="busy"
                  :aria-label="'Sélectionner ' + f.name"
                />
                <Icon :name="f.encrypted ? 'LockKeyhole' : 'files'" :class="{ accent: f.encrypted }" />
                <span
                  ><b :title="f.name" dir="auto">{{ f.name }}</b
                  ><small :class="{ warning: !f.linked }"
                    >{{ f.linked ? (f.encrypted ? 'Chiffré' : 'En clair') : 'À relier' }} ·
                    {{ bytes(f.size) }} ·
                    {{ profile.groups.find((g) => g.id === f.group)?.name || 'Sans groupe' }}</small
                  ></span
                >
              </label>
              <button
                v-if="f.encrypted && f.linked && state.key"
                class="icon-button"
                :title="'Consulter ' + f.name"
                :aria-label="'Consulter ' + f.name"
                :disabled="busy"
                @click="send('libraryPreview', f.id)"
              >
                <Icon name="eye" :size="17" />
              </button>
              <button
                class="icon-button"
                :title="'Relier ' + f.name"
                :aria-label="'Relier ' + f.name"
                :disabled="busy"
                @click="send('libraryLink', f.id)"
              >
                <Icon name="link" :size="16" />
              </button>
              <button
                class="icon-button"
                :title="'Charger ' + f.name"
                :aria-label="'Charger ' + f.name"
                :disabled="busy || !f.linked"
                @click="load([f.id])"
              >
                <Icon name="ArrowRight" :size="18" />
              </button>
            </div>
          </div>
          <div v-if="chosen.length" class="tools action-bar">
            <button class="text-button" :disabled="busy" @click="dialog?.open('libraryMove', '', chosen)">
              Déplacer
            </button>
            <button
              class="text-button remove"
              :disabled="busy"
              @click="send('libraryForget', '', '', undefined, chosen)"
            >
              Retirer
            </button>
            <button class="small-button" :disabled="busy || !canLoad" @click="load(chosen)">
              Charger dans Fichiers <Icon name="ArrowRight" :size="16" />
            </button>
            <small v-if="!canLoad">Sélectionnez jusqu’à 256 fichiers reliés.</small>
          </div>
        </template>
      </div>
    </div>
    <LibraryDialog ref="dialog" :state="state" :send="send" :section="section" :busy="busy" />
  </section>
</template>

<style scoped lang="scss">
.tools,
.profile-card,
.person,
.group,
.entry,
.entry label,
.list-label label,
.muted,
.search-row label {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}
.tools {
  flex-wrap: wrap;
}
.wait {
  color: #8fceff;
  margin-bottom: 12px;
}
.locked {
  background: radial-gradient(ellipse at 10% 70%, #1a395899, transparent 58%), #121e30;
  display: flex;
  align-items: center;
  padding: 40px 6%;
  gap: 7%;
}
.illustration {
  flex: none;
}
.intro {
  max-width: 570px;
}
.intro h2 {
  font-size: 23px;
  margin-bottom: 14px;
}
p {
  font-size: 14px;
}
.muted {
  margin-top: 16px;
  font-size: 13px;
}
.accent,
.muted svg,
.avatar {
  color: #86caff;
}
p.accent {
  margin-bottom: 10px;
}
.profile-list,
.shelf {
  display: grid;
  gap: 18px;
  margin-top: 20px;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 285px), 1fr));
}
.profile-card,
.person {
  text-align: left;
  gap: 14px;
}
.profile-card {
  border: 1px solid var(--line);
  border-radius: 20px;
  padding: 22px;
  background: #131f30;
}
.profile-card:hover {
  border-color: #72bcfa;
  background: #172b44;
}
.profile-card span:nth-child(2),
.person span:nth-child(2),
.group span,
.entry label,
.entry label span {
  flex: 1;
  min-width: 0;
}
b,
small,
.group span {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.avatar {
  display: grid;
  place-items: center;
  flex: none;
  width: 46px;
  height: 46px;
  border-radius: 15px;
  background: color-mix(in srgb, currentColor 12%, transparent);
}
.shelf {
  grid-template-columns: minmax(240px, 27%) minmax(0, 1fr);
}
.side {
  padding: 22px 18px;
  align-self: start;
}
.person {
  gap: 9px;
}
.person .icon-button,
.entry .icon-button {
  min-width: 34px;
}
.pattern-button {
  min-height: 32px;
  font-size: 13px;
  margin: 6px 0 0 45px;
}
hr {
  margin: 14px 0;
}
.side h2 {
  padding-left: 11px;
  font-size: 15px;
}
.group {
  width: 100%;
  text-align: left;
  color: #b9c9df;
  padding: 11px 12px;
  border-radius: 13px;
  font-size: 14px;
}
.group:hover,
.entry:hover {
  background: #ffffff08;
}
.group[aria-pressed='true'],
.entry.marked {
  background: #25518466;
  color: #93d0ff;
}
.folder-list {
  max-height: 42vh;
  overflow: auto;
}
.content {
  padding: 24px;
  min-height: 410px;
}
.search-row {
  margin: 20px 0 12px;
}
.search-row label {
  flex: 1;
  min-width: 170px;
  height: 42px;
  padding: 0 13px;
  border: 1px solid var(--line);
  background: #0d1726;
  border-radius: 13px;
  color: var(--muted);
}
.search-row input {
  width: 100%;
  background: none;
  color: var(--fg);
  border: 0;
  outline: 0 !important;
}
.search-row label:focus-within {
  outline: 2px solid var(--color-accent);
}
.blank {
  text-align: center;
  padding: 55px 0 16px;
}
.blank .avatar {
  margin: 0 auto 15px;
}
.blank p {
  margin: 8px auto;
  max-width: 42ch;
}
.list-label {
  color: var(--muted);
  font-size: 13px;
  padding: 10px 12px;
}
.entries {
  max-height: 40vh;
  overflow: auto;
}
.entry {
  padding: 9px 10px 9px 12px;
  border-top: 1px solid var(--line);
  gap: 3px;
}
.entry label {
  cursor: pointer;
  gap: 13px;
}
.entry b {
  font-size: 14px;
}
input[type='checkbox'] {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: #7ac4ff;
  flex: none;
}
.action-bar {
  padding-top: 15px;
  border-top: 1px solid var(--line);
}
.action-bar .small-button {
  margin-left: auto;
}
.remove {
  color: #ffb1b8;
}
@media (max-width: 760px) {
  .shelf {
    grid-template-columns: 1fr;
  }
  .locked {
    flex-direction: column;
    text-align: center;
    padding: 23px;
  }
  .illustration svg {
    width: 116px;
    height: 116px;
  }
  .intro h2 {
    font-size: 18px;
    justify-content: center;
  }
  .folder-list {
    max-height: 155px;
  }
  .content {
    padding: 16px;
  }
  .entry label {
    gap: 7px;
  }
  .entry label svg {
    display: none;
  }
  .entry {
    padding-inline: 3px;
  }
  .action-bar .small-button {
    margin: 0;
  }
  .tools {
    gap: 5px;
  }
  .tools button {
    padding-inline: 12px;
  }
  .search-row label {
    min-width: 100%;
  }
  .list-label {
    padding-inline: 4px;
  }
  .heading .tools {
    gap: 8px;
  }
  .search-row button {
    margin-top: 6px;
  }
}
</style>
