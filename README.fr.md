<p align="center"><img src="ui/gen-cypher.svg" alt="" width="72" height="72"></p>
<h1 align="center">Gen-Cypher Desktop</h1>
<p align="center">Chiffrement local et consultation temporaire de fichiers sous Linux</p>
<p align="center"><a href="README.md"><b>English</b></a> · <a href="docs/BUILD.md">Compilation</a> · <a href="SUPPORT.md">Dépannage</a> · <a href="SECURITY.md">Sécurité</a> · <a href="CHANGELOG.md">Nouveautés</a></p>

Gen-Cypher Desktop permet de chiffrer des fichiers, de les classer dans un profil chiffré et de consulter les documents et médias pris en charge sans enregistrer de copie en clair. Le moteur Rust utilise XGEN v7 de gen-cypher. L’application fonctionne hors ligne, avec une interface en français.

**v1.0.0 · Ubuntu 26.04 x86-64 · GPL-3.0-or-later**

![Dans l’Atelier, Notes de réunion.txt est sélectionné avec deux clés et l’option Créer une copie chiffrée](docs/images/library.png)

*Les captures utilisent des données fictives. Ici, l’original reste en place. Les deux clés Documents et Voyages seront nécessaires pour ouvrir la copie chiffrée.*

Conserver les originaux jusqu’à la réussite d’un [essai de récupération](#premier-essai-et-récupération). Aucun audit de sécurité indépendant de l’application et de son intégration de XGEN n’accompagne cette version.

## Installer la v1.0.0

Chercher `gen-cypher-desktop_1.0.0_amd64.deb` et `SHA256SUMS` dans les [versions publiées sur GitHub](https://github.com/ogen-technologies/gen-cypher-desktop/releases). Si le paquet est indisponible, [compiler depuis les sources](#compiler-et-démarrer).

Télécharger les deux fichiers de la même version dans un dossier vide. Vérifier leur provenance auprès de l’éditeur. Une empreinte permet de détecter un téléchargement altéré. Elle ne prouve pas l’identité de l’éditeur. Depuis ce dossier, lancer la vérification suivie de l’installation avec APT.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_1\.0\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_1.0.0_amd64.deb
```

Ouvrir **Gen-Cypher Desktop** dans le menu des applications ou lancer `gen-cypher-desktop` depuis la session graphique du compte utilisateur. La commande `gen-cypher-desktop --version` indique la version installée. [Voir le premier démarrage](docs/images/desktop.png).

**Mise à jour d’une installation existante** — Tester les sauvegardes puis fermer l’application avant l’installation. APT peut proposer de retirer le paquet précédent. Gen-Cypher Desktop ouvre les anciens fichiers `.krypted` sans conversion et crée les nouveaux fichiers chiffrés avec l’extension `.gcypher`. Le dossier de données historique est réutilisé si le nouveau dossier est absent. En présence de deux dossiers, consulter [le guide de récupération](SUPPORT.md).

## Compiler et démarrer

Installer les [prérequis Linux](docs/BUILD.md). Depuis la racine du projet, exécuter ces commandes avec le compte utilisateur.

```sh
npm ci --ignore-scripts
npm run desktop
```

`npm run desktop` compile et lance l’application. Pour la rouvrir sans recompiler, utiliser `./scripts/gen-cypher-desktop`. La commande `npm run dev` prévisualise seulement l’interface sans le moteur Rust.

## Prise en main

[Premier essai](#premier-essai-et-récupération) · [Tester une sauvegarde](#tester-ma-sauvegarde) · [Choisir les clés](#protéger-un-lot-avec-plusieurs-clés) · [Organiser les fichiers](#organiser-des-fichiers-par-profil) · [Reprendre après une interruption](#après-une-interruption)

### Lire le voyant réseau

Survoler ou activer le voyant dans la barre de titre pour afficher le détail. **Sécurité** (**Ctrl + 3**) reprend les mêmes contrôles pour l’interface GTK, WebKit, le moteur et la visionneuse. Le voyant décrit les accès réseau directs de Gen-Cypher Desktop. Il fonctionne aussi lorsque l’ordinateur est connecté à Internet. Aucune requête de test ne sort du poste.

| Indication | Signification |
| --- | --- |
| Gris · Traitement local | Vérification en cours ou prévisualisation web sans preuve fournie par Linux. |
| Vert · Réseau isolé | Le filtre hérité par les processus de Gen-Cypher Desktop bloque la création de sockets IPv4 et IPv6. Les contrôles requis ont réussi. |
| Orange · Isolation partielle | Un accès reste possible ou une partie du contrôle est incomplète. Le détail signale par exemple un descripteur déjà ouvert, un processus WebKit non confirmé ou une demande d’autorisation TPM externe. |
| Rouge · Isolation indisponible | Une protection a échoué ou le moteur est indisponible. Si la visionneuse ne confirme pas son isolation, elle ne reçoit pas le contenu déchiffré. |

Les échanges locaux nécessaires au bureau, au trousseau Linux et au son restent permis. Ces services indépendants et les dossiers synchronisés ou montés à distance peuvent communiquer avec l’extérieur. Le voyant ne couvre pas ces chemins indirects. Voir la [portée des contrôles](SECURITY.md) et le [dépannage](SUPPORT.md).

### Premier essai et récupération

1. Dans **Sécurité**, vérifier l’état du TPM et du swap. Utiliser une session graphique utilisateur, de préférence Wayland. Ne pas lancer l’application en tant que root.
2. Dans **Trousseaux**, choisir **Ouvrir une session** sous **Session temporaire** pour un essai sans TPM. Pour conserver les clés sur ce poste, choisir **Créer un trousseau**, puis **TPM 2.0** ou **Linux**. Utiliser une phrase secrète unique de 12 caractères au minimum et de 1 024 octets UTF-8 au maximum.
3. Choisir **Créer une clé**, lui donner un nom et sélectionner **32 octets** ou **64 octets**. **Exporter** crée une sauvegarde individuelle `.kkey`. **Exporter le trousseau** crée une sauvegarde `.kring` contenant toutes les clés au moment de l’export. Utiliser une phrase indépendante. Conserver l’export sur un autre support et sa phrase séparément.
4. Choisir **Tester ma sauvegarde** et saisir la phrase de l’export. Vérifier que la mention **Sauvegarde vérifiée** apparaît sur chaque clé à utiliser.
5. Dans **Atelier → Chiffrer**, sélectionner un document d’essai, cocher les clés dans **Clés du lot** et choisir **Créer une copie chiffrée**. Garder l’original pour la comparaison.
6. Après avoir sauvegardé toutes les clés temporaires, verrouiller avec **Ctrl + L**. Dans **Trousseaux**, choisir **Importer une sauvegarde** pour retrouver les clés dans une nouvelle session temporaire.
7. Dans **Atelier → Déchiffrer**, sélectionner le fichier `.gcypher`. **Consulter en mémoire** ouvre un aperçu. Pour tester la récupération complète, choisir **Restaurer une copie** dans un dossier privé distinct et comparer la copie en clair avec l’original.

Pour changer d’ordinateur ou de TPM, créer un nouveau trousseau sur l’appareil cible, l’ouvrir puis importer la sauvegarde. Les clés y sont scellées à nouveau. Un doublon d’identifiant garde son nom local. Actualiser la sauvegarde après chaque création de clé.

## Trousseaux et sauvegardes

### Reconnaître un trousseau

Chaque ligne présente un pictogramme coloré, le type de protection, un code public et l’état du trousseau. Le nom et le contenu restent masqués avant le déverrouillage. Le même code apparaît dans la demande de mot de passe puis dans le trousseau ouvert. Le pictogramme sert de repère visuel et peut être partagé par plusieurs trousseaux.

![Liste des trousseaux Linux et TPM avec des identifiants fictifs](docs/images/rings.png)

### Choisir une protection locale

| Choix | Conditions de réouverture | À retenir |
| --- | --- | --- |
| **TPM 2.0** | Phrase secrète et TPM d’origine accessible | Protection matérielle du facteur local. Le fichier `.kdb` reste lié à ce TPM. |
| **Linux** | Phrase secrète et facteur enregistré dans le trousseau de connexion Linux via Secret Service | Fonctionne sans accès au TPM. Conserver un export portable avant de remplacer ou réinitialiser le trousseau de connexion. |
| **Session temporaire** | Import d’une sauvegarde après chaque verrouillage | Utile pour vérifier une restauration ou travailler sans stockage local des clés. |

Si Linux refuse l’accès au TPM, choisir **Linux** pour créer un nouveau trousseau persistant. Les anciens trousseaux TPM gardent leur protection. Pour retrouver l’accès matériel, consulter le [dépannage](SUPPORT.md). Sur un poste compatible, **Autoriser l’accès au TPM** propose de faire ajouter le compte au groupe `tss` par Linux. Cette autorisation concerne tous les programmes du compte. Si **Reconnexion nécessaire** apparaît, exporter les clés temporaires, fermer complètement la session Linux puis se reconnecter. Relancer Gen-Cypher Desktop et vérifier la mention **Accès disponible**. Aucun redémarrage du PC n’est normalement nécessaire. Si **Accès toujours refusé** apparaît, suivre le [diagnostic de la session](SUPPORT.md).

Une clé de **session temporaire** disparaît à la fermeture ou au verrouillage. Utiliser **Sauvegarder maintenant** dans l’Atelier pour exporter tout le trousseau avant de quitter. Une copie chiffrée avec une clé perdue reste inutilisable, même si son original existe encore.

### Tester ma sauvegarde

1. Dans **Trousseaux**, choisir **Tester ma sauvegarde** et sélectionner un fichier `.kkey` ou `.kring`.
2. Saisir la phrase de l’export dans la fenêtre native. Le moteur restaure les clés dans un trousseau isolé en mémoire, vérifie leurs identifiants et libère ce trousseau. Le résultat indique le nombre de clés récupérées et le nombre de correspondances avec le trousseau actif. Aucune clé n’y est ajoutée.
3. Pour remplacer des originaux, ouvrir le trousseau concerné puis tester, importer ou exporter les sauvegardes couvrant **chaque clé du lot**, exceptions comprises. Plusieurs sauvegardes peuvent se compléter. Garder les supports connectés. Un verrouillage, un changement de trousseau ou le déplacement de la sauvegarde nécessite un nouveau contrôle. **À retester** indique qu’une sauvegarde a déjà été enregistrée mais que le moteur ne dispose plus d’un contrôle valide pour cette session.
4. Vérifier aussi la restauration complète d’un document d’essai, sur un autre support si possible. Un test réussi ne garantit ni la disponibilité future du support ni la conservation de la phrase secrète.

![Test réussi pour Documents et Voyages dans le trousseau Travail. La clé Archives reste à sauvegarder.](docs/images/keys.png)

Dans cet exemple, la sauvegarde contient les deux clés nécessaires à l’ouverture de la copie de `Notes de réunion.txt`. La clé **Archives** reste à sauvegarder. Un test réussi peut aussi indiquer zéro correspondance si aucun trousseau n’est ouvert ou si les clés appartiennent à un autre trousseau.

**La perte d’une clé obligatoire rend les fichiers concernés inaccessibles.** Il n’existe pas de récupération universelle. Une réinitialisation du TPM, un changement de carte mère ou la perte du mot de passe local nécessitent une sauvegarde portable et son mot de passe. Des essais erronés répétés peuvent entraîner un blocage temporaire du TPM. L’accès à `/dev/tpmrm0` dépend des permissions du poste et de la configuration de la hiérarchie propriétaire. Gen-Cypher Desktop ne réinitialise pas le TPM et laisse la hiérarchie propriétaire intacte.

### Choisir et reconnaître ses clés

![Choix de la taille XGEN lors de la création](docs/images/create-key.png)

Une clé XGEN peut contenir **32 octets (256 bits)** ou **64 octets (512 bits)**. Ces chiffres désignent la longueur de la clé. Le choix de 64 octets reste proposé par défaut pour assurer la continuité avec la version 0.1.0. Les deux tailles peuvent cohabiter dans un même trousseau. La clé de protection du catalogue conserve sa taille de 64 octets.

Les couleurs et le dessin des clés dépendent de leur identifiant public. Ils restent stables après renommage et import. Plusieurs clés peuvent partager une couleur ou un dessin. Dans **Trousseaux**, ouvrir le détail de la clé pour comparer son identifiant complet. Cette sélection sert à gérer la clé. Le choix des clés de chiffrement se fait dans l’Atelier.

## Fichiers et profils dans l’Atelier

### Protéger un lot avec plusieurs clés

1. Dans **Atelier**, ajouter les fichiers, cocher ceux à traiter et choisir **Chiffrer**. Dans **Clés du lot**, cocher de **1 à 8 clés** du même trousseau, en mélangeant les deux tailles si nécessaire.
2. Pour une exception, cliquer sur les pastilles de la ligne du fichier. Cocher ses clés et choisir **Appliquer**. **Hériter du lot** rétablit le choix commun. Un choix personnalisé vide empêche de lancer le traitement. Les fichiers masqués par le filtre ou hors du mode choisi sont exclus. Si la liste à traiter ou les clés attribuées changent, choisir à nouveau la destination.
3. Vérifier les noms et identifiants avant de remplacer les originaux. **Toutes les clés cochées pour un fichier sont obligatoires.** Si une seule est perdue, les autres ne suffiront pas. Tester la restauration depuis les sauvegardes avant de supprimer la dernière copie en clair.
4. Dans **Déchiffrer**, cocher les documents. Le moteur identifie les clés de chaque fichier dans le trousseau ouvert. Avec deux fichiers protégés par A et par B + C, il choisit automatiquement A pour le premier et B + C pour le second. Pour ouvrir les deux ensemble, réunir A, B et C dans un trousseau. **Changer de trousseau** conserve les fichiers cochés et efface les choix de clés. Exporter d’abord les clés temporaires.
5. Le filtre **Toutes les clés** retrouve les fichiers chiffrés associés à une clé. **Clés mémorisées** signale une association enregistrée. **Clés authentifiées** indique la validation du manifeste. **Contenu vérifié** indique un contrôle intégral lors du traitement. Une lecture partielle, par exemple une vidéo, vérifie les segments consultés. Une détection partielle peut signaler une clé manquante ou un fichier endommagé.

![Dans Déchiffrer, les clés Documents et Voyages sont reconnues pour le PDF à consulter en mémoire.](docs/images/decrypt.png)

**Compatibilité** — Un fichier à une seule clé garde le format v1. Les fichiers à une clé de 64 octets et les exports limités à cette taille restent compatibles avec la version 0.1.0. Les clés de 32 octets requièrent au moins la version 0.1.1. Les versions antérieures à la v1.0.0 ne peuvent pas ouvrir les fichiers multiclés au format v2, les profils locaux avec une récupération en attente ni les profils ou instantanés contenant les nouvelles associations de clés. Conserver une sauvegarde avant de mettre à jour un ancien profil.

### Organiser des fichiers par profil

1. Dans **Atelier**, ajouter les fichiers, les cocher et choisir **Organiser**. Choisir un profil ou sélectionner **Créer un profil**. Le nom reste masqué une fois le profil fermé. Repérer le code court pour le retrouver.
2. Dans la fenêtre native, tracer ou cliquer sur **8 à 16 points distincts** de la grille 4 × 4, puis confirmer le même parcours. Au clavier, utiliser les flèches, **Espace**, **Retour arrière** et **Entrée**. Préférer un tracé long, imprévisible et à l’abri des regards. Conserver le trousseau de connexion Linux, qui fournit un second secret propre au profil.
3. Choisir le groupe de destination et enregistrer. L’Atelier réunit fichiers temporaires et fichiers du profil. La recherche, le filtre par clé et les groupes permettent de cibler les fichiers directement. **Déplacer** change leur groupe.
4. Lors du chiffrement d’un fichier classé, le profil conserve le lien vers la version chiffrée et les identifiants des clés utilisées. Une copie chiffrée rejoint le même groupe. La vérification d’un fichier chiffré existant enrichit aussi sa référence. Si le fichier a changé de place ou a été modifié, vérifier sa provenance et choisir **Relier**. Pour un fichier déjà associé, réunir d’abord les clés dans le trousseau ouvert.
5. Pour changer de profil, utiliser **Ctrl + L**. Cette action ferme aussi le trousseau, vide la sélection de travail et interrompt la consultation. Exporter d’abord les clés temporaires.

**Le profil chiffre le classement.** Classer un fichier en clair le laisse en clair à son emplacement. Utiliser **Chiffrer** pour en protéger le contenu. Retirer un groupe conserve ses références dans **Sans groupe**. Retirer une référence ou supprimer un profil laisse les fichiers et les clés intacts.

![Sélection des fichiers et du groupe à enregistrer](docs/images/organize.png)

### Sauvegarder et restaurer le classement

Dans le profil ouvert, **Sauvegarder le profil** crée un instantané `.kprofile` protégé par une phrase secrète indépendante. Il inclut le nom du profil, ses groupes, les noms de fichiers, leurs tailles, leur état de chiffrement et les associations de clés connues. Les chemins complets, le schéma, les contenus et les clés secrètes sont exclus. Conserver séparément les documents chiffrés et les sauvegardes `.kkey` ou `.kring`. Actualiser ces trois sauvegardes au fil des changements.

Sans profil ouvert, utiliser **Ctrl + 4 → Restaurer**, fournir le mot de passe de l’instantané et définir un nouveau schéma. Gen-Cypher Desktop crée un profil distinct. Utiliser **Relier les fichiers** pour les fichiers dont le nom exact est unique, la taille et l’état de chiffrement inchangés. Pour un homonyme ou une version modifiée, vérifier le document puis utiliser **Relier** individuellement. Lorsqu’une association existe déjà, ouvrir le trousseau qui contient toutes les clés requises. Le moteur contrôle l’identifiant du fichier et tout le contenu chiffré avant la liaison. Sans association, ni le nom ni la taille ne prouvent l’identité du contenu.

En cas d’oubli du schéma ou de perte du secret Linux, l’instantané et sa phrase permettent de retrouver le classement à la date de la sauvegarde. Un schéma devinable reste vulnérable si le trousseau de connexion est compromis. Le délai après plusieurs erreurs s’applique uniquement à l’instance en cours.

### Utiliser les fichiers

La barre de titre réunit la navigation, le verrouillage et les contrôles de fenêtre. La faire glisser déplace la fenêtre. Un double-clic sur une zone libre bascule la maximisation. **Ctrl + 1**, **Ctrl + 2** et **Ctrl + 3** ouvrent respectivement **Atelier**, **Trousseaux** et **Sécurité**. **Ctrl + 4** donne accès aux profils dans l’Atelier. **Ctrl + Q** quitte Gen-Cypher Desktop. Sauvegarder les clés temporaires avant de quitter.

- **Ctrl + O** ouvre la sélection multiple. Le glisser-déposer accepte aussi les chemins locaux. Les deux modes répartissent la sélection entre fichiers ordinaires et fichiers Gen-Cypher Desktop. **Ctrl + Entrée** déclenche l’action affichée.
- Le chiffrement exige un choix de destination. **Remplacer les originaux** exige des sauvegardes contrôlées dans la session et une confirmation native. Chaque fichier est chiffré, relu et comparé à l’original. La copie `nom.ext.gcypher` est publiée sans écraser un fichier existant, puis le nom d’origine est retiré. Le nom reste visible et la suppression ne garantit pas l’effacement physique.
- **Créer une copie chiffrée** conserve l’original. Le remplacement est refusé pour les liens physiques multiples, les répertoires accessibles en écriture au groupe ou à tous et les fichiers ou dossiers parents appartenant à un autre compte. Les liens symboliques dans le chemin sont refusés. Les chemins doivent être valides en UTF-8.
- **Consulter en mémoire** ouvre un seul fichier à la fois dans une fenêtre séparée sans écrire de copie déchiffrée. Sélectionner plusieurs fichiers ne déclenche aucune restauration sur disque. **Échap** ferme la fenêtre, **F11** bascule le plein écran, **Espace** interrompt ou reprend le média. Le texte permet une recherche par Entrée. Les documents et les images disposent du zoom.
- **Restaurer une copie** dans le mode Déchiffrer est une demande explicite d’écrire en clair. Le moteur vérifie d’abord que le dossier accepte un fichier anonyme (`O_TMPFILE`) et sa publication par lien. Ce contrôle crée puis retire un fichier vide au nom aléatoire. Le moteur écrit ensuite les données dans un fichier anonyme et publie le résultat après vérification. Le fichier chiffré reste en place. Choisir un autre dossier en cas de collision.
- **Ctrl + L** annule aussi les dialogues natifs et demande l’arrêt du traitement à la prochaine vérification. La session se verrouille après cinq minutes sans interaction, y compris pendant une lecture vidéo ou une opération longue. Les signaux de verrouillage, de changement de session et de veille dépendent du bureau Linux.
- **Ctrl + +**, **Ctrl + −** et **Ctrl + 0** agrandissent, réduisent et réinitialisent la vue.

### Formats et limites de consultation

| Consultation | Limites et prise en charge |
| --- | --- |
| Texte | UTF-8 sans octet nul, 8 Mio |
| Images | PNG, JPEG, GIF et WebP, première image, 64 Mio, 40 mégapixels, 16 384 pixels au plus par côté |
| PDF | 64 Mio, rendu de page avec Poppler, PDF qui ne requiert pas de mot de passe |
| Audio et vidéo | Détection par signature, dont WAV, MP3, FLAC, Ogg, MP4 et WebM. Décodage selon les greffons GStreamer locaux. Le débit XGEN et les ressources du poste conditionnent la fluidité. |

Le chiffrement et la restauration traitent les données binaires indépendamment de la disponibilité d’un aperçu. La sélection est limitée à 256 fichiers, chaque fichier à 1 Tio de contenu logique et chaque trousseau à 1 024 clés. Ces limites de format ne constituent pas une mesure de performance. La restauration restitue le contenu, sans propriétaire, attributs étendus, dates ou permissions d’origine. Les nouvelles sorties sont privées. Les noms des fichiers et leurs tailles approximatives restent observables.

### Après une interruption

Avant de traiter le premier document, le moteur vérifie l’ensemble du lot, les droits, la place estimée, les collisions et la capacité du profil. L’espace disponible peut changer ensuite. Chaque fichier est publié séparément. Lire le bilan avant toute nouvelle tentative. **Resélectionner les échecs** ne relance aucune écriture. Pour remplacer un original ou restaurer en clair, chaque nouvelle tentative demande un choix explicite, même après l’annulation du dialogue.

Pour un fichier déjà classé au début du chiffrement, rouvrir le profil. **Traitement interrompu** indique les références à examiner. Si l’original est intact et la copie absente, **Reprendre la sélection** permet de revoir les clés et la destination. Si la copie existe, ouvrir le bon trousseau et choisir **Vérifier et réparer**. Le moteur contrôle la copie entière avant de réparer le classement. Les deux versions sont conservées si elles existent. Si vous avez déjà classé la copie dans un autre groupe, elle y reste après vérification. Si le support manque, le reconnecter puis choisir **Revérifier**. Si les deux chemins sont introuvables, **Relier** permet de choisir la copie chiffrée déplacée. Son identité et son contenu sont vérifiés avant la mise à jour.

![Après une interruption, les deux versions de Notes de réunion.txt sont présentes. Le bouton Vérifier et réparer permet de contrôler la copie.](docs/images/recovery.png)

Pour les fichiers temporaires ou une restauration en clair, examiner directement le dossier choisi. Aucun historique de ces opérations n’est conservé après verrouillage. Une interruption peut aussi laisser un fichier de travail chiffré. Conserver les originaux jusqu’au contrôle des copies.

## Architecture et limites de sécurité

La [grille des 35 contrôles](docs/CONTROLES.fr.md) détaille les protections, les essais et les limites à vérifier sur votre poste.

- `ui/` contient l’application Vue, des composants locaux conformes aux conventions visuelles de gen-uix et les ressources libres sous leurs licences respectives. `scripts/embed.mjs` regroupe les ressources en un document immuable avec CSP. Le navigateur éphémère ne reçoit que des états, des noms, des identifiants et une progression. Les choix de chemins, confirmations, schémas et mots de passe utilisent GTK. Le moteur communique par paire de sockets Unix anonymes héritées, sans service en écoute.
- `src/keys.rs` appelle `Vault::generate` avec `Usage::XgenK256` ou `Usage::XgenK512` selon la taille de la clé et les opérations `seal`, `unseal`, `hkdf_pair` et `xgen` du Vault. Le chiffrement des fichiers et des catalogues emploie XGEN, suite `0x0309`. Le scellement interne GCSL du Vault emploie XChaCha20-Poly1305. Aucune autre bibliothèque de chiffrement des fichiers n’est ajoutée.
- Les phrases et les schémas passent par Argon2id v1.3 avec un sel aléatoire de 16 octets, 256 Mio, trois passes et quatre voies. Les paramètres sont fixes et propres au format v1. Le choix de la variante suit les recommandations de la [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html#section-4). Pour un trousseau TPM, une portion de la dérivation autorise le descellement d’un facteur aléatoire de 32 octets par le TPM. Le Vault combine une autre portion et ce facteur. `native/tpm.c` passe par ESAPI, une session HMAC salée et le chiffrement des paramètres TPM. Les exports utilisent leur propre sel et mot de passe, indépendamment du TPM.
- Sur une nouvelle installation, les trousseaux TPM `.kdb`, les trousseaux Linux `.kds` et les profils `.kpf` résident dans `$XDG_DATA_HOME/gen-cypher-desktop` ou `~/.local/share/gen-cypher-desktop` si la variable est absente. Le dossier privé doit avoir les droits 0700. Un verrou exclut une deuxième instance. Le nom, les clés scellées et l’état des sauvegardes se trouvent dans le catalogue chiffré. L’identifiant, le sel, la version et, si nécessaire, l’objet TPM scellé font partie de l’en-tête. Les écritures passent par synchronisation et renommage. Les exports sont relus et réimportés avant validation.
- `src/profiles.rs` gère jusqu’à 128 profils, 64 groupes et 512 références par profil. `src/envelope.rs` combine la dérivation du schéma ou de la phrase et le facteur local. Chaque profil et chaque trousseau Linux possède un secret aléatoire distinct de 32 octets conservé via [Secret Service](https://specifications.freedesktop.org/secret-service/latest/). Un programme malveillant dans une session déverrouillée peut tenter de lire ce secret.
- `src/protection.rs` et `src/files.rs` gèrent les conteneurs v1 (`KRYPTD01`, une clé) et v2 (`KRYPTD02`, plusieurs clés). En v2, le nombre de clés est visible. Le moteur utilise des marqueurs aléatoires propres au fichier et une clé de contenu protégée par l’ensemble requis. Les identifiants figurent dans le manifeste chiffré. Les segments XGF3 de 64 Kio sont liés au manifeste et à leur indice. Pendant la lecture multimédia, seuls les segments authentifiés demandés ou préchargés entrent dans le cache. Une altération plus loin dans le flux peut donc être signalée après le début de la lecture.
- `src/ipc.rs`, `src/isolation.rs` et `native/isolation.c` limitent la surface d’exposition. Les pages de transit des mots de passe sont verrouillées et effacées. Les tampons sensibles gérés par le moteur utilisent `Zeroizing`. Les vidages mémoire sont désactivés pour les processus Gen-Cypher Desktop. Un filtre réseau seccomp est installé avant le démarrage de GTK et de ses processus enfants. Le moteur et la visionneuse ajoutent leurs propres restrictions. La visionneuse dédiée applique [Landlock ABI 8](https://docs.kernel.org/userspace-api/landlock.html) à ses threads avant de traiter le contenu, sans droit de créer des fichiers. Les sockets locales restent nécessaires au bureau et au son. L’aperçu échoue si l’isolation requise est indisponible.
- Avec systemd utilisateur et cgroups v2, le lanceur demande `MemorySwapMax=0`. Le diagnostic inspecte l’état du swap et la limite effective. Si le gestionnaire utilisateur est absent, l’exécution directe reste possible. Si le diagnostic signale un échange possible, des pages de mémoire peuvent être écrites sur disque. Un stockage chiffré et un environnement de bureau de confiance restent nécessaires.

Ces mesures réduisent l’exposition d’un trousseau fermé et les copies en clair. Elles ne garantissent pas la confidentialité face à un administrateur hostile, un noyau ou un compte compromis, un enregistreur de frappe, une capture d’écran ou une vulnérabilité du bureau et des décodeurs. Les outils système, l’hibernation, les instantanés, les sauvegardes, le GPU et les bibliothèques peuvent conserver des traces. La suppression d’un nom de fichier ne garantit aucun effacement physique sur SSD. Les vérifications d’identité et le verrou de fichier réduisent les risques de modifications concurrentes sans éliminer toutes les courses avec un processus du même compte. Le stockage n’empêche pas la restauration d’un ancien trousseau valide. Aucune certification ni résistance absolue à un test d’intrusion n’est revendiquée.

## Construire et vérifier la distribution

Suivre le [guide de compilation et de test](docs/BUILD.md) pour installer les dépendances Linux, Rust, Node.js, le simulateur TPM, Xvfb et Chromium. Utiliser Node.js 22.12 ou ultérieur et une version stable de Rust compatible avec l’édition 2024. Les tests de la distribution utilisent Rust 1.98 et Node.js 24.

Le [cœur Rust de gen-cypher](vendor/gen-cypher/README.md) est inclus sous ISC avec une extension locale du Vault pour les clés XGEN de 32 octets. L’interface utilise des composants autonomes. Le code privé de gen-uix reste hors de la distribution. Les outils de compilation téléchargent les dépendances verrouillées lors de la première construction.

```sh
npm ci --ignore-scripts
npm run release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked -- --include-ignored
npm test
npm run verify:release
(cd release/github-v1.0.0 && sha256sum --check SHA256SUMS)
```

`npm run release` contrôle les types, compile l’interface puis intègre `dist/gen-cypher-desktop.html` dans le binaire Rust. Le lanceur local `./release/bin/gen-cypher-desktop` doit rester à côté de `gen-cypher-desktop-bin`. Le dossier `release/github-v1.0.0/` contient le paquet Debian, les sources et les fichiers de publication. La [procédure de publication](docs/RELEASING.md) distingue les deux listes de contrôle et détaille les vérifications avant diffusion.

Les [instructions de test](docs/BUILD.md) couvrent le TPM simulé, les profils et le trousseau Linux, Chromium, la fenêtre GTK, les formats consultables et la compatibilité ascendante. Pour signaler une faille, suivre la [procédure confidentielle](SECURITY.md). Le code de Gen-Cypher Desktop est sous [GPL-3.0-or-later](LICENSE). Voir les [attributions des composants tiers](THIRD_PARTY.md).
