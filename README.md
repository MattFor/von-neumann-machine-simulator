# Von Neumann Machine Simulator

[![CI](https://github.com/MattFor/von-neumann-machine-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/MattFor/von-neumann-machine-simulator/actions/workflows/ci.yml)

A desktop simulator of a simple accumulator machine: memory, registers, a CPU and the data bus between them, with a console for input and output.

![Four views of the simulator: the simple view part way through the countdown example, the advanced view on a micro step with the control unit and both buses, the Instruction Set tab with the micro steps of every instruction, and the SAP-1 machine in the light theme with its carry and zero flags](docs/images/showcase.png)

A modern alternative to the [Johnny simulator](https://github.com/Laubersheini/johnny), as a native app for Linux, Windows and macOS. It opens and saves Johnny's files and adds five more machines, Back, an assembler and a command line. Start in the simple view, then switch to the advanced view to see every micro step.

## Features

- Johnny's way of working: step by instruction or by micro step, and watch the control unit. Drive the machine with a button per micro step and record new instructions. Johnny's `.ram` programs and `.mc` microcode load as they are.
- Seven machines on one engine: Standard, Johnny, Bonsai, Little Man Computer, MARIE, CARDIAC and SAP-1. Each keeps its own program.
- Back undoes up to 4096 steps and restores memory, registers and the console. Run stops on breakpoints.
- Machines of your own: rename instructions, edit their micro steps and the fetch, and set the radix, word digits, cells and accumulator range.
- `.asm` programs with labels, in the mnemonics of any set, and MARIE's `.mas`. Programs save as JSON, `.ram`, `.asm` or `.mas`.
- Dark and light themes, a tooltip on every button, and a Guide tab with a table for users coming from Johnny.

## Requirements

A [Rust](https://rustup.rs) toolchain.

## Install

```sh
git clone https://github.com/MattFor/von-neumann-machine-simulator
cd von-neumann-machine-simulator
cargo install --path . --locked
```

## Usage

```sh
# Open the window
von-neumann-machine-simulator
# Run a program without the window: prints 42
von-neumann-machine-simulator run tests/programs/lmc-add.asm --machine lmc --input 12,30
# The first 6 Fibonacci numbers, each instruction traced on stderr
von-neumann-machine-simulator run tests/programs/standard-fibonacci.asm --machine standard --input 6 --trace
# Convert to MARIE's own assembly
von-neumann-machine-simulator convert tests/programs/marie-add.asm add.mas --machine marie
# Every option and exit code
von-neumann-machine-simulator --help
```

In the window, pick a program from **Example**, then press **Run** (`F5`) or **Step** (`F10`).

More: [the window](docs/window.md), [machines and instructions](docs/machines.md), [program files](docs/program-files.md), [command line](docs/command-line.md).

## Building

```sh
cargo run --release
cargo run --release --features debug-mode   # adds the Debug tab and panel outlines
cargo test
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT, see [LICENSE](LICENSE). By [MattFor](https://github.com/MattFor) and [Krisuniooo](https://github.com/Krisuniooo).
