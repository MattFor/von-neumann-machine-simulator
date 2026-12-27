# Machines

The picker at the top right has seven machines. Each keeps its own program, so switching
loses nothing.

| Machine             | Words                                                                        |
|---------------------|------------------------------------------------------------------------------|
| Standard            | Hex: a byte of code, a byte of operand. 256 cells                            |
| Johnny              | Decimal: two digits of code, three of operand. 1000 cells                    |
| Bonsai              | Johnny's words with its minimal set: INC, DEC, JMP, TST, HLT                 |
| Little Man Computer | Three decimal digits, 100 mailboxes, values -999 to 999                      |
| MARIE               | 16-bit hex: one digit of code, three of operand. 4096 cells                  |
| CARDIAC             | A sign and three decimal digits, 100 cells, a four-digit accumulator         |
| SAP-1               | A byte: one hex digit of code, one of address. 16 cells, an 8-bit A register |

CARDIAC is Bell Labs' cardboard computer. Its cell 00 always holds `001`, the
loader, and can't be edited: run from 00, it reads the next input into 01 and
carries on there. `JMP` leaves a jump back (`8xx`) in cell 99, `SFT xy` shifts the
accumulator `x` digits left, then `y` right, and `STO` keeps the accumulator's low
three digits.

SAP-1 is Ben Eater's breadboard computer with the instructions from the end of his
series: `NOP`, `LDA`, `ADD`, `SUB`, `STA`, `LDI n` (loads its 4-bit operand), `JMP`,
`JC`, `JZ`, `OUT` and `HLT`. Its A register goes round from 255 to 0 and back.
`ADD` and `SUB` set the carry flag (on `SUB`, when nothing was borrowed) and the zero
flag, and `JC` and `JZ` jump on them; nothing else changes the flags. The registers
show them as `CF` and `ZF`.

Johnny and Bonsai work like the [Johnny simulator](https://github.com/Laubersheini/johnny).
**Open** reads Johnny's `.ram` files and **Open Set** its `.mc` microcode
files. As in Johnny, they load into any machine of Johnny's words, like Bonsai or a
set from a `.mc` file; from any other machine they switch to Johnny, and the machine
left is kept as it was. A `.mc` file's first block, which Johnny calls `FETCH`, becomes
the set's fetch; left empty, it means the usual one. Saving a program under a name
ending in `.ram` writes a Johnny file. It holds only the words, no set or entry point,
so any program in Johnny's words that starts at 0 is saved that way, Bonsai's too.

**Save Set** under a name ending in `.mc` writes Johnny microcode, laid out as Johnny
saves it: ten micro step numbers for the fetch and for each code up to 19, then the
names. The set must fit that file: Johnny's words, codes 00 to 19 with `NOP` at 00, no
fixed operands and only the micro steps Johnny has. Each block must end with `mc:=0`
or `ins->mc`, as Johnny's own do: after any other step, `stop` too, Johnny runs on to
the next one and stops with an error when there is none. An instruction of more than
ten steps runs on into the next code's block, as in Johnny, so that block must start
with its rest. A set that does not fit is refused with the reason, and nothing is
written. The other format settings, like the accumulator range, are not saved.

Once the set or its format matches none of the presets, the picker says **Custom**, and
its list offers to put the machine's own set back. That keeps the memory.

## Instructions

The Standard machine's set:

| Code | Name  | Effect                                                     |
|------|-------|------------------------------------------------------------|
| 00   | NOP   | Nothing                                                    |
| 01   | LOAD  | `ACC = mem[operand]`                                       |
| 02   | STORE | `mem[operand] = ACC`                                       |
| 03   | ADD   | `ACC += mem[operand]`                                      |
| 04   | SUB   | `ACC -= mem[operand]`                                      |
| 05   | MUL   | `ACC *= operand`                                           |
| 06   | DIV   | `ACC /= operand`, halts on zero                            |
| 07   | JMP   | `PC = operand`                                             |
| 08   | JZ    | `PC = operand` if `ACC == 0`                               |
| 09   | IN    | `ACC = next input value`                                   |
| 0A   | OUT   | Print `ACC`                                                |
| 0B   | INC   | `mem[operand] += 1`, through `ACC`                         |
| 0C   | DEC   | `mem[operand] -= 1`, through `ACC`                         |
| 0D   | NULL  | `mem[operand] = 0`, `ACC = 0`                              |
| 0E   | TST   | `ACC = mem[operand]`, skip the next instruction if it is 0 |
| FF   | HALT  | Stop                                                       |

The accumulator is kept between 0 and 19999. An operand reaches 256 cells (1000 on
Johnny); after the last one the program counter goes back to 0, on Johnny it stays on
999 like in Johnny. The Guide tab describes the machine that is loaded.

Every instruction is a list of micro steps (`ins->ab`, `ram->db`, `db->acc`, ...) that
runs after the fetch (`pc->ab`, `ram->db`, `db->ins`, `ins->mc`). The fetch belongs to
the set: the Instruction Set tab edits it, and a set file keeps one that differs. It
needs at least one step, and without `ins->mc` no instruction runs. The Guide tab and
the Instruction Set tab list them all.
