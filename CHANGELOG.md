# Changelog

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

[1.0.0]: https://github.com/MattFor/von-neumann-machine-simulator/releases/tag/v1.0.0
