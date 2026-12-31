<p align="center"><img src="ui/gen-cypher.svg" alt="" width="72" height="72"></p>
<h1 align="center">Gen-Cypher Desktop</h1>
<p align="center">Chiffrer, classer et consulter ses fichiers en local sous Linux</p>
<p align="center"><a href="README.md"><b>English</b></a> · <a href="#installer-sur-ubuntu">Installation</a> · <a href="docs/GUIDE.fr.md">Guide illustré</a> · <a href="SUPPORT.md#dépannage">Dépannage</a> · <a href="SECURITY.md">Sécurité</a> · <a href="CHANGELOG.md">Nouveautés</a></p>

Gen-Cypher Desktop fonctionne hors ligne. Vous pouvez combiner les clés de plusieurs trousseaux ouverts, retrouver vos fichiers dans un profil chiffré et [consulter des documents et des médias](docs/GUIDE.fr.md#formats-et-limites-de-consultation) sans enregistrer de copie en clair. Le moteur Rust utilise XGEN v7 de gen-cypher.

**v2.2.1** · Ubuntu 26.04 x86-64 · Interface en français · TPM 2.0 facultatif · [GPL-3.0-or-later](LICENSE)

![L’Atelier avec un profil, deux trousseaux ouverts et deux clés sélectionnées pour créer une copie chiffrée de Notes de réunion.txt](docs/images/multi-rings.png)

*Dans cet exemple, l’original reste en place. Les clés Documents et Identité seront toutes les deux nécessaires pour ouvrir la copie chiffrée. Les captures utilisent des données fictives.*

## Installer sur Ubuntu

Cherchez `gen-cypher-desktop_2.2.1_amd64.deb` et `SHA256SUMS` dans la même [version publiée sur GitHub](https://github.com/ogen-technologies/gen-cypher-desktop/releases). Si le paquet est indisponible, [compilez depuis les sources](#compiler-depuis-les-sources). Avant une [mise à jour](SUPPORT.md#passage-à-gen-cypher-desktop), [testez vos sauvegardes](docs/GUIDE.fr.md#tester-ma-sauvegarde) puis fermez l’application.

Téléchargez les deux fichiers dans un dossier vide et vérifiez leur provenance de façon indépendante. L’empreinte permet de détecter un téléchargement altéré. Elle ne prouve pas l’identité de l’éditeur. Depuis ce dossier, lancez la vérification suivie de l’installation.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_2\.2\.1_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_2.2.1_amd64.deb
```

Ouvrez **Gen-Cypher Desktop** depuis la grille des applications ou lancez `gen-cypher-desktop` avec votre compte utilisateur. La commande `gen-cypher-desktop --version` indique la version installée. [Voir le premier démarrage](docs/images/desktop.png).

## Faire un premier essai avec un fichier sans importance

1. Dans **Trousseaux → Session temporaire**, choisissez **Ouvrir une session** puis **Créer une clé**. Les clés temporaires disparaissent au verrouillage, après cinq minutes d’inactivité ou à la fermeture.
2. Cliquez sur **Exporter le trousseau**. Conservez la sauvegarde chiffrée et sa phrase secrète séparément. Vérifiez l’export avec **Tester ma sauvegarde**.
3. Dans **Atelier → Chiffrer**, ajoutez un document d’essai, cochez la clé puis choisissez **Créer une copie chiffrée**. Gardez l’original.
4. Une fois toutes vos clés temporaires sauvegardées, verrouillez avec **Ctrl + L**. Dans **Trousseaux**, choisissez **Importer une sauvegarde**. Dans **Atelier → Déchiffrer**, ajoutez le fichier `.gcypher`, choisissez **Restaurer une copie** dans un autre dossier privé et comparez la copie à l’original.

**Gardez les originaux jusqu’à la réussite de [l’essai de récupération](docs/GUIDE.fr.md#premier-essai-et-récupération).** Un fichier peut exiger une à huit clés distinctes. La perte d’une seule de ces clés peut le rendre définitivement illisible. Aucun audit de sécurité indépendant de l’application et de son intégration de XGEN n’accompagne cette version.

## Que faut-il conserver ?

| Fichier | Contenu | Pour le retrouver |
| --- | --- | --- |
| `.gcypher` | Le contenu chiffré du fichier | Gardez-en une copie séparée. L’Atelier [retrouve les clés nécessaires](docs/GUIDE.fr.md#protéger-un-lot-avec-plusieurs-clés) parmi les trousseaux ouverts. |
| `.kkey` ou `.kring` | La sauvegarde chiffrée d’une clé ou d’un trousseau | [Exportez chaque trousseau](docs/GUIDE.fr.md#utiliser-plusieurs-trousseaux-ensemble) après l’ajout de clés. Gardez les phrases secrètes à part. |
| `.kprofile` | Les références des fichiers, les groupes et les associations de clés enregistrées | [Organisez vos fichiers](docs/GUIDE.fr.md#organiser-des-fichiers-par-profil) avant l’export. Pour tout retrouver, gardez le schéma de l’export, les fichiers eux-mêmes et leurs clés. |

**Reprise par schéma.** Ouvrez le profil, puis choisissez **Ouvrir avec reprise** pour chaque trousseau local. Si plusieurs trousseaux sont déjà ouverts, **Gérer la reprise** indique combien sont autorisés et permet de choisir les autres. Vérifiez la mention **Suspension après 5 min** en bas de l’Atelier. Vous pourrez alors [reprendre avec le schéma](docs/GUIDE.fr.md#quand-la-session-se-verrouille) après cinq minutes sans interaction. Un trousseau temporaire ou en mode strict entraîne un verrouillage complet. **Ctrl + L** révoque toujours la reprise.

**Consultation masquée.** Dans la [visionneuse](docs/GUIDE.fr.md#copier-depuis-la-visionneuse), utilisez **Copier tout** pour copier un texte ou un PDF compatible sans l’afficher. **Dévoiler** et **Masquer** partagent le raccourci **Ctrl + R**. Le contenu se masque au changement de fenêtre.

**Un fichier ajouté reste temporaire.** Pour le retrouver après redémarrage, ouvrez un profil et utilisez **Organiser** ou glissez la sélection sur un groupe.

**Le texte copié est accessible aux autres applications.** Le [bouton de copie sur chaque ligne compatible](docs/GUIDE.fr.md#copier-le-texte-directement-depuis-latelier) fonctionne pour les textes et certains PDF. Gen-Cypher retire sa copie après 30 secondes. L’historique du presse-papiers peut la conserver.

## Compiler depuis les sources

Installez les [prérequis Linux](docs/BUILD.md) puis exécutez ces commandes à la racine du projet.

```sh
npm ci --ignore-scripts
npm run desktop
```

Relancez ensuite l’application avec `./scripts/gen-cypher-desktop`. Le guide explique aussi comment [construire et vérifier la distribution](docs/GUIDE.fr.md#construire-et-vérifier-la-distribution).

[Guide illustré](docs/GUIDE.fr.md) · [Dépannage](SUPPORT.md#dépannage) · [Voyant réseau](docs/GUIDE.fr.md#lire-le-voyant-réseau) · [Contrôles de sécurité](docs/CONTROLES.fr.md) · [Signaler une faille](SECURITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Contribuer](CONTRIBUTING.md) · [Licences tierces](THIRD_PARTY.md)
