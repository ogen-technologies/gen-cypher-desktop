# Recovery and support / Aide et récupération

[Guide français détaillé](README.fr.md) · [Build requirements](docs/BUILD.md) · [Security reports](SECURITY.md)

## Test an existing key backup

Use **Trousseaux → Tester ma sauvegarde** with its original export password. This restores and checks the keys in memory and shows how many match the open ring. It never imports into that ring. A successful test with zero matches can mean a different ring is open, or none is open. To replace originals, mount the backup media, open the correct keyring and test all required backups again. **Créer une copie chiffrée** remains available with the original intact.

In the [example test result](docs/images/keys.png), **Documents** and **Voyages** show **Sauvegarde vérifiée**. A file protected by those two keys requires both of them. **Archives** still needs its own backup or a new export of the whole keyring.

## Restore a backup

1. Preserve the encrypted data, backup files and existing keyring. Work on copies. Avoid resetting the TPM or removing any keyring until recovery is tested.
2. On the destination machine, open **Trousseaux**. Start a temporary session for a test, or open a new local keyring to keep the restored keys.
3. **Importer** accepts a `.kkey` or `.kring` and the password chosen **when that export was made**. Duplicate key identifiers keep the local name. A full export is a snapshot of the keys at export time.
4. Import every required key into the same keyring. In **Atelier → Déchiffrer**, select the file and let the engine verify its keys. Use **Restaurer une copie** in a new private directory. Compare a known file with its original. Keep both backups and their passwords safely separated.

A `.kds` needs its original Secret Service entry and passphrase. A `.kdb` is bound to the local TPM. Copying that file alone to another computer cannot replace a portable export. The project has no master recovery key. Lost temporary keys, unavailable TPM factors and forgotten passwords can mean permanent data loss.

## Recover an interrupted encryption

Reopen the original local profile. The [Traitement interrompu panel](docs/images/recovery.png) lists files that were already in that profile when encryption started. Keep both versions until you have checked the result.

| What you find | What to do |
| --- | --- |
| The original is intact and no encrypted copy exists | Choose **Reprendre la sélection**, review the keys and choose a destination. |
| The encrypted copy exists, with or without the original | Open the keyring containing all required keys. **Vérifier et réparer** checks the entire copy and updates the profile. It keeps existing files. |
| A drive is disconnected or the copy has moved | Reconnect the drive and choose **Revérifier**. If neither path is available, use **Relier** to locate the encrypted copy. The engine verifies it before updating the profile. |

If the destination has moved or disconnected, reconnect the original volume before looking for the output. For a temporary selection or a plaintext restore, check the destination directory directly. Compare any output with a trusted original before retrying.

## Recover a library

Keep separate copies of the encrypted files, the portable key exports and the `.kprofile` snapshot. The snapshot contains an encrypted index of file names, group assignments, sizes, encryption status and any known key associations. It excludes paths, file contents, keys and the old pattern. To test it, lock the session after exporting any temporary keys. In **Atelier → Ouvrir un profil → Restaurer**, pick the snapshot, enter its export passphrase, and confirm a new pattern. A fresh profile is created alongside the existing one. Select the corresponding local files with **Relier les fichiers** for unique exact names with the same size and encryption status, or **Relier** for individual matches. Check the source files before linking. Restore the keys first for entries with saved associations. Relinking these entries requires the same authenticated file ID, key set and full content verification. For entries without this evidence, confirm provenance yourself.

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
| Isolation partielle | Ouvrir le détail du voyant. Attendre la fin de toute demande TPM. Utiliser le lanceur local dans une session de confiance et vérifier la disponibilité de WebKit et de `procfs`. Si une socket est héritée, vérifier le programme de lancement. |
| Isolation indisponible | Consulter le message du moteur ou de la visionneuse. Vérifier les protections Linux et fermer une éventuelle autre instance avant de relancer. Conserver les protections activées. |
| Aucun TPM accessible | Vérifier les droits de la session sur `/dev/tpmrm0` avec l’administrateur. Une session temporaire permet d’importer une sauvegarde. Éviter les essais répétés et toute réinitialisation du TPM. |
| Secret Service indisponible | Utiliser la session graphique du compte d’origine et déverrouiller son trousseau de connexion persistant. Vérifier la présence d’un service compatible tel que GNOME Keyring. Une réinitialisation peut faire perdre les facteurs. |
| Profil inaccessible | Vérifier le code court, le compte et le schéma. Après plusieurs erreurs, attendre le délai affiché. Si le schéma ou le secret Linux est perdu, restaurer le dernier `.kprofile` et relier les documents. |
| Référence indisponible | Vérifier le déplacement ou la modification du document. Utiliser **Relier** pour confirmer son emplacement. La suppression d’une référence préserve le document. |
| Une seule clé détectée sur deux | Importer la deuxième clé dans le même trousseau, puis choisir **Revérifier les clés**. En cas de doute, contrôler les identifiants complets et essayer une copie intacte du document. Une clé portant le même nom ne remplace pas une clé perdue. |
| Chiffrer reste désactivé | Vérifier les lignes sélectionnées dans le mode courant. Cliquer sur les pastilles puis **Hériter du lot** pour enlever une exception vide. Vérifier la liaison au disque et la limite de 256 fichiers. |
| Clé ou mot de passe refusé | Vérifier le clavier, la version de Gen-Cypher Desktop et l’identifiant complet de la clé. Un mot de passe d’export peut différer de celui du trousseau. Conserver le fichier intact. |
| À retester | Ouvrir le trousseau, puis **Tester ma sauvegarde** pour chaque export nécessaire. Une sauvegarde de profil ne contient aucune clé. |
| Aperçu indisponible | Vérifier Landlock dans **Sécurité**, le format, la taille et les greffons multimédias. Une copie restaurée écrit des données en clair. Ne l’utiliser que si cette écriture est acceptable. |
| Remplacement refusé | Vérifier les sauvegardes de toutes les clés et garder les supports montés. Utiliser un dossier personnel sans lien symbolique et vérifier les droits et les noms déjà occupés. Les sauvegardes de clés sont protégées du remplacement. |
| Le dossier de destination a changé | Reconnecter le support, vérifier les résultats déjà publiés et sélectionner de nouveau le dossier avant de reprendre. |
| Le moteur ne répond plus | Relancer l’application. Examiner le profil et les fichiers de sortie avant de recommencer. Une clé de session temporaire nécessite sa sauvegarde. |
| Impossible de restaurer une copie | Choisir un autre dossier local compatible avec `O_TMPFILE` et les liens physiques, avec suffisamment d’espace libre. |
| [Traitement interrompu](docs/images/recovery.png) | Rouvrir le profil local. Si seule la source intacte subsiste, reprendre la sélection. Si la copie est présente, ouvrir le bon trousseau et choisir **Vérifier et réparer**. Conserver les deux fichiers le cas échéant. Pour les fichiers temporaires ou restaurés, examiner le dossier de destination. |
| Trousseau déjà ouvert | Fermer la première instance. Ne pas supprimer le fichier de verrouillage pendant l’exécution. |

## Passage à Gen-Cypher Desktop

Fermer l’ancienne application et vérifier les sauvegardes avant d’installer `gen-cypher-desktop`. Les fichiers `.krypted` restent lisibles. Seule l’extension des nouveaux fichiers chiffrés devient `.gcypher`. Les sauvegardes `.kkey`, `.kring` et `.kprofile` conservent leurs formats.

- Sur une nouvelle installation, le dossier de données est `gen-cypher-desktop` sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`.
- Si ce dossier est absent et que l’ancien dossier `krypted` existe, l’application réutilise celui-ci avec son verrou. Conserver le même compte, le trousseau de connexion et le TPM d’origine.
- Si les deux dossiers existent, `gen-cypher-desktop` est prioritaire. Aucun déplacement ni fusion automatique. Conserver les deux dossiers et les secrets du bureau. Utiliser les sauvegardes portables vérifiées pour retrouver les données de l’autre installation. Ne pas écraser un catalogue pour tenter une fusion.

**Existing installations** — The new data directory takes precedence. If it is absent, Gen-Cypher Desktop continues using the previous `krypted` directory, lock and desktop factors. Keep both directories if present. Recover missing keys and profiles from verified exports. Existing `.krypted` files need no conversion. Older builds may append `.restaure` to the name when restoring a `.gcypher` file.

## Versions

Check the installed version with `gen-cypher-desktop --version`. After `npm run desktop`, check the local build with `./scripts/gen-cypher-desktop --version`. After `npm run release`, use `./release/bin/gen-cypher-desktop --version`. Version 1.0.0 reads the 0.2.1 formats. Before updating a profile, keep a separate snapshot. Earlier versions cannot open multi-key v2 files, local profiles awaiting recovery, or profiles and snapshots containing the new key associations. Verify portable recovery before changing devices, accounts or desktop secret collections.

Si Gen-Cypher Desktop signale un stockage local non privé, fermer toutes les instances. Contrôler le propriétaire et les permissions du dossier actif (`gen-cypher-desktop` ou `krypted`) sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`. Le dossier doit être privé (`0700`). Chaque catalogue local (`.kdb`, `.kds`, `.kpf`) et le verrou `.lock` doivent appartenir à votre compte, avoir des droits privés (`0600`) et un seul lien physique. En présence de liens inattendus ou d’un changement de propriétaire, conserver une copie et examiner l’origine du changement avant toute correction. Éviter les modifications récursives.

Gen-Cypher Desktop 0.2.0 adds Linux keyrings and library profiles. Earlier versions cannot open these new objects. Existing TPM keyrings retain their original protection. Gen-Cypher Desktop 0.1.1 and later keep the K512-only catalog encoding. They can read 0.1.0 file and portable backup formats. Adding a 32-byte key makes a mixed catalog unreadable to 0.1.0. Keep a separate verified snapshot before upgrading. An individual 64-byte export remains usable with the old release. Never edit a catalog to change key length. A new key requires re-encryption of existing content.

## Getting help

For ordinary bugs, use the repository issue template and share the app version, OS, kernel, desktop session and synthetic steps. Omit file paths, screenshots with identifying information, secrets and encrypted backups. Follow [SECURITY.md](SECURITY.md) for private issues.
