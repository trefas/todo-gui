# todo-gui

A desktop GUI for the task lists managed by the
[todo](https://github.com/trefas/todo-zig) command-line utility.

Reads and writes the same files as the CLI — no migration, no lock-in:
open a list in the GUI, and `todo list` shows your changes on the next run.

> Status: early development. The API and the file layout may still change.

## Format

Tasks live in plain text files in a git-friendly Markdown checkbox format:

```text
- [ ] 2026-12-12 Купить хлеб +Дом @телефон
- [x] !! 2026-12-10 Сдать отчёт +Работа
```

- `- [ ]` / `- [x]` — active or completed task
- `!`, `!!`, `!!!` — priority (higher sorts first)
- `YYYY-MM-DD` — creation date (optional; tasks without a date sort first)
- `+project` / `@context` — tags used for filtering

Non-task lines (notes, comments, foreign format) are preserved as-is.

## Lists

| List    | File                             |
| ------- | -------------------------------- |
| Local   | `.todo` in the current directory |
| Global  | `$XDG_DATA_HOME/todo/.todo`, falling back to `$HOME/.local/share/todo/.todo` |

## Installation

Binaries for Linux (x86_64) are on the
[Releases page](https://github.com/trefas/todo-gui/releases):
`.deb` (Debian/Ubuntu), `.rpm` (Fedora/openSUSE), `.pkg.tar.zst`
(Arch) or a plain `.tar.gz`. Any of the packages installs the binary
to `/usr/bin` and registers the app in the application menu.

To run from source instead:

```sh
cargo build --release
install -Dm755 target/release/todo-gui ~/.local/bin/todo-gui
install -Dm644 assets/todo-gui.desktop ~/.local/share/applications/todo-gui.desktop
install -Dm644 assets/todo-gui.svg ~/.local/share/icons/hicolor/scalable/apps/todo-gui.svg
```

(`~/.local/bin` must be on your `PATH`; otherwise point `Exec=` in
the desktop file at the binary's full path.)

## Usage

- The left panel shows every folder under your home directory that
  contains a `.todo` file; the global list is pinned above the tree.
- The plus button above the tree opens the system folder picker and
  creates a new empty `.todo` in the chosen folder.
- A row has a checkbox (status), a priority pictogram that cycles
  `0 → 1 → 2 → 3 → 0` on click, the text, and the project/context tags.
- Clicking a column header sorts the list; clicking the same header
  again reverses the order.
- The pencil icon on a row edits its text, project and context
  (Enter applies, Esc cancels); the trash icon deletes the row.
- The plus button below the list adds a task and opens its editor.
- Every change is written to disk immediately; the floppy-disk button
  in the header (or `Ctrl+S`) saves explicitly. Lists are also saved
  when you switch between them and on exit — even an abrupt one —
  so nothing is lost.
- Two colour schemes based on [Catppuccin](https://catppuccin.com) —
  Latte (light) and Frappé (dark) — follow the system theme and switch
  live; all pictograms are flat and monochrome.

## Related projects

- [todo-zig](https://github.com/trefas/todo-zig) — the original CLI utility
  (Zig), which owns the file format.

## Development

Built with [Rust](https://www.rust-lang.org/) and [egui](https://github.com/emilk/egui)
via [eframe](https://github.com/emilk/eframe).

```sh
cargo run    # build and start
cargo test   # run tests
cargo build --release
```

## Licence

[MIT](LICENSE.md)
