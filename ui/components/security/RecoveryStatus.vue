<script setup lang="ts">
import { computed } from 'vue'
import { shortId, type WorkFile } from '../../bridge'
const props = defineProps<{ files: WorkFile[]; disabled: boolean }>()
defineEmits<{ recover: [id: string] }>()
const pending = computed(() =>
  props.files.flatMap((f) => (f.recovery ? [{ ...f.recovery, id: f.id, source: f.name }] : [])),
)
const statuses = {
  original: 'Original intact · copie absente',
  both: 'Les deux versions sont présentes',
  repair: 'Copie à vérifier · référence à réparer',
  unavailable: 'Emplacement indisponible · reconnectez le support',
}
</script>
<template>
  <section v-if="pending.length" class="panel repair">
    <h2 role="status">Traitement interrompu · {{ pending.length }} à examiner</h2>
    <p>
      La réparation vérifie le contenu de la copie avant de la classer. Elle conserve tous les fichiers
      présents.
    </p>
    <div class="pending">
      <div v-for="p in pending" :key="p.id" class="entry-recovery">
        <div>
          <b>{{ p.source }} → {{ p.name }}</b
          ><small>{{ statuses[p.state] }} · {{ p.keys.map((k) => shortId(k.id)).join(' + ') }}</small>
        </div>
        <button class="small-button" :disabled="disabled" @click="$emit('recover', p.id)">
          {{
            p.state === 'original'
              ? 'Reprendre la sélection'
              : p.state === 'unavailable'
                ? 'Revérifier'
                : 'Vérifier et réparer'
          }}
        </button>
      </div>
    </div>
  </section>
</template>
<style scoped>
.repair {
  padding: 18px;
  margin-bottom: 14px;
}
.repair h2 {
  color: #ffd69b;
}
.pending {
  max-height: 275px;
  overflow: auto;
}
.entry-recovery {
  border-top: 1px solid var(--line);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 0;
  flex-wrap: wrap;
  font-size: 14px;
  overflow-wrap: anywhere;
}
.entry-recovery small {
  display: block;
  margin-top: 6px;
}
</style>
