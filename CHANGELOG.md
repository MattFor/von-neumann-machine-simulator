# Changelog

## [1.1.0] - 15:02 CET 02-01-2027

### Added

- Linux: an AppImage, `Von-Neumann-Machine-Simulator-x86_64.AppImage`, which runs without an installation. AppImageUpdate and similar tools can update it.
- Undo (`Ctrl+Z`) and redo (`Ctrl+Y`) for the program: an edited cell, **Clear**, a loaded program, a text put into the memory. Each machine keeps up to 100 changes. After **Clear** or a load, the status bar has an **Undo** button too.
- The Control Unit draws the way of an instruction, from the data bus into the instruction register and on to the micro steps, the address bus and the program counter. Each micro step button sits on the arrow that it drives, and the last way used lights up.
- An ALU card with the accumulator, the arithmetic and a zero lamp. On SAP-1 it has a lamp for the carry flag and one for the zero flag.
- The console lists the numbers that wait for the program, with a **Discard** button.
- The View menu shows the zoom level.
- Solved exercises stay marked between launches.
- `--version` prints the version, and the window has an icon.

### Changed

- The ALU card replaces the CPU card. The program counter is in the Control Unit.
- The Control Unit and the ALU show only the micro steps that the loaded instruction set uses. **Record** brings back the others.
- The task of an exercise is a card above the machine with the whole text. Exercises start on the Machine tab, and **Start Empty** asks before it erases a custom program.
- The window grows with the zoom, and the zoom stops where the screen has no room for more.
- A hidden console opens when a program waits for a number.

### Fixed

- The right edge of every card is in sight at every window width and zoom.
- `ab->pc`, in MARIE's `JumpI`, lights up the program counter as every other jump does.
- Only what a step changed lights up, not a program counter or accumulator set by hand.
- The trace shows whole rows only, and its `ACC` heading is no longer cut off on SAP-1.
- Linux: a malformed D-Bus message from another program can no longer cut off the file dialogs (RUSTSEC-2026-0724).

## [1.0.0] - 17:58 CET 27-12-2026

### Added

- Desktop and browser simulator of an accumulator machine: memory, registers, CPU, address and data buses, and a console for input and output, with light and dark themes and zoom up to 200%.
- Seven built-in machine presets on one engine: Little Man Computer, MARIE, CARDIAC, SAP-1, Johnny, Bonsai and a 16-bit hex Standard machine.
- Assembly tab with labels, comments, directives (`DAT`, `DEC`, `HEX`, `ORG`, `END`), line-by-line error reporting, breakpoints and execution highlighting.
- Step-by-instruction and micro-step execution, adjustable run speed, up to 4096 steps of undo with Back, Restart without damaging the loaded program, and an instruction trace ready to copy.
- Advanced view with live bus arrows, the control unit micro-step list, hand-driven micro-step buttons and macro-instruction recording.
- Custom machines on the Instruction Set tab: edit opcodes, aliases, fixed operands, masks, micro steps, the fetch sequence and the word format (radix, digits, memory size, accumulator range, flags and overflow rules).
- 21 built-in exercises with automatic case checking, custom JSON exercise files and 19 bundled example programs.
- File compatibility for JSON programs and sets, `.asm` text, MARIE `.mas` programs, and Johnny `.ram` programs and `.mc` microcode (with custom `FETCH` blocks), plus drag-and-drop loading.
- Command-line mode in the same binary: `run` (with `--input`, `--max-steps` and `--trace`), `check` for grading folders of student programs against an exercise file, and `convert` between formats.
- Browser edition at `https://vnm.mattfor.com/` with local storage persistence and file downloads, plus prebuilt archives for Linux (x86_64 and aarch64), Windows (x86_64) and macOS (universal).

[1.1.0]: https://github.com/MattFor/von-neumann-machine-simulator/releases/tag/v1.1.0
[1.0.0]: https://github.com/MattFor/von-neumann-machine-simulator/releases/tag/v1.0.0
