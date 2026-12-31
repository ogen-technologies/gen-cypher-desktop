# Guide de Gen-Cypher Desktop

[Accueil et installation](../README.fr.md) · [English guide](GUIDE.md) · [Dépannage](../SUPPORT.md#dépannage) · [Sécurité](../SECURITY.md)

Les captures montrent des données fictives. Pour commencer, gardez les originaux et vérifiez que vous pouvez retrouver vos clés, puis restaurer une copie dans un autre dossier.

| Objectif | Parcours |
| --- | --- |
| Chiffrer un premier document | [Essai avec un fichier fictif](#premier-essai-et-récupération) · [Test de sauvegarde](#tester-ma-sauvegarde) |
| Utiliser les clés de plusieurs trousseaux | [Ouvrir les trousseaux](#utiliser-plusieurs-trousseaux-ensemble) · [Choisir les clés par fichier](#protéger-un-lot-avec-plusieurs-clés) |
| Retrouver son classement après redémarrage | [Enregistrer des fichiers](#organiser-des-fichiers-par-profil) · [Exporter ou restaurer le profil](#sauvegarder-et-restaurer-le-classement) |
| Lire ou copier du texte | [Copie depuis une ligne](#copier-le-texte-directement-depuis-latelier) · [Visionneuse](#copier-depuis-la-visionneuse) · [Formats](#formats-et-limites-de-consultation) |
| Comprendre les protections | [Voyant réseau](#lire-le-voyant-réseau) · [Fonctionnement et limites](#architecture-et-limites-de-sécurité) |
| Récupérer un document | [Après une interruption](#après-une-interruption) · [Problèmes fréquents](../SUPPORT.md#dépannage) |

## Prise en main

### Lire le voyant réseau

Survoler ou activer le voyant dans la barre de titre pour afficher le détail. **Sécurité** (**Ctrl + 3**) reprend les mêmes contrôles pour l’interface GTK, WebKit, le moteur et la visionneuse. Le voyant décrit les accès réseau directs de Gen-Cypher Desktop. Il fonctionne aussi lorsque l’ordinateur est connecté à Internet. Aucune requête de test ne sort du poste.

| Indication | Signification |
| --- | --- |
| Gris · Traitement local | Vérification en cours ou prévisualisation web sans preuve fournie par Linux. |
| Vert · Réseau isolé | Le filtre hérité par les processus de Gen-Cypher Desktop bloque la création de sockets IPv4 et IPv6. Les contrôles requis ont réussi. |
| Orange · Isolation partielle | Un accès reste possible ou une partie du contrôle est incomplète. Le détail signale par exemple un descripteur déjà ouvert, un processus WebKit non confirmé ou une demande d’autorisation TPM externe. |
| Rouge · Isolation indisponible | Une protection a échoué ou le moteur est indisponible. Si la visionneuse ne confirme pas son isolation, elle ne reçoit pas le contenu déchiffré. |

Les échanges locaux nécessaires au bureau, au trousseau Linux et au son restent permis. Ces services indépendants et les dossiers synchronisés ou montés à distance peuvent communiquer avec l’extérieur. Le voyant ne couvre pas ces chemins indirects. Voir la [portée des contrôles](../SECURITY.md) et le [dépannage](../SUPPORT.md).

### Premier essai et récupération

[Voir l’Atelier au premier lancement](images/desktop.png)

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

Cliquez sur la ligne ou sur **Ouvrir**. Au clavier, utilisez **Tab** puis **Entrée**. À partir de six trousseaux, la recherche accepte le code ou le type de protection. Avec un seul résultat accessible, **Entrée** depuis la recherche ouvre la demande de mot de passe.

Chaque ligne présente un pictogramme coloré, le type de protection, un code public et l’état du trousseau. Le nom et le contenu restent masqués avant le déverrouillage. Le même code apparaît dans la demande de mot de passe puis dans le trousseau ouvert. Le pictogramme sert de repère visuel et peut être partagé par plusieurs trousseaux.

![Liste des trousseaux Linux et TPM avec des identifiants fictifs](images/rings.png)

### Choisir une protection locale

| Choix | Conditions de réouverture | À retenir |
| --- | --- | --- |
| **TPM 2.0** | Phrase secrète et TPM d’origine accessible | Protection matérielle du facteur local. Le fichier `.kdb` reste lié à ce TPM. |
| **Linux** | Phrase secrète et facteur enregistré dans le trousseau de connexion Linux via Secret Service | Fonctionne sans accès au TPM. Conserver un export portable avant de remplacer ou réinitialiser le trousseau de connexion. |
| **Session temporaire** | Import d’une sauvegarde après chaque verrouillage | Utile pour vérifier une restauration ou travailler sans stockage local des clés. |

Si Linux refuse l’accès au TPM, choisir **Linux** pour créer un nouveau trousseau persistant. Les anciens trousseaux TPM gardent leur protection. Pour retrouver l’accès matériel, consulter le [dépannage](../SUPPORT.md). Sur un poste compatible, **Autoriser l’accès au TPM** propose de faire ajouter le compte au groupe `tss` par Linux. Cette autorisation concerne tous les programmes du compte. Si **Reconnexion nécessaire** apparaît, exporter les clés temporaires, fermer complètement la session Linux puis se reconnecter. Relancer Gen-Cypher Desktop et vérifier la mention **Accès disponible**. Aucun redémarrage du PC n’est normalement nécessaire. Si **Accès toujours refusé** apparaît, suivre le [diagnostic de la session](../SUPPORT.md).

Une clé de **session temporaire** disparaît à la fermeture ou au verrouillage. Utiliser **Sauvegarder maintenant** dans l’Atelier pour exporter tout le trousseau avant de quitter. Une copie chiffrée avec une clé perdue reste inutilisable, même si son original existe encore.

Une fois le trousseau ouvert, le bouton bleu indique l’action conseillée. **Créer une clé** apparaît en priorité dans un trousseau vide. **Exporter le trousseau** passe au premier plan quand il reste des clés à sauvegarder. **Tester ma sauvegarde** permet de vérifier un export dans la session en cours. Quand toutes les clés sont couvertes, **Retour à l’atelier** reprend votre sélection.

### Utiliser plusieurs trousseaux ensemble

1. Dans **Trousseaux**, choisissez **Ouvrir un autre trousseau**. Vous pouvez aussi cliquer sur le **+** à côté des trousseaux dans l’Atelier. Déverrouillez chaque trousseau avec son propre mot de passe.
2. La rangée **Ouverts dans l’Atelier** permet de choisir le trousseau à gérer. Créer, importer, renommer, sauvegarder ou supprimer une clé concerne ce trousseau. Un export `.kring` couvre un seul trousseau. Sauvegardez séparément ceux dont vous utilisez les clés.
3. Dans l’Atelier, ouvrez **Agrandir la liste des clés** pour chercher par nom de clé, de trousseau ou par identifiant. Une même clé présente dans plusieurs trousseaux compte une seule fois. **+1** indique un autre emplacement. La liste agrandie montre aussi les éventuels autres noms de cette clé.
4. Cliquez sur les pastilles d’un fichier pour retrouver ses clés et leurs trousseaux ouverts. Les identifiants authentifiés sont conservés dans le profil chiffré. Le nom privé d’un trousseau fermé reste masqué.
5. Pour en fermer un seul, sélectionnez sa carte puis **Verrouiller ce trousseau**. Les fichiers restent sélectionnés. Si une clé devient indisponible, le choix de chiffrement qui en dépend est vidé en entier et doit être revu. **Ctrl + L** verrouille tout.

![Le trousseau Travail est sélectionné pour la gestion. Personnel reste ouvert dans l’Atelier.](images/open-rings.png)

Dans cet exemple, les trois clés de **Travail** et les deux clés de **Personnel** donnent quatre clés distinctes dans l’Atelier. **Documents** et **Documents partagés** ont le même identifiant. Recherchez « Personnel » dans la liste agrandie pour voir cette correspondance.

![La recherche Personnel montre les deux emplacements de Documents et la clé Identité](images/key-sources.png)

Vous pouvez ouvrir plusieurs trousseaux Linux et TPM et une session temporaire. L’application accepte 1 024 clés par trousseau et 4 096 entrées ouvertes au total, doublons compris.

### Supprimer un trousseau

Dans **Trousseaux**, utiliser **Supprimer…** à droite du code public, ou la corbeille dans une fenêtre étroite. Sur un trousseau ouvert, **Supprimer le trousseau…** se trouve sous la liste des clés. Le moteur vérifie alors la sauvegarde de chaque clé. Une session temporaire se ferme simplement.

**La suppression d’un trousseau verrouillé reste possible même sans son mot de passe ou sans TPM.** Le moteur ne peut alors vérifier ni le contenu ni les sauvegardes. Vérifier le type de protection et le code affiché dans la fenêtre native, recopier le code puis confirmer. En cas de doute, annuler. Le code est public et protège des erreurs de sélection. Il ne prouve pas l’identité de l’utilisateur.

Le retrait est définitif. Les documents, les profils et les exports séparés restent en place. Sans sauvegarde de chaque clé requise et son mot de passe, les fichiers concernés peuvent devenir définitivement illisibles.

### Mettre à jour une sauvegarde après avoir ajouté une clé

1. Dans **Trousseaux**, ouvrir le trousseau puis choisir **Exporter le trousseau**.
2. Sélectionner la sauvegarde `.kring` existante et confirmer le remplacement si Linux le demande.
3. Saisir le **mot de passe actuel de cette sauvegarde** et choisir **Mettre à jour**. Ce mot de passe peut différer de celui du trousseau. L’application vérifie que toutes les anciennes clés sont présentes et contrôle la nouvelle sauvegarde avant de remplacer le fichier.

S’il manque une ancienne clé, importer la sauvegarde dans le trousseau ou utiliser un autre nom pour conserver les deux versions. Pour changer le mot de passe ou si le support ne permet pas le remplacement, créer une nouvelle sauvegarde sous un autre nom dans un dossier personnel. Tester la nouvelle sauvegarde et en garder une copie séparée.

### Tester ma sauvegarde

1. Dans **Trousseaux**, choisir **Tester ma sauvegarde** et sélectionner un fichier `.kkey` ou `.kring`.
2. Saisir la phrase de l’export dans la fenêtre native. Le moteur restaure les clés dans un trousseau isolé en mémoire, vérifie leurs identifiants et libère ce trousseau. Le résultat indique le nombre de clés récupérées et le nombre de correspondances avec le trousseau sélectionné. Depuis l’Atelier, si plusieurs trousseaux sont ouverts, le test compare la sauvegarde à l’ensemble de leurs clés et compte chaque identifiant une seule fois. Le test n’importe aucune clé.
3. Avant de remplacer les originaux, le moteur exige une sauvegarde vérifiée pour **chaque clé du lot**, exceptions comprises. Plusieurs sauvegardes peuvent se compléter. Garder les supports connectés.
4. Vérifier aussi la restauration complète d’un document d’essai, sur un autre support si possible. Un test réussi ne garantit ni la disponibilité future du support ni la conservation de la phrase secrète.

Après un export, un import ou un test réussi avec un trousseau local ouvert, le moteur conserve jusqu’à deux emplacements par clé et leurs preuves dans un fichier local chiffré `.checks`. Il contrôle automatiquement le contenu des copies à l’ouverture. Il ne conserve aucun mot de passe d’export. Les vérifications d’une session temporaire restent en mémoire.

- **Sauvegarde vérifiée** indique qu’une copie contrôlée est disponible. Un changement de nom ou de couleur n’exige aucun nouvel export. Ajouter une clé laisse les autres couvertes.
- **Déjà sauvegardée** signale un export antérieur dont l’emplacement est inconnu. Ouvrir le trousseau et tester cette copie une fois pour activer le contrôle automatique.
- **Copie indisponible** invite à reconnecter le support et choisir **Revérifier les copies**. Si la copie a été déplacée ou modifiée, la sélectionner avec **Tester ma sauvegarde**.
- **À sauvegarder** désigne les clés sans historique de sauvegarde. Exporter le trousseau ou tester un export les contenant.

![Test réussi pour Documents et Voyages dans le trousseau Travail. La clé Archives reste à sauvegarder.](images/keys.png)

Dans cet exemple, la sauvegarde contient les deux clés nécessaires à l’ouverture de la copie de `Notes de réunion.txt`. La clé **Archives** reste à sauvegarder. Un test réussi peut aussi indiquer zéro correspondance si aucun trousseau n’est ouvert ou si les clés appartiennent à un autre trousseau.

**La perte d’une clé obligatoire rend les fichiers concernés inaccessibles.** Il n’existe pas de récupération universelle. Une réinitialisation du TPM, un changement de carte mère ou la perte du mot de passe local nécessitent une sauvegarde portable et son mot de passe. Des essais erronés répétés peuvent entraîner un blocage temporaire du TPM. L’accès à `/dev/tpmrm0` dépend des permissions du poste et de la configuration de la hiérarchie propriétaire. Gen-Cypher Desktop ne réinitialise pas le TPM et laisse la hiérarchie propriétaire intacte.

### Choisir et reconnaître ses clés

![Choix de la taille XGEN lors de la création](images/create-key.png)

Une clé XGEN peut contenir **32 octets (256 bits)** ou **64 octets (512 bits)**. Ces chiffres désignent la longueur de la clé. La taille proposée par défaut est de 64 octets. Les deux tailles peuvent cohabiter dans un même trousseau. La clé de protection du catalogue conserve sa taille de 64 octets.

Dans **Trousseaux**, déplier une clé pour comparer son identifiant complet ou choisir **Filtrer les fichiers dans l’Atelier**. La consultation de cette fiche laisse la sélection de chiffrement intacte. La forme de la clé se retrouve dans la pastille des fichiers. Plusieurs clés peuvent partager un dessin ou une couleur. Dans un grand trousseau, rechercher une clé par nom ou par code.

### Personnaliser les icônes

1. Dans **Trousseaux**, ouvrir un trousseau et cliquer sur son icône ou celle d’une clé, marquée d’une petite palette.
2. Choisir une des huit teintes, vérifier l’aperçu puis cliquer sur **Appliquer**. Les flèches permettent de parcourir les choix. **Échap** annule la modification.
3. Choisir **Automatique** pour retrouver la couleur d’origine, calculée à partir de l’identifiant public. Un changement de couleur conserve le dessin, les clés du lot et les sauvegardes vérifiées.

![Aperçu de la couleur Menthe pour la clé Documents, avec retour possible à la couleur automatique Violet](images/colors.png)

L’Atelier reprend les couleurs des clés dans le sélecteur, le filtre et les pastilles des fichiers. Pour une même clé dans plusieurs trousseaux ouverts, le nom et la couleur proviennent du premier ouvert. La couleur du trousseau reste visible après verrouillage. Les couleurs des clés sont chiffrées sur cet appareil, séparément pour chaque trousseau. Elles restent après renommage et réouverture. Les exports ne les contiennent pas. Dans une session temporaire, toutes les personnalisations disparaissent à la fermeture.

## Fichiers et profils dans l’Atelier

### Protéger un lot avec plusieurs clés

![Deux clés sélectionnées pour créer une copie chiffrée de Notes de réunion.txt](images/library.png)

1. Dans **Atelier**, ajouter les fichiers, cocher ceux à traiter et choisir **Chiffrer**. Dans **Clés du lot**, cocher de **1 à 8 clés** parmi les trousseaux ouverts, en mélangeant les deux tailles si nécessaire.
2. Pour une exception, cliquer sur les pastilles de la ligne du fichier. Cocher ses clés et choisir **Appliquer**. **Hériter du lot** rétablit le choix commun. Un choix personnalisé vide empêche de lancer le traitement. Les fichiers masqués par le filtre ou hors du mode choisi sont exclus. Si la liste à traiter ou les clés attribuées changent, choisir à nouveau la destination.
3. Vérifier les noms et identifiants avant de remplacer les originaux. **Toutes les clés cochées pour un fichier sont obligatoires.** Si une seule est perdue, les autres ne suffiront pas. Tester la restauration depuis les sauvegardes avant de supprimer la dernière copie en clair.
4. Dans **Déchiffrer**, cocher les documents. Le moteur identifie les clés de chaque fichier dans tous les trousseaux ouverts. Avec deux fichiers protégés par A et par B + C, il choisit automatiquement A pour le premier et B + C pour le second. S’il manque une clé, ouvrir le trousseau qui la contient pour relancer la détection sur la sélection.
5. Le filtre **Toutes les clés** présente les clés associées aux fichiers chiffrés avec leurs codes et le nombre de fichiers. La croix du filtre réaffiche toutes les clés. **Clés mémorisées** signale une association enregistrée. **Clés authentifiées** indique la validation du manifeste. **Contenu vérifié** indique un contrôle intégral lors du traitement. Une lecture partielle, par exemple une vidéo, vérifie les segments consultés. Une détection partielle peut signaler une clé manquante ou un fichier endommagé.

Après un remplacement, l’Atelier reste en mode **Chiffrer** et décoche les originaux traités. Déplier le bilan puis choisir **Voir dans Déchiffrer** pour sélectionner les fichiers chiffrés correspondants. Cette action laisse les fichiers fermés. Une restauration en clair demande toujours un choix explicite.

Dans le détail d’un fichier, **Clés mémorisées** indique l’association enregistrée. Dans cet exemple, **Contrat.pdf.gcypher** exige les clés **Documents** et **Identité**. Le nom **Documents partagés** désigne une autre copie de la première clé. Utiliser **Vérifier** pour contrôler le manifeste avec les clés disponibles.

![Détail des deux clés du contrat, avec leur taille, leur identifiant abrégé et leurs trousseaux](images/file-keys.png)

![Dans Déchiffrer, les clés Documents et Voyages sont reconnues pour le PDF à consulter en mémoire.](images/decrypt.png)

**Compatibilité** — Un fichier à une seule clé garde le format v1. Si une ancienne installation accepte uniquement les clés de 64 octets, elle ne pourra pas ouvrir un trousseau mixte. Vérifiez un export séparé des clés de 64 octets avant d’y ajouter une clé de 32 octets. Les versions antérieures à la prise en charge de plusieurs clés par fichier ne peuvent pas ouvrir les fichiers multiclés au format v2, les profils locaux avec une récupération en attente ni les profils ou instantanés contenant les nouvelles associations de clés. Conserver une sauvegarde avant de mettre à jour un ancien profil.

### Organiser des fichiers par profil

Le bouton **Profils** de la barre de titre et **Ctrl + 4** ouvrent le sélecteur. Les profils verrouillés se reconnaissent à leur symbole et à leur code public. Une fois le profil ouvert, ce même bouton donne accès au changement de nom, à l’export et au changement de schéma. Pour retirer un profil verrouillé, utiliser **Supprimer des profils…** dans le sélecteur.

![Deux profils verrouillés identifiables par leur code et leur pictogramme](images/profiles.png)

1. Dans **Atelier**, ajouter les fichiers, les cocher et choisir **Organiser**. Choisir un profil ou sélectionner **Créer un profil**. Le nom reste masqué une fois le profil fermé. Repérer le code court pour le retrouver.
2. Dans la fenêtre native, tracer ou cliquer sur **8 à 16 points distincts** de la grille 4 × 4, puis confirmer le même parcours. Au clavier, utiliser les flèches, **Espace**, **Retour arrière** et **Entrée**. Le tracé reste visible entre les clics. **Ctrl + H** permet de le masquer ou de le révéler. Après dix secondes sans saisie ou quand la fenêtre perd le focus, le tracé se masque et le compteur conserve les points saisis. Choisir un tracé long et imprévisible. Suspendre les captures et le partage d’écran avant la saisie. Conserver le trousseau de connexion Linux, qui fournit un second secret propre au profil.
3. Choisir le groupe de destination et enregistrer. L’Atelier réunit fichiers temporaires et fichiers du profil. Les groupes personnalisés apparaissent juste après **Tous les fichiers**, avant **Temporaires** et **Sans groupe**. La recherche, le filtre par clé et les groupes permettent de cibler les fichiers directement. **Déplacer** change leur groupe.
4. Lors du chiffrement d’un fichier classé, le profil conserve le lien vers la version chiffrée et les identifiants des clés utilisées. Une copie chiffrée rejoint le même groupe. La vérification d’un fichier chiffré existant enrichit aussi sa référence. Si le fichier a changé de place ou a été modifié, vérifier sa provenance et choisir **Relier**. Pour un fichier déjà associé, ouvrir d’abord les trousseaux contenant les clés nécessaires.
5. Pour changer de profil, utiliser **Ctrl + L**. Cette action ferme aussi tous les trousseaux, vide la sélection de travail et interrompt la consultation. Exporter d’abord les clés temporaires.

**Classer par glisser-déposer** — Une fois le profil ouvert, créez un groupe avec **+** à côté de **Classement**. Cochez les fichiers et faites glisser le nom d’un fichier coché sur le groupe à gauche. Le compteur indique combien de fichiers seront classés. Relâchez sur la cible surlignée pour enregistrer les temporaires et déplacer les références existantes en une fois. **Sans groupe** enregistre les références à la racine. Les lignes masquées par un filtre restent intactes. Glisser une ligne non cochée agit sur ce seul fichier. **Échap** annule le geste. Au clavier, utilisez **Organiser** ou **Déplacer**.

![Glissement de la sélection vers un groupe du profil ouvert](images/group-drag.png)

**Le profil chiffre le classement.** Classer un fichier en clair le laisse en clair à son emplacement. Utiliser **Chiffrer** pour en protéger le contenu. Retirer un groupe conserve ses références dans **Sans groupe**. Retirer une référence ou supprimer un profil laisse les fichiers et les clés intacts.

![Sélection des fichiers et du groupe à enregistrer](images/organize.png)

### Supprimer un ou plusieurs profils verrouillés

1. Si un profil est ouvert, sauvegarder les clés temporaires puis verrouiller avec **Ctrl + L**. Pour conserver le classement, exporter d’abord le profil et terminer les opérations de récupération en attente.
2. Ouvrir **Profils** avec **Ctrl + 4**, puis choisir **Supprimer des profils…**. Cocher les codes voulus ou utiliser **Tout sélectionner**. En cas de recherche, seuls les résultats visibles sont sélectionnés. Changer la recherche décoche les profils.
3. Choisir **Supprimer** et vérifier la liste des codes dans la fenêtre native. **Annuler** est le choix par défaut. La confirmation permet de supprimer le classement local même si le schéma est oublié ou le profil illisible.

![Sélection de deux profils verrouillés avant confirmation](images/profile-removal.png)

**La suppression est irréversible.** Elle retire le catalogue, ses groupes, ses références, ses associations de clés et ses informations de récupération. L’application demande aussi la suppression du secret Linux de chaque profil retiré. Les documents, les trousseaux et les sauvegardes restent intacts. Un export `.kprofile` antérieur permet de récupérer le classement à sa date. En cas d’interruption pendant une suppression multiple, vérifier les codes encore présents avant de recommencer.

### Sauvegarder et restaurer le classement

Le classement est enregistré dès que vous déposez les fichiers dans un groupe ou validez **Organiser**. En rouvrant le même profil sur cet ordinateur, vous retrouvez les références sans importer de sauvegarde. **Ajouter** seul les laisse temporaires.

**Exporter le profil** affiche un récapitulatif. Utilisez **Organiser d’abord** pour inclure des fichiers encore temporaires, puis relancez l’export.

![Récapitulatif des références enregistrées et des fichiers temporaires exclus de l’export](images/profile-export.png)

Choisissez la destination puis confirmez un **schéma de sauvegarde de 8 à 16 points distincts** dans la fenêtre native. L’instantané `.kprofile` est protégé par ce seul schéma. Il inclut le nom du profil, ses groupes, les noms de fichiers, leurs tailles, leur état de chiffrement et les associations de clés connues. Les chemins complets, le schéma, les contenus et les clés secrètes sont exclus. Conserver séparément les documents chiffrés et les sauvegardes `.kkey` ou `.kring`. Actualiser ces trois sauvegardes au fil des changements.

Sans profil ouvert, utiliser **Ctrl + 4 → Restaurer**, tracer le schéma de sauvegarde puis définir un nouveau schéma local. Les anciennes sauvegardes demandent encore leur mot de passe d’origine. Les sauvegardes de clés et de trousseaux conservent leur mot de passe. Gen-Cypher Desktop crée un profil distinct. Utiliser **Relier les fichiers** pour les fichiers dont le nom exact est unique, la taille et l’état de chiffrement inchangés. Pour un homonyme ou une version modifiée, vérifier le document puis utiliser **Relier** individuellement. Lorsqu’une association existe déjà, ouvrir les trousseaux qui contiennent les clés requises. Le moteur contrôle l’identifiant du fichier et tout le contenu chiffré avant la liaison. Sans association, ni le nom ni la taille ne prouvent l’identité du contenu.

L’instantané et son schéma permettent de récupérer le classement même en cas de perte du secret Linux. Choisir un tracé long, imprévisible et distinct du schéma local. Conserver l’export en lieu sûr. Quiconque en possède une copie peut essayer des schémas hors ligne, sans le délai de l’application. Un schéma de sauvegarde perdu ne peut pas être réinitialisé.

### Utiliser les fichiers

La barre de titre réunit la navigation, le verrouillage et les contrôles de fenêtre. La faire glisser déplace la fenêtre. Un double-clic sur une zone libre bascule la maximisation. **Ctrl + 1**, **Ctrl + 2** et **Ctrl + 3** ouvrent respectivement **Atelier**, **Trousseaux** et **Sécurité**. **Ctrl + 4** donne accès aux profils dans l’Atelier. **Ctrl + Q** quitte Gen-Cypher Desktop. Sauvegarder les clés temporaires avant de quitter.

- **Ctrl + O** ouvre la sélection multiple. Le glisser-déposer accepte aussi les chemins locaux. Les deux modes répartissent la sélection entre fichiers ordinaires et fichiers Gen-Cypher Desktop. **Ctrl + Entrée** déclenche l’action affichée.
- Le chiffrement exige un choix de destination. **Remplacer les originaux** exige des sauvegardes contrôlées dans la session et une confirmation native. Chaque fichier est chiffré, relu et comparé à l’original. La copie `nom.ext.gcypher` est publiée sans écraser un fichier existant, puis le nom d’origine est retiré. Le nom reste visible et la suppression ne garantit pas l’effacement physique.
- **Créer une copie chiffrée** conserve l’original. Le remplacement exige un seul lien physique et la propriété du fichier et de son dossier parent. Les droits usuels Ubuntu `0775` pour le dossier et `0664` pour le fichier sont acceptés si le moteur peut confirmer un groupe personnel local, sans droits étendus ni écriture pour tous. Les droits restent inchangés. Consulter le [dépannage](../SUPPORT.md) en cas de refus. Les liens symboliques dans le chemin sont refusés. Les chemins doivent être valides en UTF-8.
- **Consulter en mémoire** ouvre un seul fichier à la fois dans une fenêtre séparée sans écrire de copie déchiffrée. Sélectionner plusieurs fichiers ne déclenche aucune restauration sur disque. **Échap** ferme la fenêtre, **F11** bascule le plein écran, **Espace** interrompt ou reprend le média. Le texte permet une recherche par Entrée. Les documents et les images disposent du zoom.
- **Restaurer une copie** dans le mode Déchiffrer est une demande explicite d’écrire en clair. Le moteur vérifie d’abord que le dossier accepte un fichier anonyme (`O_TMPFILE`) et sa publication par lien. Ce contrôle crée puis retire un fichier vide au nom aléatoire. Le moteur écrit ensuite les données dans un fichier anonyme et publie le résultat après vérification. Le fichier chiffré reste en place. Choisir un autre dossier en cas de collision.
- **Ctrl + L** annule aussi les dialogues natifs et demande l’arrêt du traitement à la prochaine vérification. Une écriture ou une suppression déjà engagée par le système peut se terminer. Après une interruption, conservez les deux versions éventuelles et testez la sauvegarde. Après cinq minutes sans interaction pendant une vidéo ou une opération longue, la session se verrouille complètement. Les signaux de verrouillage, de changement de session et de veille dépendent du bureau Linux.
- **Ctrl + +**, **Ctrl + −** et **Ctrl + 0** agrandissent, réduisent et réinitialisent la vue.

### Quand la session se verrouille

Par défaut, cinq minutes sans interaction ferment le profil et tous les trousseaux. La lecture d’une vidéo et la progression d’un traitement ne repoussent jamais ce délai.

Pour reprendre avec le schéma local, autorisez les trousseaux dont vous avez besoin pour cette session.

1. Ouvrez le profil avec **Ctrl + 4**, puis **Trousseaux** avec **Ctrl + 2**.
2. Choisissez **Ouvrir avec reprise** pour chaque trousseau local. Vérifiez le nom et le code du profil dans la fenêtre native, puis saisissez le mot de passe du trousseau. Pour un seul trousseau déjà ouvert, cliquez sur **Activer la reprise** dans l’Atelier. Si plusieurs sont ouverts, **Gérer la reprise · 1/2** signifie qu’un seul des deux a votre autorisation. Cliquez sur ce bouton, repérez le nom et le code du trousseau en mode strict, puis choisissez **Autoriser** sur sa ligne. Vous pouvez aussi utiliser **Autoriser la reprise** dans **Trousseaux**.
3. Vérifiez que **Activée pour cette session** apparaît dans **Sécurité**. Un trousseau temporaire ou un trousseau ouvert sans autorisation maintient le verrouillage strict pour tout l’Atelier. Sauvegardez vos clés temporaires avant de fermer leur trousseau.
4. En bas de l’Atelier, cliquez sur **Verrouillage après 5 min** ou **Suspension après 5 min** pour vérifier les autorisations. Une fois la reprise activée, cliquez sur **Suspendre** pour essayer. La suspension automatique intervient après cinq minutes sans interaction lorsque le moteur est disponible. La visionneuse se ferme avant la suspension. Un traitement de fichiers ou un dialogue natif encore actif entraîne le verrouillage complet. Le message en indique la raison jusqu’à sa fermeture ou à la prochaine action.

![Choix entre Ouvrir avec reprise et Mode strict pour un trousseau local](images/session-opening.png)

![Session suspendue avec le temps restant, la reprise par schéma et le verrouillage complet](images/suspended.png)

**Session suspendue.** Les noms disparaissent et les commandes de fichiers et de clés sont bloquées. Choisissez **Reprendre avec le schéma**. Seul le schéma du profil local d’origine convient. À la reprise, vous retrouvez les trousseaux, les fichiers temporaires et les choix de clés. Vérifiez à nouveau les fichiers à traiter et la destination. Le presse-papiers de l’application et les confirmations précédentes sont abandonnés.

**Limites de la reprise.** Le verrouillage complet intervient après 30 minutes depuis la dernière interaction avant suspension, soit environ 25 minutes restantes après une suspension automatique. Trois schémas incorrects, quatre heures depuis la première autorisation, **Ctrl + L**, la fermeture de l’application ou la réception d’un signal de verrouillage, de veille ou de changement de session Linux révoquent aussi la reprise. Un échec de réouverture des catalogues peut provoquer le même verrouillage. Chaque trousseau exige alors à nouveau son mot de passe. Il faut autoriser de nouveau la reprise.

**Après la reprise.** Lancez directement l’export, la mise à jour de la sauvegarde ou la suppression. La fenêtre native vous demande le mot de passe du trousseau concerné et poursuit l’action après validation. Vous pouvez annuler à tout moment avant la validation finale. Le mot de passe du fichier de sauvegarde reste distinct. Pour exporter ou supprimer le profil ou changer son schéma, confirmez tous les trousseaux repris encore ouverts. **Désactiver la reprise** rétablit le verrouillage strict sans annuler ces contrôles.

Une personne qui connaît votre schéma et accède à votre session Linux peut consulter les fichiers pendant la période de reprise. Gardez le verrouillage strict sur un poste partagé. Une sauvegarde de profil ne contient aucune autorisation de reprise.

Avant de quitter le poste, sauvegardez les clés temporaires et utilisez **Ctrl + L**. Les notifications de verrouillage et de veille dépendent du bureau Linux. En cas d’arrêt brutal, le système peut interrompre le nettoyage de la mémoire. L’historique du presse-papiers peut aussi garder une copie. [Vérifiez les fichiers concernés](#après-une-interruption) avant de relancer une opération.

### Copier le texte directement depuis l’Atelier

Sur une ligne compatible, cliquez sur les deux feuilles **Copier le texte**. La sélection du lot reste inchangée. Vérifiez le nom du document dans la fenêtre native puis confirmez. Pour un fichier chiffré, ouvrez d’abord les trousseaux nécessaires. Le moteur authentifie l’intégralité du contenu. La visionneuse reste fermée et aucun document déchiffré n’est écrit sur disque.

![La confirmation native nomme original.txt et propose Annuler ou Copier le texte](images/copy-confirm.png)

Le raccourci apparaît pour les extensions de texte courantes, les noms sans extension et les PDF, y compris avec le suffixe `.gcypher` ou `.krypted`. Le moteur contrôle ensuite le contenu. Le texte doit être valide en UTF‑8 sans octet nul. La copie est limitée à 8 Mio de texte, y compris pour un PDF de 64 Mio maximum autorisant l’extraction.

**Effacer la copie** ou **Ctrl + L** permet de la retirer avant les 30 secondes. Quand vous copiez un autre texte, le bouton disparaît dès que l’application détecte le changement. La nouvelle copie reste disponible. Les autres applications peuvent lire et conserver ce texte en clair dès la confirmation. Évitez de copier un secret si votre historique ou une synchronisation risque de l’enregistrer.

### Copier depuis la visionneuse

Dans **Atelier → Déchiffrer**, choisissez un seul fichier, puis **Consulter en mémoire**. La visionneuse masque le contenu à chaque ouverture. Utilisez **Copier tout** pour obtenir le texte d’un document compatible sans jamais l’afficher.

![Visionneuse masquée et boutons Dévoiler et Copier tout](images/viewer-masked.png)

Cliquez sur **Dévoiler** pour lire le document ou démarrer la lecture d’un média. **Masquer** ou un changement de fenêtre cache à nouveau le document et met le média en pause. Revenir à la fenêtre laisse le contenu masqué. Le masque protège des regards. Les données nécessaires à la consultation ou à la copie peuvent toujours être en mémoire. Pour copier un extrait après avoir dévoilé le document, faites glisser le pointeur sur un passage du texte ou de la page PDF. Dans un fichier texte, vous pouvez aussi étendre la sélection avec **Maj** et les flèches.

| Action | Raccourci |
| --- | --- |
| Dévoiler ou masquer | **Ctrl + R** |
| Copier la sélection | **Ctrl + C** |
| Sélectionner tout le document | **Ctrl + A** |
| Copier tout, y compris les autres pages d’un PDF | **Ctrl + Maj + C** |
| Rechercher dans un fichier texte | **Ctrl + F** puis **Entrée** |

![Sélection de texte dans la visionneuse avec les actions Copier et Copier tout](images/viewer.png)

La copie fournit du texte brut, dans la limite de 8 Mio par opération. Un PDF doit autoriser la copie et contenir du texte extractible. Une page numérisée sans couche de texte reste une image.

**Le presse-papiers est partagé.** La sélection seule reste dans la visionneuse. **Copier** et **Copier tout** envoient le texte en clair au presse-papiers du système. Collez-le pendant que la fenêtre est ouverte. **Effacer** retire la copie de la visionneuse. Le retrait est aussi demandé après 30 secondes ou à la fermeture normale si cette copie est toujours active. Un gestionnaire d’historique, une synchronisation ou une autre application peut en conserver une copie. Pour un secret qui doit rester dans la visionneuse, évitez la copie.

### Formats et limites de consultation

La visionneuse nécessite un noyau compatible avec Landlock ABI 8 et les bibliothèques locales du format concerné. Vérifiez **Sécurité** puis les [prérequis Linux](BUILD.md#linux-prerequisites) si elle refuse de démarrer.

| Consultation | Limites et prise en charge |
| --- | --- |
| Texte | UTF-8 sans octet nul, 8 Mio |
| Images | PNG, JPEG, GIF et WebP, première image, 64 Mio, 40 mégapixels, 16 384 pixels au plus par côté |
| PDF | 64 Mio, rendu de page avec Poppler, PDF qui ne requiert pas de mot de passe |
| Audio et vidéo | Détection par signature, dont WAV, MP3, FLAC, Ogg, MP4 et WebM. Décodage selon les greffons GStreamer locaux. Le débit XGEN et les ressources du poste conditionnent la fluidité. |

Le chiffrement et la restauration traitent les données binaires indépendamment de la disponibilité d’un aperçu. La sélection est limitée à 256 fichiers, chaque fichier à 1 Tio de contenu logique et chaque trousseau à 1 024 clés. Ces limites de format ne constituent pas une mesure de performance. La restauration restitue le contenu, sans propriétaire, attributs étendus, dates ou permissions d’origine. Les nouvelles sorties sont privées. Les noms des fichiers et leurs tailles approximatives restent observables.

### Après une interruption

Avant de traiter le premier document, le moteur vérifie l’ensemble du lot, les droits, la place estimée, les collisions et la capacité du profil. L’espace disponible peut changer ensuite. Chaque fichier est publié séparément. Lire le bilan avant toute nouvelle tentative. **Resélectionner les échecs** ne relance aucune écriture. Pour remplacer un original ou restaurer en clair, chaque nouvelle tentative demande un choix explicite, même après l’annulation du dialogue.

Pour un fichier déjà classé au début du chiffrement, rouvrir le profil. **Traitement interrompu** indique les références à examiner. Si l’original est intact et la copie absente, **Reprendre la sélection** permet de revoir les clés et la destination. Si la copie existe, ouvrir les trousseaux nécessaires et choisir **Vérifier et réparer**. Le moteur contrôle la copie entière avant de réparer le classement. Les deux versions sont conservées si elles existent. Si vous avez déjà classé la copie dans un autre groupe, elle y reste après vérification. Si le support manque, le reconnecter puis choisir **Revérifier**. Si les deux chemins sont introuvables, **Relier** permet de choisir la copie chiffrée déplacée. Son identité et son contenu sont vérifiés avant la mise à jour.

![Après une interruption, les deux versions de Notes de réunion.txt sont présentes. Le bouton Vérifier et réparer permet de contrôler la copie.](images/recovery.png)

Pour les fichiers temporaires ou une restauration en clair, examiner directement le dossier choisi. Aucun historique de ces opérations n’est conservé après verrouillage. Une interruption peut aussi laisser un fichier de travail chiffré. Conserver les originaux jusqu’au contrôle des copies.

## Architecture et limites de sécurité

La [grille des 35 contrôles](CONTROLES.fr.md) détaille les protections, les essais et les limites à vérifier sur votre poste.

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

Suivre le [guide de compilation et de test](BUILD.md) pour installer les dépendances Linux, Rust, Node.js, le simulateur TPM, Xvfb et Chromium. Utiliser Node.js 22.12 ou ultérieur et une version stable de Rust compatible avec l’édition 2024. Les tests de la distribution utilisent Rust 1.98 et Node.js 24.

Le [cœur Rust de gen-cypher](../vendor/gen-cypher/README.md) est inclus sous ISC avec une extension locale du Vault pour les clés XGEN de 32 octets. L’interface utilise des composants autonomes. Le code privé de gen-uix reste hors de la distribution. Les outils de compilation téléchargent les dépendances verrouillées lors de la première construction.

```sh
npm run verify:docs
npm ci --ignore-scripts
npm run release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked -- --include-ignored
npm test
npm run verify:release
(cd release/github-v2.2.1 && sha256sum --check SHA256SUMS)
```

`npm run release` contrôle les types, compile l’interface puis intègre `dist/gen-cypher-desktop.html` dans le binaire Rust. Le lanceur local `./release/bin/gen-cypher-desktop` doit rester à côté de `gen-cypher-desktop-bin`. Le dossier `release/github-v2.2.1/` contient le paquet Debian, les sources et les fichiers de publication. La [procédure de publication](RELEASING.md) distingue les deux listes de contrôle et détaille les vérifications avant diffusion.

Les [instructions de test](BUILD.md) couvrent le TPM simulé, les profils et le trousseau Linux, Chromium, la fenêtre GTK, les formats consultables et la compatibilité ascendante. Pour signaler une faille, suivre la [procédure confidentielle](../SECURITY.md). Le code de Gen-Cypher Desktop est sous [GPL-3.0-or-later](../LICENSE). Voir les [attributions des composants tiers](../THIRD_PARTY.md).
