# The Window

Pick a program from **Example**, then **Run** or **Step**. There is one for every
machine, and it loads on its machine. The **Guide** tab explains everything in the
app, and every button has a tooltip.

The app starts in a simple view: memory, registers and the data bus. **Advanced**
(top right) adds the teal Address Bus bar above the cards, the control unit, the
buttons to drive the machine by hand and the view switches. The arrow of the last micro
step lights up. **Machine** next to it picks the machine to simulate.

| Key      | Action                            |
|----------|-----------------------------------|
| `F5`     | Run / pause                       |
| `F10`    | Step                              |
| `F9`     | Back: undo the last step          |
| `F11`    | Micro step (control unit visible) |
| `Ctrl+R` | Reset the CPU                     |
| `Ctrl+O` | Open a program                    |
| `Ctrl+S` | Save the program                  |

The keys work on the Machine tab.

- **Memory**: each cell is one word, an instruction code and then an operand. Edit a
  cell through its instruction, its operand or the number it holds (`Val`, negative
  numbers included). The instruction column shows what the cell runs as. The orange
  row is the next instruction and the view follows it: the cell the program counter
  points at, or the one the set's fetch reads when it moves the program counter first.
  The teal row is the cell the address bus points at.
- **Breakpoints**: click an address to toggle one. Run stops before the instruction
  in that cell runs. Run started on a breakpoint runs that instruction first, so press
  Run again to carry on.
- **Back**: undoes the last step, micro step or micro step button, up to 4096 of them.
  Memory, registers, flags, console output, the input queue, the program counter and
  whether the machine halted or waits for input go back to how they were. Loading a
  program, Reset, Clear and editing a memory cell by hand forget the steps before, so
  Back has nothing to undo after them. Each machine keeps its own steps, so switching
  machines loses none.
- **Registers**: the ones the last step changed are highlighted. A machine with flags,
  like SAP-1, also shows its carry (`CF`) and zero (`ZF`) flags.
- **Console**: `OUT` prints here. When the program stops on `IN`, type one or more
  numbers and press Enter; a running program carries on by itself. `0x` and `0b`
  values are words in the machine's encoding, as with `--input`.
- **Control unit** (advanced view): shows the micro steps of the
  current instruction. **Micro Step** does one of them at a time. Every micro step
  the loaded set uses is also a button, so the machine can be driven by hand, and
  **Record** turns the buttons you press into a new instruction.
- **Instruction Set**: rename instructions, change their codes or add your own
  aliases, and save the set as JSON or as Johnny's `.mc` microcode. An instruction
  set to `Custom` has its micro steps edited right there, and so does the fetch. An
  instruction can have a fixed operand, like LMC's `INP` (901) and `OUT` (902), and a
  mask, like MARIE's `Skipcond`.
- **Format**, on the Instruction Set tab: the radix, the digits of code and operand,
  how many codes and cells there are, the accumulator range, how negative numbers
  are stored, what an unknown code or the end of memory does, whether Run stops on an
  instruction that leaves the program counter where it was, and whether plus and
  minus set flags, like SAP-1's. A format the
  machine can't hold is not applied, and the tab says why.

Speed, visible panels, the view, the machine, theme and window size are remembered
between launches.
