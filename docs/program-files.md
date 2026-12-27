# Program Files

Programs are JSON, see [`assets/countdown.json`](../assets/countdown.json):

```json
{ "name": "countdown", "entry_point": 0, "memory": [266, 2560, 3082] }
```

`memory` lists the words from address 0. Saved programs also carry the instruction
set they were written with, under `instruction_set`, and opening one switches to
that set. Files without it keep the set that is currently loaded. `source` holds the text
of a program typed on the Assembly tab, with its labels and comments.

A program is saved as it was loaded or typed, without what running it changed. Only a
`.ram` file holds the memory as it is now, as in Johnny. Saved on the Assembly tab, a file
holds the text there, or its words, also when it is not assembled yet.

Files ending in `.asm` are programs as text. They do not say which machine they are for, so
**Open** takes the loaded one if the text fits it, else the one with the fewest mistakes. A
file with mistakes opens on the Assembly tab.

```asm
start:  LOAD count   ; comments start with ;, # or MARIE's /
        OUT
        DEC count
        JZ end
        JMP start
end:    HALT
count:  DAT 5
```

- Mnemonics can be in any case; two that differ only in case can't be used.
  Instructions with a fixed operand, like LMC's `INP` and `OUT`, take none; MARIE's
  `Skipcond` takes its condition, as in `Skipcond 400`.
- Numbers are in the set's radix unless `0x`, `0b` or `0d` says otherwise, and a
  label can stand in for one. Where B or D is a digit, as in hex, `0B` and `0D` are
  just numbers, so MARIE's `HEX 0D05` is `D05`. A label is letters, digits and `_`, not
  starting with a digit. It ends in `:` or MARIE's `,`, or is LMC's first word that is
  not a mnemonic (a directive's name counts as a label there, unless only a number in
  its radix follows it: `HEX ADD` is the number `ADD`, and so is `DAT ADD` in hex).
- `DAT n` (`DAT` alone is 0) writes a number, as do MARIE's `DEC n` and `HEX n`. On
  MARIE, `DEC -1` is stored as `FFFF`. An instruction of the same name wins over
  any directive, like Johnny's `DEC`.
- `ORG n` carries on at address `n`; going back over a filled cell is an error.
  CARDIAC's fixed cell 00 counts as filled, so its programs start with an `ORG`.
- `END` stops reading, like in MARIE. `END n` or `END label` also says where the
  program starts; without it, it starts at its first instruction or number.

Saving under `.asm` keeps the text of a program that was typed or opened as text. Any other
program is written in this form: words that are no instruction come out as `DAT` (MARIE's
negative ones as `DEC`), and a start other than 0 as `END n`.

Files ending in `.mas` are MARIE's own assembly. They are always read in MARIE's
mnemonics, whatever machine is loaded, and opening one switches to MARIE. Saving
a MARIE program under `.mas` writes one.
