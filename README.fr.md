# Gen-Cypher Desktop

[English](README.md) · [Compilation](docs/BUILD.md) · [Dépannage](SUPPORT.md) · [Sécurité](SECURITY.md)

Application de bureau en français pour Ubuntu 26.04, x86-64. Le moteur Rust utilise **XGEN v7** de gen-cypher. L’interface Vue est embarquée dans WebKitGTK. Aucun serveur local, compte distant ou CDN n’est nécessaire.

![Écran Fichiers et barre de fenêtre native](docs/images/desktop.png)

## Installer la v1.0.0

Dans **Releases**, télécharger `gen-cypher-desktop_1.0.0_amd64.deb` et `SHA256SUMS` dans un même dossier vide. Vérifier la provenance du paquet et de la liste de contrôle auprès de l’éditeur. Une empreinte permet de détecter un téléchargement altéré. Elle ne prouve pas l’identité de l’éditeur. Depuis ce dossier, lancer la vérification suivie de l’installation avec APT.

```sh
grep -E '^[0-9a-f]{64}  gen-cypher-desktop_1\.0\.0_amd64\.deb$' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./gen-cypher-desktop_1.0.0_amd64.deb
```

Ouvrir **Gen-Cypher Desktop** dans le menu des applications. La commande `gen-cypher-desktop --version` indique la version installée. Avant une mise à jour, [tester la récupération](SUPPORT.md) sur des copies et conserver les sauvegardes séparément.

**Mise à jour d’une installation existante** — Fermer l’application avant l’installation. APT peut proposer de retirer le paquet précédent. Gen-Cypher Desktop ouvre les anciens fichiers `.krypted` sans conversion et crée les nouveaux fichiers chiffrés avec l’extension `.gcypher`. Le dossier de données historique est réutilisé si le nouveau dossier est absent. En présence de deux dossiers, consulter [le guide de récupération](SUPPORT.md).

## Compiler et démarrer

Depuis les sources, suivre les [prérequis](docs/BUILD.md), puis construire avec `npm ci --ignore-scripts` et `npm run release`. Le paquet se trouve dans `release/` et le lanceur local dans `release/bin/`.

Pour installer le raccourci et déclarer les dépendances à APT, exécuter `sudo apt install ./release/gen-cypher-desktop_1.0.0_amd64.deb` après vérification de la provenance. Lancer ensuite **Gen-Cypher Desktop** depuis le menu des applications.

Pour une exécution sans installation avec les bibliothèques nécessaires déjà présentes, utiliser le lanceur dans le dossier du projet.

```sh
(cd release && sha256sum --check SHA256SUMS)
./release/bin/gen-cypher-desktop
```

Conserver le lanceur et `gen-cypher-desktop-bin` ensemble. Les sommes de contrôle permettent de repérer une copie endommagée. Elles ne constituent pas une signature de provenance.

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
2. Dans **Trousseaux → Créer un trousseau**, choisir **TPM 2.0** ou **Linux**. Choisir une longue phrase secrète unique, au minimum 12 caractères et au maximum 1 024 octets UTF-8. Noter l’identifiant court du trousseau. Son nom reste chiffré jusqu’à l’ouverture.
3. Choisir **Créer une clé**, lui donner un nom et sélectionner **32 octets** ou **64 octets**. **Exporter** crée une sauvegarde individuelle `.kkey`. **Exporter le trousseau** crée une sauvegarde `.kring` contenant toutes les clés au moment de l’export. Utiliser une phrase indépendante. Conserver l’export sur un autre support et sa phrase séparément.
4. Essayer **Chiffrer → Enregistrer ailleurs** sur un document de test. Verrouiller avec **Ctrl + L**. Dans une session temporaire, **Importer** la sauvegarde, reprendre le fichier `.gcypher` dans **Déchiffrer**, puis **Consulter** ou **Enregistrer une copie**. Comparer la copie avec l’original.
5. Pour changer d’ordinateur ou de TPM, créer un nouveau trousseau sur l’appareil cible, l’ouvrir puis importer la sauvegarde. Les clés y sont scellées à nouveau. Un doublon d’identifiant garde son nom local. Actualiser la sauvegarde après toute création de clé.

### Choisir une protection locale

| Choix | Conditions de réouverture | À retenir |
| --- | --- | --- |
| **TPM 2.0** | Phrase secrète et TPM d’origine accessible | Protection matérielle du facteur local. Le fichier `.kdb` reste lié à ce TPM. |
| **Linux** | Phrase secrète et facteur enregistré dans le trousseau de connexion Linux via Secret Service | Fonctionne sans accès au TPM. Conserver un export portable avant de remplacer ou réinitialiser le trousseau de connexion. |
| **Session temporaire** | Import d’une sauvegarde après chaque verrouillage | Utile pour vérifier une restauration ou travailler sans stockage local des clés. |

Si Linux refuse l’accès au TPM, choisir **Linux** pour créer un nouveau trousseau persistant. Les anciens trousseaux TPM gardent leur protection. Pour retrouver l’accès matériel, consulter le [dépannage](SUPPORT.md). Sur un poste compatible, **Autoriser l’accès au TPM** propose de faire ajouter le compte au groupe `tss` par Linux. Cette autorisation concerne tous les programmes du compte. Après validation par un administrateur, fermer la session Linux et se reconnecter, puis utiliser **Revérifier**.

Une clé de **session temporaire** disparaît à la fermeture ou au verrouillage. Exporter la clé avant tout remplacement. Le statut « Sauvegarde vérifiée » indique qu’un import a réussi au moment de la vérification. Il ne garantit pas la disponibilité future du support.

**La perte de la clé rend les fichiers inaccessibles.** Il n’existe pas de récupération universelle. Une réinitialisation du TPM, un changement de carte mère ou la perte du mot de passe local nécessitent une sauvegarde portable et son mot de passe. Des essais erronés répétés peuvent entraîner un blocage temporaire du TPM. L’accès à `/dev/tpmrm0` dépend des permissions du poste et de la configuration de la hiérarchie propriétaire. Gen-Cypher Desktop ne réinitialise pas le TPM et laisse la hiérarchie propriétaire intacte.

### Choisir et reconnaître ses clés

![Choix de la taille XGEN lors de la création](docs/images/create-key.png)

Une clé XGEN peut contenir **32 octets (256 bits)** ou **64 octets (512 bits)**. Ces chiffres désignent la longueur de la clé. Le choix de 64 octets reste proposé par défaut pour assurer la continuité avec la version 0.1.0. Les deux tailles peuvent cohabiter dans un même trousseau. La clé de protection du catalogue conserve sa taille de 64 octets.

Dans **Trousseaux**, sélectionner la carte voulue. La couleur et les dents de la clé sont calculées à partir de son identifiant public. Elles restent stables après renommage et import. Plusieurs clés peuvent partager un dessin. Déplier **Clé active · Voir l’identifiant** pour vérifier l’identifiant complet. La taille est conservée à l’import. Pour restaurer un fichier, sa clé exacte est nécessaire, même si d’autres clés portent le même nom et ont la même taille.

![Exemples de clés avec des identifiants fictifs dans la démonstration web](docs/images/keys.png)

**Migration de 0.1.0** — Vérifier une sauvegarde séparée avant la mise à jour. Les fichiers et les exports de clés de 64 octets seuls restent lisibles dans les deux sens. Dès l’ajout d’une clé de 32 octets, le trousseau local et son export complet nécessitent Gen-Cypher Desktop 0.1.1 ou ultérieur. Conserver un export de 64 octets séparé pour un poste resté en 0.1.0. Pour modifier la taille d’une clé, créer une nouvelle clé, la sauvegarder et rechiffrer les données avec elle. Le renommage conserve la clé existante.

### Organiser des fichiers par profil

1. Dans **Fichiers**, ajouter des fichiers puis cliquer sur **Organiser**. Choisir un profil ou sélectionner **Créer un profil**. Le nom reste masqué une fois le profil fermé. Repérer le code court pour le retrouver.
2. Dans la fenêtre native, tracer ou cliquer sur **8 à 16 points distincts** de la grille 4 × 4, puis confirmer le même parcours. Au clavier, utiliser les flèches, **Espace**, **Retour arrière** et **Entrée**. Préférer un tracé long, imprévisible et à l’abri des regards. Conserver le trousseau de connexion Linux, qui fournit un second secret propre au profil.
3. Cocher les fichiers à classer, choisir un groupe existant ou **Nouveau groupe**, puis enregistrer. Dans **Bibliothèque** (**Ctrl + 4**), utiliser la recherche, déplacer une sélection ou ajouter des fichiers directement au groupe. Les changements sont enregistrés automatiquement dans le catalogue chiffré.
4. Utiliser **Charger dans Fichiers** pour remplacer la sélection de travail. Pour consulter directement un fichier chiffré, ouvrir aussi son trousseau et activer sa clé. Si un fichier a changé de place ou a été modifié, vérifier sa provenance et le sélectionner avec **Relier**.
5. Pour changer de profil, utiliser **Ctrl + L**. Cette action ferme aussi le trousseau, vide la sélection de travail et interrompt la consultation. Exporter d’abord les clés temporaires.

![Bibliothèque ouverte avec groupes et recherche sur des données fictives](docs/images/library.png)

**Le classement protège les informations de la bibliothèque.** Un fichier en clair sur le disque reste en clair tant que l’on n’a pas utilisé **Chiffrer**. Le classement laisse les fichiers à leur emplacement. Si Gen-Cypher Desktop remplace un original référencé dans le profil ouvert, il met à jour son lien vers le fichier chiffré. Retirer un groupe conserve ses références dans **Sans groupe**. Retirer une référence ou supprimer un profil laisse les fichiers et les clés intacts.

![Sélection des fichiers et du groupe à enregistrer](docs/images/organize.png)

### Sauvegarder et restaurer le classement

Dans le profil ouvert, **Sauvegarder** crée un instantané `.kprofile` protégé par une phrase secrète indépendante. Il inclut le nom du profil, ses groupes, les noms de fichiers, leurs tailles et leur état de chiffrement. Les chemins complets, le schéma, les contenus et les clés sont exclus. Conserver séparément les documents chiffrés et les sauvegardes `.kkey` ou `.kring`. Actualiser ces trois sauvegardes au fil des changements.

Depuis **Bibliothèque** verrouillée, choisir **Restaurer**, fournir le mot de passe de l’instantané et définir un nouveau schéma. Gen-Cypher Desktop crée un profil distinct. Utiliser **Relier par nom** pour les fichiers dont le nom exact est unique, la taille et l’état de chiffrement inchangés. Pour un homonyme ou une version modifiée, vérifier le document puis utiliser **Relier** individuellement. Ces contrôles ne prouvent pas l’identité du contenu.

En cas d’oubli du schéma ou de perte du secret Linux, l’instantané et sa phrase permettent de retrouver le classement à la date de la sauvegarde. Un schéma devinable reste vulnérable si le trousseau de connexion est compromis. Le délai après plusieurs erreurs s’applique uniquement à l’instance en cours.

### Utiliser les fichiers

La barre de titre réunit la navigation, le verrouillage et les contrôles de fenêtre. La faire glisser déplace la fenêtre. Un double-clic sur une zone libre bascule la maximisation. **Ctrl + 1**, **Ctrl + 2**, **Ctrl + 3** et **Ctrl + 4** ouvrent respectivement **Fichiers**, **Trousseaux**, **Sécurité** et **Bibliothèque**. **Ctrl + Q** quitte Gen-Cypher Desktop. Sauvegarder les clés temporaires avant de quitter.

- **Ctrl + O** ouvre la sélection multiple. Le glisser-déposer accepte aussi les chemins locaux. Les deux modes répartissent la sélection entre fichiers ordinaires et fichiers Gen-Cypher Desktop. **Ctrl + Entrée** déclenche l’action affichée.
- **Remplacer les originaux**, proposé par défaut, demande une confirmation native. Si la clé n’a pas de sauvegarde vérifiée, **Exporter d’abord** est proposé par défaut. L’export laisse les originaux intacts. Relancer ensuite le chiffrement. **Remplacer quand même** présente un risque de perte définitive, particulièrement avec une clé temporaire. Chaque fichier est chiffré, relu, authentifié et comparé à l’original. La version `nom.ext.gcypher` est publiée sans écraser un fichier existant, puis le nom d’origine est retiré. Le traitement est indépendant pour chaque fichier. Une interruption peut laisser les deux versions ou un fichier de travail chiffré.
- **Enregistrer ailleurs** conserve l’original. Le remplacement est refusé pour les liens physiques multiples, les répertoires accessibles en écriture au groupe ou à tous et les fichiers ou dossiers parents appartenant à un autre compte. Les liens symboliques dans le chemin sont refusés. Les chemins doivent être valides en UTF-8.
- **Consultation temporaire** ouvre une fenêtre séparée sans écrire de copie déchiffrée. **Échap** ferme la fenêtre, **F11** bascule le plein écran, **Espace** interrompt ou reprend le média. Le texte permet une recherche par Entrée. Les documents et les images disposent du zoom.
- **Enregistrer une copie** dans le mode Déchiffrer est une demande explicite d’écrire en clair. Cette opération exige un système de fichiers compatible `O_TMPFILE` et la publication par lien. Les données sont écrites dans un fichier anonyme avant publication. Le fichier chiffré reste en place. Choisir un autre dossier en cas de collision.
- **Ctrl + L** verrouille la session et interrompt la tâche à la prochaine vérification. L’application verrouille aussi après cinq minutes sans activité et à réception des signaux de veille ou de verrouillage du bureau. Une lecture en cours ou une opération qui progresse maintient la session active.

| Consultation | Limites et prise en charge |
| --- | --- |
| Texte | UTF-8 sans octet nul, 8 Mio |
| Images | PNG, JPEG, GIF et WebP, première image, 64 Mio, 40 mégapixels, 16 384 pixels au plus par côté |
| PDF | 64 Mio, rendu de page avec Poppler, PDF qui ne requiert pas de mot de passe |
| Audio et vidéo | Détection par signature, dont WAV, MP3, FLAC, Ogg, MP4 et WebM. Décodage selon les greffons GStreamer locaux. Le débit XGEN et les ressources du poste conditionnent la fluidité. |

Le chiffrement et la restauration traitent les données binaires indépendamment de la disponibilité d’un aperçu. La sélection est limitée à 256 fichiers, chaque fichier à 1 Tio de contenu logique et chaque trousseau à 1 024 clés. Ces limites de format ne constituent pas une mesure de performance. La restauration restitue le contenu, sans propriétaire, attributs étendus, dates ou permissions d’origine. Les nouvelles sorties sont privées. Les noms des fichiers et leurs tailles approximatives restent observables.

## Architecture et limites de sécurité

- `ui/` contient l’application Vue, des composants locaux conformes aux conventions visuelles de gen-uix et les ressources libres sous leurs licences respectives. `scripts/embed.mjs` regroupe les ressources en un document immuable avec CSP. Le navigateur éphémère ne reçoit que des états, des noms, des identifiants et une progression. Les choix de chemins, confirmations, schémas et mots de passe utilisent GTK. Le moteur communique par paire de sockets Unix anonymes héritées, sans service en écoute.
- `src/keys.rs` appelle `Vault::generate` avec `Usage::XgenK256` ou `Usage::XgenK512` selon la taille de la clé et les opérations `seal`, `unseal`, `hkdf_pair` et `xgen` du Vault. Le chiffrement des fichiers et des catalogues emploie XGEN, suite `0x0309`. Le scellement interne GCSL du Vault emploie XChaCha20-Poly1305. Aucune autre bibliothèque de chiffrement des fichiers n’est ajoutée.
- Les phrases et les schémas passent par Argon2id v1.3 avec un sel aléatoire de 16 octets, 256 Mio, trois passes et quatre voies. Les paramètres sont fixes et propres au format v1. Le choix de la variante suit les recommandations de la [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html#section-4). Pour un trousseau TPM, une portion de la dérivation autorise le descellement d’un facteur aléatoire de 32 octets par le TPM. Le Vault combine une autre portion et ce facteur. `native/tpm.c` passe par ESAPI, une session HMAC salée et le chiffrement des paramètres TPM. Les exports utilisent leur propre sel et mot de passe, indépendamment du TPM.
- Sur une nouvelle installation, les trousseaux TPM `.kdb`, les trousseaux Linux `.kds` et les profils `.kpf` résident dans `$XDG_DATA_HOME/gen-cypher-desktop` ou `~/.local/share/gen-cypher-desktop` si la variable est absente. Le dossier privé doit avoir les droits 0700. Un verrou exclut une deuxième instance. Le nom, les clés scellées et l’état des sauvegardes se trouvent dans le catalogue chiffré. L’identifiant, le sel, la version et, si nécessaire, l’objet TPM scellé font partie de l’en-tête. Les écritures passent par synchronisation et renommage. Les exports sont relus et réimportés avant validation.
- `src/profiles.rs` gère jusqu’à 128 profils, 64 groupes et 512 références par profil. `src/envelope.rs` combine la dérivation du schéma ou de la phrase et le facteur local. Chaque profil et chaque trousseau Linux possède un secret aléatoire distinct de 32 octets conservé via [Secret Service](https://specifications.freedesktop.org/secret-service/latest/). Un programme malveillant dans une session déverrouillée peut tenter de lire ce secret.
- `src/files.rs` définit le conteneur Gen-Cypher Desktop v1. Après `KRYPTD01` et la suite vient un manifeste XGEN authentifié qui contient un identifiant aléatoire et la taille logique. Des segments XGF3 de 64 Kio de texte clair sont liés au manifeste et à leur indice par les données associées. Ce format nécessite Gen-Cypher Desktop. Pendant la lecture multimédia, seuls les segments authentifiés demandés ou préchargés entrent dans le cache. Une altération plus loin dans le flux peut donc être signalée après le début de la lecture.
- `src/ipc.rs`, `src/isolation.rs` et `native/isolation.c` limitent la surface d’exposition. Les pages de transit des mots de passe sont verrouillées et effacées. Les tampons sensibles gérés par le moteur utilisent `Zeroizing`. Les vidages mémoire sont désactivés pour les processus Gen-Cypher Desktop. Un filtre réseau seccomp est installé avant le démarrage de GTK et de ses processus enfants. Le moteur et la visionneuse ajoutent leurs propres restrictions. La visionneuse dédiée applique [Landlock ABI 8](https://docs.kernel.org/userspace-api/landlock.html) à ses threads avant de traiter le contenu, sans droit de créer des fichiers. Les sockets locales restent nécessaires au bureau et au son. L’aperçu échoue si l’isolation requise est indisponible.
- Avec systemd utilisateur et cgroups v2, le lanceur demande `MemorySwapMax=0`. Le diagnostic inspecte l’état du swap et la limite effective. Si le gestionnaire utilisateur est absent, l’exécution directe reste possible. Si le diagnostic signale un échange possible, des pages de mémoire peuvent être écrites sur disque. Un stockage chiffré et un environnement de bureau de confiance restent nécessaires.

Ces mesures réduisent l’exposition d’un trousseau fermé et les copies en clair. Elles ne garantissent pas la confidentialité face à un administrateur hostile, un noyau ou un compte compromis, un enregistreur de frappe, une capture d’écran ou une vulnérabilité du bureau et des décodeurs. Les outils système, l’hibernation, les instantanés, les sauvegardes, le GPU et les bibliothèques peuvent conserver des traces. La suppression d’un nom de fichier ne garantit aucun effacement physique sur SSD. Les vérifications d’identité et le verrou de fichier réduisent les risques de modifications concurrentes sans éliminer toutes les courses avec un processus du même compte. Le stockage n’empêche pas la restauration d’un ancien trousseau valide. Aucune certification ni résistance absolue à un test d’intrusion n’est revendiquée.

## Compilation et vérification

Utiliser Rust stable récent (édition 2024, compilation vérifiée avec 1.98), Node.js 22.12 ou ultérieur, npm, GCC, pkg-config et dpkg-deb. Les en-têtes Ubuntu proviennent notamment de `libwebkitgtk-6.0-dev`, `libgtk-4-dev`, `libgstreamer1.0-dev`, `libgstreamer-plugins-base1.0-dev`, `libpoppler-glib-dev`, `libtss2-dev`, `libsecret-1-dev` et `libseccomp-dev`. Les greffons d’exécution sont déclarés dans `scripts/package.sh`.

Le [cœur Rust de gen-cypher](vendor/gen-cypher/README.md) est inclus sous ISC avec une extension locale du Vault pour les clés XGEN de 32 octets. L’interface utilise des composants autonomes. Le code privé de gen-uix reste hors de la distribution. Les outils de compilation téléchargent les dépendances verrouillées au premier lancement.

```sh
npm ci --ignore-scripts
npm run release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
```

`npm run release` effectue le contrôle TypeScript et la compilation de l’interface avant d’intégrer `dist/gen-cypher-desktop.html` dans Rust. Pour construire et lancer le logiciel, utiliser `npm run desktop`. La commande `npm run dev` affiche uniquement une prévisualisation de l’interface, sans accès au moteur.

Les [instructions de test](docs/BUILD.md) couvrent le TPM simulé, les profils et le trousseau Linux, Chromium, la fenêtre GTK, les formats consultables et la compatibilité ascendante. Pour signaler une faille, suivre la [procédure confidentielle](SECURITY.md). Le code de Gen-Cypher Desktop est sous [GPL-3.0-or-later](LICENSE). Voir les [attributions des composants tiers](THIRD_PARTY.md).
