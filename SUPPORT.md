# Recovery and support / Aide et récupération

[Guide français détaillé](README.fr.md) · [Build requirements](docs/BUILD.md) · [Security reports](SECURITY.md)

## Restore a backup

1. Preserve the encrypted data, backup files and existing keyring. Work on copies. Avoid resetting the TPM or removing any keyring until recovery is tested.
2. On the destination machine, open **Trousseaux**. Start a temporary session for a test, or open a new local keyring to keep the restored keys.
3. **Importer** accepts a `.kkey` or `.kring` and the password chosen **when that export was made**. Duplicate key identifiers keep the local name. A full export is a snapshot of the keys at export time.
4. Select the key and check its full identifier. In **Fichiers → Déchiffrer**, use **Enregistrer une copie** in a new private directory. Compare a known file with its original. Keep both backups and their passwords safely separated.

A `.kds` needs its original Secret Service entry and passphrase. A `.kdb` is bound to the local TPM. Copying that file alone to another computer cannot replace a portable export. The project has no master recovery key. Lost temporary keys, unavailable TPM factors and forgotten passwords can mean permanent data loss.

## Recover a library

Keep separate copies of the encrypted files, the portable key exports and the `.kprofile` snapshot. The snapshot contains an encrypted index of file names, group assignments, sizes and encryption status. It excludes paths, file contents, keys and the old pattern. To test it, lock the session after exporting any temporary keys. In **Bibliothèque → Restaurer**, pick the snapshot, enter its export passphrase, and confirm a new pattern. A fresh profile is created alongside the existing one. Select the corresponding local files with **Relier par nom** for unique exact names with the same size and encryption status, or **Relier** for individual matches. Check the source files before linking. Restore keys separately.

## Accès au TPM sous Linux

Dans **Trousseaux**, le diagnostic distingue un accès refusé, un périphérique absent, masqué ou occupé. Un accès refusé peut venir des permissions sur `/dev/tpmrm0`. Pour vérifier les droits dans la session qui lance Gen-Cypher Desktop, utiliser ces commandes en lecture seule.

```sh
ls -l /dev/tpmrm0
id -nG
getent group tss
```

Si le périphérique appartient au groupe `tss` avec accès en lecture et en écriture, **Autoriser l’accès au TPM** propose de faire ajouter le compte courant à ce groupe. La [demande système](https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html) nécessite le gestionnaire systemd de la session utilisateur, un agent polkit et un administrateur. Elle concerne tous les programmes du compte. Si le poste est administré, suivre les règles de son responsable. Si le compte est déjà inscrit mais que `id -nG` n’affiche pas le groupe, sauvegarder les clés temporaires, fermer complètement la session Linux et se reconnecter. Utiliser **Revérifier**. Voir aussi la [gestion des comptes Ubuntu](https://documentation.ubuntu.com/server/how-to/security/user-management/).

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
| Clé ou mot de passe refusé | Vérifier le clavier, la version de Gen-Cypher Desktop et l’identifiant complet de la clé. Un mot de passe d’export peut différer de celui du trousseau. Conserver le fichier intact. |
| Sauvegarde vérifiée | L’export a été contrôlé au moment de sa création ou de son import. Vérifier qu’il est encore disponible et lisible sur un autre support. |
| Aperçu indisponible | Vérifier Landlock dans **Sécurité**, le format, la taille et les greffons multimédias. Une copie restaurée écrit des données en clair. Ne l’utiliser que si cette écriture est acceptable. |
| Remplacement refusé | Utiliser un dossier personnel sans lien symbolique et vérifier les droits et les noms déjà occupés. Les sauvegardes de clés sont protégées du remplacement. |
| Impossible de restaurer une copie | Choisir un autre dossier local compatible avec `O_TMPFILE` et les liens physiques, avec suffisamment d’espace libre. |
| Traitement interrompu | Contrôler chaque résultat séparément. Si les deux versions sont présentes, conserver l’original jusqu’à avoir testé la restauration. |
| Trousseau déjà ouvert | Fermer la première instance. Ne pas supprimer le fichier de verrouillage pendant l’exécution. |

## Passage à Gen-Cypher Desktop

Fermer l’ancienne application et vérifier les sauvegardes avant d’installer `gen-cypher-desktop`. Les fichiers `.krypted` restent lisibles. Seule l’extension des nouveaux fichiers chiffrés devient `.gcypher`. Les sauvegardes `.kkey`, `.kring` et `.kprofile` conservent leurs formats.

- Sur une nouvelle installation, le dossier de données est `gen-cypher-desktop` sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`.
- Si ce dossier est absent et que l’ancien dossier `krypted` existe, l’application réutilise celui-ci avec son verrou. Conserver le même compte, le trousseau de connexion et le TPM d’origine.
- Si les deux dossiers existent, `gen-cypher-desktop` est prioritaire. Aucun déplacement ni fusion automatique. Conserver les deux dossiers et les secrets du bureau. Utiliser les sauvegardes portables vérifiées pour retrouver les données de l’autre installation. Ne pas écraser un catalogue pour tenter une fusion.

**Existing installations** — The new data directory takes precedence. If it is absent, Gen-Cypher Desktop continues using the previous `krypted` directory, lock and desktop factors. Keep both directories if present. Recover missing keys and profiles from verified exports. Existing `.krypted` files need no conversion. Older builds may append `.restaure` to the name when restoring a `.gcypher` file.

## Versions

Check the installed version with `gen-cypher-desktop --version` or the local build with `./release/bin/gen-cypher-desktop --version`. Version 1.0.0 reads the 0.2.1 formats without migrating them. Verify portable recovery before changing devices, accounts or desktop secret collections.

Si Gen-Cypher Desktop signale un stockage local non privé, fermer toutes les instances. Contrôler le propriétaire et les permissions du dossier actif (`gen-cypher-desktop` ou `krypted`) sous `$XDG_DATA_HOME` ou, par défaut, sous `$HOME/.local/share`. Le dossier doit être privé (`0700`). Chaque catalogue local (`.kdb`, `.kds`, `.kpf`) et le verrou `.lock` doivent appartenir à votre compte, avoir des droits privés (`0600`) et un seul lien physique. En présence de liens inattendus ou d’un changement de propriétaire, conserver une copie et examiner l’origine du changement avant toute correction. Éviter les modifications récursives.

Gen-Cypher Desktop 0.2.0 adds Linux keyrings and library profiles. Earlier versions cannot open these new objects. Existing TPM keyrings retain their original protection. Gen-Cypher Desktop 0.1.1 and later keep the K512-only catalog encoding. They can read 0.1.0 file and portable backup formats. Adding a 32-byte key makes a mixed catalog unreadable to 0.1.0. Keep a separate verified snapshot before upgrading. An individual 64-byte export remains usable with the old release. Never edit a catalog to change key length. A new key requires re-encryption of existing content.

## Getting help

For ordinary bugs, use the repository issue template and share the app version, OS, kernel, desktop session and synthetic steps. Omit file paths, screenshots with identifying information, secrets and encrypted backups. Follow [SECURITY.md](SECURITY.md) for private issues.
