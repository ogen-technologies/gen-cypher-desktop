# Contrôles de Gen-Cypher Desktop

Cette grille décrit les protections et les moyens de les vérifier. Les essais utilisent des fichiers fictifs et des clés jetables. Une vérification locale ne garantit ni la sécurité d’un poste compromis ni la disponibilité future des sauvegardes.

## Protection des données

| Nº | Comportement attendu | Comment le vérifier |
| --- | --- | --- |
| 01 | Aucune destination de chiffrement présélectionnée. Le bouton indique le traitement et le nombre de fichiers. | Ajouter un fichier. Vérifier que Ctrl + Entrée reste sans effet avant le choix. Changer les clés d’un fichier après le choix réinitialise la destination. Dans la confirmation GTK, Entrée annule par défaut. Une nouvelle tentative demande un nouveau choix. |
| 02 | Le moteur refuse de remplacer un original dès qu’une clé requise manque de sauvegarde vérifiée dans la session. | Choisir A et B, tester uniquement A. Essayer aussi de déplacer la sauvegarde entre préparation et exécution. La copie avec conservation reste disponible. |
| 03 | Le test d’une sauvegarde restaure les clés dans un trousseau isolé puis le libère. | Comparer les résultats avec et sans trousseau ouvert. Essayer une phrase incorrecte et vérifier que les clés actives restent inchangées. |
| 04 | Une session temporaire signale la perte des clés au verrouillage et permet un export du trousseau entier. | Exporter, verrouiller, ouvrir une session vierge puis importer et restaurer un document d’essai. |
| 05 | Le verrouillage annule les dialogues et interrompt les traitements. La progression, la lecture automatique et le signal de vie de la visionneuse ne repoussent pas le délai. | Tester Ctrl + L dans un dialogue, pendant un chiffrement ou une restauration et dans la visionneuse. Contrôler aussi les signaux du bureau sur le poste cible. |
| 06 | Les intentions de chiffrement de documents classés restent dans le profil local chiffré jusqu’à la mise à jour des références. | Simuler une interruption avant publication, après publication ou après suppression de la source. Une copie altérée doit empêcher la réparation. Une copie valide déjà classée conserve son groupe, sans doublon. |
| 07 | Le moteur vérifie l’ensemble du lot avant le premier traitement. Les contrôles finaux restent actifs. | Créer une collision sur la deuxième sortie. Contrôler le refus du lot, une destination déplacée, la publication d’un fichier anonyme vide, la place réservée pour une copie en attente et une erreur simulée de disque plein. |
| 08 | Une sélection multiple ne déclenche jamais une restauration en clair. | Cocher deux documents chiffrés. Choisir explicitement la restauration puis vérifier le libellé du sélecteur GTK. |

## Architecture et frontières de confiance

| Nº | Contrôle | Point de vérification |
| --- | --- | --- |
| 09 | Commandes typées avec rejet des champs inconnus et validation des paramètres. | `src/commands.rs` et `ui/bridge/commands.ts`. Un chemin fourni à une commande qui n’en attend aucun est refusé. |
| 10 | Les commandes internes et les jetons d’exécution restent hors de l’interface web. | Essais de décodage de commandes réservées dans le type public. |
| 11 | Le moteur décide de l’admissibilité du lot et de la publication. GTK collecte les choix et les confirmations. | Tests directs du moteur dans `tests/profiles.py`. |
| 12 | Les révisions et le contexte actif limitent les actions obsolètes. | Réutiliser une révision, un profil ou une génération de trousseau antérieurs. |
| 13 | La fenêtre sérialise les demandes, le moteur consomme chaque plan une fois. | Double-cliquer avant la réponse de GTK, réutiliser un jeton ou envoyer une annulation tardive. Le verrouillage reste prioritaire. |
| 14 | Les choix GTK, limites et déclarations communes sont regroupés. | `native/contract.h` et génération des constantes Rust par `build.rs`. |
| 15 | Seules les métadonnées nécessaires au rendu sont projetées. | Examiner les listes de champs autorisés dans `src/projection.rs` et les tests associés. Les données imbriquées des clés, erreurs et récupérations sont filtrées elles aussi. |
| 16 | Avant suppression d’une clé, GTK propose sa sauvegarde et précise les limites des références connues. | Vérifier les fichiers liés dans le profil ouvert. Les autres profils et les documents extérieurs restent inconnus. |
| 17 | La reconnexion d’un fichier associé vérifie son identité et son contenu avec les clés. | Essayer un autre document valide. Sans identité mémorisée, vérifier la provenance manuellement. |
| 18 | Les erreurs ont un code, une catégorie et une action. Les échecs d’authentification restent génériques. | `src/error.rs` et conseils dans l’interface. |
| 19 | Les délais, pertes de canal et arrêts du moteur invalident la session affichée. | Suspendre le moteur de test sous Xvfb et demander le verrouillage. Vérifier l’arrêt du processus, le voyant rouge et le rejet des états tardifs. Contrôler aussi les délais sur les supports lents. |
| 20 | La page embarquée utilise une politique de sécurité fondée sur les empreintes des ressources. | `tests/security.test.mjs` recalcule les empreintes et inspecte la configuration native. Les tests de bureau lancent WebKitGTK. |

## Interface, tests et diffusion

| Nº | Repère | Vérification |
| --- | --- | --- |
| 21 | Clés mémorisées, détectées ou authentifiées, puis contenu vérifié. | Comparer une association de profil, un manifeste valide et une lecture intégrale. Une lecture multimédia à la demande ne valide que les segments lus. |
| 22 | Résumé des clés sélectionnées pendant la recherche. | Filtrer un trousseau contenant plus de cinq clés. |
| 23 | Explication de l’action principale désactivée. | Retirer les clés, la destination ou la sauvegarde et lire le conseil. |
| 24 | Bilan par fichier et resélection limitée aux échecs admissibles. | Vérifier les fichiers réussis, non traités, interrompus et en échec. La resélection attend une nouvelle décision. |
| 25 | Progression du fichier et du lot, débit et temps estimé. | Observer les étapes de chiffrement et de vérification. Le temps restant du lot tient compte du volume déjà traité et de la fraction du fichier en cours. Il reste indicatif. |
| 26 | Distinction entre configuration, contrôle effectif et protection indisponible. | Comparer les observations de la page Sécurité avant et pendant une consultation. Le voyant couvre l’accès IP direct. |
| 27 | Les fichiers masqués ou hors du mode actif sont exclus du lot. | Filtrer, changer de groupe, de mode ou de trousseau et vérifier le compteur avant validation. |
| 28 | Navigation au clavier, focus, annonces, zoom et réduction des animations. | Tester les raccourcis GTK, les dialogues et différentes largeurs. Compléter avec un lecteur d’écran sur le poste cible. |
| 29 | Aide contextuelle sur le profil, le trousseau, les clés et leur récupération. | Déplier l’aide sous l’Atelier. |
| 30 | Les noms restent visibles et retirer une source ne garantit pas son effacement physique. | Lire l’avertissement de remplacement et la confirmation native. |
| 31 | Liste de fichiers, lignes, destination, bilan, progression, récupération et sécurité séparés. Les sélections de fichiers et de clés ont chacune leur logique dédiée. | `ui/components/`, `ui/composables/` et `ui/bridge/`. |
| 32 | Modules dédiés au contrôle préalable, aux sauvegardes, au lot et à la récupération. | `src/preflight.rs`, `src/backups.rs`, `src/batch.rs` et `src/recovery.rs`. |
| 33 | Réutilisation de l’inventaire récent et limitation des événements de progression. | L’actualisation explicite relit les capacités. Les contrôles de publication utilisent le système de fichiers courant. |
| 34 | Essais Rust, Chromium, GTK, WebKitGTK, Secret Service et compatibilité. | Suivre la [matrice de tests](BUILD.md). Les anciens exécutables doivent venir d’une source de confiance. Lire les scénarios ignorés. |
| 35 | Cohérence des manifestes, du paquet, des sources, des licences et des empreintes. | Exécuter `npm run release` puis `npm run verify:release`. Contrôler aussi les captures référencées, les liens locaux et les noms de paquets dans les guides. Suivre la [procédure de diffusion](RELEASING.md). |

## Comment reproduire les contrôles

| Périmètre | Essais automatisés | Vérification complémentaire |
| --- | --- | --- |
| 01–08 · Protection des données | `src/files.rs`, `src/storage.rs`, `src/backups.rs`, `src/preflight.rs` et `src/recovery.rs` testent les refus et les interruptions. `tests/profiles.py` pilote le moteur dans une session de test. | Restaurer des documents fictifs sur un second support et comparer les octets. Vérifier le verrouillage de session et la veille sur le poste cible. |
| 09–20 · Frontières de confiance | Les tests de commandes, du moteur et du shell couvrent les révisions, la révocation et les métadonnées. `tests/security.test.mjs` examine les ressources et la configuration. `tests/display.py` lance GTK et WebKitGTK. | Vérifier les autorisations du bureau, le TPM physique, polkit et les changements de session. |
| 21–30 · Interface | `tests/ui.test.mjs` pilote Chromium. Les essais du bureau contrôlent notamment les dialogues, la consultation et l’indicateur réseau. | Tester un lecteur d’écran, les contrastes et le zoom sur le matériel cible. |
| 31–35 · Projet et distribution | La CI vérifie les types, le formatage, les tests, les dépendances et la distribution. Les tests de compatibilité supplémentaires utilisent les exécutables historiques disponibles localement. | Examiner les scénarios ignorés, reconstruire l’archive dans un dossier vierge et tester l’installation sur un système jetable. |

Cette grille décrit des comportements contrôlables. Elle ne constitue ni une certification ni un audit de sécurité indépendant.

## Limites à examiner avant diffusion

Les essais sous Xvfb et avec un TPM simulé doivent être complétés sur le matériel cible, sous Wayland et lors d’une vraie mise en veille. Une panne entre la publication et la mise à jour du profil peut laisser plusieurs versions. Garder les documents et leurs sauvegardes de clés sur des supports indépendants. Les traitements temporaires et les restitutions en clair n’ont pas de journal persistant.

Consulter le [guide utilisateur](../README.fr.md), le [dépannage](../SUPPORT.md) et les [limites de sécurité](../SECURITY.md).
