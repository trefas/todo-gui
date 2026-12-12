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
