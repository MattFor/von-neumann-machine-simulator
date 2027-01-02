# The Window

The app opens with a small program. Press **Run** or **Step**. **Example** has more for
every machine and loads each on its machine. The **Guide** tab explains everything in the
app, and every button has a tooltip.

The app starts in a simple view: memory, registers and the data bus. **Advanced**
(top right) adds the teal address bus above the cards, the control unit and the
buttons to drive the machine by hand. The arrow of the last micro step lights up. The list
next to it picks the machine to simulate. **View** switches the cards of the advanced view
on and off and sets the zoom and the theme.

| Key          | Action                                        |
|--------------|-----------------------------------------------|
| `F5`         | Run / pause, after a halt start over          |
| `F6`         | Restart: the memory as it was loaded or typed |
| `F10`        | Step                                          |
| `F9`         | Back: undo the last step                      |
| `F11`        | Micro step (control unit visible)             |
| `Ctrl+Z`     | Undo a change to the program, `Ctrl+Y` redo   |
| `Ctrl+Enter` | Assemble the text on the Assembly tab         |
| `Ctrl+R`     | Reset the CPU, the memory stays as it is      |
| `Ctrl+O`     | Open a program                                |
| `Ctrl+S`     | Save the program                              |
| `Ctrl++`     | Zoom in to 200%, `Ctrl+-` out, `Ctrl+0` back  |

The keys work on the Machine and Assembly tabs, the zoom everywhere. A window too small for the
zoom grows with it, unless it is maximized or snapped to a side of the screen. The zoom stops
where the screen has no room for more.

- **Assembly**: the same machine with the program as text in place of the memory cells.
  Every line shows the address of its cell, and the running line is followed. Mistakes are
  listed with their lines. **Run**, **Step** and **Check** put a changed text into the
  memory first. **Reload** writes the text anew from the cells. **Save** on this tab
  keeps labels and comments, also of a half-typed program.
- **Exercises**: tasks to program. **Check** runs the program through every case and says
  what went wrong. The count of right cases stays beside the button until the program
  changes. [Exercises](exercises.md) tells teachers how to write custom sets.
- **Trace**, in the Registers card: the instructions since Reset, each with the accumulator
  after it and what it wrote or printed. **Copy** puts the table on the clipboard for a
  spreadsheet or a lab report.
- **Memory**: each cell is one word, an instruction code and then an operand. Edit a
  cell through its instruction, its operand or its value (negative numbers included). The
  instruction column shows what the cell runs as. **What it does** says it in words like
  `ACC = mem[0A]`; a narrow card has no room for it and shortens the other titles. The orange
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
- **Undo**: `Ctrl+Z` takes back changes made by hand, up to 100 of them on each machine: an
  edited cell, **Clear**, a program loaded over another one, or a text put into the memory. The
  program comes back with its text and breakpoints, ready to start. Text typed since then goes
  back first, on its own. After **Clear** or a load the status bar has an **Undo** button too.
  In a text or number field the keys undo the typing there. The steps of a run are for
  **Back**. Changes to the instruction set, and the program counter or accumulator set by
  hand, can't be undone. Closing the app forgets the changes.
- **Registers**: the ones the last step changed are highlighted. A machine with flags,
  like SAP-1, also shows its carry (`CF`) and zero (`ZF`) flags. Hover over a number to read
  it in decimal, hex and binary. Under **Next** stands what the next instruction will do,
  like `ACC = ACC + mem[0A]`.
- **Console**: `OUT` prints here. When the program stops on `IN`, type one or more
  numbers and press Enter; a running program carries on by itself. Numbers sent before
  a run or after a halt are for the next **Run**; **Queued** lists those still to be read
  and **Discard** takes them back.
  `0x` and `0b`
  values are words in the machine's encoding, as with `--input`. Hidden in the **View** menu,
  the console comes back when a program asks for a number, and the edge of its field pulses for
  a moment.
- **Control unit** (advanced view): shows the way of an instruction. It comes from the
  data bus into the instruction register (IR), its code picks the micro steps in the table
  below, and its operand goes on to the address bus or, in a jump, to the program counter
  (PC). **Micro Step** does the marked step. Every micro step the loaded set uses is also a
  button, most of them on the arrow they send a value along, so the machine can be driven by
  hand, and **Record** turns the buttons pressed into a new instruction. While it records, the
  usual steps no other instruction uses have buttons too. **Set entry** makes the program
  counter the address **Reset** starts from.
- **ALU** (advanced view): the accumulator (ACC). The arithmetic sits on the way a number
  takes from the data bus into it, and beside it are the other micro steps. The lamp in
  the corner tells whether the accumulator is zero. A machine with flags, like SAP-1, has a
  lamp for its carry (`CF`) and one for its zero flag (`ZF`) there, which its jumps test.
- **Instruction Set**: rename instructions, change their codes or add custom
  aliases, and save the set as JSON or as Johnny's `.mc` microcode. An instruction
  set to `Custom` has its micro steps edited right there, and so does the fetch. The button
  of a machine whose set was changed puts its own set back. An
  instruction can have a fixed operand, like LMC's `INP` (901) and `OUT` (902), and a
  mask, like MARIE's `Skipcond`.
- **Format**, on the Instruction Set tab: the radix, the digits of code and operand,
  how many codes and cells there are, the accumulator range, how negative numbers
  are stored, what an unknown code or the end of memory does, whether Run stops on an
  instruction that leaves the program counter where it was, and whether plus and
  minus set flags, like SAP-1's. A format the
  machine can't hold is not applied, and the tab says why.

The programs of all machines, the solved exercises, speed, visible panels, the view, the
machine, zoom, theme and window size are remembered between launches. A program, an
instruction set or a file of exercises dropped on the window opens. So does one named on the
command line.

## In the browser

[vnm.mattfor.com](https://vnm.mattfor.com/)
runs the same app without an installation. Programs run locally in the browser and are not sent
anywhere. These things differ:

- **Save** and **Save Set** open a menu with the kinds of file, and the file goes to the
  browser's downloads. `Ctrl+S` takes `.asm` on the Assembly tab and `.json` elsewhere.
- Programs and settings are remembered by that browser. Clearing its site data erases them, so
  save any program that should be kept.
- `F5` and `Ctrl+R` run and reset the program. To reload the page, use the browser's button.
- There is no command line, so marking a class with `check` needs the installed app.
