# Von Neumann Machine Simulator

[![CI](https://github.com/MattFor/von-neumann-machine-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/MattFor/von-neumann-machine-simulator/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MattFor/von-neumann-machine-simulator)](https://github.com/MattFor/von-neumann-machine-simulator/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![|](https://img.shields.io/badge/-6e7681?style=flat)
[![Discord](https://img.shields.io/badge/Discord-5865F2?logo=discord&logoColor=white)](https://discord.gg/T2yNra8A9x)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/mattfor)

A desktop simulator of a simple accumulator machine: memory, registers, a CPU and the data bus between them, with a console for input and output.

![A Little Man Computer program that divides 17 by 5, stopped on a breakpoint with its trace beside it](docs/images/showcase.png)

**[Open in the browser](https://vnm.mattfor.com/)**, or install offline on Linux, Windows or macOS.

It is made for university courses in computer architecture. Students write assembly and watch it run, down to the micro steps. Teachers write exercises and mark a whole class with one command.

It is also a modern alternative to the [Johnny simulator](https://github.com/Laubersheini/johnny): it keeps Johnny's way of working and opens and saves its files.

## Features

- Seven machines: Little Man Computer, MARIE, CARDIAC, SAP-1, Johnny, Bonsai and a hex Standard machine. MARIE's `.mas` files and Johnny's `.ram` programs and `.mc` microcode open as they are.
- An assembly editor with labels, comments and breakpoints. It lists every mistake with its line and highlights the line that runs.
- Step by instruction or micro step, and undo up to 4096 steps. Micro step buttons in the advanced view drive the control unit by hand.
- A trace of every instruction, with the accumulator and the cells it wrote. It pastes into a spreadsheet or a lab report.
- 21 exercises that test a program against every case and report what went wrong. Teachers can [write custom sets](docs/exercises.md).
- Custom machines: record instructions, edit their micro steps, and set the radix, the word size and the number of cells.

![The advanced view of the Johnny machine part way through an ADD instruction, with the control unit, the ALU and both buses](docs/images/control-unit.png)

## Install

On Linux (x86_64):

```sh
curl -LO https://github.com/MattFor/von-neumann-machine-simulator/releases/latest/download/Von-Neumann-Machine-Simulator-x86_64.AppImage
chmod +x Von-Neumann-Machine-Simulator-x86_64.AppImage
./Von-Neumann-Machine-Simulator-x86_64.AppImage
```

The AppImage also takes the commands under [Usage](#usage).

Windows, macOS and Linux ARM archives: [releases](https://github.com/MattFor/von-neumann-machine-simulator/releases/latest).

## Usage

```sh
# Open the window
von-neumann-machine-simulator
# Run a program without the window: prints 42
von-neumann-machine-simulator run tests/programs/lmc-add.asm --machine lmc --input 12,30
# Print each instruction too, with the accumulator after it
von-neumann-machine-simulator run tests/programs/marie-sum.asm --machine marie --input 10 --trace
# Mark programs against an exercise: prints ok or FAIL for each
von-neumann-machine-simulator check assets/exercises.json tests/programs/lmc-*.asm --exercise "Multiply" --machine lmc
# Every command, option and exit code
von-neumann-machine-simulator --help
```

In the window, press **Run** (`F5`) or **Step** (`F10`), or go to **Exercises** and pick a task. The **Guide** tab explains the rest.

More: [the window](docs/window.md), [exercises](docs/exercises.md), [machines and instructions](docs/machines.md), [program files](docs/program-files.md), [command line](docs/command-line.md).

## Building

Requires a [Rust](https://rustup.rs) toolchain.

```sh
cargo install --path . --locked
cargo run --release
cargo run --release --features debug-mode   # adds the Debug tab and panel outlines
cargo test --locked
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT, see [LICENSE](LICENSE). By [MattFor](https://github.com/MattFor) and [Krisuniooo](https://github.com/Krisuniooo).
