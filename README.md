# EduPython

<p align="center">
  <img src="./edupython_icon.png" alt="EduPython logo" width="190" />
</p>

<p align="center">
  A native Python editor for school: write code, run it, and see your classes as a <b>UML class diagram</b>.
</p>

<p align="center">
  <a href="https://edupython.lu">edupython.lu</a>
  ·
  <a href="https://github.com/dren413/EduPython/releases">Downloads</a>
  ·
  <a href="https://github.com/dren413/EduPython/releases/latest">Latest Release</a>
  ·
  <a href="#code-signing-policy">Code signing policy</a>
</p>

---

EduPython was created from a teacher's perspective to fill a gap in teaching tools.
Version 2 is a native rewrite in Rust. It drops the tkinter GUI designer and adds a live, two-way
UML class diagram. There is no web view, no Node.js, and nothing to install for pupils.

| Class | What they use |
|-------|---------------|
| **2CB** | Code only: editor + console (with `input()` support). Hide the UML panel. |
| **1CB** | Classes and pygame, with a live, two-way UML diagram. |

## Getting started in 2.1

1. Choose **New Python File** and name it `hello.py`.
2. Type `print("Moien!")` and press **F5**. The console should show `Moien!`.
3. Try `name = input("Name? ")` followed by `print("Hello", name)` on the next line.

Use **View → Layout** to choose Automatic, Beginner or Advanced when the school allows it.
Single files start without UML. **F11** hides both side panels. EduPython starts in light
mode and remembers your choice. Select **Français** or **Deutsch** on the start screen or
under **View → Language** for French or German menus, dialogs, help and explanations of common Python errors. **Copy** in
the console keeps the original Python traceback. Some technical messages remain in English.

### Editor feedback

Pause for a second or save the active file to check its Python syntax. Hover over
the marked line for an explanation in English, French or German. Correct the first error
to see the next one. Saving always remains available. The check runs locally
using the selected interpreter and never executes the program. Run with **F5**
to check what happens when the code executes.

Red marks a syntax error. Once the syntax is valid, an orange triangle and
underline mark the first unreachable statement after `return`, `break`,
`continue` or `raise` in the same block. You also get a warning if every
branch of an `if` (including its `else`) ends with one of these. Hover for an explanation.
Warnings never block saving or running. This check shares the
`live_syntax_check` setting and is off by default in exam mode.

Place the cursor beside a bracket to see its partner, or select a whole identifier
to highlight matching names in that file. Matching is by spelling, across scopes.
The editor skips quoted text and comments. Light guides show four-space indentation
levels. The line and column count starts at 1 and follows the original source even
when a long line wraps.

### Keyboard shortcuts and tools

- **F5** runs the current file. **F6** runs the main file in a project.
- **Ctrl+F** or **Ctrl+H** finds and replaces literal, case-sensitive text in the active file.
  **Ctrl+Shift+F** searches the booklet.
- **File → Export assignment ZIP** includes selected Python sources, including your current
  edits. Add images and other game assets separately. Review the file list before submitting.
- **Help → School setup and diagnostics** checks imports, the booklet and the projects folder.
- [School deployment and pilot checks](docs/site/school.md) · [Local website preview](docs/site/index.html)

## Features

- **Editor**: Python highlighting, line numbers, auto-indent after `:`, Tab/Shift+Tab
  (also on several lines), Backspace removes a whole indent level, Ctrl+/ comments lines,
  undo/redo, adjustable font size (good for projectors).
- **Run** (F5) runs the file that is open in the editor (no `if __name__ == "__main__":`
  needed). **Stop** with Shift+F5. Files are saved automatically before running.
- **Console**: output and errors, an **input field for `input()`**, clickable traceback lines.
  The line with the error is shown in red in the editor.
- **UML class diagram (left)**, built live from the code as you type:
  - boxes with three parts: class name / attributes `x: int` / methods `move(p:(int,int))`
  - types come from annotations or are guessed from values (`self.speed = (4, 3)` → `(int,int)`)
  - class attributes are underlined
  - arrows for associations (`self.balls: list[Ball]`)
  - drag boxes, scroll/pinch to zoom, double-click to open the code, **Export SVG** for worksheets
- **UML → code**: right-click in the diagram to add a **class** (optionally in its own file, with
  the import added to `main.py`), **attributes** (optionally as constructor parameters),
  **methods** with typed parameters and return types, or a **constructor**, or to **delete a method**.
  You can type types in UML style (`(int,int)`); the code gets `tuple[int, int]`.
- **File tabs** above the editor: one tab per file. **+** adds a file; A dot means *not saved yet*, the **X**
  (or Ctrl+W) closes the tab after asking and keeps the file; right-click a tab to rename or delete it.
- **Drag and drop**: drop `.py` files on the window to edit and run them, with or without a project.
  They stay where they are (Save changes the original file).
- **Open File** (Ctrl+Shift+O): open single `.py` files without a project; they work like dropped files.
- **Open with**: right-click a `.py` file > *Open with* > EduPython. (Windows exe: choose the exe once
  with *Choose another app*. Linux: run `install.sh` once.)
- **New Python file** (Ctrl+N): one file on its own, no project folder (e.g. one file per 2CB exercise). Empty or the Pygame skeleton (window and game loop, as in the booklet). New files go next to the open one; the start screen lists recent files.
- **New project** (Ctrl+Shift+N): several files, classes and UML (1CB). Try the cinema ticket exercise, Classes or Pong.
- **Python**: uses the built-in Python (release builds) or finds an installed one.
  Click the Python version in the toolbar to see the interpreter, all installed libraries with
  their versions, and to install pygame-ce into it.
- **Print** (Ctrl+P) and **Export as PDF**: the whole project or one file, with colors and line
  numbers. Review the file checklist before exporting. Anonymous sharing uses file names and dates.
  Identified hand-in adds a pupil ID and, when allowed by school settings, full paths. Windows and macOS use the system's own print dialog;
  on Linux the PDF opens in the PDF viewer.
- **Build .exe** (File menu, mainly for teachers): turns the open file and the files it imports into
  one program that runs without Python, e.g. the exam game in the pupils' exam folder, so they can
  try it before and while programming. It is compiled with [Nuitka](https://nuitka.net) (built in),
  which packages the program for distribution. Keep confidential exam solutions out of demos. It takes a few minutes; the first build on a Windows PC
  also downloads a C compiler (MinGW64, about 150 MB) once. pygame/tkinter programs get no console
  window unless they use `input()`. Console programs (2CB/2CI, `print`/`input`) work too: their window
  waits for Enter at the end, so the last output and error messages stay readable. Files the program opens itself (images, sounds, `.txt`) go next
  to the `.exe`. A Windows `.exe` must be built on Windows (on macOS/Linux it builds a program for that system).
- **Booklet**: the exam reference booklet (PDF) in a side panel, with clickable table of
  contents and links, page jump, zoom
  (buttons, Ctrl + mouse wheel or trackpad pinch) and **search** (Ctrl+Shift+F, finds French words
  without typing accents, and code such as `my_list[:]`). Text can be **selected and copied**
  (drag, double-click a word, Ctrl+C or right-click > Copy) and pastes into code with its
  indentation and plain `-`, `*` and `'` characters.
  If no booklet is installed, EduPython **downloads *Python reference.pdf* once** from
  edupython.lu (mirror: gashi.lu) into the user's app-data folder, so there is always one that
  works (also offline afterwards). To use your own booklet, **drop a PDF anywhere in the
  window** or choose **File → Open booklet PDF…**. This opens the panel even when hidden
  and saves an offline copy. You can replace a downloaded booklet the same way.
  A fixed booklet or exam configuration takes precedence. The empty panel's *For IT* section
  shows the three ways to install it for all users. A school can show
  another one (see below), so a new booklet needs no new EduPython version.
- The editor scrolls only vertically; long lines wrap. Ctrl + mouse wheel or trackpad pinch
  changes the code size (also A− / A+ in the toolbar).
- On a Mac, Ctrl works like ⌘ for all shortcuts (copy, paste, undo, save, …).
- Light mode (default) or dark mode, and interface zoom (Ctrl +/−).

## School setup (IT): booklet and fixed Python

Put these files **in the same folder as `EduPython.exe`** (e.g. `C:\Program Files\EduPython\`):

```
EduPython.exe
edupython.ini          <- copy of packaging/edupython.example.ini
Python reference.pdf    <- the booklet named in the ini
```

`edupython.ini` sets:

- `[python] path = ...` (repeatable): the interpreters to use, **always tried first**.
  If none work and `fallback_search = yes`, EduPython searches the computer as usual.
- `allow_change = no`: pupils cannot pick another interpreter (the default with an ini).
- `allow_install = no`: hides *Install pygame-ce* (the default with an ini).
- `packages = pygame, numpy`: import names (pygame-ce is imported as `pygame`), checked at start; missing ones turn the toolbar dot orange.
- `packages_path = ...`: extra package folders (added to `PYTHONPATH`).
- `[booklet] file = ...` and `title = ...`: the booklet PDF (relative to the ini).
- `[display] show_paths = no`: hides file and network paths (Python, package folders,
  the ini) from pupils.
- `[display] language = fr`: the interface language, `en`, `fr` or `de`. Without it (or with an
  unknown value) EduPython starts in English. A pupil's own choice in the app wins and is remembered.
- `[projects] folder = H:\Documents`: the folder offered for every new project and in
  *Open Project*. Pupils can still choose another one when they create a project; EduPython remembers
  it for them.

**Ini or booklet kept elsewhere (e.g. on a network share).** Start EduPython with
`--config <file>` and/or `--booklet <pdf>`, for example from a Start-menu shortcut:

```
Target:  \\server\apps\EduPython\EduPython.exe --config "\\server\config\edupython.ini" --booklet "\\server\config\Python reference.pdf"
```

An update then only replaces `EduPython.exe`; the ini and the booklet stay where they are.
The booklet shown is the first one found of: `--booklet`, the ini's `[booklet] file`
(or a `booklet.pdf` next to the program), a PDF the pupil chose, and finally the downloaded one
(`%LOCALAPPDATA%\EduPython\booklet\Python reference.pdf`).

**At home no ini is needed.** On first start EduPython creates its own `edupython.ini` with
open defaults in the user's app-data folder (`%LOCALAPPDATA%\EduPython`,
`~/Library/Application Support/EduPython`, `~/.local/share/EduPython`). It can be edited, and
it is only used when no other ini is found: an ini next to the program, in the system folder,
in `EDUPYTHON_CONFIG` or given with `--config` always wins.
Relative paths in the ini (such as the booklet) are relative to the ini's folder.

**Crashes.** If EduPython ever crashes, it shows a message and saves the details to
`%LOCALAPPDATA%\EduPython\crash.log` (macOS: `~/Library/Application Support/EduPython/crash.log`,
Linux: `~/.local/share/EduPython/crash.log`).

Without an ini, a file called `booklet.pdf` next to the program is shown as the booklet.
Other places that are searched, in order: the file given with `--config`, the file in the environment variable
`EDUPYTHON_CONFIG`, the folder next to `EduPython.app` (macOS),
`%ProgramData%\EduPython` (Windows), `/Library/Application Support/EduPython` (macOS),
and last the user's own ini in the app-data folder.
When replacing a booklet, update its optional edition and SHA-256 digest too.

An explicit configuration or booklet that cannot be read shows a warning. Reconnect and use
**Retry**. Without the configured booklet, EduPython uses the downloaded one, and pupils can
drop their own PDF. Only the exam profile or a `sha256` digest requires the exact booklet. Editing and saving stay available if the settings are missing. See
[the sample configuration](packaging/edupython.example.ini) for offline, history and build controls.
The optional `[editor]` section controls the visual aids individually. Live syntax
checks default to off for the exam profile. Set `live_syntax_check = yes` explicitly
to allow them in that profile. Setting it to `no` disables both idle and save checks.
These switches control the editor. Python code runs under the current account and can use
its files and network. Run only trusted files, and use managed OS accounts for exams.

## Saving and recovery

Before running or saving, EduPython checks disk changes. Review a clean reload before
running again. If both copies changed, choose **Compare** and **Save a copy** before
discarding any edits. A save is written to a temporary file in the same folder and
replaces the original after a successful write. The folder must allow file creation.
When using a synced folder, finish syncing on one computer before editing on another.

Drafts are saved locally about every four seconds while editing. After a crash, choose
**Review recovered work** and save each draft under a new name. The original stays intact.
Closing normally clears the session draft. Old interrupted sessions expire after seven
days by default, checked at startup. School IT can set `recovery_days = 0` to disable this.
Use an individual operating system account for each pupil.

## Project format

A project is just a folder of `.py` files. `edupython.json` remembers the main file and
the UML box positions. Any folder with Python files can be opened. Old tkinter projects
also open; `gui.py` then appears as a normal file.

## Develop

```bash
cargo run                 # debug build, uses an installed Python 3
cargo run -- path/to/project
cargo test                # parser, code generator, editor, console, runner tests
```

## Ready-to-run downloads (no installation for pupils)

The `Build EduPython` GitHub workflow (`.github/workflows/build.yml`)
builds:

- `EduPython-windows-x64.exe`: a **single portable exe**. Double-click and it runs. No installer
  and no Visual C++ runtime needed.
- `EduPython-macos-arm64.dmg` / `EduPython-macos-x64.dmg`: the app can be started directly
  from the DMG, or dragged to Applications.
- `EduPython-linux-x64.tar.gz`: unpack and start `EduPython/EduPython`; `./install.sh` adds it to
  the app menu. Needs a 64-bit Linux desktop (Ubuntu 22.04 or newer, Debian 12, Fedora, …).
  School settings can also go to `/etc/edupython/edupython.ini`.

All of them have **Python 3.12 + pygame-ce, numpy and matplotlib built in**. On first start the built-in Python is unpacked
once (a few seconds) into the user's local app-data folder
(`%LOCALAPPDATA%\EduPython` / `~/Library/Application Support/EduPython` / `~/.local/share/EduPython`).
Push a tag like `v2.0.0` to publish a release.

To build locally, use Python 3.12 or newer for the preparation script. Runtime URLs and
SHA-256 digests are recorded in packaging/python-builds.json. Refresh package hashes with
`uv pip compile packaging/requirements.in --python-version 3.12 --universal --generate-hashes --no-header -o packaging/requirements.txt`.
Test the embedded interpreter by running the same build command below with `test` in
place of `build`. Set `EDUPYTHON_TEST_BOOKLET` to the 26-page 2.5.4 reference to exercise
the PDF integration tests. CI can enable them with the matching `EDUPYTHON_TEST_BOOKLET_SHA256` repository variable.


```bash
python3 packaging/prepare_python.py aarch64-apple-darwin python-runtime.zip   # downloads Python, installs the packages
EDUPYTHON_PYTHON_ZIP="$PWD/python-runtime.zip" cargo build --release --features bundled-python
packaging/macos/make_dmg.sh target/release/edupython EduPython.dmg         # macOS only
```

Python builds come from [python-build-standalone](https://github.com/astral-sh/python-build-standalone).

## Code signing policy

Local Mac test builds use ad-hoc signing. For distribution, the macOS packaging script
accepts `MACOS_SIGN_IDENTITY` and `MACOS_NOTARY_PROFILE` from an operator with a Developer ID
and a configured keychain profile. It verifies the signature and staples the notarization
ticket when configured. Windows release builds verify the signature when SignPath is
configured. Verify release checksums and publisher identity before rollout. If an
unexpected warning appears, ask school IT or a parent for help.

Committer and release reviewer — [Dren Gashi](https://github.com/dren413)

## Privacy

The app keeps preferences, optional recent paths, draft files, the cached booklet and crash
details under your user profile. Anonymous PDF export omits login and path metadata. Source
text and file names may still identify you. Identified printouts can show a pupil ID and
full paths. Check the preview and review diagnostics before sharing.

If enabled, a missing booklet is fetched from edupython.lu or gashi.lu. The server sees
ordinary network request data. Package installation and program compilation can also
download components. Pupil programs, shared folders and cloud sync tools have their own
network behavior. See the [school guide](docs/site/school.md) for managed and offline use.

## License

EduPython is open source under the [MIT License](LICENSE). The built-in Python runtime and
its packages keep their own licenses (Python: PSF License, pygame-ce: LGPL, numpy: BSD,
matplotlib: matplotlib License). The booklet PDF is not part of EduPython;
it is downloaded separately.
