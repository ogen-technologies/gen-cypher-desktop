# Recovery and support / Aide et récupération

[Guide illustré](docs/GUIDE.fr.md) · [Dépannage en français](#dépannage) · [User guide](docs/GUIDE.md) · [Build requirements](docs/BUILD.md) · [Security reports](SECURITY.md)

## Quick checks

| Symptom | Next step |
| --- | --- |
| The Atelier is empty after restarting | Open the correct profile, choose **Tous les fichiers** and clear the filters. **Ajouter** is temporary. [Organiser or dropping onto a group](docs/GUIDE.md#keep-an-encrypted-library) saves a reference. A profile export contains only saved references. |
| A key seems to be missing | Click the [key dots on the file](docs/images/file-keys.png), open any other required keyrings and choose **Revérifier les clés**. Compare full identifiers in **Trousseaux**. A new key with the same name cannot recover a file. |
| Two open keyrings show fewer keys than expected | A shared key appears once. [Expand the key list](docs/images/key-sources.png) to see all its names and locations. Select the keyring to manage under **Ouverts dans l’Atelier**. |
| The keyring asks for a password after five minutes | Open the profile first, then choose **Ouvrir avec reprise** for every local keyring. Check **Suspension après 5 min** in the Atelier. A single strict or temporary keyring prevents suspension. See [full-lock conditions](docs/GUIDE.md#resume-with-a-local-pattern). |
| The document stays hidden after returning to the viewer | Click **Dévoiler** or press **Ctrl + R** again. **Copier tout** works on text and permitted PDF text without revealing it. |
| The copy shortcut is missing or fails | Check the [file type and size](docs/GUIDE.md#copy-text-directly-from-a-file), open the necessary keyrings and check that a PDF permits extraction. Scans may contain no text. Other applications can retain copied text. |
| The Ubuntu dock icon is missing or appears twice | Close older windows, unpin the old launcher and open **Gen-Cypher Desktop** from the app grid. Right-click its icon and select **Pin to Dock** or **Pin to Dash**. The viewer shares this launcher. |

For a missing or interrupted output, [review both versions](#recover-an-interrupted-encryption) before retrying. Keep all backups until you have [restored a test file](#restore-a-backup).

## Test an existing key backup

Use **Trousseaux → Tester ma sauvegarde** with the original export password. This restores the keys in isolation in memory and compares them with the selected keyring. A test from the Atelier compares against all open keyrings, counting each matching key once. Neither test imports the keys. Zero matches can mean a different keyring is selected or none is open. To replace originals, mount the backup media and open the required keyrings. Use **Revérifier les copies** for reconnected drives and test any moved or changed exports. **Créer une copie chiffrée** keeps the original intact.

In the [example test result](docs/images/keys.png), **Documents** and **Voyages** show **Sauvegarde vérifiée**. A file protected by those two keys requires both of them. **Archives** still needs its own backup or a new export of the whole keyring.

## Update a keyring backup

Choose **Exporter le trousseau**, select your existing `.kring` and enter the password used to create that export. **Mettre à jour** keeps the same password. To set a different password, choose a new file name.

- **AUTHENTICATION** — Check the export password and use **Tester ma sauvegarde**. If the file cannot be authenticated, keep it and export the open keyring under a new name.
- **BACKUP_MISSING_KEYS** — The previous backup includes keys absent from the open keyring. Import it first if those keys belong in this keyring, or keep separate backups.
- **BACKUP_TARGET** or **BACKUP_CHANGED** — Check the selected file. Use a private local folder, a regular file without links and a filesystem supporting atomic exchange. If the file changed during the operation, examine it before selecting it again.
- **BACKUP_RECOVERY** or an interrupted update — Keep both the selected file and any hidden `.gcypher-update-*.kring` files in its folder. Show hidden files with **Ctrl + H** in GNOME Files. Use **Tester ma sauvegarde** on each copy and check coverage against the open keyring. If in doubt, save a fresh backup under a different name before locking a temporary session.

Single-key and profile exports still require a new file name.

## Restore a backup

1. Preserve the encrypted data, backup files and existing keyring. Work on copies. Avoid resetting the TPM or removing any keyring until recovery is tested.
2. On the destination machine, open **Trousseaux**. Start a temporary session for a test, or open a new local keyring to keep the restored keys.
3. **Importer** accepts a `.kkey` or `.kring` and the password chosen **when that export was made**. Duplicate key identifiers keep the local name. A full export is a snapshot of the keys at export time.
4. Open the keyrings holding the required keys or import their backups. In **Atelier → Déchiffrer**, select the file and let the engine verify its keys. Use **Restaurer une copie** in a new private directory. Compare a known file with its original. Keep both backups and their passwords safely separated.

A `.kds` needs its original Secret Service entry and passphrase. A `.kdb` is bound to the local TPM. Copying that file alone to another computer cannot replace a portable export. The project has no master recovery key. Lost temporary keys, unavailable TPM factors and forgotten passwords can mean permanent data loss.

## Recover an interrupted encryption

Reopen the original local profile. The [Traitement interrompu panel](docs/images/recovery.png) lists files that were already in that profile when encryption started. Keep both versions until you have checked the result.

| What you find | What to do |
| --- | --- |
| The original is intact and no encrypted copy exists | Choose **Reprendre la sélection**, review the keys and choose a destination. |
| The encrypted copy exists, with or without the original | Open all keyrings needed for that file. **Vérifier et réparer** checks the entire copy and updates the profile. It keeps existing files. |
| A drive is disconnected or the copy has moved | Reconnect the drive and choose **Revérifier**. If neither path is available, use **Relier** to locate the encrypted copy. The engine verifies it before updating the profile. |

If the destination has moved or disconnected, reconnect the original volume before looking for the output. For a temporary selection or a plaintext restore, check the destination directory directly. Compare any output with a trusted original before retrying.

## Recover a library

Keep separate copies of the encrypted files, the portable key exports and the `.kprofile` snapshot. The snapshot contains an encrypted index of file names, group assignments, sizes, encryption status and any known key associations. It excludes paths, file contents, keys and the old pattern. To test it, lock the session after exporting any temporary keys. In **Profils → Restaurer**, pick the snapshot, enter its export pattern (the original password for older snapshots), and confirm a new local pattern. If you forget the export pattern, create a new export from the original profile while you still have access to it. A fresh profile is created alongside the existing one. Select the corresponding local files with **Relier les fichiers** for unique exact names with the same size and encryption status, or **Relier** for individual matches. Check the source files before linking. Restore the keys first for entries with saved associations. Relinking these entries requires the same authenticated file ID, key set and full content verification. For entries without this evidence, confirm provenance yourself.

## Accès au TPM sous Linux

La demande [polkit](https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html) autorise Linux à ajouter le compte au groupe `tss`. Elle concerne les programmes du compte. Elle ne modifie ni le micrologiciel ni les clés du TPM. Le gestionnaire systemd de la session, un agent polkit et un administrateur sont nécessaires.

| Message dans **Trousseaux** | Que faire |
| --- | --- |
| **Autorisation nécessaire** | Sur un poste compatible, sélectionner **Autoriser l’accès au TPM**. Si le poste est administré, suivre les règles de son responsable. |
| **Autorisation en cours** | Terminer la demande dans la fenêtre Linux. L’application revérifie ensuite les droits. |
| **Reconnexion nécessaire** | L’inscription est enregistrée. Exporter les clés temporaires, sauvegarder le travail et fermer toutes les sessions graphiques de ce compte. Se reconnecter, puis relancer l’application. Verrouiller l’écran ou rouvrir l’application dans la session existante ne suffit généralement pas. |
| **Accès disponible** | Le moteur a ouvert le périphérique en lecture et écriture. La création ou l’ouverture d’un trousseau nécessite aussi un TPM fonctionnel. |
| **Accès toujours refusé** | Le processus possède déjà le groupe `tss`. Faire vérifier les permissions du périphérique et les restrictions de l’application. |
| **Accès restreint** | Les conditions d’un ajout automatique au groupe ne sont pas réunies. Contacter l’administration du poste. |

Pour comparer les groupes du processus et ceux enregistrés pour le compte, exécuter dans un terminal ouvert depuis la même session que l’application.

```sh
id -nG
id -nG "$(id -un)"
ls -l /dev/tpmrm0
```

Si `tss` apparaît seulement sur la deuxième ligne de résultats, la session de ce terminal n’a pas hérité des nouveaux droits. Les [groupes supplémentaires sont hérités par les processus](https://man7.org/linux/man-pages/man7/credentials.7.html). Une déconnexion complète suivie d’une reconnexion suffit généralement. **Revérifier** contrôle l’accès courant sans changer ces droits.

Ne pas lancer Gen-Cypher Desktop avec `sudo`, rendre le périphérique accessible à tous ou réinitialiser le TPM. Pour créer un trousseau sans accès matériel, choisir **Créer un trousseau → Linux**. Pour ouvrir un ancien trousseau TPM, il faut son TPM et sa phrase, ou une sauvegarde portable à importer.

## Dépannage

| Symptôme | Action conseillée |
| --- | --- |
| Le trousseau redemande le mot de passe après cinq minutes | Ouvrez le profil, puis choisissez **Ouvrir avec reprise** pour chaque trousseau local. Vérifiez la mention **Suspension après 5 min**. Un seul trousseau en mode strict ou temporaire empêche la suspension. Consultez les [conditions de verrouillage complet](docs/GUIDE.fr.md#quand-la-session-se-verrouille). |
| Le document reste masqué au retour dans la visionneuse | Cliquez sur **Dévoiler** ou utilisez **Ctrl + R**. **Copier tout** fonctionne aussi sur l’écran masqué pour les textes et les PDF compatibles. |
| Isolation partielle | Ouvrir le détail du voyant. Attendre la fin de toute demande TPM. Utiliser le lanceur local dans une session de confiance et vérifier la disponibilité de WebKit et de `procfs`. Si une socket est héritée, vérifier le programme de lancement. |
| Isolation indisponible | Consulter le message du moteur ou de la visionneuse. Vérifier les protections Linux et fermer une éventuelle autre instance avant de relancer. Conserver les protections activées. |
| Aucun TPM accessible | Vérifier les droits de la session sur `/dev/tpmrm0` avec l’administrateur. Une session temporaire permet d’importer une sauvegarde. Éviter les essais répétés et toute réinitialisation du TPM. |
| Secret Service indisponible | Utiliser la session graphique du compte d’origine et déverrouiller son trousseau de connexion persistant. Vérifier la présence d’un service compatible tel que GNOME Keyring. Une réinitialisation peut faire perdre les facteurs. |
| Le tracé disparaît mais le compteur reste rempli | La fenêtre masque le dessin après dix secondes sans saisie ou lors d’un changement de fenêtre. Continuer la saisie ou utiliser **Afficher le tracé** (**Ctrl + H**) à l’abri des regards. |
| Le trousseau reste fermé malgré un accès TPM disponible | Le contrôle d’accès vérifie le périphérique. Vérifier le code public du trousseau, l’ordinateur d’origine et la phrase secrète. Éviter les essais répétés. Restaurer un export si nécessaire. |
| Atelier vide après redémarrage | Vérifier le code du profil, ouvrir **Tous les fichiers** et retirer les filtres. **Ajouter** seul prépare des fichiers temporaires. Pour les retrouver, les déposer dans un groupe du profil ouvert ou valider **Organiser**. **Exporter le profil** ne copie que les références déjà enregistrées. |
| Supprimer un profil illisible | Dans **Profils → Supprimer des profils…**, cocher les codes à retirer et vérifier la confirmation native. Cela supprime le classement, y compris les informations de récupération locales. Les trousseaux, fichiers et sauvegardes sont conservés. Une suppression ne permet pas de retrouver un schéma perdu. |
| Profil inaccessible | Vérifier le code court, le compte et le schéma. Après plusieurs erreurs, attendre le délai affiché. Si le schéma ou le secret Linux est perdu, restaurer le dernier `.kprofile` et relier les documents. |
| Référence indisponible | Vérifier le déplacement ou la modification du document. Utiliser **Relier** pour confirmer son emplacement. La suppression d’une référence préserve le document. |
| Une clé apparaît une seule fois dans deux trousseaux | Dans la [liste agrandie](docs/images/key-sources.png), vérifiez ses noms et ses emplacements. Une même clé compte une seule fois. Pour modifier ou exporter un trousseau, sélectionnez sa carte dans **Ouverts dans l’Atelier**. |
| Une seule clé détectée sur deux | Ouvrir le trousseau contenant la deuxième clé ou importer sa sauvegarde, puis choisir **Revérifier les clés**. En cas de doute, contrôler les identifiants complets et essayer une copie intacte du document. Une clé portant le même nom ne remplace pas une clé perdue. |
| Chiffrer reste désactivé | Vérifier les lignes sélectionnées dans le mode courant. Cliquer sur les pastilles puis **Hériter du lot** pour enlever une exception vide. Vérifier la liaison au disque et la limite de 256 fichiers. |
| Clé ou mot de passe refusé | Vérifier le clavier, la version de Gen-Cypher Desktop et l’identifiant complet de la clé. Un mot de passe d’export peut différer de celui du trousseau. Conserver le fichier intact. |
| Déjà sauvegardée | Tester l’export antérieur avec le bon trousseau ouvert pour mémoriser son emplacement chiffré. Un profil ne contient aucune clé. |
| Sauvegarde signalée comme indisponible | Rebrancher le support et choisir **Revérifier les copies**. Si l’export a changé de place ou de contenu, sélectionner **Tester ma sauvegarde**. |
| Trousseau inaccessible à supprimer | Vérifier les sauvegardes indépendantes avant d’utiliser la corbeille à droite du code public. Une fois verrouillé, le contenu ne peut pas être contrôlé. |
| Bouton **Copier le texte** absent ou copie refusée | Vérifier le [format et la taille](docs/GUIDE.fr.md#copier-le-texte-directement-depuis-latelier), puis ouvrir les trousseaux nécessaires. Un PDF doit autoriser l’extraction et contenir du texte. Une page numérisée peut contenir uniquement une image. |
| Aperçu indisponible | Vérifier Landlock dans **Sécurité**, le format, la taille et les greffons multimédias. Une copie restaurée écrit des données en clair. Ne l’utiliser que si cette écriture est acceptable. |
| Remplacement refusé | Vérifier les sauvegardes de toutes les clés et garder les supports montés. Utiliser un dossier personnel sans lien symbolique et vérifier les droits et les noms déjà occupés. Les sauvegardes de clés sont protégées du remplacement. |
| Écriture autorisée au groupe · `UNSAFE_REPLACEMENT` | L’application ne peut pas confirmer que le groupe d’écriture est personnel. Vérifier les droits du fichier et de son dossier parent. Sur un partage ou un poste administré, privilégier **Créer une copie chiffrée**. |
| Plusieurs liens physiques · `SOURCE_LINKS` | Le même fichier possède plusieurs noms. Remplacer un seul nom laisserait des données en clair. Vérifier les autres emplacements avant toute suppression. |
| Droits étendus · `REPLACEMENT_ACL` | Une liste de contrôle d’accès peut accorder des droits supplémentaires. Vérifier les permissions avec le gestionnaire de fichiers ou utiliser une copie. |
| Le dossier de destination a changé | Reconnecter le support, vérifier les résultats déjà publiés et sélectionner de nouveau le dossier avant de reprendre. |
| Le moteur ne répond plus | Relancer l’application. Examiner le profil et les fichiers de sortie avant de recommencer. Une clé de session temporaire nécessite sa sauvegarde. |
| Impossible de restaurer une copie | Choisir un autre dossier local compatible avec `O_TMPFILE` et les liens physiques, avec suffisamment d’espace libre. |
| [Traitement interrompu](docs/images/recovery.png) | Rouvrir le profil local. Si seule la source intacte subsiste, reprendre la sélection. Si la copie est présente, ouvrir les trousseaux nécessaires et choisir **Vérifier et réparer**. Conserver les deux fichiers le cas échéant. Pour les fichiers temporaires ou restaurés, examiner le dossier de destination. |
| Icône absente ou en double dans le dock Ubuntu | Comparer la sortie de `gen-cypher-desktop --version` avec la version du paquet installé. Fermer les anciennes fenêtres puis rouvrir l’application depuis la grille. Désépingler l’ancien favori. Faire un clic droit sur **Gen-Cypher Desktop** puis choisir **Épingler au dock** ou **Épingler au Dash**. La visionneuse partage cette icône. |
| Trousseau déjà ouvert | Fermer la première instance. Ne pas supprimer le fichier de verrouillage pendant l’exécution. |

## Passage à Gen-Cypher Desktop

Vérifier toutes les sauvegardes, notamment les clés temporaires, puis fermer l’ancienne application avant d’installer `gen-cypher-desktop`. APT peut proposer de retirer l’ancien paquet. Les fichiers `.krypted` restent lisibles. Seule l’extension des nouveaux fichiers chiffrés devient `.gcypher`. Les formats `.kkey` et `.kring` restent inchangés. Pour les anciens exports `.kprofile`, saisir le mot de passe d’origine. Les nouveaux exports `.kprofile` utilisent un schéma de sauvegarde distinct.

- Sur une nouvelle installation, le dossier de données est `gen-cypher-desktop` sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`.
- Si ce dossier est absent et que l’ancien dossier `krypted` existe, l’application réutilise celui-ci avec son verrou. Conserver le même compte, le trousseau de connexion et le TPM d’origine.
- Si les deux dossiers existent, `gen-cypher-desktop` est prioritaire. Aucun déplacement ni fusion automatique. Conserver les deux dossiers et les secrets du bureau. Utiliser les sauvegardes portables vérifiées pour retrouver les données de l’autre installation. Ne pas écraser un catalogue pour tenter une fusion.

**Existing installations** — Verify your backups and close older versions before upgrading. APT may offer to remove the previous package. The new data directory takes precedence. If it is absent, Gen-Cypher Desktop continues using the previous `krypted` directory, lock and desktop factors. Keep both directories if present. Recover missing keys and profiles from verified exports. Existing `.krypted` files need no conversion. Older builds may append `.restaure` to the name when restoring a `.gcypher` file.

## Versions

Check the installed version with `gen-cypher-desktop --version`. After `npm run desktop`, check the local build with `./scripts/gen-cypher-desktop --version`. After `npm run release`, use `./release/bin/gen-cypher-desktop --version`. This version opens both `.krypted` and `.gcypher` files and writes pattern-protected profile exports. Before updating a profile, keep a separate snapshot. Builds predating multi-key support cannot open v2 files, local profiles awaiting recovery, or profiles and snapshots containing the new key associations. Verify portable recovery before changing devices, accounts or desktop secret collections.

Si Gen-Cypher Desktop signale un stockage local non privé, fermer toutes les instances. Contrôler le propriétaire et les permissions du dossier actif (`gen-cypher-desktop` ou `krypted`) sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`. Le dossier doit être privé (`0700`). Chaque catalogue local (`.kdb`, `.kds`, `.kpf`) et le verrou `.lock` doivent appartenir à votre compte, avoir des droits privés (`0600`) et un seul lien physique. En présence de liens inattendus ou d’un changement de propriétaire, conserver une copie et examiner l’origine du changement avant toute correction. Éviter les modifications récursives.

Existing TPM keyrings retain their original protection. The application preserves the catalog encoding of keyrings that contain only 64-byte keys and reads legacy single-key files and key exports. If you also use a build limited to 64-byte keys, verify a separate export of those keys before adding a 32-byte key. That build cannot read a mixed catalog. Never edit a catalog to change key length. A new key requires re-encryption of existing content.

## Getting help

Pour une anomalie ordinaire, utilisez le formulaire GitHub et des fichiers fictifs. Indiquez la version, la distribution Linux et les étapes pour reproduire le problème. Gardez les chemins, les identifiants, les fichiers et les sauvegardes privés. Pour une faille, suivez la [procédure de signalement confidentiel](SECURITY.md).

For ordinary bugs, use the repository issue template and share the app version, OS, kernel, desktop session and synthetic steps. Omit file paths, screenshots with identifying information, secrets and encrypted backups. Follow [SECURITY.md](SECURITY.md) for private issues.
