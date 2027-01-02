use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, Frame, Label, Margin, TextStyle, Ui};

use super::{entry, listing, memory_view, theme};
use crate::app::gui_state::{PRESETS, preset_of};
use crate::machine::{DataEncoding, Machine, MicroOp, Opcode, PcOverflow, UnknownCode};

// In the texts `code` is monospace and *the name of a control* looks like the button.
enum Block {
    Text(&'static str),
    Title(&'static str),
    Rows(&'static [(&'static str, &'static str)]),
    Sample(&'static str),
    Colours,
    Loaded,
    MicroSteps,
    Set,
}

use Block::*;

type Section = (&'static str, &'static [Block]);

const COUNTDOWN: &str = "\
start:  LOAD count   ; a comment
        OUT
        DEC count
        JZ end
        JMP start
end:    HALT
count:  DAT 5";

const EXERCISE: &str = r#"[{
  "title": "Double",
  "task": "Read a number and print it twice as large.",
  "machine": "lmc",
  "cases": [{ "input": [4], "output": [8] }]
}]"#;

const GUIDE: [(&str, &[Section]); 5] = [
    ("First steps", &[
        ("Quick start", &[
            Text("The app opens with a small program in the memory. Press *Run* to watch it, or \
                  *Step* to go one instruction at a time. What it prints shows up in the console \
                  at the bottom."),
            Rows(&[
                ("More programs", "*Example* has some for every machine."),
                ("Custom program", "Write it as text on the *Assembly* tab."),
                ("Tasks to solve", "The *Exercises* tab has them, and checks the program."),
                ("Another machine", "Pick it from the list at the top right."),
                ("A look inside", "*Advanced*, at the top right, adds the control unit and the \
                                   buttons to drive the machine by hand."),
                ("Cards, zoom, theme", "*View* switches the cards of the advanced view on and off \
                                        and sets the zoom, up to 200% if the screen has room, \
                                        and the theme."),
            ]),
            Text("The app starts in a simple view: the memory, the registers and the bus between \
                  them. Hover over any button, column or register to see what it does."),
        ]),
        ("Running a program", &[
            Rows(&[
                ("*Run* F5", "Carries out instructions at the chosen speed, and becomes *Pause* \
                              while it does. After a halt it starts the program over."),
                ("*Step* F10", "Carries out one instruction."),
                ("*Back* F9", "Undoes the last step or micro step, up to 4096 of them. The memory, \
                               registers, flags, console and input go back to how they were."),
                ("*Restart* F6", "Starts over with the memory as it was loaded or typed."),
                ("*Reset* Ctrl+R", "Puts the registers and the console back to the start. The \
                                    memory stays as the program left it, as in Johnny."),
                ("*Clear*", "Erases the memory."),
                ("*Undo* Ctrl+Z", "Takes back an edited cell, *Clear*, a program loaded over another \
                                    one, or a text put into the memory. Ctrl+Y redoes it."),
                ("*Open* Ctrl+O", "Reads a program file. A file dropped on the window opens too."),
                ("*Save* Ctrl+S", "Writes the program to a file."),
            ]),
            Text("A running program stops by itself on `HALT`, on a breakpoint, and while `IN` \
                  waits for a number."),
            Text("Loading a program, *Reset*, *Clear* and editing a memory cell start afresh, so \
                  *Back* has nothing to undo after them. Each machine keeps its own steps, and \
                  switching machines loses none. The programs of all machines are kept between \
                  launches."),
        ]),
        ("Colours", &[Colours]),
        ("Console", &[
            Text("`OUT` prints the accumulator. When a program stops on `IN`, type one or more \
                  numbers and press Enter. A running program then carries on by itself. \
                  Numbers sent before a run or after a halt are for the next *Run*; *Queued* lists \
                  those still to be read and *Discard* takes them back."),
            Text("`0x` and `0b` values are words in the machine's encoding, so `0xFFFF` is -1 on \
                  MARIE. A number `IN` would have to cut to fit, like 5000 on LMC, is not sent: \
                  the console says which numbers the machine keeps."),
        ]),
    ]),
    ("Programs", &[
        ("Writing assembly", &[
            Text("The *Assembly* tab is the same machine with the program as text in place of the \
                  memory cells. Type one instruction on each line. This one counts down from 5 on \
                  the Standard machine:"),
            Sample(COUNTDOWN),
            Rows(&[
                ("*Assemble* Ctrl+Enter", "Puts the text into the memory. *Run*, *Step* and \
                                           *Check* do that first when the text has changed."),
                ("*Reload*", "Writes the text anew from the cells, without labels and \
                              comments."),
                ("*Save* Ctrl+S", "On this tab it writes the text as it is, also half typed, to \
                                   an `.asm` file. The other kinds of file get its words, \
                                   assembled or not yet."),
            ]),
            Text("Each line shows its number and the address of its cell. Click there to put a \
                  breakpoint on it, or hover to see what the line does. Mistakes are listed under \
                  the text with their lines."),
            Text("The words \"not in memory\" mean that the memory still holds another program. \
                  Text that was not typed by hand follows the memory."),
        ]),
        ("Assembly language", &[
            Text("Mnemonics can be in any case. Two that differ only in case can't be used."),
            Title("Labels and comments"),
            Text("A name with `:` or `,` after it at the start of a line is a label, and can \
                  stand in for a number. As in the Little Man Computer, a line may also start \
                  with a bare label and then the instruction. A label is letters, digits and \
                  `_`, and does not start with a digit."),
            Text("A comment starts with `;`, `#` or MARIE's `/`."),
            Title("Numbers"),
            Text("Numbers are in the machine's radix: hex on the Standard machine, decimal on \
                  Johnny. `0x` in front makes a number hex. `0b` and `0d` make it binary or \
                  decimal where B and D are not digits of the machine, so `0B05` stays hex on \
                  MARIE."),
            Title("Operands"),
            Text("Instructions with a fixed operand, like LMC's `INP` and `OUT`, take none. \
                  MARIE's `Skipcond` takes its condition, as in `Skipcond 400`."),
            Title("Directives"),
            Rows(&[
                ("`DAT 5`", "Puts the number 5 in a cell."),
                ("`DEC 5`, `HEX 5`", "The same, with the number in decimal or hex. On MARIE, \
                                     `DEC -1` is stored as `FFFF`."),
                ("`ORG 40`", "Carries on at address 40. Going back over a filled cell is a \
                              mistake. CARDIAC's fixed cell 00 counts as filled, so its programs \
                              start with an `ORG`."),
                ("`END`", "Stops reading, as in MARIE."),
                ("`END 40`, `END start`", "Also says where the program starts. Without an address \
                                           it starts at the first instruction or number."),
            ]),
            Text("An instruction of the same name wins over any of these, like Johnny's `DEC`."),
        ]),
        ("Files", &[
            Rows(&[
                ("`.json`", "A program with its instruction set, or an instruction set alone."),
                ("`.asm`", "A program as text, one instruction on each line."),
                ("`.mas`", "MARIE's own text files. *Open* reads them in MARIE's mnemonics, \
                            whatever machine is loaded, and switches to MARIE. Saving under \
                            `.mas` writes a MARIE program that way."),
                ("`.ram`", "Johnny's program files. Any program in Johnny's format that starts \
                            at 0 can be saved as one."),
                ("`.mc`", "Johnny's microcode, an instruction set. *Open Set* and *Save Set* on \
                           the *Instruction Set* tab read and write it."),
            ]),
            Title("Text"),
            Text("An `.asm` file does not say which machine it is for. It opens on the loaded \
                  machine if it fits there, else on the one it fits best. A file with mistakes \
                  opens on the *Assembly* tab."),
            Text("Typed text keeps its labels and comments when saved as `.asm`. \
                  Otherwise cells that hold no instruction come out as `DAT` (MARIE's negative \
                  ones as `DEC`), and a start other than 0 as `END`."),
            Title("Johnny's files"),
            Text("`.ram` and `.mc` files hold no machine. They open into the loaded one when it \
                  uses Johnny's format (Johnny, Bonsai or a custom format) and switch to Johnny \
                  otherwise. An `.mc` file brings its own fetch, in the block Johnny calls \
                  `FETCH`. Left empty, that block means the usual fetch."),
            Text("*Save Set* writes a set in Johnny's format as `.mc`, fetch included, if the \
                  file can hold it. That takes codes 00 to 19 with `NOP` at 00, no fixed operands \
                  and only Johnny's micro steps. Every block must end with `mc:=0` or `ins->mc`: \
                  Johnny runs on past any other last step, `stop` too, and fails when the next \
                  slot holds none. A set that does not fit is not written, and the app says why."),
        ]),
        ("Exercises", &[
            Text("The *Exercises* tab has tasks to program. Most work on any machine with input \
                  and output. The others name their machine and use its cells."),
            Rows(&[
                ("*Start*", "Goes to the *Machine* tab with the task above the machine. A custom \
                             program stays there, an example makes room."),
                ("*Start Empty*", "The same with an empty memory. It asks before it erases a \
                                   custom program."),
                ("*Check*", "Runs the program through every case, each from the start, and says \
                             which come out right and what went wrong. The count stays beside the \
                             button until the program changes."),
            ]),
            Text("A solved exercise stays marked in the list, also after the app was closed."),
            Text("Pressed on the *Exercises* tab, *Check* runs the program of the previous tab, \
                  *Assembly* or *Machine*. The active run is left as it is."),
        ]),
        ("Custom exercises", &[
            Text("Teachers can write their own. *Open Exercises* reads a JSON file with one \
                  exercise or a list of them, for example:"),
            Sample(EXERCISE),
            Rows(&[
                ("`input`, `output`", "The numbers the program reads, and the ones it must print."),
                ("`before`, `after`", "Cells to set and cells to check, in place of input and \
                                      output. `\"before\": [[100, 6]]` puts 6 in cell 100. \
                                      Addresses are decimal."),
                ("`machine`, `max_steps`", "Can be left out."),
            ]),
            Text("From a terminal, `check` marks every program at once and prints `ok` or `FAIL` \
                  for each:"),
            Sample("von-neumann-machine-simulator check exercises.json *.asm --exercise Double"),
        ]),
    ]),
    ("The machine", &[
        ("The loaded machine", &[Loaded]),
        ("Memory", &[
            Text("Change a cell through its instruction, its operand or its value. The value is \
                  the number the cell holds, negative ones included. The last column says what \
                  the instruction does. A narrow card leaves it out and calls the others Asm, \
                  Opnd and Val."),
            Text("The instruction column shows what the cell runs as. A word that is no \
                  instruction shows its code with a `?`."),
            Title("The next instruction"),
            Text("The orange row is the next instruction, and the view follows it. It is the cell \
                  the program counter points at, or the one the fetch reads when it moves the \
                  program counter first."),
            Text("While an instruction runs, the row after it is orange: the one where its `pc++` \
                  or jump leaves the program counter. A jump on a condition is only known once it \
                  has run."),
            Text("No row is orange once the fetch has a word that no cell holds. That happens \
                  when a word was placed on the data bus by hand, or the cell it came from has \
                  changed since."),
            Title("Breakpoints"),
            Text("Click an address to put a breakpoint on it. *Run* stops before the instruction \
                  there runs. Started on a breakpoint, *Run* carries out that instruction first, \
                  so press it again to carry on."),
            Title("Where a program starts"),
            Text("A program starts at address 0. To start it somewhere else, switch on \
                  *Advanced*, set the program counter (PC) in the Control Unit card and press \
                  *Set entry*. *Reset* starts there from then on, and the button is greyed out while \
                  the program counter is on it."),
        ]),
        ("Registers and trace", &[
            Text("Hover over a register to read it in decimal, hex and binary."),
            Text("Next shows what the next instruction will do, like `ACC = ACC + mem[0A]`. The \
                  app works it out from the micro steps, so it also holds for custom \
                  instructions."),
            Title("Trace"),
            Text("The trace lists the instructions carried out since *Reset*, and keeps the last \
                  4096. A row has the step, the address, the instruction, the accumulator after \
                  it, and the cells it wrote or the number it printed. *Back* takes the last row \
                  off again."),
            Text("*Copy* puts the table on the clipboard, ready to paste into a spreadsheet or a \
                  lab report."),
        ]),
        ("Machines", &[
            Text("The list at the top right picks what to simulate. Each machine keeps its own \
                  program, so switching back and forth loses nothing. One picked for the first \
                  time comes with an example, and *Example* loads each program on its machine."),
            Rows(&MACHINES),
            Text("Once the instruction set or its format matches none of them, the list says \
                  Custom and offers to put the machine's own set back. That keeps the memory."),
        ]),
    ]),
    ("Inside an instruction", &[
        ("Micro steps", &[
            Text("The control unit carries out an instruction as a list of micro steps, each of \
                  which moves one value. On the Standard machine `LOAD` takes these:"),
            Rows(&[
                ("Fetch", "`pc->ab`  `ram->db`  `db->ins`  `ins->mc`"),
                ("`LOAD`", "`ins->ab`  `ram->db`  `db->acc`  `pc++`  `mc:=0`"),
            ]),
            Text("The fetch comes first and is the same for every instruction. It reads the cell \
                  the program counter points at into the instruction register. `ins->mc` then \
                  hands over to the steps of that instruction, and `mc:=0` ends it. Most \
                  instructions do `pc++` just before that. The jumps set the program counter \
                  themselves."),
            Text("The fetch belongs to the instruction set, so a set can change it."),
            Title("Watching them"),
            Text("Switch on *Advanced*. The Control Unit card shows the way of an instruction: \
                  from the data bus into the instruction register (IR), its code down to the micro \
                  steps, its operand to the address bus or the program counter (PC). The way used \
                  last lights up, and the next step is marked. \
                  *Micro Step* (F11) carries out only that one, *Step* finishes the instruction."),
        ]),
        ("By hand", &[
            Text("In the advanced view every micro step the machine uses is also a button, so the \
                  control unit can be driven by hand."),
            Rows(&[
                ("Under the top bar", "The transfers of the address bus, on its arrows."),
                ("Above the bottom bar", "The transfers of the data bus, on its arrows."),
                ("Control Unit card", "The rest of an instruction's way, on its arrows, and what \
                                       moves the program counter under it."),
                ("ALU card", "The arithmetic, on the way from the data bus into the accumulator \
                              (ACC), and beside it the other micro steps."),
            ]),
            Text("A step gets its button when an instruction of the loaded set or its fetch uses it, \
                  like `shift` on CARDIAC. While a new instruction is recorded, the usual steps no \
                  other one uses have buttons too, like `times` on Johnny."),
            Title("Values on the buses"),
            Text("The number on the address bus (top) and on the data bus (bottom) put a value on \
                  either bus directly. Like the accumulator in the ALU card, the data bus takes a \
                  whole word in the machine's radix, so on MARIE `FFFF` is -1."),
            Text("The lamp in the ALU card says whether the accumulator is zero, which is what the \
                  `=0:` steps look at. A machine with flags, like SAP-1, has lamps for its carry \
                  (`CF`) and zero (`ZF`) flags there instead, as its `JC` and `JZ` jump on those."),
        ]),
        ("Custom instructions", &[
            Title("Recording"),
            Text("In the Control Unit card type a name and press *Record*. Press the micro step \
                  buttons in the order the instruction should do them, then *Finish*. The \
                  new instruction gets the next free code and can be picked in the memory like \
                  any other."),
            Text("Finish with `pc++`, or the program never moves on, and then `mc:=0`, which ends \
                  it for a `.mc` file too."),
            Title("Editing the set"),
            Text("The *Instruction Set* tab lists the steps of every instruction. It lets a user \
                  rename instructions, change their codes and add aliases. Set Operation to \
                  Custom to edit the steps: *+* adds one at the end, clicking a step removes it."),
            Text("The Fetch row above the list edits the fetch the same way. It needs at least \
                  one step, and without `ins->mc` no instruction ever runs."),
            Text("*Save Set* writes the set to a file, as JSON or, under a name ending in `.mc`, \
                  as Johnny's microcode. A saved program carries its set with it."),
            Title("Operand and mask"),
            Text("Tick Operand to make the operand part of an instruction, like LMC's `INP` (901) \
                  and `OUT` (902), which share code 9. Tick Mask as well and only the operand \
                  bits under the mask have to match, like MARIE's three `Skipcond`s."),
            Title("Marks in the list"),
            Rows(&[
                ("duplicate", "Two instructions match the same words. Only the first of them \
                               runs."),
                ("same name", "Two have the same mnemonic, in any case."),
                ("no name", "One has no mnemonic."),
            ]),
            Text("The memory cannot tell instructions with the same name or none apart, and a \
                  program saved as `.asm` writes their words as `DAT` lines."),
        ]),
        ("Custom format", &[
            Text("The Format on the *Instruction Set* tab sets what the words look like."),
            Rows(&[
                ("Radix, digits", "How words are written: the radix, and the digits of code and \
                                   operand."),
                ("Codes, Cells", "How many there are."),
                ("Accumulator", "The numbers it can hold."),
                ("Negative numbers", "How they are stored."),
                ("Unknown code", "What happens on a word that is no instruction."),
                ("After the last cell", "What the program counter does there."),
                ("Stop when the PC stays", "Whether *Run* stops on an instruction that leaves the \
                                            program counter where it was."),
                ("Flags", "Whether `plus` and `minus` set the carry and zero flags."),
            ]),
            Text("A format the registers cannot hold, or one that leaves an instruction without \
                  its code, is not applied, and the tab says why."),
        ]),
    ]),
    ("Reference", &[
        ("Every micro step", &[MicroSteps]),
        ("The loaded instruction set", &[Set]),
        ("From a terminal", &[
            Text("Programs also run without the window. `run` prints what the program outputs:"),
            Sample("von-neumann-machine-simulator run add.asm --machine lmc --input 12,30"),
            Text("`convert` saves a program in the format of the second file's extension:"),
            Sample("von-neumann-machine-simulator convert add.asm add.json --machine lmc"),
            Text("`check` marks programs, see Custom exercises. `--help` lists the options."),
        ]),
        ("In the browser", &[
            Text("The app also runs in a browser, at `vnm.mattfor.com`. Programs run locally in \
                  the browser there too."),
            Rows(&[
                ("*Save*", "Has a menu with the kinds of file, and the file goes to the \
                            downloads."),
                ("Saved programs", "The browser remembers them until its data for the site is \
                                    erased, so save any program that should be kept."),
                ("F5, Ctrl+R", "Run and reset the program. To reload the page, use the browser's \
                                button."),
            ]),
        ]),
        ("Coming from Johnny", &[
            Text("Everything Johnny does is here, some of it under another name."),
            Rows(&[
                ("New / Save / Load RAM", "*Clear*, *Save*, *Open* (reads and writes `.ram`)"),
                ("Macro step, Run, Pause, Reset", "*Step*, *Run*, *Pause*, *Reset* and the Speed \
                                                   slider"),
                ("Show control unit", "*Advanced*, top right"),
                ("One micro step", "*Micro Step* in the Control Unit card"),
                ("Micro step buttons", "Same names, on the bus arrows and in the Control Unit and \
                                        ALU cards"),
                ("ManuellAb", "The number on the address bus"),
                ("ManuellDb", "The number on the data bus"),
                ("RAM write panel", "Edit the cells in the Memory card"),
                ("Record macrocode", "*Record* in the Control Unit card, or Custom on the \
                                      *Instruction Set* tab"),
                ("New / Save / Load microcode", "*Johnny*, *Save Set*, *Open Set* (`.mc`) on the \
                                                 *Instruction Set* tab"),
                ("FETCH in the microcode", "The Fetch row on the *Instruction Set* tab"),
                ("Bonsai mode", "Bonsai in the list of machines"),
                ("=0? lamp", "\"= 0\" at the top of the ALU card"),
            ]),
            Text("These are extra: the *Assembly* tab, exercises, the trace, *Restart*, \
                  breakpoints, *Back*, the console with `IN` and `OUT`, `MUL`, `DIV` and `JZ`."),
        ]),
    ]),
];

const MACHINES: [(&str, &str); 7] = [
    ("Standard", "Hex words: a byte of code, then a byte of operand."),
    ("Johnny", "Works like the Johnny simulator: decimal words, 1000 cells and the instructions \
                `TAKE`, `ADD`, `SUB`, `SAVE`, `JMP`, `TST`, `INC`, `DEC`, `NULL` and `HLT`."),
    ("Bonsai", "Johnny with its minimal five instructions."),
    ("Little Man Computer", "100 mailboxes of three decimal digits."),
    ("MARIE", "4096 cells of 16-bit hex words."),
    ("CARDIAC", "Bell Labs' cardboard computer: 100 cells of a sign and three decimal digits, and \
                 a four-digit accumulator. Cell 00 always holds `001`, the loader: run from 00, \
                 it reads the next input into 01 and carries on there. `JMP` leaves a jump back \
                 in cell 99, and `SFT 21` shifts the accumulator 2 digits left, then 1 right."),
    ("SAP-1", "Ben Eater's breadboard computer: 16 bytes of a hex digit of code and one of \
               address. Its 8-bit A register goes round from 255 to 0 instead of stopping. `ADD` \
               and `SUB` set the zero flag and the carry flag (on `SUB`, when nothing was \
               borrowed). `JC` and `JZ` jump on them, and the Registers card shows them as CF \
               and ZF."),
];

// The machine that is loaded, and its registers.
fn loaded(machine: &Machine) -> (String, Vec<(&'static str, String)>) {
    let set = &machine.instruction_set;
    let format = &set.format;
    let (max_code, max_operand, _) = set.limits();
    let last = format.operand_text(format.cells() as i32 - 1);
    let radix = match format.radix {
        2 => "binary".to_string(),
        8 => "octal".to_string(),
        10 => "decimal".to_string(),
        16 => "hex".to_string(),
        radix => format!("base {radix}"),
    };
    let (code, operand) = (format.code_text(1), format.operand_text(max_operand.min(10)));

    let negative = match format.data_encoding {
        DataEncoding::Unsigned if format.acc_min < 0 => {
            " Memory holds no negative numbers: a negative accumulator is stored as 0.".to_string()
        }
        DataEncoding::Unsigned => String::new(),
        DataEncoding::TwosComplement => format!(
            " Negative numbers are stored in two's complement, so -1 is {}.",
            format.text(format.word(-1), format.code_digits + format.operand_digits)
        ),
        DataEncoding::Lmc => {
            " A cell keeps its sign, from -999 to 999; a wider value keeps its low three digits."
                .to_string()
        }
    };
    let after_last = match format.pc_overflow {
        PcOverflow::Wrap => "it goes back to 0".to_string(),
        PcOverflow::Stay => format!("it stays on {last}"),
        PcOverflow::Halt => "the machine halts".to_string(),
    };
    let fixed = match format.fixed_cell {
        Some((cell, word)) => format!(
            " Cell {} always holds {} and can't be changed.",
            format.operand_text(cell as i32),
            format.text(word, format.code_digits + format.operand_digits)
        ),
        None => String::new(),
    };
    let unknown = match format.unknown_code {
        UnknownCode::Nop => "is skipped",
        UnknownCode::Halt => "halts the machine",
    };
    let stays = if format.stop_when_pc_stays {
        " Run stops on an instruction that leaves it where it was, like a jump to itself."
    } else {
        ""
    };
    let round = if format.flags {
        " Past one end of that range it comes round from the other, like a register."
    } else {
        ""
    };
    let digits = |count: u32| match count {
        1 => "1 digit".to_string(),
        count => format!("{count} digits"),
    };

    let text = format!(
        "The loaded machine is {}. Its memory holds the program and its data, in {} cells from 0 \
         to {last}.{fixed} Every cell is one word: an instruction code and an operand, usually \
         the address the instruction works on.\n\
         Words are written in {radix}: {} of code, then {} of operand. So `{code}{operand}` is \
         code {code} with operand {operand}. There are {} codes, and a word whose code is no \
         instruction {unknown}.",
        preset_of(set).map_or("Custom", |preset| PRESETS[preset].0),
        format.cells(),
        digits(format.code_digits),
        digits(format.operand_digits),
        max_code + 1,
    );

    let mut registers = vec![
        ("ACC", format!(
            "The accumulator, where all arithmetic happens. It stays between {} and {}.\
             {negative}{round}",
            format.acc_min, format.acc_max,
        )),
        ("PC", format!(
            "The program counter: the address of the next instruction. After the last cell \
             {after_last}.{stays}"
        )),
        ("IR", "The instruction register: the instruction being carried out.".to_string()),
        ("MAR", "The address bus. It picks a memory cell, and is the teal bar above the cards in \
                 the advanced view.".to_string()),
        ("MBR", "The data bus. It carries a value between the memory and the CPU, and is the blue \
                 bar under the cards.".to_string()),
    ];

    if format.flags {
        registers.push(("CF, ZF", "The carry and zero flags. `plus` and `minus` set them, the \
                                   `cf:` and `zf:` jumps test them.".to_string()));
    }

    (text, registers)
}


// A text cut at its marks, each piece with the mark it stood between.
fn pieces(text: &str) -> Vec<(Option<char>, &str)> {
    let mut pieces = Vec::new();
    let mut mark = None;
    let mut rest = text;

    while let Some(at) = rest.find(|next| mark.map_or(next == '`' || next == '*', |mark| next == mark)) {
        pieces.push((mark, &rest[..at]));
        mark = if mark.is_none() { rest[at..].chars().next() } else { None };
        rest = &rest[at + 1..];
    }

    pieces.push((mark, rest));
    pieces.retain(|(_, piece)| !piece.is_empty());

    pieces
}

fn plain(ui: &Ui) -> TextFormat {
    TextFormat {
        font_id: TextStyle::Body.resolve(ui.style()),
        color: ui.visuals().text_color(),
        line_height: Some(20.0),
        ..Default::default()
    }
}

fn rich(ui: &Ui, text: &str) -> LayoutJob {
    let plain = plain(ui);
    let mut job = LayoutJob::default();

    for (mark, piece) in pieces(text) {
        let format = match mark {
            Some('`') => TextFormat {
                font_id: TextStyle::Monospace.resolve(ui.style()),
                ..plain.clone()
            },
            Some(_) => TextFormat {
                // The hovered fill, as the resting one is lost on a striped row.
                background: ui.visuals().widgets.hovered.weak_bg_fill,
                background_margin: Margin::symmetric(6, 1),
                expand_bg: 0.0,
                background_corner_radius: CornerRadius::same(4),
                ..plain.clone()
            },
            None => plain.clone(),
        };

        job.append(piece, 0.0, format);
    }

    job
}

fn text(ui: &mut Ui, text: &str) {
    for paragraph in text.lines() {
        let job = rich(ui, paragraph);
        ui.add(Label::new(job).wrap());
        ui.add_space(6.0);
    }
}

fn rows(ui: &mut Ui, rows: Vec<(LayoutJob, LayoutJob)>) {
    let widest = rows
        .iter()
        .map(|(key, _)| ui.fonts_mut(|fonts| fonts.layout_job(key.clone())).size().x)
        .fold(0.0, f32::max);
    let width = widest.min(190.0).ceil();

    for (index, (key, text)) in rows.into_iter().enumerate() {
        let fill = if index % 2 == 0 {
            ui.visuals().faint_bg_color
        } else {
            Color32::TRANSPARENT
        };

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 0.0);

            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            ui.add(Label::new(key).wrap());
                        });
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.add(Label::new(text).wrap());
                        });
                    });
                });
        });
    }

    ui.add_space(8.0);
}

fn sample(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(egui::RichText::new(text).monospace()).wrap());
        });
    ui.add_space(8.0);
}

// Every colour as it looks in the window.
fn colours(ui: &mut Ui) {
    let dark = ui.visuals().dark_mode;
    let plain = plain(ui);
    let row = |background| TextFormat {
        background,
        background_margin: Margin::symmetric(5, 0),
        ..plain.clone()
    };
    let colour = |color| TextFormat {
        color,
        ..plain.clone()
    };
    let changed = ui.visuals().warn_fg_color;

    let legend = [
        ("orange row", row(memory_view::highlight(dark)), "The next instruction, in the memory and \
         in the assembly text."),
        ("teal row", row(memory_view::addressed(dark)), "The cell the address bus points at, so \
         the one that was last read or written."),
        ("orange value", colour(changed), "A register the last step changed."),
        ("orange arrow", colour(theme::data_bus(dark).active), "The transfer of the last micro \
         step."),
        ("\u{25CF}", colour(ui.visuals().error_fg_color), "A breakpoint. Click an address to put \
         one there or take it away."),
    ];

    let legend = legend.map(|(key, format, text)| {
        (LayoutJob::single_section(key.to_string(), format), rich(ui, text))
    });
    rows(ui, legend.into());
}

fn block(ui: &mut Ui, machine: &Machine, block: &Block) {
    match block {
        Text(paragraph) => text(ui, paragraph),
        Title(title) => {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(*title).size(16.0));
            ui.add_space(2.0);
        }
        Rows(list) => {
            let list = list.iter().map(|(key, text)| (rich(ui, key), rich(ui, text)));
            let list = list.collect();
            rows(ui, list);
        }
        Sample(code) => sample(ui, code),
        Colours => colours(ui),
        Loaded => {
            let (about, registers) = loaded(machine);
            text(ui, &about);

            let list = registers.iter().map(|(key, text)| (rich(ui, key), rich(ui, text)));
            let list = list.collect();
            rows(ui, list);
        }
        MicroSteps => {
            let list = MicroOp::ALL.iter().map(|op| {
                let (label, text) = op.info();

                (rich(ui, &format!("`{label}`")), rich(ui, text))
            });
            let list = list.collect();
            rows(ui, list);
        }
        Set => {
            let set = &machine.instruction_set;
            text(ui, &format!(
                "This is the {} set. Every instruction starts with the fetch: `{}`",
                set.name,
                listing(&set.fetch)
            ));

            if set.definitions.iter().any(|one| one.opcode == Opcode::Custom) {
                text(ui, "In `PC = n` and the like, `n` is the operand.");
            }

            let list = set.definitions.iter().map(|definition| {
                let code = set.format.code_text(definition.code);
                let steps = listing(definition.steps());
                // Its description only says that it is a list of steps.
                let about = match definition.opcode {
                    Opcode::Custom => format!("`{}`", set.effect_of(definition)),
                    opcode => opcode.description().to_string(),
                };

                (
                    rich(ui, &format!("`{code} {}`", definition.mnemonic)),
                    rich(ui, &format!("{about}\n`{steps}`")),
                )
            });
            let list = list.collect();
            rows(ui, list);
        }
    }
}

// The section being read, and the one the list was last scrolled to.
type Place = (&'static str, &'static str);

fn place_id() -> egui::Id {
    egui::Id::unique("guide_place")
}

pub fn show(ui: &mut Ui, machine: &Machine) {
    let first = GUIDE[0].1[0].0;
    let (reading, listed) =
        ui.data_mut(|data| *data.get_temp_mut_or::<Place>(place_id(), (first, first)));
    let mut picked = None;

    egui::Panel::left("guide_list")
        .resizable(false)
        .default_size(230.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, (group, sections)) in GUIDE.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(8.0);
                        }

                        ui.weak(*group);

                        for (title, _) in *sections {
                            let entry = entry(ui, reading == *title, title, "")
                                .on_hover_text("Go to this section");

                            if reading == *title && listed != reading {
                                entry.scroll_to_me(None);
                            }

                            if entry.clicked() {
                                picked = Some(*title);
                            }
                        }
                    }
                });
        });

    let mut now = first;

    egui::ScrollArea::vertical()
        .id_salt("guide_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(720.0));

            Frame::new()
                .inner_margin(Margin::symmetric(12, 0))
                .show(ui, |ui| {
                    let view = ui.clip_rect();
                    let mut top = 0.0;

                    for (title, blocks) in GUIDE.iter().flat_map(|(_, sections)| *sections) {
                        let heading = ui.heading(*title);
                        top = heading.rect.top();

                        if picked == Some(*title) {
                            heading.scroll_to_me(Some(egui::Align::TOP));
                        }

                        if top < view.top() + 40.0 {
                            now = *title;
                        }

                        ui.add_space(4.0);

                        for part in *blocks {
                            block(ui, machine, part);
                        }

                        ui.add_space(16.0);
                    }

                    // Room for the last section to reach the top, or the list never marks it.
                    let last = ui.min_rect().bottom() - top;
                    ui.add_space((view.height() - last).max(0.0));
                });
        });

    ui.data_mut(|data| data.insert_temp::<Place>(place_id(), (now, reading)));

    // The list is drawn first, so it learns of the new place a frame late.
    if now != reading || reading != listed {
        ui.ctx().request_repaint();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::InstructionSet;

    #[test]
    fn the_machine_section_describes_the_loaded_machine() {
        let mut machine = Machine::new();

        for (preset, facts) in [
            (InstructionSet::default(), ["is Standard", "256 cells from 0 to FF", "goes back to 0"]),
            (InstructionSet::johnny(), ["in decimal", "2 digits of code", "stays on 999"]),
            (InstructionSet::lmc(), ["1 digit of code", "-999 and 999", "keeps its sign"]),
            (InstructionSet::marie(), ["4096 cells", "100A is code 1", "-1 is FFFF"]),
            (InstructionSet::cardiac(), ["is CARDIAC", "-9999 and 9999", "Cell 00 always holds 001"]),
            (InstructionSet::sap1(), ["is SAP-1", "16 cells from 0 to F", "CF, ZF"]),
        ] {
            machine.instruction_set = preset;
            let (mut text, registers) = loaded(&machine);

            for (name, about) in registers {
                text += &format!("\n{name} {about}");
            }

            for (_, piece) in pieces(&text) {
                assert!(!piece.contains(['`', '*']), "{piece}");
            }

            let text = text.replace('`', "");

            for fact in facts {
                assert!(text.contains(fact), "{fact}: {text}");
            }

            assert_eq!(text.contains("CF, ZF"), machine.instruction_set.format.flags);
        }

        assert_eq!(MACHINES.map(|(name, _)| name), PRESETS.map(|(name, _)| name));
    }

    #[test]
    fn every_mark_in_the_texts_is_closed() {
        assert_eq!(
            pieces("a *b* `c*`d"),
            [(None, "a "), (Some('*'), "b"), (None, " "), (Some('`'), "c*"), (None, "d")]
        );

        for (title, blocks) in GUIDE.iter().flat_map(|(_, sections)| *sections) {
            let texts = blocks.iter().flat_map(|block| match block {
                Text(text) | Title(text) => vec![*text],
                Rows(rows) => rows.iter().flat_map(|(key, text)| [*key, *text]).collect(),
                _ => Vec::new(),
            });

            for text in texts {
                let length: usize = pieces(text)
                    .iter()
                    .map(|(mark, piece)| piece.len() + if mark.is_some() { 2 } else { 0 })
                    .sum();

                assert_eq!(length, text.len(), "{title}: {text}");
            }
        }
    }

    // The guide called these "Your own list of micro steps", also where they came with the machine.
    #[test]
    fn an_instruction_made_of_steps_says_what_it_does() {
        for (set, mnemonic, effect) in [
            (InstructionSet::sap1(), "JC", "PC = n if CF == 1"),
            (InstructionSet::lmc(), "OUT", "prints ACC"),
            (InstructionSet::marie(), "AddI", "ACC = ACC + mem[mem[n]]"),
        ] {
            let definition = set
                .definitions
                .iter()
                .find(|definition| definition.mnemonic == mnemonic)
                .unwrap();

            assert_eq!(set.effect_of(definition), effect);
        }
    }

    #[test]
    fn the_samples_are_right() {
        let set = InstructionSet::default();
        let (memory, start) = crate::assembler::assemble(COUNTDOWN, &set).unwrap();
        assert_eq!((memory.len(), start), (7, 0));

        let exercises: Vec<crate::exercise::Exercise> = serde_json::from_str(EXERCISE).unwrap();
        assert_eq!(exercises[0].title, "Double");
    }

    // The last one is shorter than the window, and the list drew the place of the frame before.
    #[test]
    fn the_list_marks_the_section_being_read_also_the_last() {
        let ctx = egui::Context::default();
        let machine = Machine::new();
        let titles: Vec<_> = GUIDE.iter().flat_map(|(_, sections)| *sections).collect();

        for (delta, expected) in [(0.0, titles[0].0), (-1e6, titles[titles.len() - 1].0)] {
            let mut idle = false;

            for frame in 0..100 {
                let mut events = Vec::new();

                if frame == 1 {
                    events.push(egui::Event::PointerMoved(egui::pos2(600.0, 300.0)));
                    events.push(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, delta),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: Default::default(),
                    });
                }

                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(854.0, 2000.0),
                    )),
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| show(ui, &machine));
                output.textures_delta.clear();
                let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;

                idle = frame > 1 && delay == std::time::Duration::MAX;

                if idle {
                    break;
                }
            }

            assert!(idle);

            let place = ctx.data(|data| data.get_temp::<Place>(place_id()));
            assert_eq!(place, Some((expected, expected)));
        }
    }
}
