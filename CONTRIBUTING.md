# Contributing

Bug reports and pull requests are welcome. Open them on [GitHub](https://github.com/MattFor/von-neumann-machine-simulator), against `master`. Codeberg is a mirror.

## Building

Build and run as the README's Building section says. A stable Rust toolchain is enough.

## Before a pull request

```sh
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
```

CI runs both. The tests also run on Windows and macOS. `tests/cli.rs` runs the built binary on every program in `tests/programs`.

## Rules

- Keep the 4-space indentation of the sources. Do not run `cargo fmt` over the tree: `rustfmt.toml` asks for tabs, so it rewrites every file.
- Describe a change users can see in three places: `docs/`, the Guide tab (`src/gui/guide_view.rs`) and `--help` (`src/cli.rs`). Give a new control a tooltip.
- Change memory, the program counter and the accumulator only through `Machine::edit`, `edit_pc` and `edit_acc`, so that Back can undo it.
- Old program and settings files must still load. Give a new field a default.
- Add a new machine to three lists in the same order: `InstructionSet::presets` (`src/machine/instructions.rs`), `PRESETS` (`src/app/gui_state.rs`) and `MACHINES` (`src/cli.rs`). Also add an example to `EXAMPLES` (`src/program.rs`), a program in `tests/programs`, a test in `tests/cli.rs` and its rows in `docs/`.
- Give a new exercise in `assets/exercises.json` a solution in `src/exercise.rs`: a test checks every one of them.
- The app also runs in the browser (`src/web.rs`, `web/`). Read and write files through `read_text` and `write_text`, and take the time from `web_time`: std's files and clock do not work there. `web/build.sh` builds the page into `target/web`.
- Keep every function of the [Johnny simulator](https://github.com/Laubersheini/johnny). Check Johnny before you change one.
- At the smallest window, 854x480 with every view on, the memory card must keep three rows.
