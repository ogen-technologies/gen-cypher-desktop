<script setup lang="ts">
import { ref, onBeforeUnmount } from 'vue'
import Icon from '../../Icon.vue'

defineProps<{ disabled: boolean }>()
const dialog = ref<HTMLDialogElement>()
onBeforeUnmount(() => dialog.value?.close())
</script>
<template>
  <button
    class="text-button workshop-help"
    aria-haspopup="dialog"
    :disabled="disabled"
    @click="dialog?.showModal()"
  >
    <Icon name="Info" :size="16" />Aide
  </button>
  <dialog ref="dialog" class="app-dialog workshop-guide" aria-labelledby="guide-title">
    <div class="dialog-content">
      <h2 id="guide-title">Utiliser l’Atelier</h2>
      <button class="icon-button dialog-close" aria-label="Fermer" @click="dialog?.close()">
        <Icon name="X" />
      </button>
      <h3><Icon name="pattern" />Profils <kbd>Ctrl + 4</kbd></h3>
      <p>
        Un profil protège votre classement par schéma. Avec <b>Organiser</b>, enregistrez les références de
        vos fichiers et leurs groupes. Vous pouvez aussi glisser la sélection sur un groupe ou « Sans groupe
        ». Les documents restent à leur emplacement. « Exporter le profil » crée une sauvegarde du classement
        déjà enregistré, protégée par son propre schéma.
      </p>
      <h3><Icon name="KeyRound" />Trousseaux <kbd>Ctrl + 2</kbd></h3>
      <p>
        Ouvrez plusieurs trousseaux pour réunir leurs clés. Dans Trousseaux, la sélection désigne le trousseau
        à gérer et à exporter. Les autres restent ouverts. Une clé présente dans plusieurs trousseaux compte
        une seule fois.
      </p>
      <p>
        Choisissez les clés du lot ou cliquez sur les pastilles d’un fichier pour personnaliser son choix.
        Toutes les clés cochées pour ce fichier sont indispensables. Comparez les identifiants, les couleurs
        peuvent se répéter.
      </p>
      <h3><Icon name="clock" />Suspendre ou verrouiller</h3>
      <p>
        Ouvrez le profil, puis choisissez <b>Ouvrir avec reprise</b> pour chaque trousseau local.
        Pour un trousseau déjà ouvert, utilisez <b>Activer la reprise</b>. Si plusieurs sont ouverts,
        cliquez sur <b>Gérer la reprise</b> et choisissez les trousseaux à autoriser.
        Vérifiez la mention « Suspension après 5 min ». Un trousseau temporaire ou en mode strict
        impose le verrouillage complet. <kbd>Ctrl + L</kbd> ferme tous les trousseaux et désactive la reprise.
      </p>
      <h3><Icon name="ShieldCheck" />Vérification et sauvegardes</h3>
      <p>
        Les clés mémorisées ou détectées restent à confirmer. L’authentification vérifie le manifeste et «
        Contenu vérifié » indique une lecture intégrale réussie.
      </p>
      <p>
        Exportez les clés temporaires avant de verrouiller <kbd>Ctrl + L</kbd>. Un trousseau local revérifie
        ses sauvegardes connues à l’ouverture. Si une copie a été déplacée, utilisez
        <b>Tester ma sauvegarde</b> pour la retrouver. Gardez séparément les documents, les clés et le profil.
      </p>
      <h3><Icon name="eye" />Consulter en mémoire</h3>
      <p>
        Pour copier tout le texte sans ouvrir la visionneuse, utilisez l’icône
        <Icon name="copy" :size="15" /> sur la ligne du fichier. Vérifiez le nom dans la fenêtre de
        confirmation. « Effacer la copie » permet de la retirer avant les 30 secondes.
      </p>
      <p>
        La visionneuse s’ouvre masquée. Pour un texte ou un PDF compatible, <b>Copier tout</b>
        (<kbd>Ctrl + Maj + C</kbd>) fonctionne sans l’afficher. Cliquez sur <b>Dévoiler</b>
        (<kbd>Ctrl + R</kbd>) pour lire et copier un passage avec <kbd>Ctrl + C</kbd>.
        Changer de fenêtre masque à nouveau le contenu. La visionneuse retire sa copie du
        presse-papiers partagé après 30 secondes, mais un historique peut la conserver.
      </p>
      <h3><Icon name="files" />Sélection <kbd>Ctrl + O</kbd></h3>
      <p>
        Les lignes masquées par un filtre sont exclues du traitement. Changer de groupe efface la sélection.
        Les noms restent visibles sur le disque.
      </p>
    </div>
  </dialog>
</template>
<style lang="scss">
.workshop-guide {
  width: min(520px, 93vw);
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 15px;
    margin-top: 20px;
    color: #b9daff;
  }
  kbd {
    font-size: 12px;
    white-space: nowrap;
  }
  p {
    color: #c3d1e4;
    font-size: 14px;
    margin-top: 6px;
  }
}
</style>
