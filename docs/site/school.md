# EduPython 2.1 · School deployment and pilot

Use one standard OS account per pupil. EduPython's controls apply to editor features. A Python program runs with the pupil account's permissions. Apply network and filesystem restrictions through school management tools. Distribute trusted exercises and keep confidential answers out of example programs.

## Install

1. Select the approved build for your architecture. Verify the publisher and checksum before installing. Keep the previous approved build for rollback.
2. Place the executable, the approved PDF and an `edupython.ini` in a location pupils can read. On a network use a shortcut passing `--config` with the full path. The default Windows system folder is `%ProgramData%\EduPython`. For macOS use `/Library/Application Support/EduPython` and for Linux use `/etc/edupython`.
3. Start under a pupil login with the intended display scale, group policy and network access. The bundled Python unpacks per user. If local execution is blocked, use the school's installed Python and set `fallback_search = no` with an explicit interpreter path.
4. Choose **Help → School setup and diagnostics**. It checks imports, reads the PDF and creates a temporary file in the suggested projects folder. Review the report before sharing. Repeat on a fresh profile and with the network disconnected.

## Sample offline setup

```ini
[school]
profile = auto
allow_downloads = no
allow_build = no
remember_recent = yes
recovery_days = 7
identified_print = no

[python]
allow_install = no
allow_change = no
packages = pygame, numpy

[booklet]
file = Python reference.pdf
title = Reference
; Set edition to the school's actual year and SHA-256 to its verified digest.
; edition = 2026–27
; sha256 = ...

[display]
show_paths = no
; en, fr or de (English by default)
language = fr

[projects]
folder = H:\Documents
```

Choose a local writable folder if the mapped drive is unavailable. Use `Get-FileHash -Algorithm SHA256` on Windows or `shasum -a 256` on Mac to read the approved file's digest. Set `sha256` to the 64 hexadecimal characters only. Update the digest when the school changes the booklet.

- `auto` chooses the beginner layout for standalone files and advanced layout for projects. `beginner` and `advanced` select the respective preferences. Build requires allowed downloads and allowed builds, and is hidden by `beginner`.
- `exam` disables editable Python selection, installation, downloads, Build, history and recovery. Provide the approved booklet and check the hash. It does not restrict Python code, the OS or saved files. A separate account is still necessary.
- For shared logins, disable recent lists and use `recovery_days = 0`. Separate logins are preferable. Drafts are local JSON in the user app-data recovery folder. Old drafts expire on startup with recovery enabled. Disabling recovery does not erase existing drafts.
- The anonymous PDF option removes header paths and login metadata. Source text and filenames can still identify pupils. Identified hand-in adds the chosen ID and shows paths only when allowed. ZIP includes selected Python files only.

## Test before class

- Run an input exercise, stop a fast printing loop, run a pygame example, then use F6 from a class file. Check a French name in the console and on paper.
- At 125% and 150% scaling, reach Run, Stop and Save using the keyboard. Test with your screen reader. F11 hides side panels.
- Close a class tab, open an unrelated file and inspect the submission checklist. Verify the project includes its closed member. Check an anonymous PDF's author metadata and unzip the hand-in.
- Edit the same test file in a second window. Verify Compare and Save a copy preserve both versions. End a test session unexpectedly with a draft and restore it to a new name. Recheck under the next pupil login.
- Disconnect a configured share or use an incorrect booklet hash. Expect a warning. Reconnect and use Retry. Check the actual booklet edition and interpreter before proceeding.

## Déploiement rapide

Utilisez un compte par élève. Installez le programme, le fichier de configuration et le livret approuvé dans un emplacement protégé. Vérifiez le dossier de travail, les bibliothèques et le livret sous un compte élève, puis recommencez hors connexion. Le profil examen limite les commandes de l’éditeur. Les restrictions du poste et du réseau relèvent de l’établissement. Vérifiez la liste des fichiers et l’identité avant toute remise de devoir.
