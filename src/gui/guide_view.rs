use egui::Ui;

use super::listing;
use crate::app::gui_state::{PRESETS, preset_of};
use crate::machine::{DataEncoding, Machine, MicroOp, PcOverflow, UnknownCode};

// The quick start, then "The machine", which describes the loaded one, then the rest.
const SECTIONS: [(&str, &str); 13] = [
    (
        "Quick start",
        "The app opens with a small program in the memory. Press Run (F5) to watch it or Step \
         (F10) to go one instruction at a time. What it prints shows up in the Console. Example \
         has more programs for every machine.\n\n\
         To write a program of your own, go to the Assembly tab. For tasks to solve, go to the \
         Exercises tab.\n\n\
         The app starts in a simple view: the memory, the registers and the bus between them. \
         Advanced, top right, adds the control unit and the buttons to drive the machine by \
         hand. The list next to it picks the machine to simulate. View switches the cards of \
         the advanced view on and off and sets the zoom and the theme.\n\n\
         Hover over any button, column or register to see what it does.",
    ),
    (
        "Running a program",
        "Run (F5) carries out instructions at the chosen speed and becomes Pause while it \
         does. After a halt it starts the program over.\n\
         Step (F10) carries out one instruction.\n\
         Back (F9) undoes the last step or micro step, up to a few thousand of them: memory, \
         registers, flags, console and input go back to how they were. Loading a program, \
         Reset, Clear and editing a memory cell start afresh, so there is nothing to go back \
         to. Each machine keeps its own steps, so switching machines loses none.\n\
         Restart (F6) starts over with the memory as it was loaded or typed.\n\
         Reset (Ctrl+R) puts the registers and the console back to the start. The memory stays \
         as the program left it, as in Johnny.\n\
         Clear erases the memory.\n\
         Open (Ctrl+O) and Save (Ctrl+S) read and write program files. A file dropped on the \
         window opens too. The programs of all machines are kept between launches.\n\n\
         A running program stops by itself on HALT, on a breakpoint, and while IN waits for a \
         number.\n\n\
         Programs also run without the window, from a terminal: von-neumann-machine-simulator \
         run add.asm --machine lmc --input 12,30 prints what the program outputs, and convert \
         add.asm add.json --machine lmc saves it in the format of the second file's extension. \
         --help there lists the options.",
    ),
    (
        "Writing assembly",
        "The Assembly tab is the same machine with the program as text in place of the memory \
         cells. Type one instruction on each line. Programs as text, further down, describes \
         the labels, numbers and directives.\n\n\
         Each line shows its number and the address of its cell. Click there to put a \
         breakpoint on it, or hover to see what the line does. The orange line is the next \
         instruction. Mistakes are listed under the text with their lines.\n\n\
         Run, Step and Check put a changed text into the memory first. Assemble (Ctrl+Enter) \
         does only that. The words not in memory mean that the memory holds another program \
         until then. Text you did not type follows the memory. Reload writes the text anew \
         from the cells, without your labels and comments.\n\n\
         Save on this tab writes the text as it is, also half typed, to an .asm file. The other \
         kinds of file get its words, assembled or not yet.",
    ),
    (
        "Trace",
        "The Registers card lists the instructions carried out since Reset: the step, the \
         address, the instruction, the accumulator after it, and the cells it wrote or the \
         number it printed. It keeps the last 4096. Copy puts the table on the clipboard, ready \
         to paste into a spreadsheet or a lab report. Back takes the last row off again.\n\n\
         Under Next stands what the next instruction will do, like ACC = ACC + mem[0A]. It is \
         worked out from the micro steps, so it also holds for instructions of your own. Hover \
         over a register to read it in decimal, hex and binary.",
    ),
    (
        "Exercises",
        "The Exercises tab has tasks to program. Start goes to the Assembly tab with the task \
         above the machine. Check runs your program through every case, each from the start, \
         and says which come out right and what went wrong. Pressed on the Exercises tab, it \
         runs the program of the tab you come from, Assembly or Machine. Your own run is left as \
         it is. Most tasks work on any machine with input and output, the others name their \
         machine and use its cells.\n\n\
         Teachers can write their own. Open Exercises reads a JSON file with one exercise or a \
         list of them, for example:\n\n\
         [{\"title\": \"Double\", \"task\": \"Read a number and print it twice as large.\", \
         \"machine\": \"lmc\", \"cases\": [{\"input\": [4], \"output\": [8]}]}]\n\n\
         Instead of input and output, before and after set and check cells: \"before\": [[100, \
         6]] puts 6 in cell 100. Addresses are decimal. machine and max_steps can be left \
         out.\n\n\
         From a terminal, von-neumann-machine-simulator check exercises.json *.asm --exercise \
         Double marks every program at once and prints ok or FAIL for each.",
    ),
    (
        "Memory",
        "Change a cell through its instruction (Asm), its operand (Opnd) or the number it holds \
         (Val, negative numbers included). Asm shows the instruction the cell runs as, so a word \
         that is no instruction shows its code with a ?. The orange row is the next \
         instruction and the view follows it: the cell the program counter points at, or the \
         one the fetch reads when it moves the program counter first. While an instruction \
         runs it is the one after it, where its pc++ or jump leaves the program counter; a \
         jump on a condition is only known once it has run. No row is orange once \
         the fetch has a word that no cell holds, put on the data bus by hand or read from a \
         cell changed since. The teal row is the cell the address bus points at, so the one \
         that was last read or written.\n\n\
         Click an address to put a breakpoint on it. Run stops before the instruction there \
         runs. Run started on a breakpoint runs that instruction first, so press Run again to \
         carry on.\n\n\
         A program starts at address 0. To start it somewhere else, switch on Advanced, set \
         the program counter in the CPU card and press Set as entry point. Reset starts there \
         from then on, and the button is greyed out while the program counter is on it.",
    ),
    (
        "Console",
        "OUT prints the accumulator. When a program stops on IN, type one or more numbers and \
         press Enter. A running program then carries on by itself. Numbers sent before a run or \
         after a halt are for the next Run. 0x and 0b values are words \
         in the machine's encoding, so 0xFFFF is -1 on MARIE. A number IN would have to cut to \
         fit, like 5000 on LMC, is not sent: the console says which numbers the machine keeps.",
    ),
    (
        "Micro steps",
        "An instruction is not one action. The control unit carries it out as a list of micro \
         steps, each of which moves one value. First come the fetch steps, the same for every \
         instruction: they read the cell the program counter points at into the instruction \
         register. ins->mc then hands over to the steps of that instruction, and mc:=0 ends it. \
         Most instructions do pc++ just before that, the jumps set the program counter \
         themselves. The fetch belongs to the instruction set, so a set can change it.\n\n\
         Switch on Advanced to watch this in the Control Unit card. The next step is marked \
         with >. Micro Step (F11) carries out only that one, Step finishes the instruction.",
    ),
    (
        "By hand",
        "In the advanced view every micro step is also a button, so you can play control unit \
         yourself. The address bus transfers sit on the arrows under the top bar, the data bus \
         transfers on the arrows above the bottom bar, the arithmetic in the CPU card and the \
         rest in the Control Unit card. The arrow for the last micro step lights up in orange. \
         Steps only some machines use, like CARDIAC's shift or SAP-1's cf:ins->pc, get their \
         button when the loaded instruction set has them.\n\n\
         The number on the Address Bus bar (top) and the Data Bus bar (bottom) put a value on \
         either bus directly. Like the accumulator in the CPU card, the data bus bar takes a \
         whole word in the machine's radix, so on MARIE FFFF is -1. Next to the accumulator it \
         says whether it is zero, which is what TST, JZ and the =0: steps look at.",
    ),
    (
        "Your own instructions",
        "In the Control Unit card type a name, press Record, press the micro step buttons in \
         the order the instruction should do them and press Stop recording. The new instruction \
         gets the next free code and can be picked in the memory like any other. Finish with \
         pc++, or the program never moves on, and then mc:=0, which ends it for a .mc file \
         too.\n\n\
         The Instruction Set tab lists the steps of every instruction. There you can rename \
         instructions, change their codes and add aliases. Set Operation to Custom to edit the \
         steps: + adds one at the end, clicking a step removes it. The Fetch row above the list \
         edits the fetch the same way. It needs at least one step, and without ins->mc no \
         instruction ever runs. Save Set writes the set to a file, as JSON or, under a name \
         ending in .mc, as Johnny's microcode. A saved program carries its set with it.\n\n\
         Tick Operand to make the operand part of an instruction, like LMC's INP (901) and OUT \
         (902), which share code 9. Tick Mask as well and only the operand bits under the mask \
         have to match, like MARIE's three Skipconds. Two instructions that match the same \
         words are marked duplicate: only the first of them runs. Two with the same mnemonic, \
         in any case, are marked same name, and one without a mnemonic no name: the memory \
         cannot tell them apart, and a program saved as .asm writes their words as DAT lines.",
    ),
    (
        "Programs as text",
        "Open also reads .asm files: a program as text, one instruction per line in the \
         mnemonics of an instruction set, like LOAD 1F. The file does not say which, so it \
         opens on the loaded machine if it fits there, else on the one it fits best. A file \
         with mistakes opens on the Assembly tab. Mnemonics can be in any case. Numbers are in \
         the machine's radix, hex on the Standard machine and decimal on Johnny; 0x in front \
         makes a number hex. 0b and 0d make it binary or decimal where B and D are not digits \
         of the machine, so 0B05 stays hex on MARIE.\n\n\
         Comments start with ;, # or / (MARIE's). A name with : or , after it at the start of \
         a line is a label, and can stand in for a number. A label is letters, digits and _, \
         not starting with a digit. Like in the Little Man Computer, a \
         line may also start with a label followed by the instruction. Instructions with a \
         fixed operand, like LMC's INP and OUT, take none; MARIE's Skipcond takes its \
         condition, as in Skipcond 400. Two mnemonics that differ only in case can't be used.\n\n\
         DAT 5 puts the number 5 in a cell, and DEC 5 and HEX 5 do it in decimal or hex. On \
         MARIE, DEC -1 is stored as FFFF. An instruction of the same name wins over any of \
         these, like Johnny's DEC. ORG 40 carries on at address 40; going back over a filled \
         cell is a mistake. CARDIAC's fixed cell 00 counts as filled, so its programs start \
         with an ORG. END stops reading, like in MARIE, and END 40 or END start also \
         says where the program starts. Without it, it starts at the first instruction or \
         number.\n\n\
         Save a program under a name ending in .asm to write it as text. Text you typed keeps \
         its labels and comments. Otherwise cells that hold no instruction come out as DAT \
         (MARIE's negative ones as DEC), and a start other than 0 as END.\n\n\
         Files ending in .mas are MARIE's own: Open reads them in MARIE's mnemonics, \
         whatever machine is loaded, and switches to MARIE. Saving under .mas writes a MARIE \
         program that way.",
    ),
    (
        "In the browser",
        "The app also runs in a browser, at mattfor.com/apps/von-neumann-machine-simulator. \
         Programs run on your own computer there too. Save has a menu with the kinds of file, \
         and the file goes to the downloads. The browser remembers your programs until its \
         data for the site is erased, so save what you want to keep. F5 and Ctrl+R run and \
         reset the program: to reload the page, use the browser's button.",
    ),
    (
        "Machines",
        "The list at the top right picks what to simulate. Standard has hex words: a byte of code, \
         then a byte of operand. Johnny works like the Johnny simulator: decimal words, 1000 \
         cells and the instructions TAKE, ADD, SUB, SAVE, JMP, TST, INC, DEC, NULL and HLT. \
         Bonsai is Johnny with its minimal five instructions. The Little Man Computer has 100 \
         mailboxes of three decimal digits, and MARIE 4096 cells of 16-bit hex words. CARDIAC, \
         Bell Labs' cardboard computer, has 100 cells of a sign and three decimal digits and a \
         four-digit accumulator. Its cell 00 always holds 001, the loader: run from 00, it \
         reads the next input into 01 and carries on there. JMP leaves a jump back in cell 99, \
         and SFT 21 shifts the accumulator 2 digits left, then 1 right. SAP-1, Ben Eater's \
         breadboard computer, has 16 bytes of a hex digit of code and one of address, and an \
         8-bit A register that goes round from 255 to 0 instead of stopping. ADD and SUB set \
         its carry flag (on SUB, when nothing was borrowed) and zero flag, shown as CF and ZF \
         in the Registers card, and JC and JZ jump on them. Each machine keeps its own \
         program, so switching back and forth loses nothing.\n\n\
         Once the instruction set or its format matches none of them, the picker says Custom. \
         Picking the machine again gives it its own set back and keeps the memory.\n\n\
         Example has programs for every machine and loads each on its machine. A machine picked \
         for the first time comes with one.\n\n\
         The Format on the Instruction Set tab sets what the words look like: the radix, the \
         digits of code and operand, how many codes and cells there are, the accumulator range, \
         how negative numbers are stored, what happens on an unknown code or after the last \
         cell, whether Run stops when the program counter stays, and whether plus and minus \
         set flags. A format the registers cannot hold, or one \
         that leaves an instruction without its code, is not applied, and the tab says why.\n\n\
         Open reads Johnny's .ram files and Open Set its .mc microcode files. They hold \
         no machine, so they open into the loaded one when it uses Johnny's format (Johnny, \
         Bonsai or your own) and switch to Johnny otherwise. Any program in Johnny's format \
         that starts at 0 can be saved as .ram. A .mc file brings its own fetch, in the block \
         Johnny calls FETCH; left empty, that block means the usual fetch. Save Set under a \
         name ending in .mc writes a set in Johnny's format as microcode, fetch included, if \
         the file can hold it: codes 00 to 19 with NOP at 00, no fixed operands, only Johnny's \
         micro steps, and every block ending with mc:=0 or ins->mc. Otherwise it says why and \
         writes nothing. The ending matters because Johnny runs on past any other last step, \
         stop too, and fails when the next slot holds none.",
    ),
];

// "The machine", for the one that is loaded.
fn machine_text(machine: &Machine) -> String {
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
    let flags = if format.flags {
        " Past one end of that range it comes round from the other, like a register.\n\
         CF and ZF are the carry and zero flags: plus and minus set them, the cf: and zf: \
         jumps test them."
    } else {
        ""
    };
    let digits = |count: u32| match count {
        1 => "1 digit".to_string(),
        count => format!("{count} digits"),
    };

    format!(
        "The loaded machine is {}. Memory holds the program and its data, in {} cells from 0 to \
         {last}. Every cell is one word: an instruction code and an operand, usually the address \
         the instruction works on. Words are written in {radix}: {} of code, then {} of operand, \
         so {code}{operand} is code {code} with operand {operand}. There are {} codes; a word \
         whose code is no instruction {unknown}.{fixed}\n\n\
         ACC is the accumulator, where all arithmetic happens. It stays between {} and {}.\
         {negative}{flags}\n\
         PC is the program counter, the address of the next instruction. After the last cell \
         {after_last}.{stays}\n\
         IR is the instruction register, the instruction being carried out.\n\
         MAR is the address bus, it picks a memory cell. It is the teal bar above the cards \
         in the advanced view.\n\
         MBR is the data bus, it carries a value between the memory and the CPU. It is the \
         blue bar under the cards.",
        preset_of(set).map_or("Custom", |preset| PRESETS[preset].0),
        format.cells(),
        digits(format.code_digits),
        digits(format.operand_digits),
        max_code + 1,
        format.acc_min,
        format.acc_max,
    )
}

const FROM_JOHNNY: [(&str, &str); 13] = [
    (
        "New / Save / Load RAM",
        "Clear, Save, Open (reads and writes .ram)",
    ),
    (
        "Macro step, Run, Pause, Reset",
        "Step, Run, Pause, Reset and the Speed slider",
    ),
    ("Show control unit", "Advanced, top right"),
    ("One micro step", "Micro Step in the Control Unit card"),
    (
        "Micro step buttons",
        "Same names, on the bus arrows and in the CPU and Control Unit cards",
    ),
    ("ManuellAb", "The number on the address bus bar"),
    ("ManuellDb", "The number on the data bus bar"),
    ("RAM write panel", "Edit the cells in the Memory card"),
    (
        "Record macrocode",
        "Record in the Control Unit card, or Custom on the Instruction Set tab",
    ),
    (
        "New / Save / Load microcode",
        "Johnny, Save Set (writes .mc), Open Set (reads .mc) on the Instruction Set tab",
    ),
    ("FETCH in the microcode", "The Fetch row on the Instruction Set tab"),
    ("Bonsai mode", "Bonsai in the Machine picker"),
    ("=0? lamp", "\"= 0\" next to the accumulator"),
];

fn row(ui: &mut Ui, key: &str, width: usize, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.monospace(format!("{key:<width$}"));
        ui.label(text);
    });
}

pub fn show(ui: &mut Ui, machine: &Machine) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(760.0);

            for (index, (title, text)) in SECTIONS.into_iter().enumerate() {
                ui.heading(title);
                ui.label(text);
                ui.add_space(12.0);

                if index == 0 {
                    ui.heading("The machine");
                    ui.label(machine_text(machine));
                    ui.add_space(12.0);
                }
            }

            ui.heading("Every micro step");

            for op in MicroOp::ALL {
                let (label, text) = op.info();

                row(ui, label, 11, text);
            }

            ui.add_space(12.0);
            ui.heading(format!(
                "Instructions of the {} set",
                machine.instruction_set.name
            ));
            ui.label(format!(
                "Every instruction starts with the fetch: {}",
                listing(&machine.instruction_set.fetch)
            ));

            for definition in &machine.instruction_set.definitions {
                row(
                    ui,
                    &format!(
                        "{} {}",
                        machine.instruction_set.format.code_text(definition.code),
                        definition.mnemonic
                    ),
                    9,
                    definition.opcode.description(),
                );
                ui.weak(format!("          {}", listing(definition.steps())));
            }

            ui.add_space(12.0);
            ui.heading("Coming from Johnny");
            ui.label(
                "Everything Johnny does is here, some of it under another name. The Assembly \
                 tab, exercises, the trace, Restart, breakpoints, Back, the console with IN and \
                 OUT, MUL, DIV and JZ are extra.",
            );

            for (johnny, here) in FROM_JOHNNY {
                row(ui, johnny, 30, here);
            }
        });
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
            (InstructionSet::sap1(), ["is SAP-1", "16 cells from 0 to F", "CF and ZF"]),
        ] {
            machine.instruction_set = preset;
            let text = machine_text(&machine);

            for fact in facts {
                assert!(text.contains(fact), "{fact}: {text}");
            }

            assert_eq!(text.contains("CF and ZF"), machine.instruction_set.format.flags);
        }

        // The machine list names every machine.
        let machines = SECTIONS.iter().find(|(title, _)| *title == "Machines").unwrap().1;

        for (name, _) in PRESETS {
            assert!(machines.contains(name), "{name}");
        }
    }
}
