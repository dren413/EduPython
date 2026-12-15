# Changelog

Each section is the text of that GitHub release. Add the new section before tagging.

## v2.1.0

- Orange warnings explain unreachable code after return, break, continue, raise or a conditional where every branch leaves the block.
- Check the active file's syntax after a pause or on Save. Hover over the first error for feedback in English, French or German. Exam mode disables these checks by default.
- Highlight the current line, matching brackets and occurrences of a selected identifier. Show indentation guides and the cursor's line and column.
- A shorter File menu with New, Open and Export submenus. New File creates the file in the open project, or on its own. Python Interpreter is now under Help.
- Single-file and project layouts with independent panel preferences. Use F11 to focus on code, F5 for the open file and F6 for the project main file.
- Find and replace in code with Ctrl+F or Ctrl+H. Search the booklet with Ctrl+Shift+F.
- Recover local crash drafts to a new file. Export selected Python files as a ZIP and review PDF identification before sharing.
- Drop a booklet PDF anywhere in the window or choose it from View, even with a downloaded booklet open. An available school booklet stays in place. If it is missing, pupils see a warning and can still download or drop one, except in exam mode or when a SHA-256 digest is set.
- Restore the right-aligned Python, UML, Booklet and theme controls. Dialogs grow to fit their contents and the available screen space.
- The interface is available in English, French and German, including help and common Python diagnostics. Schools can set `language` in the ini.
- Added a cinema ticket example and more Unicode support in PDFs.
- School profiles, booklet edition and SHA-256 checks, and a setup report with package imports and a writable folder check.
- Pinned Python runtime and package hashes. Release checks cover the bundled libraries and optional signing steps.
- Includes version 2.0.12, which was not released separately: safer saves with conflict comparison, clearer project exports, and school switches for downloads, builds and history. See the [changelog](https://github.com/dren413/EduPython/blob/main/CHANGELOG.md).

## v2.0.12

- Project exports and UML keep closed files and exclude unrelated tabs by default. Review the file list and choose anonymous or identified printing.
- Safer saves, external change detection, conflict comparison and Save a copy.
- Creating a standalone class uses the active exercise folder. Validate UML edits with Python and handle optional parameters and duplicate class names.
- Missing managed settings and requested booklets show a warning with Retry. Added school switches for downloads, builds, history and exam use.
- Bounded console output and input, process group cancellation, private input clearing and a fix for toggling several comments.
- Explicit Python choices take priority over automatic detection when the school allows them. Trying a new release preserves older runtimes.

## v2.0.11

- Build .exe: next to the spinner, a clock shows how long the build has been running, so it is clear that it has not hung.
- Build .exe: Nuitka's messages are no longer shown in red (they are not errors), and before the long C compilation step a hint says that it can take 10 minutes or more the first time.
- Build .exe: no more warning about missing Windows Runtime DLLs: the DLLs the program needs come from EduPython's Python and are always included.

## v2.0.10

- **File > Build .exe** (mainly for teachers): turns the open program into one `.exe` that runs without Python, e.g. the exam game in the pupils' exam folder, so they can try it before and while programming. It is compiled with Nuitka (built in), which packages the program for distribution. The first build on a PC downloads a C compiler (about 150 MB) once and takes several minutes.
  - pygame games get no console window; console programs (`print`/`input`) wait for Enter before their window closes.
  - Files the program opens itself (images, sounds, `.txt`) must be next to the `.exe`.
- **New Python File** (Ctrl+N): one file on its own, without a project folder: empty or the pygame skeleton. The start screen lists recent files.

## v2.0.9

- While the built-in Python is unpacked (first start after installing or updating), the status shows "preparing Python…" instead of the misleading "looking for Python…".
- If antivirus software briefly locks the new files, EduPython waits and tries again.
- If the built-in Python cannot be used, EduPython says why instead of silently searching the computer for another Python.
- Two EduPython windows started at the same time no longer disturb each other while unpacking.

## v2.0.8

- numpy and matplotlib are built in.
- Any tab can be closed (X, Ctrl+W or middle click), always after a confirmation. A dot marks unsaved files.
- The built-in Python ignores packages of other Pythons on the computer.

## v2.0.7

- Open File (Ctrl+Shift+O) for single Python files, without a project.
- The folder chosen for new projects is remembered.
- UML shows types for negative values and imported math functions, e.g. `-sqrt(...)`.

## v2.0.6

- pygame-ce replaces pygame. Programs still use `import pygame`.
- Python files open by drag and drop or with *Open with*.
- New BMI template for 2CB.
- The booklet panel is open on first run.
- Fixed a black strip when resizing the side panels.

## v2.0.5

- Package for the Microsoft Store (MSIX).
- Privacy statement and signing policy updated.

## v2.0.4

- Booklet panel without a booklet: download it, drop the PDF, or choose it. The copy also works offline.
- Second download address, and installation help for IT.

## v2.0.3

- EduPython is open source under the MIT License.
- The booklet is downloaded once instead of being part of the program.

## v2.0.2

- Print and Export as PDF, with file path, login name and date on every page.
- Run (F5) always runs the open file.
- List of installed libraries, and a default settings file.
- `--booklet` option for shortcuts; light mode is the default.
- Linux version.

## v2.0.1

- Fixed a crash when opening the Edit menu without a project.
- Clickable links in the booklet.
- School options: hide paths, default project folder, `--config`.
- Crash log.

## v2.0.0

- New native version, written in Rust and renamed to EduPython.
- Live UML class diagram that can also edit the code.
- Booklet viewer with search and text selection.
- School settings in `edupython.ini`.
- File tabs, and the Pong exercise as a template.
