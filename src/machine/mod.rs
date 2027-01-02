mod effect;
mod executor;
mod format;
mod instructions;
mod memory;
mod registers;

use std::collections::{HashSet, VecDeque};

pub use format::{DataEncoding, Format, PcOverflow, UnknownCode};
pub use instructions::{Definition, InstructionSet, MicroOp, Opcode};
pub use memory::MEMORY_SIZE;
pub use registers::{ACC_MAX, ACC_MIN};

use executor::execute;
use memory::Memory;
use registers::Registers;

// Output is ASCII only, so cutting at a byte offset is safe.
const OUTPUT_LIMIT: usize = 16 * 1024;

// More micro steps than this in one instruction means its micro program loops.
const MICRO_LIMIT: usize = 1000;

// How many steps Back can undo, and how many instructions the trace keeps.
const HISTORY_LIMIT: usize = 4096;

// The micro steps that put a new word on the data bus.
const TO_DB: [MicroOp; 6] = [
    MicroOp::RamToDb,
    MicroOp::InsToDb,
    MicroOp::PcToDb,
    MicroOp::ReturnToDb,
    MicroOp::AccToDb,
    MicroOp::InputToDb,
];

// What a step changed besides the registers, so that Back can put it back.
enum Change {
    Cell(usize, i32, i32), // a memory cell, the word it held and the one it got
    Input(i32),            // a value IN took from the queue
    Output(String),        // the console before the limit cut it short
    Printed(String),       // what it printed, for the trace; Back cuts the console by length
}

// The machine before a step, apart from the changes it logs.
struct Undo {
    cpu: Registers,
    previous: Registers,
    last_op: Option<MicroOp>,
    halted: bool,
    waiting: bool,
    executing: bool,
    mc: usize,
    past_end: bool,
    bus_cell: Option<u16>,
    ir_cell: Option<u16>,
    output: usize,
    instructions: u64,
    recorded: bool,
    by_hand: bool,
    // The step finished an instruction, which has a row in the trace.
    traced: bool,
    changes: Vec<Change>,
}

// A cell before it was edited by hand, for Ctrl+Z.
#[derive(Debug, PartialEq)]
pub struct Edit {
    pub address: usize,
    memory: i32,
    original: i32,
    starts: u64,
}

// One finished instruction, a row of the trace table.
pub struct Traced {
    pub number: u64,       // counted from Reset
    pub cell: Option<u16>, // where it was read; None for a word from no cell
    pub word: i32,
    pub acc: i32,                // after it ran
    pub written: Vec<(u16, i32)>, // cells and their new words
    pub printed: String,
}

// Why Machine::run ended.
pub enum Stop {
    Halted,
    StepLimit,
    NoInput,
}

// Where the word a fetch puts in the instruction register is: in a cell it reads, or already on
// the data bus or in the instruction register.
#[derive(Clone, Copy)]
enum Fetched {
    Cell(u16),
    Bus,
    Ir,
}

// What fetched knows of the steps to come: the PC they leave and whether it ran past the last
// cell, and the buses; None for what no step tells.
struct Ahead {
    next: Option<u16>,
    past_end: bool,
    ab: Option<u16>,
    bus: Option<Fetched>,
    last: u16,
}

impl Ahead {
    // A micro step, as the executor takes it. A jump that tests the accumulator or a flag is
    // not known, nor is an address the data bus gives.
    fn pass(&mut self, op: MicroOp, overflow: PcOverflow) {
        match op {
            MicroOp::PcToAb => self.ab = self.next,
            MicroOp::AbLast => self.ab = Some(self.last),
            MicroOp::InsToAb | MicroOp::DbToAb => self.ab = None,
            MicroOp::RamToDb => self.bus = self.ab.map(Fetched::Cell),
            op if TO_DB.contains(&op) => self.bus = None,

            // As next_pc moves it.
            MicroOp::PcInc => match self.next {
                Some(cell) if cell < self.last => self.next = Some(cell + 1),
                Some(_) => match overflow {
                    PcOverflow::Wrap => self.next = Some(0),
                    PcOverflow::Stay => self.next = Some(self.last),
                    PcOverflow::Halt => self.past_end = true,
                },
                None => {}
            },
            MicroOp::AbToPc => (self.next, self.past_end) = (self.ab, false),
            MicroOp::InsToPc
            | MicroOp::InsToPcIfZero
            | MicroOp::InsToPcIfNonNegative
            | MicroOp::InsToPcIfNegative
            | MicroOp::InsToPcIfCarry
            | MicroOp::InsToPcIfZeroFlag
            | MicroOp::PcIncIfZero
            | MicroOp::PcIncIfPositive
            | MicroOp::PcIncIfNegative => self.next = None,

            _ => {}
        }
    }
}

pub struct Machine {
    pub cpu: Registers,
    pub previous: Registers, // registers before the last step
    pub memory: Memory,

    // The program as it was loaded or typed, without what running it changed.
    pub original: Memory,

    // The cells edited by hand, until the app puts them into its history, and how often the memory
    // was set to the original, which leaves nothing of what a run wrote before.
    pub edited: Vec<Edit>,
    starts: u64,

    pub instruction_set: InstructionSet,

    pub entry_point: u16,

    pub halted: bool,
    pub waiting: bool,

    // Control unit: fetching or executing, the index of the next micro step, and the last one run.
    pub executing: bool,
    pub mc: usize,
    pub last_op: Option<MicroOp>,

    // The PC ran past the last cell in this instruction; Halt halts at its end unless it jumps.
    past_end: bool,

    // The cell the word on the data bus was read from, and the one the word in the instruction
    // register was; None for a word that came from anywhere else. Kept, as the address bus
    // can move after the read, by a step or by hand.
    bus_cell: Option<u16>,
    ir_cell: Option<u16>,

    // Micro steps fired by hand since recording was switched on.
    pub recording: Option<Vec<MicroOp>>,

    pub breakpoints: HashSet<u16>,

    pub input: VecDeque<i32>,
    pub output: String,

    // How many values at the end of the queue were sent after the halt, so for the next run.
    sent_ahead: usize,

    // Finished since Reset, and the last ones of them, oldest first.
    pub instructions: u64,
    pub trace: VecDeque<Traced>,

    // The steps Back can undo, oldest first, what the current one has changed so far, and
    // whether it finished an instruction.
    history: VecDeque<Undo>,
    changes: Vec<Change>,
    finished: bool,

    // Off for runs nobody steps back through or reads the trace of.
    pub keeps_history: bool,
}

impl Machine {
    pub fn new() -> Self {
        Self {
            cpu: Registers::new(),
            previous: Registers::new(),
            memory: Memory::new(),
            original: Memory::new(),

            edited: Vec::new(),
            starts: 0,

            instruction_set: InstructionSet::default(),

            entry_point: 0,

            halted: false,
            waiting: false,

            executing: false,
            mc: 0,
            last_op: None,

            past_end: false,

            bus_cell: None,
            ir_cell: None,

            recording: None,

            breakpoints: HashSet::new(),

            input: VecDeque::new(),
            output: String::new(),
            sent_ahead: 0,

            instructions: 0,
            trace: VecDeque::new(),

            history: VecDeque::new(),
            changes: Vec::new(),
            finished: false,

            keeps_history: true,
        }
    }

    pub fn reset(&mut self) {
        self.cpu.reset();
        self.fit_to_cells();
        self.cpu.pc = self.entry_point;
        self.previous = self.cpu;

        self.halted = false;
        self.waiting = false;

        self.executing = false;
        self.mc = 0;
        self.last_op = None;
        self.past_end = false;

        self.bus_cell = None;
        self.ir_cell = None;

        self.input.clear();
        self.output.clear();
        self.sent_ahead = 0;
        self.history.clear();

        self.instructions = 0;
        self.trace.clear();
    }

    // Reset, with the cells the run changed back to the words they were loaded or typed with.
    pub fn restart(&mut self) {
        let ahead = self.take_sent_ahead();
        self.memory.clone_from(&self.original);
        self.starts += 1;
        self.reset();
        self.input = ahead;
    }

    // The input for the next run: all of it before the first step, and after a halt what was sent
    // since. What a run left unread stays behind.
    pub fn take_sent_ahead(&mut self) -> VecDeque<i32> {
        let started = self.halted || self.instructions > 0 || self.last_op.is_some();
        let left = if started { self.input.len().saturating_sub(self.sent_ahead) } else { 0 };
        self.sent_ahead = 0;

        self.input.split_off(left)
    }

    pub fn load(&mut self, words: &[i32]) {
        self.memory.load(words);
        self.original.load(words);
        self.starts += 1;
    }

    // The entry point into the format's cells, for when they shrink under it. The PC is left
    // alone: every fetch reduces it, and the Format tab applies each keystroke.
    pub fn fit_to_cells(&mut self) {
        self.entry_point = self.address(self.entry_point as i32);
    }

    pub fn clear(&mut self) {
        self.memory.reset();
        self.original.reset();
        self.starts += 1;
        self.entry_point = 0;
        self.breakpoints.clear();

        self.reset();
    }

    // A cell edited by hand: the fixed cell can't be, and the steps before can't be undone.
    pub fn edit(&mut self, address: usize, word: i32) {
        if !self.is_fixed(address) {
            let before = self.cell(address);

            if (before.memory, before.original) != (word, word) {
                self.edited.push(before);
            }

            self.memory.write(address, word);
            self.original.write(address, word);
            self.history.clear();
        }
    }

    pub fn cell(&self, address: usize) -> Edit {
        Edit {
            address,
            memory: self.memory.read(address),
            original: self.original.read(address),
            starts: self.starts,
        }
    }

    // The cell as it was, and what it was until now.
    pub fn put_back(&mut self, edit: Edit) -> Edit {
        let now = self.cell(edit.address);
        let word = if edit.starts == self.starts { edit.memory } else { edit.original };

        self.memory.write(edit.address, word);
        self.original.write(edit.address, edit.original);
        self.history.clear();

        now
    }

    // Registers set by hand, like a cell: the steps before can't be undone.
    pub fn edit_pc(&mut self, pc: u16) {
        self.cpu.pc = pc;
        self.previous.pc = pc; // no step changed it
        self.past_end = false;
        self.history.clear();
    }

    pub fn edit_acc(&mut self, value: i32) {
        self.set_acc(value);
        self.previous.acc = self.cpu.acc;
        self.history.clear();
    }

    pub fn is_fixed(&self, address: usize) -> bool {
        self.instruction_set
            .format
            .fixed()
            .is_some_and(|(cell, _)| cell == address)
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    fn save(&self) -> Undo {
        Undo {
            cpu: self.cpu,
            previous: self.previous,
            last_op: self.last_op,
            halted: self.halted,
            waiting: self.waiting,
            executing: self.executing,
            mc: self.mc,
            past_end: self.past_end,
            bus_cell: self.bus_cell,
            ir_cell: self.ir_cell,
            output: self.output.len(),
            instructions: self.instructions,
            recorded: false,
            by_hand: false,
            traced: false,
            changes: Vec::new(),
        }
    }

    fn keep(&mut self, mut undo: Undo) {
        undo.changes = std::mem::take(&mut self.changes);
        let finished = std::mem::take(&mut self.finished);

        self.instructions += u64::from(finished);

        if !self.keeps_history {
            return;
        }

        // A step that changed nothing, like Step while IN waits, is not worth a Back.
        let same = (undo.cpu, undo.halted, undo.waiting, undo.executing, undo.mc, undo.past_end)
            == (self.cpu, self.halted, self.waiting, self.executing, self.mc, self.past_end)
            && (undo.bus_cell, undo.ir_cell) == (self.bus_cell, self.ir_cell)
            && undo.output == self.output.len();

        if same && undo.changes.is_empty() && !undo.recorded {
            return;
        }

        if finished {
            undo.traced = true;
            self.log(&undo);
        }

        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }

        self.history.push_back(undo);
    }

    // The instruction `last` finished, with what its earlier micro steps changed.
    fn log(&mut self, last: &Undo) {
        let begun = self
            .history
            .iter()
            .rposition(|undo| undo.traced)
            .map_or(0, |index| index + 1);
        let mut written = Vec::new();
        let mut printed = String::new();

        for change in self
            .history
            .range(begun..)
            .chain([last])
            .filter(|undo| !undo.by_hand)
            .flat_map(|undo| &undo.changes)
        {
            match change {
                Change::Cell(address, _, word) => written.push((*address as u16, *word)),
                Change::Printed(text) => printed.push_str(text),
                Change::Input(_) | Change::Output(_) => {}
            }
        }

        if self.trace.len() == HISTORY_LIMIT {
            self.trace.pop_front();
        }

        self.trace.push_back(Traced {
            number: self.instructions,
            cell: self.ir_cell,
            word: self.cpu.ir as i32,
            acc: self.cpu.acc,
            written,
            printed,
        });
    }

    // Undoes the last step, micro step or micro step by hand; false if there is none.
    pub fn back(&mut self) -> bool {
        let Some(undo) = self.history.pop_back() else {
            return false;
        };

        for change in undo.changes.into_iter().rev() {
            match change {
                Change::Cell(address, word, _) => self.memory.write(address, word),
                Change::Input(value) => self.input.push_front(value),
                Change::Output(text) => self.output = text,
                Change::Printed(_) => {}
            }
        }

        // Drops what the step printed after the old end.
        self.output.truncate(undo.output);

        if undo.recorded
            && let Some(steps) = &mut self.recording
        {
            steps.pop();
        }

        if undo.traced {
            self.trace.pop_back();
        }

        self.instructions = undo.instructions;

        self.cpu = undo.cpu;
        self.previous = undo.previous;
        self.last_op = undo.last_op;
        self.halted = undo.halted;
        // Before the halt again, the run it is in reads what was sent after it.
        self.sent_ahead = 0;
        // With input sent since, IN no longer waits; Run would skip a machine that did.
        self.waiting = undo.waiting && self.input.is_empty();
        self.executing = undo.executing;
        self.mc = undo.mc;
        self.past_end = undo.past_end;
        self.bus_cell = undo.bus_cell;
        self.ir_cell = undo.ir_cell;

        true
    }

    // Cleared by hand, the console stays clear through Back, past the limit's cuts too.
    pub fn clear_output(&mut self) {
        self.output.clear();

        for undo in &mut self.history {
            undo.changes.retain(|change| !matches!(change, Change::Output(_)));
        }
    }

    pub(super) fn pop_input(&mut self) -> Option<i32> {
        let value = self.input.pop_front()?;
        self.changes.push(Change::Input(value));

        Some(value)
    }

    // What IN reads next, first to last. After a halt only what was sent since: the rest is not for
    // the next run.
    pub fn queued(&self) -> impl ExactSizeIterator<Item = i32> {
        let left = if self.halted { self.input.len().saturating_sub(self.sent_ahead) } else { 0 };

        self.input.iter().skip(left).copied()
    }

    pub fn push_input(&mut self, value: i32) {
        self.input.push_back(value);
        self.sent_ahead += usize::from(self.halted);
        self.waiting = false;
    }

    // What IN has read stays read, and Back still returns it.
    pub fn discard_queued(&mut self) {
        self.input.clear();
        self.sent_ahead = 0;
    }

    // Not clamp(), which panics on a format whose minimum is above its maximum.
    pub fn set_acc(&mut self, value: i32) {
        let format = &self.instruction_set.format;

        self.cpu.acc = value.max(format.acc_min).min(format.acc_max);
    }

    pub(super) fn set_arithmetic_acc(&mut self, value: i64) {
        let format = self.instruction_set.format;
        let value = match format.data_encoding {
            // Past one end it comes round from the other, like SAP-1's A register.
            _ if format.flags => {
                let min = i64::from(format.acc_min);
                let span = (i64::from(format.acc_max) - min + 1).max(1);

                (min + (value - min).rem_euclid(span)) as i32
            }
            DataEncoding::TwosComplement => (value as i16) as i32,
            DataEncoding::Unsigned | DataEncoding::Lmc => {
                value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
            }
        };

        self.set_acc(value);
    }

    // Plus and minus latch the flags, like SAP-1's flags register; loads leave them alone.
    pub(super) fn set_flags(&mut self, carry: bool) {
        if self.instruction_set.format.flags {
            self.cpu.carry = carry;
            self.cpu.zero = self.cpu.acc == 0;
        }
    }

    pub(super) fn address(&self, address: i32) -> u16 {
        let cells = self.instruction_set.format.cells().max(1) as i32;

        address.rem_euclid(cells) as u16
    }

    pub(super) fn normalize_pc(&mut self) {
        self.cpu.pc = self.address(self.cpu.pc as i32);
    }

    // A word from anywhere but the memory, by a step or by hand: no cell holds it.
    pub(super) fn set_data_bus(&mut self, value: i32) {
        let values = self.instruction_set.format.bus_values();

        self.cpu.mbr = value.clamp(*values.start(), *values.end());
        self.bus_cell = None;
    }

    // What the memory cell holds, unless the format fixes it.
    pub fn read(&self, address: usize) -> i32 {
        match self.instruction_set.format.fixed() {
            Some((cell, word)) if cell == address => word,
            _ => self.memory.read(address),
        }
    }

    // The cell's word on the data bus, and which cell it was.
    pub(super) fn memory_to_data_bus(&mut self, address: u16) {
        let value = self.read(address as usize);
        let value = match self.instruction_set.format.data_encoding {
            DataEncoding::Unsigned => value.clamp(0, 0xffff),
            DataEncoding::TwosComplement => (value as u16 as i16) as i32,
            DataEncoding::Lmc => value.clamp(-999, 999),
        };

        self.set_data_bus(value);
        self.bus_cell = Some(address);
    }

    pub(super) fn data_bus_to_ir(&mut self) {
        self.cpu.ir = self.cpu.mbr as u16;
        self.ir_cell = self.bus_cell;
    }

    pub(super) fn write_data_bus(&mut self) {
        let value = match self.instruction_set.format.data_encoding {
            DataEncoding::Unsigned => self.cpu.mbr,
            DataEncoding::TwosComplement => (self.cpu.mbr as i16 as u16) as i32,
            DataEncoding::Lmc => self.cpu.mbr.clamp(-999, 999),
        };

        let address = self.address(self.cpu.mar as i32);
        self.cpu.mar = address;

        let old = self.memory.read(address as usize);
        self.changes.push(Change::Cell(address as usize, old, value));
        self.memory.write(address as usize, value);
    }

    pub fn print(&mut self, text: &str) {
        self.output.push_str(text);
        self.changes.push(Change::Printed(text.to_string()));

        if self.output.len() > OUTPUT_LIMIT {
            self.changes.push(Change::Output(self.output.clone()));
            self.output.drain(..OUTPUT_LIMIT / 2);
        }
    }

    // The micro steps the control unit is working through.
    pub fn steps(&self) -> &[MicroOp] {
        if self.executing {
            let (code, operand) = self.instruction_set.split(self.cpu.ir as i32);

            self.instruction_set.steps_for(code, operand)
        } else {
            &self.instruction_set.fetch
        }
    }

    // Running off the end of a micro program ends the instruction.
    fn micro(&mut self) {
        let op = self
            .steps()
            .get(self.mc)
            .copied()
            .unwrap_or(MicroOp::McZero);

        let executing = self.executing;

        self.waiting = false;
        self.last_op = Some(op);

        execute(self, op);

        // A fetch that halts, or ends without ins->mc, ran no instruction.
        self.finished = executing && (self.halted || !self.executing);

        if !self.waiting && !matches!(op, MicroOp::InsToMc | MicroOp::McZero) {
            self.mc += 1;
        }
    }

    pub fn micro_step(&mut self) {
        if self.halted {
            return;
        }

        let undo = self.save();
        self.previous = self.cpu;
        self.micro();
        self.keep(undo);
    }

    // A micro step fired by hand; it does not move the control unit on.
    pub fn manual(&mut self, op: MicroOp) {
        let mut undo = self.save();
        undo.by_hand = true;
        self.previous = self.cpu;
        self.last_op = Some(op);

        execute(self, op);

        if let Some(steps) = &mut self.recording {
            steps.push(op);
            undo.recorded = true;
        }

        self.keep(undo);
    }

    // Finishes the current instruction, from wherever the micro steps are.
    pub fn step(&mut self) {
        if self.halted {
            return;
        }

        let undo = self.save();
        self.previous = self.cpu;

        let ended = (0..MICRO_LIMIT).any(|_| {
            self.micro();

            self.halted || self.waiting || (!self.executing && self.mc == 0)
        });

        if !ended {
            self.print("error: the instruction never ends\n");
            self.halted = true;
            self.finished = self.executing;
        }

        self.keep(undo);
    }

    // Returns true when it stopped on a breakpoint, or on an instruction that left the program
    // counter where it was if the format says so.
    pub fn run_steps(&mut self, steps: usize) -> bool {
        for _ in 0..steps {
            if self.halted || self.waiting {
                break;
            }

            let pc = self.cpu.pc;

            self.step();

            let stays = self.instruction_set.format.stop_when_pc_stays && self.cpu.pc == pc;
            // Before the instruction in the cell runs, also when the fetch moves the PC first.
            let breakpoint = !self.breakpoints.is_empty()
                && self
                    .next_fetch()
                    .is_some_and(|cell| self.breakpoints.contains(&cell));

            // Checked after the step, so running from a breakpoint moves past it.
            if !self.halted && !self.waiting && (stays || breakpoint) {
                return true;
            }
        }

        false
    }

    // Runs to a halt, to `limit` instructions or to an IN with no input left. `done` sees every
    // step that finished, with the cell its fetch read and the word that cell had before it ran;
    // no cell for a fetch that halted first.
    pub fn run(
        &mut self,
        limit: usize,
        mut done: impl FnMut(&mut Self, Option<(u16, i32)>),
    ) -> Stop {
        for _ in 0..limit {
            let read = self.next_fetch().map(|cell| (cell, self.word_at(cell)));
            let stopped = self.run_steps(1);

            if self.waiting {
                return Stop::NoInput;
            }

            done(self, read);

            if self.halted || stopped {
                return Stop::Halted;
            }
        }

        Stop::StepLimit
    }

    // The cell whose word the fetch puts in the instruction register: what the ram->db before
    // its db->ins reads, from the address bus that pc->ab, ab:=last or the machine left there.
    // A read that has run gives the cell it read, wherever the address bus went after it.
    // Counted from where the fetch is now, so once this fetch's db->ins has run it is the cell
    // that loaded. While an instruction runs it is the cell the fetch after it reads, from where
    // its pc++ or ins->pc leaves the PC. None when the fetch halts first, past the last cell
    // under Halt or on stop. A cell no step tells, as after a jump that tests the accumulator
    // or a flag, gives the PC, as nothing short of running it tells more.
    pub fn next_fetch(&self) -> Option<u16> {
        let pc = self.address(self.cpu.pc as i32);
        let cell = |cell: Option<u16>| cell.map_or(pc, |cell| self.address(cell as i32));

        // The cell a word in hand was read from, also when it holds another word by now, else
        // the PC, as for a word typed on the data bus.
        self.fetched().map(|fetched| match fetched {
            Fetched::Cell(cell) => cell,
            Fetched::Bus => cell(self.bus_cell),
            Fetched::Ir => cell(self.ir_cell),
        })
    }

    // What next_fetch counts its way to: a cell still to be read, or the word this fetch
    // already has on the data bus or in the instruction register.
    fn fetched(&self) -> Option<Fetched> {
        let fetch = &self.instruction_set.fetch;
        let format = self.instruction_set.format;
        let halts = format.pc_overflow == PcOverflow::Halt;
        let pc = self.address(self.cpu.pc as i32);
        let at_pc = Fetched::Cell(pc);
        let mut ahead = Ahead {
            next: Some(pc),
            past_end: self.past_end,
            ab: Some(self.address(self.cpu.mar as i32)),
            bus: Some(Fetched::Bus),
            last: self.address(-1),
        };

        // As the executor halts on them.
        let halted = |op: MicroOp, ahead: &Ahead| {
            op == MicroOp::Stop
                || ahead.past_end
                    && halts
                    && matches!(
                        op,
                        MicroOp::PcToAb | MicroOp::PcToDb | MicroOp::ReturnToDb | MicroOp::McZero
                    )
        };

        // The rest of a running instruction first, to its mc:=0, for where it leaves the PC.
        if self.executing {
            let rest = self.steps().get(self.mc..).unwrap_or_default();
            // The operand ins->pc and ins->ab take, until a db->ins changes it.
            let mut operand = Some(self.address(self.instruction_set.split(self.cpu.ir as i32).1));

            for &op in rest.iter().chain(&[MicroOp::McZero]) {
                if halted(op, &ahead) {
                    return None;
                }

                match op {
                    MicroOp::McZero => break,
                    MicroOp::InsToPc => (ahead.next, ahead.past_end) = (operand, false),
                    MicroOp::InsToAb => ahead.ab = operand,
                    MicroOp::DbToIns => operand = None,
                    // Hands over to the instruction register's steps again.
                    MicroOp::InsToMc => return Some(at_pc),
                    op => ahead.pass(op, format.pc_overflow),
                }
            }

            // mc:=0 ends the instruction without halting, so the fetch starts afresh.
            ahead.past_end = false;
        }

        // The steps of this fetch that have run; none while an instruction runs.
        let done = if self.executing {
            &[][..]
        } else {
            &fetch[..self.mc.min(fetch.len())]
        };

        // The instruction register's word once this fetch's db->ins has run, and the data bus
        // word. Not what the address bus points at: it may have moved since the read, and the
        // cell or the bus may have been edited.
        let loaded = done.contains(&MicroOp::DbToIns).then_some(Fetched::Ir);

        for &op in &fetch[done.len()..] {
            if halted(op, &ahead) {
                return None;
            }

            match op {
                MicroOp::DbToIns => return Some(ahead.bus.unwrap_or(at_pc)),
                MicroOp::InsToMc | MicroOp::McZero => return Some(loaded.unwrap_or(at_pc)),
                op => ahead.pass(op, format.pc_overflow),
            }
        }

        // Running off the end is mc:=0.
        (!(ahead.past_end && halts)).then_some(loaded.unwrap_or(at_pc))
    }

    // The cell the memory follows: the one next_fetch names, else the PC.
    pub fn next_cell(&self) -> u16 {
        self.next_fetch()
            .unwrap_or_else(|| self.address(self.cpu.pc as i32))
    }

    // The word a fetch of the cell puts in the instruction register.
    pub fn word_at(&self, cell: u16) -> i32 {
        self.instruction_set.format.fetched(self.read(cell as usize))
    }

    // The word the next fetch puts in the instruction register: the one it already has on the
    // data bus or in the instruction register, which may be typed there or have left a cell
    // edited since, else the cell's.
    pub fn next_word(&self) -> i32 {
        match self.fetched() {
            Some(Fetched::Bus) => self.cpu.mbr as u16 as i32,
            Some(Fetched::Ir) => self.cpu.ir as i32,
            Some(Fetched::Cell(cell)) => self.word_at(cell),
            None => self.word_at(self.next_cell()),
        }
    }

    // The cell the memory marks as next: next_cell while it holds the word Next shows, none
    // once a word typed on the data bus or a cell edited after its read sets them apart.
    pub fn next_marked(&self) -> Option<u16> {
        let cell = self.next_cell();

        (self.word_at(cell) == self.next_word()).then_some(cell)
    }

    // The word whose micro steps come after the fetch: the instruction register once db->ins has
    // filled it, as a fetch that moves the PC after its read has the PC past it by then.
    pub fn upcoming_word(&self) -> i32 {
        let done = &self.instruction_set.fetch[..self.mc.min(self.instruction_set.fetch.len())];

        if self.executing || done.contains(&MicroOp::DbToIns) {
            self.cpu.ir as i32
        } else {
            self.next_word()
        }
    }

    pub fn current_instruction(&self) -> String {
        self.describe(self.next_word())
    }

    // What the word does as an instruction: "ACC = ACC + mem[0A]".
    pub fn effect(&self, raw: i32) -> String {
        let set = &self.instruction_set;
        let (code, operand) = set.split(raw);

        effect::effect(set, set.steps_for(code, operand), Some(operand))
    }

    // As a line of a program: "ADD 0A", or "HALT" where the operand does nothing.
    pub fn instruction(&self, raw: i32) -> String {
        let set = &self.instruction_set;
        let (code, operand) = set.split(raw);
        let mnemonic = set.mnemonic_for(code, operand);

        if set.uses_operand(code, operand) {
            format!("{mnemonic} {}", set.format.operand_text(operand))
        } else {
            mnemonic
        }
    }

    pub fn describe(&self, raw: i32) -> String {
        let set = &self.instruction_set;
        let (code, operand) = set.split(raw);
        let operand = set.format.operand_text(operand);

        format!(
            "{}.{operand}  {} {operand}",
            set.format.code_text(code),
            set.mnemonic_for(code, set.split(raw).1)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::Program;

    fn word(opcode: i32, operand: i32) -> i32 {
        (opcode << 8) | operand
    }

    fn machine_with(program: &[i32]) -> Machine {
        let mut machine = Machine::new();
        machine.memory.load(program);
        machine
    }

    #[test]
    fn program_counter_wraps_instead_of_overflowing() {
        let mut machine = Machine::new();
        machine.cpu.pc = u16::MAX;

        machine.step();

        assert_eq!(machine.cpu.pc, 0);
    }

    #[test]
    fn program_counter_stays_inside_the_cells_of_its_mode() {
        let mut machine = Machine::new();
        machine.cpu.pc = 255;

        machine.step();

        assert_eq!(machine.cpu.pc, 0);

        machine.instruction_set = InstructionSet::johnny();
        machine.cpu.pc = 999;

        machine.step();

        assert_eq!(machine.cpu.pc, 999);
    }

    #[test]
    fn explicit_addresses_are_reduced_to_the_formats_cells() {
        let mut machine = machine_with(&[word(7, 50)]);
        machine.instruction_set.format.cells = Some(10);
        machine.memory.write(50, word(255, 0));

        machine.step();

        assert_eq!(machine.cpu.pc, 0);
        assert!(!machine.halted);
    }

    #[test]
    fn invalid_program_counters_are_reduced_before_fetching() {
        let mut machine = Machine::new();
        machine.instruction_set.format.cells = Some(10);
        machine.memory.write(5, word(255, 0));
        machine.cpu.pc = u16::MAX;

        machine.step();

        assert!(machine.halted);
        assert_eq!(machine.cpu.pc, 5);
    }

    #[test]
    fn accumulator_stays_clamped_on_multiply() {
        let mut program = vec![word(1, 10), word(5, 255), word(5, 255)];
        program.resize(11, 0);
        program[10] = 200;

        let mut machine = machine_with(&program);

        machine.run_steps(3);

        assert_eq!(machine.cpu.acc, ACC_MAX);
    }

    #[test]
    fn subtract_does_not_go_below_zero() {
        let mut machine = machine_with(&[word(4, 10)]);
        machine.memory.write(10, 10);
        machine.set_acc(5);

        machine.step();

        assert_eq!(machine.cpu.acc, 0);
    }

    #[test]
    fn store_and_load_move_through_the_buffer_register() {
        let mut machine = machine_with(&[word(1, 10), word(2, 100), word(1, 100), word(255, 0)]);
        machine.memory.write(10, 42);

        machine.run_steps(3);

        assert_eq!(machine.memory.read(100), 42);
        assert_eq!(machine.cpu.mbr, 42);
        assert_eq!(machine.cpu.mar, 100);
        assert_eq!(machine.cpu.acc, 42);

        machine.step();

        assert!(machine.halted);
    }

    #[test]
    fn division_by_zero_halts_with_a_message() {
        let mut machine = machine_with(&[word(6, 0)]);

        machine.step();

        assert!(machine.halted);
        assert!(machine.output.contains("division by zero"));
    }

    #[test]
    fn run_steps_stops_at_halt() {
        let mut machine = machine_with(&[word(1, 10), word(255, 0), word(3, 10)]);
        machine.memory.write(10, 1);

        machine.run_steps(100);

        assert!(machine.halted);
        assert_eq!(machine.cpu.acc, 1);
        assert_eq!(machine.cpu.pc, 1);
    }

    #[test]
    fn reset_keeps_memory_and_returns_to_entry_point() {
        let mut machine = machine_with(&[word(1, 10), word(255, 0)]);
        machine.memory.write(10, 5);
        machine.entry_point = 0;

        machine.run_steps(8);
        machine.reset();

        assert!(!machine.halted);
        assert_eq!(machine.cpu.pc, 0);
        assert_eq!(machine.cpu.acc, 0);
        assert_eq!(machine.memory.read(0), word(1, 10));
    }

    #[test]
    fn countdown_asset_runs_to_completion() {
        let raw = std::fs::read_to_string("assets/countdown.json").unwrap();
        let program: Program = serde_json::from_str(&raw).unwrap();

        let mut machine = Machine::new();
        program.apply(&mut machine);
        machine.run_steps(1000);

        assert!(machine.halted);
        assert_eq!(machine.output, "5\n4\n3\n2\n1\n");
    }

    #[test]
    fn out_of_range_memory_access_is_ignored() {
        let mut machine = Machine::new();

        machine.memory.write(MEMORY_SIZE_FOR_TESTS, 7);

        assert_eq!(machine.memory.read(MEMORY_SIZE_FOR_TESTS), 0);
    }

    #[test]
    fn add_and_subtract_use_values_from_memory() {
        let mut machine = machine_with(&[word(1, 10), word(3, 11), word(4, 10)]);
        machine.memory.write(10, 7);
        machine.memory.write(11, 2);

        machine.run_steps(3);

        assert_eq!(machine.cpu.acc, 2);
        assert_eq!(machine.cpu.mar, 10);
        assert_eq!(machine.cpu.mbr, 7);
    }

    #[test]
    fn inc_and_dec_modify_memory_with_clamping() {
        let mut machine = machine_with(&[word(11, 10), word(12, 11)]);
        machine.memory.write(10, ACC_MAX);
        machine.memory.write(11, 0);

        machine.run_steps(2);

        assert_eq!(machine.memory.read(10), ACC_MAX);
        assert_eq!(machine.memory.read(11), 0);
    }

    #[test]
    fn null_sets_memory_to_zero() {
        let mut machine = machine_with(&[word(13, 10)]);
        machine.memory.write(10, 123);

        machine.step();

        assert_eq!(machine.memory.read(10), 0);
    }

    #[test]
    fn tst_skips_the_next_instruction_when_memory_is_zero() {
        let mut machine = machine_with(&[word(14, 10), word(3, 11), word(255, 0)]);
        machine.memory.write(11, 7);

        machine.run_steps(2);

        assert_eq!(machine.cpu.acc, 0);
        assert!(machine.halted);
        assert_eq!(machine.cpu.pc, 2);
    }

    #[test]
    fn input_waits_then_resumes_when_a_value_arrives() {
        let mut machine = machine_with(&[word(9, 0), word(10, 0), word(255, 0)]);

        machine.run_steps(10);

        assert!(machine.waiting);
        assert_eq!(machine.cpu.pc, 0);

        machine.push_input(7);
        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.output, "7\n");
    }

    #[test]
    fn output_is_capped() {
        let mut machine = machine_with(&[word(10, 0), word(7, 0)]);

        machine.run_steps(OUTPUT_LIMIT * 2);

        assert!(machine.output.len() <= OUTPUT_LIMIT);
    }

    #[test]
    fn run_stops_on_a_breakpoint_and_continues_past_it() {
        let mut machine = Machine::new();
        machine.breakpoints.insert(2);

        assert!(machine.run_steps(10));
        assert_eq!(machine.cpu.pc, 2);

        assert!(!machine.run_steps(10));
        assert_eq!(machine.cpu.pc, 12);
    }

    #[test]
    fn saved_program_carries_its_instruction_set() {
        let mut machine = machine_with(&[word(1, 10), word(255, 0)]);
        machine.instruction_set.name = "Custom".to_string();
        machine.instruction_set.definitions[1].code = 77;
        machine.breakpoints.insert(1);

        let path = crate::utilities::temp_path("roundtrip.json");
        Program::from_machine("roundtrip".to_string(), &machine)
            .save(&path)
            .unwrap();
        let program = Program::load(&path, &machine.instruction_set).unwrap();
        std::fs::remove_file(&path).unwrap();

        let mut loaded = Machine::new();
        loaded.breakpoints.insert(5);
        program.apply(&mut loaded);

        assert_eq!(program.name, "roundtrip");
        assert_eq!(loaded.memory.read(0), word(1, 10));
        assert_eq!(loaded.instruction_set.name, "Custom");
        assert_eq!(loaded.instruction_set.definitions[1].code, 77);
        assert!(loaded.breakpoints.is_empty());
    }

    #[test]
    fn micro_steps_walk_through_fetch_and_execute() {
        let mut machine = machine_with(&[word(1, 10)]);
        machine.memory.write(10, 42);

        for _ in 0..instructions::FETCH.len() {
            machine.micro_step();
        }

        assert!(machine.executing);
        assert_eq!(machine.cpu.ir as i32, word(1, 10));
        assert_eq!(machine.cpu.acc, 0);

        machine.step();

        assert!(!machine.executing);
        assert_eq!(machine.cpu.acc, 42);
        assert_eq!(machine.cpu.pc, 1);
    }

    #[test]
    fn recorded_micro_steps_run_as_an_instruction() {
        let mut machine = machine_with(&[word(77, 10)]);
        machine.memory.write(10, 5);
        machine.recording = Some(Vec::new());

        for op in [
            MicroOp::InsToAb,
            MicroOp::RamToDb,
            MicroOp::DbToAcc,
            MicroOp::Plus,
            MicroOp::PcInc,
        ] {
            machine.manual(op);
        }

        let micro = machine.recording.take().unwrap();
        machine.instruction_set.definitions.push(Definition {
            code: 77,
            operand: None,
            operand_mask: None,
            mnemonic: "DBL".to_string(),
            opcode: Opcode::Custom,
            micro,
        });

        machine.reset();
        machine.step();

        assert_eq!(machine.cpu.acc, 10);
        assert_eq!(machine.cpu.pc, 1);
    }

    #[test]
    fn micro_program_that_never_ends_halts() {
        let mut machine = machine_with(&[word(77, 0)]);
        machine.instruction_set.definitions.push(Definition {
            code: 77,
            opcode: Opcode::Custom,
            micro: vec![MicroOp::InsToMc],
            ..Default::default()
        });

        machine.step();

        assert!(machine.halted);
    }

    #[test]
    fn instruction_sets_saved_before_micro_steps_still_load() {
        let old = r#"{"name":"Old","definitions":[{"code":1,"mnemonic":"LOAD","opcode":"Load"}]}"#;
        let set: InstructionSet = serde_json::from_str(old).unwrap();

        assert_eq!(set.steps_for(1, 0), Opcode::Load.micro());
    }

    #[test]
    fn johnny_program_file_runs_with_decimal_words() {
        let program = Program::from_ram("sum", include_str!("../../assets/sum.ram")).unwrap();

        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::johnny();
        program.apply(&mut machine);
        machine.run_steps(100);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(12), 12);
        assert_eq!(machine.describe(4012), "04.012  SAVE 012");
        assert!(
            program
                .to_ram()
                .starts_with("1010\r\n2011\r\n4012\r\n10000\r\n")
        );
        assert_eq!(program.to_ram().lines().count(), 1000);
    }

    #[test]
    fn the_johnny_set_saved_as_microcode_runs_a_program_like_the_preset() {
        let path = crate::utilities::temp_path("johnny-saved.mc");
        InstructionSet::johnny().save(&path).unwrap();
        let microcode = InstructionSet::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        let program = Program::from_ram("sum", include_str!("../../assets/sum.ram")).unwrap();
        let run = |set: InstructionSet| {
            let mut machine = Machine::new();
            machine.instruction_set = set;
            program.apply(&mut machine);
            machine.run_steps(100);

            let cpu = machine.cpu;

            (machine.halted, cpu.acc, cpu.pc, cpu.ir, machine.memory.data().to_vec())
        };

        assert_ne!(microcode, InstructionSet::johnny());
        assert_eq!(run(microcode), run(InstructionSet::johnny()));
    }

    // The standard machine with `program` and a fetch of its own.
    fn fetching(fetch: &[MicroOp], program: &[i32]) -> Machine {
        let mut machine = machine_with(program);
        machine.instruction_set.fetch = fetch.to_vec();

        machine
    }

    #[test]
    fn a_fetch_without_ins_mc_only_ever_fetches() {
        use MicroOp::*;

        // OUT, then HALT, neither of which ever runs.
        let mut machine = fetching(&[PcToAb, RamToDb, DbToIns, PcInc], &[word(10, 0), word(255, 0)]);
        machine.step();

        assert_eq!(machine.steps(), [PcToAb, RamToDb, DbToIns, PcInc]);
        assert_eq!((machine.cpu.pc, machine.cpu.ir), (1, 0x0a00));
        assert_eq!((machine.executing, machine.mc), (false, 0));
        assert!(matches!(machine.run(50, |_, _| {}), super::Stop::StepLimit));
        assert!(!machine.halted && machine.output.is_empty());

        while machine.back() {}

        assert_eq!((machine.cpu.pc, machine.cpu.ir), (0, 0));
    }

    #[test]
    fn a_one_step_fetch_neither_hangs_nor_reads_memory() {
        use MicroOp::*;

        // The instruction register stays 0, NOP, so each step only moves the PC on.
        let mut machine = fetching(&[InsToMc], &[word(255, 0)]);
        machine.step();

        assert_eq!((machine.cpu.pc, machine.halted), (1, false));
        assert!(matches!(machine.run(10, |_, _| {}), super::Stop::StepLimit));
        assert_eq!(machine.cpu.pc, 11);

        while machine.back() {}

        assert_eq!(machine.cpu.pc, 0);

        // mc:=0 alone, or no step at all, ends every step before it does anything.
        for fetch in [&[McZero][..], &[][..]] {
            let mut machine = fetching(fetch, &[word(255, 0)]);
            machine.step();

            assert!(matches!(machine.run(10, |_, _| {}), super::Stop::StepLimit));
            assert_eq!((machine.cpu.pc, machine.halted), (0, false));
            assert!(!machine.can_go_back());
        }
    }

    #[test]
    fn a_fetch_that_stops_halts_and_back_undoes_it() {
        use MicroOp::*;

        let mut machine = fetching(&[PcToAb, RamToDb, DbToIns, Stop, InsToMc], &[word(10, 0)]);
        machine.step();

        assert!(machine.halted);
        assert_eq!((machine.mc, machine.executing, machine.cpu.ir), (4, false, 0x0a00));
        assert!(matches!(machine.run(10, |_, _| {}), super::Stop::Halted));
        assert!(machine.back());
        assert!(!machine.halted);
        assert_eq!((machine.mc, machine.cpu.ir), (0, 0));

        machine.micro_step();

        assert_eq!(machine.mc, 1);
    }

    #[test]
    fn a_microcode_file_with_its_own_fetch_runs_with_it() {
        let mut lines = vec!["0"; 200];

        // pc++ is in the fetch, and TAKE, ADD, SAVE and HLT leave it out.
        for (start, ids) in [
            (0, &["8", "2", "3", "9", "5"][..]),
            (10, &["4", "2", "18", "7"][..]),
            (20, &["4", "2", "13", "7"][..]),
            (40, &["4", "15", "1", "7"][..]),
            (100, &["19", "7"][..]),
        ] {
            lines[start..start + ids.len()].copy_from_slice(ids);
        }

        let set = InstructionSet::from_mc("own", &lines.join("\r\n")).unwrap();
        let program = Program::from_ram("sum", include_str!("../../assets/sum.ram")).unwrap();

        let mut machine = Machine::new();
        machine.instruction_set = set;
        program.apply(&mut machine);
        machine.run_steps(100);

        // HLT ran at 3, but the fetch had already moved the PC on.
        assert!(machine.halted);
        assert_eq!((machine.memory.read(12), machine.cpu.pc), (12, 4));
    }

    #[test]
    fn a_saved_program_carries_the_fetch_of_its_set() {
        let mut machine = machine_with(&[word(1, 10)]);
        machine.instruction_set.fetch.insert(0, MicroOp::AccInc);

        let path = crate::utilities::temp_path("fetch.json");
        Program::from_machine("fetch".to_string(), &machine)
            .save(&path)
            .unwrap();
        let program = Program::load(&path, &InstructionSet::default());
        std::fs::remove_file(&path).unwrap();

        let set = program.unwrap().instruction_set.unwrap();

        assert_eq!(set.fetch, machine.instruction_set.fetch);
    }

    #[test]
    fn johnny_microcode_file_becomes_an_instruction_set() {
        let mut lines = vec!["0".to_string(); 200];

        for (line, id) in [(0, 8), (1, 2), (2, 3), (3, 5)] {
            lines[line] = id.to_string();
        }

        for (line, id) in [(10, 4), (11, 2), (12, 18), (13, 9), (14, 7)] {
            lines[line] = id.to_string();
        }

        lines.extend(["FETCH".to_string(), "TAKE".to_string()]);

        let set = InstructionSet::from_mc("mine", &lines.join("\r\n")).unwrap();

        assert_eq!(set.format, Format::johnny());
        assert_eq!(set.mnemonic_for(1, 0), "TAKE");
        assert_eq!(set.steps_for(1, 0), Opcode::Load.micro());
        assert!(set.find(2).is_none());
    }

    #[test]
    fn a_custom_format_runs_its_own_words() {
        // Octal words: one digit of code, then three of operand.
        let set: InstructionSet = serde_json::from_str(
            r#"{"name":"Octal","format":{"radix":8,"code_digits":1,"operand_digits":3},
                "definitions":[{"code":1,"mnemonic":"LOAD","opcode":"Load"},
                {"code":2,"mnemonic":"ADD","opcode":"Add"},
                {"code":3,"mnemonic":"STORE","opcode":"Store"},
                {"code":4,"mnemonic":"OUT","opcode":"Output"},
                {"code":7,"mnemonic":"HALT","opcode":"Halt"}]}"#,
        )
        .unwrap();
        let octal = |code: i32, operand: i32| code * 0o1000 + operand;

        set.check().unwrap();

        let mut machine = machine_with(&[
            octal(1, 0o100),
            octal(2, 0o101),
            octal(3, 0o102),
            octal(4, 0),
            octal(7, 0),
        ]);
        machine.instruction_set = set;
        machine.memory.write(0o100, 5);
        machine.memory.write(0o101, 7);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(0o102), 12);
        assert_eq!(machine.output, "12\n");
        assert_eq!(machine.instruction_set.limits(), (7, 0o777, 0o7777));
        assert_eq!(machine.instruction_set.format.cells(), 512);
        assert_eq!(machine.describe(octal(3, 0o102)), "3.102  STORE 102");
    }

    #[test]
    fn a_signed_accumulator_clamps_at_its_negative_minimum() {
        let mut machine = machine_with(&[word(4, 10), word(4, 10), word(10, 0), word(255, 0)]);
        machine.instruction_set.format.acc_min = -10;
        machine.memory.write(10, 7);

        machine.step();

        assert_eq!(machine.cpu.acc, -7);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.cpu.acc, -10);
        assert_eq!(machine.output, "-10\n");
    }

    #[test]
    fn past_the_last_cell_the_program_counter_does_what_the_format_says() {
        for (overflow, pc, halted) in [
            (PcOverflow::Wrap, 0, false),
            (PcOverflow::Stay, 15, false),
            (PcOverflow::Halt, 15, true),
        ] {
            let mut machine = Machine::new();
            machine.instruction_set.format.cells = Some(16);
            machine.instruction_set.format.pc_overflow = overflow;
            machine.cpu.pc = 15;

            machine.step();

            assert_eq!((machine.cpu.pc, machine.halted), (pc, halted), "{overflow:?}");
        }
    }

    // A machine with `cell` in its last cell, the PC on it, and Halt past the end.
    fn last_cell(set: InstructionSet, cell: i32) -> Machine {
        let mut machine = Machine::new();
        machine.instruction_set = set;
        machine.instruction_set.format.pc_overflow = PcOverflow::Halt;
        let last = machine.instruction_set.format.cells() - 1;
        machine.memory.write(last, cell);
        machine.cpu.pc = last as u16;
        machine
    }

    #[test]
    fn past_the_last_cell_the_pc_names_no_cell() {
        use MicroOp::*;

        let custom = |code, name: &str, micro| Definition {
            code,
            mnemonic: name.to_string(),
            opcode: Opcode::Custom,
            micro,
            ..Default::default()
        };

        // MARIE's JnS 010 in FFF has no return address; 011 prints, 012 is JumpI 010.
        let mut machine = last_cell(InstructionSet::marie(), 0x0010);
        machine.memory.write(0x011, 0x6000);
        machine.memory.write(0x012, 0xC010);

        assert!(matches!(machine.run(20, |_, _| {}), super::Stop::Halted));
        assert!(machine.output.is_empty());

        // A fetch that moves the PC on first runs OUT in the last cell once.
        let mut machine = last_cell(InstructionSet::default(), 0x0A00);
        machine.instruction_set.fetch = vec![PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        machine.instruction_set.definitions.retain(|definition| definition.code != 10);
        machine.instruction_set.definitions.push(custom(10, "OUT", vec![Output, McZero]));
        machine.cpu.pc = 254;
        machine.run(5, |_, _| {});

        assert_eq!((machine.halted, machine.output.as_str()), (true, "0\n"));

        // A two-word instruction in the last cell has no next word.
        let mut machine = last_cell(InstructionSet::default(), 0x7700);
        let steps = vec![PcInc, PcToAb, RamToDb, DbToOut, PcInc, McZero];
        machine.instruction_set.definitions.push(custom(0x77, "PRN", steps));
        machine.step();

        assert_eq!((machine.halted, machine.output.as_str()), (true, ""));
    }

    #[test]
    fn a_jump_taken_in_the_last_cell_jumps_where_the_format_halts_past_it() {
        let standard = InstructionSet::default();
        let (lmc, sap1) = (InstructionSet::lmc(), InstructionSet::sap1());
        let none = (false, false);

        // The word in the last cell, the accumulator, carry and zero, then the PC and halted.
        for (set, cell, acc, flags, expected) in [
            (&standard, word(8, 0x10), 0, none, (0x10, false)),
            (&standard, word(8, 0x10), 1, none, (255, true)),
            (&standard, word(7, 0x10), 1, none, (0x10, false)),
            (&standard, word(0, 0), 0, none, (255, true)),
            (&lmc, 710, 0, none, (10, false)),
            (&lmc, 710, 1, none, (99, true)),
            (&lmc, 810, 0, none, (10, false)),
            (&lmc, 810, -1, none, (99, true)),
            (&lmc, 902, 5, none, (99, true)),
            (&sap1, 0x7a, 0, (true, false), (10, false)),
            (&sap1, 0x7a, 0, (false, true), (15, true)),
            (&sap1, 0x8a, 0, (false, true), (10, false)),
            (&sap1, 0x8a, 0, (true, false), (15, true)),
        ] {
            let mut machine = last_cell(set.clone(), cell);
            machine.set_acc(acc);
            (machine.cpu.carry, machine.cpu.zero) = flags;

            machine.step();

            assert_eq!((machine.cpu.pc, machine.halted), expected, "{} {cell}", set.name);
        }

        // A micro program without mc:=0 ends when it runs out.
        let mut machine = last_cell(standard.clone(), word(77, 0));
        machine.instruction_set.definitions.push(Definition {
            code: 77,
            opcode: Opcode::Custom,
            micro: vec![MicroOp::PcInc],
            ..Default::default()
        });

        machine.step();

        assert_eq!((machine.cpu.pc, machine.halted), (255, true));

        // The other ends of memory are as they were.
        for (overflow, expected) in [
            (PcOverflow::Wrap, (0, false)),
            (PcOverflow::Stay, (255, false)),
        ] {
            let mut machine = last_cell(standard.clone(), word(8, 0x10));
            machine.instruction_set.format.pc_overflow = overflow;
            machine.set_acc(1);

            machine.step();

            assert_eq!((machine.cpu.pc, machine.halted), expected, "{overflow:?}");
        }
    }

    #[test]
    fn run_halts_on_the_last_cell_after_an_instruction_that_moves_past_it() {
        let mut machine = last_cell(InstructionSet::default(), word(10, 0));

        let stop = machine.run(10, |_, _| {});

        assert!(matches!(stop, Stop::Halted) && machine.halted);
        assert_eq!((machine.cpu.pc, machine.output.as_str()), (255, "0\n"));
    }

    #[test]
    fn micro_steps_by_hand_halt_past_the_last_cell_only_where_the_instruction_ends() {
        for (acc, expected) in [(0, (0x10, false)), (1, (255, true))] {
            let mut machine = last_cell(InstructionSet::default(), word(8, 0x10));
            machine.set_acc(acc);

            for op in instructions::FETCH {
                machine.manual(op);
            }

            machine.manual(MicroOp::PcInc);

            assert_eq!((machine.cpu.pc, machine.halted), (255, false));

            machine.manual(MicroOp::InsToPcIfZero);
            machine.manual(MicroOp::McZero);

            assert_eq!((machine.cpu.pc, machine.halted), expected, "AC {acc}");
        }

        // Micro Step: the fetch, pc++, then mc:=0.
        let mut machine = last_cell(InstructionSet::default(), word(0, 0));

        for _ in 0..=instructions::FETCH.len() {
            machine.micro_step();

            assert!(!machine.halted);
        }

        machine.micro_step();

        assert_eq!((machine.cpu.pc, machine.halted), (255, true));
    }

    #[test]
    fn back_takes_the_pc_back_from_past_the_last_cell() {
        let mut machine = last_cell(InstructionSet::default(), word(0, 0));

        machine.step();
        machine.back();

        assert_eq!((machine.cpu.pc, machine.halted), (255, false));

        machine.step();

        assert_eq!((machine.cpu.pc, machine.halted), (255, true));

        // Back over pc++, then the end of the instruction: it did not run past the cell.
        let mut machine = last_cell(InstructionSet::default(), word(0, 0));

        for _ in 0..=instructions::FETCH.len() {
            machine.micro_step();
        }

        machine.back();
        machine.manual(MicroOp::McZero);

        assert!(!machine.halted);

        // A pc++ by hand changes nothing else, and Back still takes it back.
        let mut machine = last_cell(InstructionSet::default(), word(0, 0));
        machine.manual(MicroOp::PcInc);

        assert!(machine.back());

        machine.manual(MicroOp::McZero);

        assert!(!machine.halted);

        // Back over a jump that was taken, then not taken: it ran past the cell after all.
        let mut machine = last_cell(InstructionSet::default(), word(8, 0x10));

        for _ in 0..instructions::FETCH.len() + 2 {
            machine.micro_step();
        }

        assert_eq!(machine.cpu.pc, 0x10);

        machine.back();
        machine.edit_acc(1);
        machine.step();

        assert_eq!((machine.cpu.pc, machine.halted), (255, true));
    }

    #[test]
    fn reset_a_load_and_a_pc_edit_forget_the_pc_ran_past_the_last_cell() {
        let forgets: [fn(&mut Machine); 3] = [
            Machine::reset,
            |machine| machine.edit_pc(0),
            |machine| {
                Program {
                    name: "x".to_string(),
                    entry_point: 0,
                    memory: vec![0],
                    instruction_set: None,
                    source: None,
                }
                .apply(machine)
            },
        ];

        for (index, forget) in forgets.into_iter().enumerate() {
            let mut machine = last_cell(InstructionSet::default(), word(0, 0));

            for _ in 0..=instructions::FETCH.len() {
                machine.micro_step();
            }

            forget(&mut machine);
            machine.manual(MicroOp::McZero);

            assert!(!machine.halted, "{index}");
        }
    }

    #[test]
    fn an_unknown_code_is_skipped_or_halts() {
        for (unknown, pc, halted) in [(UnknownCode::Nop, 1, false), (UnknownCode::Halt, 0, true)] {
            let mut machine = machine_with(&[word(200, 0)]);
            machine.instruction_set.format.unknown_code = unknown;

            machine.step();

            assert_eq!((machine.cpu.pc, machine.halted), (pc, halted), "{unknown:?}");
        }
    }

    #[test]
    fn run_stops_on_an_instruction_that_keeps_the_program_counter_if_the_format_says_so() {
        let mut machine = machine_with(&[word(7, 0)]);

        assert!(!machine.run_steps(5));

        machine.instruction_set.format.stop_when_pc_stays = true;

        assert!(machine.run_steps(5));
        assert!(!machine.halted);
        assert_eq!(machine.cpu.pc, 0);
    }

    #[test]
    fn every_bundled_example_runs_on_its_machine() {
        use crate::program::EXAMPLES;

        let presets = InstructionSet::presets();

        // What each prints for its input, and a cell it leaves a result in.
        for (example, (preset, title, input, output, cell)) in EXAMPLES.iter().zip([
            (0, "Countdown", &[][..], "5\n4\n3\n2\n1\n", None),
            (0, "Fibonacci numbers", &[6], "0\n1\n1\n2\n3\n5\n", None),
            (1, "Sum of two cells", &[], "", Some((12, 12))),
            (1, "Multiply", &[], "", Some((12, 42))),
            (2, "Sum of two cells", &[], "", Some((6, 7))),
            (2, "Increment", &[], "", Some((5, 5))),
            (3, "Countdown", &[2], "2\n1\n0\n", None),
            (3, "Echo", &[42], "42\n", None),
            (3, "Add two numbers", &[12, 30], "42\n", None),
            (3, "Larger of two numbers", &[3, 8], "8\n", None),
            (3, "Multiply", &[6, 7], "42\n", None),
            (3, "Divide", &[17, 5], "3\n2\n", None),
            (4, "Sum from 1 to n", &[10], "55\n", None),
            (4, "Echo", &[42], "42\n", None),
            (4, "Subroutine", &[21], "42\n84\n", None),
            (4, "Negative numbers", &[], "-7\n-2\n-9\n", None),
            (5, "Digits of a number", &[], "4\n7\n2\n", None),
            (6, "Count up and down", &[], "0\n51\n102\n153\n204\n255\n255\n204\n153\n102\n51\n0\n", None),
            (6, "Multiply", &[], "42\n", None),
        ]) {
            let mut machine = Machine::new();
            example.program().apply(&mut machine);

            assert_eq!((example.preset, example.title), (preset, title));
            assert_eq!(machine.instruction_set, presets[preset], "{title}");

            for &value in input {
                machine.push_input(value);
            }

            machine.run_steps(500);

            assert!(machine.halted, "{title} did not halt");
            assert_eq!(machine.output, output, "{title}");

            if let Some((cell, value)) = cell {
                assert_eq!(machine.memory.read(cell), value, "{title}");
            }
        }
    }

    #[test]
    fn lmc_branches_on_zero_and_nonnegative_accumulator() {
        for (word, acc, expected_pc) in [
            (704, 0, 4),
            (704, 1, 1),
            (804, -1, 1),
            (804, 0, 4),
            (804, 1, 4),
        ] {
            let mut machine = machine_with(&[word]);
            machine.instruction_set = InstructionSet::lmc();
            machine.set_acc(acc);

            machine.step();

            assert_eq!(machine.cpu.pc, expected_pc, "word {word}, AC {acc}");
        }
    }

    #[test]
    fn lmc_input_and_output_use_the_fixed_instruction_operands() {
        let mut machine = machine_with(&[901, 902, 0]);
        machine.instruction_set = InstructionSet::lmc();
        machine.push_input(321);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.output, "321\n");

        let mut invalid = machine_with(&[903]);
        invalid.instruction_set = InstructionSet::lmc();
        invalid.step();

        assert!(!invalid.halted);
        assert_eq!(invalid.cpu.pc, 1);
    }

    #[test]
    fn lmc_stores_and_loads_signed_values() {
        let mut machine = machine_with(&[310, 510, 902, 0]);
        machine.instruction_set = InstructionSet::lmc();
        machine.set_acc(-1);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(10), -1);
        assert_eq!(machine.cpu.acc, -1);
        assert_eq!(machine.output, "-1\n");
    }

    #[test]
    fn lmc_addition_uses_a_negative_value_loaded_from_memory() {
        let mut machine = machine_with(&[510, 211, 312, 512, 111, 902, 0]);
        machine.instruction_set = InstructionSet::lmc();
        machine.memory.write(10, 0);
        machine.memory.write(11, 1);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(12), -1);
        assert_eq!(machine.cpu.acc, 0);
        assert_eq!(machine.output, "0\n");
    }

    #[test]
    fn lmc_brp_treats_a_reloaded_negative_value_as_negative() {
        let mut machine = machine_with(&[510, 211, 312, 512, 807]);
        machine.instruction_set = InstructionSet::lmc();
        machine.memory.write(10, 0);
        machine.memory.write(11, 1);

        machine.run_steps(4);
        machine.step();

        assert_eq!(machine.memory.read(12), -1);
        assert_eq!(machine.cpu.acc, -1);
        assert_eq!(machine.cpu.pc, 5);
    }

    #[test]
    fn marie_skipcond_checks_less_zero_equal_zero_and_greater_zero() {
        for (acc, condition, should_skip) in [
            (-1, 0x000, true),
            (0, 0x000, false),
            (0, 0x400, true),
            (1, 0x400, false),
            (1, 0x800, true),
            (0, 0x800, false),
        ] {
            let mut machine = machine_with(&[0x8000 + condition]);
            machine.instruction_set = InstructionSet::marie();
            machine.set_acc(acc);

            machine.step();

            assert_eq!(machine.cpu.pc, if should_skip { 2 } else { 1 });
        }
    }

    #[test]
    fn marie_skipcond_ignores_the_low_ten_operand_bits() {
        let mut machine = machine_with(&[0x8401]);
        machine.instruction_set = InstructionSet::marie();

        machine.step();

        assert_eq!(machine.cpu.pc, 2);
        assert_eq!(machine.instruction_set.mnemonic_for(8, 0x401), "Skipcond =0");
    }

    #[test]
    fn marie_indirect_addresses_are_reduced_to_twelve_bits_and_cells() {
        let mut machine = machine_with(&[0xe010]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(0x010, 0x1014);
        machine.set_acc(42);

        machine.step();

        assert_eq!(machine.memory.read(0x014), 42);
        assert_eq!(machine.memory.read(0x1014), 0);

        let mut jump = machine_with(&[0xc010]);
        jump.instruction_set = InstructionSet::marie();
        jump.memory.write(0x010, 0x1014);

        jump.step();

        assert_eq!(jump.cpu.pc, 0x014);
    }

    #[test]
    fn marie_negative_indirect_jump_addresses_wrap_euclideanly() {
        let mut machine = machine_with(&[0xc010]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(0x010, 0xffff);

        machine.step();

        assert_eq!(machine.cpu.pc, 0xfff);
    }

    #[test]
    fn marie_jns_and_jumpi_return_to_the_instruction_after_the_call() {
        let mut memory = vec![0; 12];
        memory[0] = 0x000a;
        memory[1] = 0x6000;
        memory[2] = 0x7000;
        memory[11] = 0xc00a;

        let mut machine = machine_with(&memory);
        machine.instruction_set = InstructionSet::marie();
        machine.set_acc(42);
        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(10), 1);
        assert_eq!(machine.output, "42\n");
    }

    #[test]
    fn marie_indirect_add_load_and_store_follow_the_pointer_cell() {
        let mut machine = machine_with(&[0xd00a, 0xb00a, 0xe00a, 0x1014, 0x6000, 0x7000]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(10, 20);
        machine.memory.write(20, 5);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(20), 10);
        assert_eq!(machine.cpu.acc, 10);
        assert_eq!(machine.output, "10\n");
    }

    #[test]
    fn marie_stores_and_loads_negative_accumulator_values_in_twos_complement() {
        let mut machine = machine_with(&[0xa000, 0x400a, 0x200b, 0x100b, 0x6000, 0x7000]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(10, 123);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(11), 65_413);
        assert_eq!(machine.cpu.acc, -123);
        assert_eq!(machine.output, "-123\n");
    }

    #[test]
    fn marie_addition_wraps_at_the_signed_word_boundary() {
        let mut machine = machine_with(&[0x100a, 0x300b]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(10, 0x7fff);
        machine.memory.write(11, 1);

        machine.run_steps(2);

        assert_eq!(machine.cpu.acc, i16::MIN as i32);
    }

    #[test]
    fn marie_subtraction_wraps_at_the_signed_word_boundary() {
        let mut machine = machine_with(&[0x100a, 0x400b]);
        machine.instruction_set = InstructionSet::marie();
        machine.memory.write(10, 0x8000);
        machine.memory.write(11, 1);

        machine.run_steps(2);

        assert_eq!(machine.cpu.acc, i16::MAX as i32);
    }

    #[test]
    fn the_fetched_word_of_a_cell_is_what_the_fetch_leaves_in_the_instruction_register() {
        for preset in InstructionSet::presets() {
            for cell in [0, 5, 902, -1, -999, 1500, 0x8400, 0xffff, 70_000] {
                // Cell 1, since CARDIAC's cell 0 is fixed.
                let mut machine = machine_with(&[0, cell]);
                machine.instruction_set = preset.clone();
                machine.cpu.pc = 1;

                for op in instructions::FETCH {
                    machine.manual(op);
                }

                assert_eq!(
                    machine.cpu.ir as i32,
                    preset.format.fetched(cell),
                    "{} {cell}",
                    preset.name
                );
            }
        }
    }

    // CARDIAC's cell 00 is its loader, so a program starts at 01.
    fn cardiac(program: &[i32]) -> Machine {
        let mut machine = machine_with(&[&[0], program].concat());
        machine.instruction_set = InstructionSet::cardiac();
        machine.entry_point = 1;
        machine.reset();
        machine
    }

    #[test]
    fn every_cardiac_instruction_does_what_its_card_says() {
        let mut machine = cardiac(&[20, 120, 221, 722, 307, 900, 623, 523, 410, 830]);
        machine.memory.write(21, 5);
        machine.memory.write(22, 20);
        machine.memory.write(30, 931);
        machine.set_acc(3);
        machine.push_input(7);

        let step = |machine: &mut Machine| {
            machine.step();
            (machine.cpu.acc, machine.cpu.pc)
        };

        assert_eq!(step(&mut machine), (3, 2), "INP 20 leaves the accumulator alone");
        assert_eq!(machine.memory.read(20), 7);
        assert_eq!(step(&mut machine), (7, 3), "CLA 20");
        assert_eq!(step(&mut machine), (12, 4), "ADD 21");
        assert_eq!(step(&mut machine), (-8, 5), "SUB 22");
        assert_eq!(step(&mut machine), (-8, 7), "TAC 07 jumps on a negative accumulator");
        assert_eq!(step(&mut machine), (-8, 8), "STO 23");
        assert_eq!(machine.memory.read(23), -8);
        assert_eq!(step(&mut machine), (-8, 9), "OUT 23");
        assert_eq!(machine.output, "-8\n");
        assert_eq!(step(&mut machine), (-80, 10), "SFT 10");
        assert_eq!(step(&mut machine), (-80, 30), "JMP 30");
        assert_eq!(machine.memory.read(99), 811);
        assert_eq!(step(&mut machine), (-80, 31), "HRS 31");
        assert!(machine.halted);

        for acc in [0, 1] {
            let mut machine = cardiac(&[307]);
            machine.set_acc(acc);
            machine.step();

            assert_eq!(machine.cpu.pc, 2, "TAC on {acc}");
        }
    }

    #[test]
    fn cardiac_jmp_leaves_a_jump_back_that_returns() {
        // 01 JMP 10, 02 HRS 00; 10 CLA 99, 11 STO 12, 12 the jump back.
        let mut machine = cardiac(&[810, 900]);
        machine.memory.write(10, 199);
        machine.memory.write(11, 612);

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!(machine.memory.read(12), 802);
        assert_eq!(machine.cpu.pc, 0);
    }

    #[test]
    fn cardiac_sft_drops_the_digits_it_shifts_out_and_keeps_the_sign() {
        for (acc, word, expected) in [
            (1234, 400, 1234),
            (1234, 410, 2340),
            (1234, 401, 123),
            (1234, 422, 34),
            (1234, 413, 2),
            (-1234, 411, -234),
            (1234, 440, 0),
            (1234, 450, 0),
            (1234, 405, 0),
            (-9999, 499, 0),
        ] {
            let mut machine = cardiac(&[word]);
            machine.set_acc(acc);
            machine.step();

            assert_eq!(machine.cpu.acc, expected, "{acc} {word}");
        }
    }

    #[test]
    fn cardiac_sto_keeps_the_low_three_digits_and_the_sign() {
        for (acc, stored) in [(1234, 234), (-1234, -234), (9999, 999), (-5, -5), (1000, 0)] {
            let mut machine = cardiac(&[610]);
            machine.set_acc(acc);
            machine.step();

            assert_eq!(machine.memory.read(10), stored, "{acc}");
        }
    }

    #[test]
    fn cardiac_inp_clamps_input_to_the_word_range() {
        for (input, stored) in [(1000, 999), (2500, 999), (-1000, -999), (42, 42)] {
            let mut machine = cardiac(&[10]);
            machine.push_input(input);
            machine.step();

            assert_eq!(machine.memory.read(10), stored, "{input}");
        }
    }

    #[test]
    fn cardiac_cell_00_always_holds_its_loader() {
        // STO 00, then a write by hand.
        let mut machine = cardiac(&[600, 100]);
        machine.set_acc(42);
        machine.run_steps(2);

        assert_eq!((machine.read(0), machine.cpu.acc), (1, 1));

        machine.memory.write(0, 5);
        machine.cpu.pc = 0;

        assert_eq!(machine.read(0), 1);
        assert_eq!(machine.current_instruction(), "0.01  INP 01");

        // From 00 the loader reads the next input into 01 and runs it: HRS 00 here.
        let mut boot = cardiac(&[]);
        boot.entry_point = 0;
        boot.reset();
        boot.push_input(900);
        boot.run_steps(10);

        assert!(boot.halted);
        assert_eq!((boot.memory.read(1), boot.cpu.pc), (900, 0));

        // Other machines have no fixed cell.
        let mut lmc = machine_with(&[5]);
        lmc.instruction_set = InstructionSet::lmc();

        assert_eq!(lmc.read(0), 5);
    }

    fn sap1(program: &[i32]) -> Machine {
        let mut machine = machine_with(program);
        machine.instruction_set = InstructionSet::sap1();
        machine
    }

    #[test]
    fn every_sap1_instruction_does_what_its_table_says() {
        let mut machine = sap1(&[
            0x00, 0x1e, 0x2f, 0x75, 0xf0, 0x3d, 0x88, 0xf0, 0x59, 0x4c, 0xe0, 0x64, 0, 44, 200, 100,
        ]);

        let step = |machine: &mut Machine| {
            machine.step();
            (machine.cpu.acc, machine.cpu.pc, machine.cpu.carry, machine.cpu.zero)
        };

        assert_eq!(step(&mut machine), (0, 1, false, false), "NOP");
        assert_eq!(step(&mut machine), (200, 2, false, false), "LDA E");
        assert_eq!(step(&mut machine), (44, 3, true, false), "ADD F");
        assert_eq!(step(&mut machine), (44, 5, true, false), "JC 5");
        assert_eq!(step(&mut machine), (0, 6, true, true), "SUB D");
        assert_eq!(step(&mut machine), (0, 8, true, true), "JZ 8");
        assert_eq!(step(&mut machine), (9, 9, true, true), "LDI 9 leaves the flags alone");
        assert_eq!(step(&mut machine), (9, 10, true, true), "STA C");
        assert_eq!(machine.memory.read(0xc), 9);
        assert_eq!(step(&mut machine), (9, 11, true, true), "OUT");
        assert_eq!(machine.output, "9\n");
        assert_eq!(step(&mut machine), (9, 4, true, true), "JMP 4");
        assert_eq!(step(&mut machine), (9, 4, true, true), "HLT");
        assert!(machine.halted);
        assert_eq!(machine.describe(0x75), "7.5  JC 5");
    }

    #[test]
    fn sap1_add_and_sub_set_the_flags_that_jc_and_jz_test() {
        for (a, op, b, acc, carry, zero) in [
            (200, "ADD", 100, 44, true, false),
            (200, "ADD", 56, 0, true, true),
            (1, "ADD", 2, 3, false, false),
            (5, "SUB", 3, 2, true, false),
            (5, "SUB", 5, 0, true, true),
            (3, "SUB", 5, 254, false, false),
        ] {
            let code = if op == "ADD" { 0x2f } else { 0x3f };

            for (jump, taken) in [(0x79, carry), (0x89, zero)] {
                // LDA E, ADD or SUB F, then JC or JZ 9.
                let mut machine = sap1(&[0x1e, code, jump]);
                machine.memory.write(0xe, a);
                machine.memory.write(0xf, b);

                machine.run_steps(3);

                let flags = (machine.cpu.acc, machine.cpu.carry, machine.cpu.zero);
                assert_eq!(flags, (acc, carry, zero), "{a} {op} {b}");
                assert_eq!(machine.cpu.pc, if taken { 9 } else { 3 }, "{a} {op} {b} {jump:x}");
            }
        }
    }

    #[test]
    fn sap1_a_register_wraps_where_other_accumulators_stop() {
        let mut machine = sap1(&[]);
        machine.set_acc(255);

        machine.manual(MicroOp::AccInc);
        assert_eq!(machine.cpu.acc, 0);

        machine.manual(MicroOp::AccDec);
        assert_eq!(machine.cpu.acc, 255);

        machine.cpu.mbr = 0x200 + 3;
        machine.manual(MicroOp::Plus);
        assert_eq!((machine.cpu.acc, machine.cpu.carry), (2, true));

        // A machine without flags still stops at its ends and sets none.
        let mut standard = Machine::new();
        standard.set_acc(ACC_MAX);
        standard.cpu.mbr = 1;
        standard.manual(MicroOp::Plus);

        assert_eq!(standard.cpu.acc, ACC_MAX);
        assert!(!standard.cpu.carry && !standard.cpu.zero);

        // Reset clears the flags.
        machine.reset();
        assert!(!machine.cpu.carry && !machine.cpu.zero);
    }

    #[test]
    fn the_next_word_is_read_from_the_cell_the_fetch_reduces_the_pc_to() {
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::lmc();
        machine.memory.write(5, 901);
        machine.memory.write(105, 902);
        machine.cpu.pc = 105;

        let next = machine.next_word();

        for op in instructions::FETCH {
            machine.manual(op);
        }

        assert_eq!((next, machine.cpu.ir as i32), (901, 901));
    }

    // OUT and LOAD that leave the PC alone, for a fetch that moves it first.
    fn moving_first(fetch: &[MicroOp], program: &[i32]) -> Machine {
        use MicroOp::*;

        let mut machine = fetching(fetch, program);
        let set = &mut machine.instruction_set;
        set.definitions.retain(|definition| ![1, 10].contains(&definition.code));
        set.definitions.extend([
            Definition {
                code: 1,
                mnemonic: "LOAD".to_string(),
                opcode: Opcode::Custom,
                micro: vec![InsToAb, RamToDb, DbToAcc, McZero],
                ..Default::default()
            },
            Definition {
                code: 10,
                mnemonic: "OUT".to_string(),
                opcode: Opcode::Custom,
                micro: vec![Output, McZero],
                ..Default::default()
            },
        ]);

        machine
    }

    #[test]
    fn the_next_cell_is_the_one_the_fetch_reads_after_the_pc_steps_before_it() {
        use MicroOp::*;

        let first = [PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        let program = [word(255, 0), word(1, 5), word(10, 0), word(255, 0), 0, 42];
        let mut machine = moving_first(&first, &program);

        assert_eq!((machine.next_fetch(), machine.next_word()), (Some(1), word(1, 5)));
        assert_eq!(machine.current_instruction(), "01.05  LOAD 05");

        // Once its pc++ has run, the fetch reads where the PC is, all the way through.
        for _ in 0..first.len() {
            machine.micro_step();

            assert_eq!(machine.next_cell(), if machine.executing { 2 } else { 1 });
        }

        machine.step();

        assert_eq!((machine.cpu.acc, machine.next_cell()), (42, 2));

        // Two pc++ count twice; a PC moved any other way first is not known, so it is the PC.
        for (fetch, cell) in [
            (&[PcInc, AccInc, PcInc, PcToAb, RamToDb, DbToIns, InsToMc][..], Some(3)),
            (&[InsToPc, PcToAb, RamToDb, DbToIns, InsToMc][..], Some(1)),
            (&[PcIncIfZero, PcToAb, RamToDb, DbToIns, InsToMc][..], Some(1)),
            (&[InsToMc, PcInc, PcToAb][..], Some(1)),
            (&[PcInc][..], Some(1)),
            (&[Stop, PcToAb, RamToDb, DbToIns, InsToMc][..], None),
        ] {
            let mut machine = moving_first(fetch, &program);
            machine.cpu.pc = 1;

            assert_eq!(machine.next_fetch(), cell, "{fetch:?}");
            assert_eq!(machine.next_cell(), cell.unwrap_or(1), "{fetch:?}");
        }
    }

    #[test]
    fn the_control_unit_shows_the_fetched_word_once_the_fetch_has_it() {
        use MicroOp::*;

        // Johnny's fetch that moves the PC after its read, and the standard one.
        for fetch in [&[PcToAb, RamToDb, DbToIns, PcInc, InsToMc][..], &instructions::FETCH] {
            let mut machine = moving_first(fetch, &[word(10, 0), word(1, 5)]);

            for _ in 0..fetch.len() {
                assert_eq!(machine.upcoming_word(), word(10, 0), "{fetch:?} {}", machine.mc);

                machine.micro_step();
            }

            assert_eq!((machine.executing, machine.upcoming_word()), (true, word(10, 0)));
        }
    }

    #[test]
    fn the_next_cell_is_the_one_the_last_read_before_db_ins_takes() {
        use MicroOp::*;

        let program = [0, 0, word(1, 0x10), 0, word(10, 0), 0, word(255, 0)];

        // Two pc->ab: the second one's cell is read, at every micro step of the fetch.
        let twice = [PcInc, PcToAb, PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        let mut machine = moving_first(&twice, &program);
        let mut seen = Vec::new();

        for _ in 0..twice.len() {
            seen.push(machine.next_fetch());
            machine.micro_step();
        }

        assert_eq!(seen, [Some(2); 7]);
        assert_eq!((machine.executing, machine.next_fetch()), (true, Some(4)));

        let mut machine = moving_first(&twice, &program);
        let mut cells = Vec::new();
        machine.run(5, |_, read| cells.push(read.map(|(cell, _)| cell)));

        assert_eq!(cells, [Some(2), Some(4), Some(6)]);

        // The PC on 1, the address bus on 6: ab:=last, ins->ab and acc->db, which leave the PC
        // to stand in, no pc->ab, and ab->pc.
        for (fetch, cell) in [
            (&[PcToAb, AbLast, RamToDb, DbToIns, InsToMc][..], 255),
            (&[PcInc, PcToAb, InsToAb, RamToDb, DbToIns, InsToMc][..], 1),
            (&[PcInc, PcToAb, RamToDb, AccToDb, DbToIns, InsToMc][..], 1),
            (&[RamToDb, DbToIns, InsToMc][..], 6),
            (&[AbToPc, PcInc, PcToAb, RamToDb, DbToIns, InsToMc][..], 7),
        ] {
            let mut machine = moving_first(fetch, &program);
            (machine.cpu.pc, machine.cpu.mar) = (1, 6);

            assert_eq!(machine.next_fetch(), Some(cell), "{fetch:?}");
        }
    }

    #[test]
    fn mid_fetch_the_next_cell_is_the_one_this_fetch_loads() {
        use MicroOp::*;

        // pc++ first, pc++ after the read, and the standard fetch, from the PC on 1: the cell
        // each loads, then the next fetch's once the instruction runs.
        for (fetch, cell, after) in [
            (&[PcInc, PcToAb, RamToDb, DbToIns, InsToMc][..], 2, 3),
            (&[PcToAb, RamToDb, DbToIns, PcInc, InsToMc][..], 1, 2),
            (&instructions::FETCH[..], 1, 1),
        ] {
            let mut machine = moving_first(fetch, &[0, word(10, 0), word(10, 0), word(10, 0)]);
            machine.cpu.pc = 1;

            for _ in 0..fetch.len() {
                assert_eq!(machine.next_cell(), cell, "{fetch:?} {}", machine.mc);

                machine.micro_step();
            }

            assert_eq!((machine.executing, machine.next_cell()), (true, after), "{fetch:?}");
        }
    }

    // HALT typed on the data bus over the OUT that ram->db read: db->ins loads HALT, so Next
    // and the step list said OUT for an instruction that never ran.
    #[test]
    fn a_word_typed_on_the_data_bus_is_the_next_instruction() {
        let mut machine = machine_with(&[word(10, 0)]);
        machine.set_acc(7);

        machine.micro_step();
        machine.micro_step();
        machine.set_data_bus(word(255, 0));

        // Before db->ins and after it. No cell holds HALT, so none is marked; the memory still
        // follows the cell the fetch read.
        for _ in 0..2 {
            assert_eq!(machine.current_instruction(), "FF.00  HALT 00", "{}", machine.mc);
            assert_eq!(machine.upcoming_word(), word(255, 0), "{}", machine.mc);
            assert_eq!(machine.next_marked(), None, "{}", machine.mc);
            assert_eq!(machine.next_fetch(), Some(0), "{}", machine.mc);

            machine.micro_step();
        }

        machine.step();

        assert_eq!((machine.halted, machine.output.as_str()), (true, ""));
    }

    // Cell 0 edited to HALT after ram->db read its OUT: the bus keeps OUT, which runs, so Next
    // said HALT for an instruction that never ran.
    #[test]
    fn a_cell_edited_after_its_read_is_not_the_next_instruction() {
        let mut machine = machine_with(&[word(10, 0)]);
        machine.set_acc(7);

        machine.micro_step();
        machine.micro_step();

        assert_eq!(machine.next_marked(), Some(0));

        // Marked again once it holds the word read from it.
        machine.edit(0, word(255, 0));
        assert_eq!(machine.next_marked(), None);
        machine.edit(0, word(10, 0));
        assert_eq!(machine.next_marked(), Some(0));
        machine.edit(0, word(255, 0));

        for _ in 0..2 {
            assert_eq!(machine.current_instruction(), "0A.00  OUT 00", "{}", machine.mc);
            assert_eq!(machine.upcoming_word(), word(10, 0), "{}", machine.mc);
            assert_eq!(machine.next_marked(), None, "{}", machine.mc);

            machine.micro_step();
        }

        machine.step();

        assert_eq!((machine.halted, machine.output.as_str()), (false, "7\n"));
    }

    #[test]
    fn a_read_names_its_cell_after_the_address_bus_moves_by_hand() {
        use MicroOp::*;

        // Set on the bar, by ab:=last, and by pc->ab from a PC set on 50.
        let moves: [fn(&mut Machine); 3] = [
            |machine| machine.cpu.mar = 50,
            |machine| machine.manual(AbLast),
            |machine| {
                machine.edit_pc(50);
                machine.manual(PcToAb);
            },
        ];

        for (index, move_bus) in moves.into_iter().enumerate() {
            let mut machine = machine_with(&[word(10, 0)]);
            machine.memory.write(50, word(255, 0));
            machine.memory.write(255, word(255, 0));
            machine.set_acc(7);

            // The fetch's pc->ab and ram->db read cell 0, then the address bus moves.
            machine.micro_step();
            machine.micro_step();
            move_bus(&mut machine);

            // db->ins takes the word read from cell 0, so cell 0 it is, before it and after.
            for _ in 0..2 {
                assert_eq!(machine.next_fetch(), Some(0), "{index} {}", machine.mc);
                assert_eq!(machine.current_instruction(), "0A.00  OUT 00", "{index}");
                assert_eq!(machine.upcoming_word(), word(10, 0), "{index}");

                machine.micro_step();
            }

            machine.step();

            assert_eq!((machine.halted, machine.output.as_str()), (false, "7\n"), "{index}");
        }
    }

    #[test]
    fn a_read_or_load_by_hand_names_its_cell_until_back_takes_it_back() {
        use MicroOp::*;

        // The fetch's pc->ab and ram->db read cell 0, then cell 50 is read by hand.
        let mut machine = machine_with(&[word(10, 0)]);
        machine.memory.write(50, word(255, 0));
        machine.micro_step();
        machine.micro_step();
        machine.cpu.mar = 50;
        machine.manual(RamToDb);

        assert_eq!(machine.next_fetch(), Some(50));
        assert!(machine.back());
        assert_eq!(machine.next_fetch(), Some(0));

        // The fetch's db->ins loads cell 0's word, then cell 50's is loaded by hand.
        machine.micro_step();
        machine.manual(RamToDb);
        machine.manual(DbToIns);

        assert_eq!(machine.next_fetch(), Some(50));
        assert!(machine.back());
        assert_eq!(machine.next_fetch(), Some(0));

        // What runs is the cell 0 it named: OUT, not cell 50's HALT.
        machine.step();

        assert!(!machine.halted);
    }

    #[test]
    fn past_the_last_cell_the_next_fetch_reads_what_the_format_says() {
        use MicroOp::*;

        let first = [PcInc, PcToAb, RamToDb, DbToIns, InsToMc];

        for (overflow, cell) in [
            (PcOverflow::Wrap, Some(0)),
            (PcOverflow::Stay, Some(255)),
            (PcOverflow::Halt, None),
        ] {
            let mut machine = moving_first(&first, &[word(10, 0)]);
            machine.instruction_set.format.pc_overflow = overflow;
            machine.cpu.pc = 255;

            assert_eq!(machine.next_fetch(), cell, "{overflow:?}");
            assert_eq!(machine.next_cell(), cell.unwrap_or(255), "{overflow:?}");
        }

        // Under Halt the step that runs past reads no cell, and run says so.
        let mut machine = moving_first(&first, &[]);
        machine.instruction_set.format.pc_overflow = PcOverflow::Halt;
        machine.memory.write(255, word(10, 0));
        machine.cpu.pc = 254;
        let mut seen = Vec::new();

        machine.run(5, |_, read| seen.push(read));

        assert_eq!(seen, [Some((255, word(10, 0))), None]);
        assert!(machine.halted);
    }

    // Through the fetch; while an instruction runs it is where the instruction leaves the PC.
    #[test]
    fn the_standard_fetch_reads_the_cell_of_the_pc_at_every_micro_step() {
        let mut machine = machine_with(&[word(1, 3), word(10, 0), word(255, 0), 7]);
        machine.instruction_set.format.cells = Some(16);
        machine.cpu.pc = 16;

        while !machine.halted {
            if !machine.executing {
                assert_eq!(machine.next_fetch(), Some(machine.address(machine.cpu.pc as i32)));
            }

            machine.micro_step();
        }

        assert_eq!(machine.output, "7\n");
    }

    // While OUT ran, Next was OUT itself until its pc++: the fetch after an instruction reads
    // the cell its pc++ or ins->pc leaves the PC on.
    #[test]
    fn while_an_instruction_runs_next_is_the_one_after_it() {
        // OUT, JMP 05; JZ 00 at 5, which the accumulator's 7 passes by, and HALT.
        let mut machine = machine_with(&[word(10, 0), word(7, 5), 0, 0, 0, word(8, 0)]);
        machine.memory.write(6, word(255, 0));
        machine.set_acc(7);

        let fetch = |machine: &mut Machine| {
            for _ in 0..4 {
                machine.micro_step();
            }

            assert!(machine.executing);
        };

        // OUT's acc->out, pc++ and mc:=0.
        fetch(&mut machine);
        for _ in 0..3 {
            assert_eq!(machine.next_fetch(), Some(1), "{}", machine.mc);
            assert_eq!(machine.current_instruction(), "07.05  JMP 05", "{}", machine.mc);
            assert_eq!(machine.next_marked(), Some(1), "{}", machine.mc);

            machine.micro_step();
        }

        // JMP's ins->pc and mc:=0: its operand, before the jump lands.
        fetch(&mut machine);
        for _ in 0..2 {
            assert_eq!(machine.next_fetch(), Some(5), "{}", machine.mc);

            machine.micro_step();
        }

        // JZ's pc++, =0:ins->pc and mc:=0 test the accumulator, which only running them tells,
        // so the PC.
        fetch(&mut machine);
        for _ in 0..3 {
            assert_eq!(machine.next_fetch(), Some(machine.cpu.pc), "{}", machine.mc);

            machine.micro_step();
        }

        // HALT's stop halts before any fetch.
        fetch(&mut machine);
        assert_eq!(machine.next_fetch(), None);

        machine.micro_step();
        assert!(machine.halted);
        assert_eq!((machine.cpu.pc, machine.output.as_str()), (6, "7\n"));

        // Off the last cell under Halt, OUT's mc:=0 halts.
        let mut machine = machine_with(&[]);
        machine.instruction_set.format.cells = Some(16);
        machine.instruction_set.format.pc_overflow = PcOverflow::Halt;
        machine.memory.write(15, word(10, 0));
        machine.edit_pc(15);

        fetch(&mut machine);
        assert_eq!(machine.next_fetch(), None);
    }

    #[test]
    fn a_breakpoint_stops_before_its_instruction_also_when_the_fetch_moves_the_pc_first() {
        use MicroOp::*;

        let first = [PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        let mut machine = moving_first(&first, &[0, word(10, 0), word(10, 0), word(10, 0)]);
        machine.set_acc(7);
        machine.breakpoints.insert(3);

        assert!(machine.run_steps(10));
        assert_eq!((machine.output.as_str(), machine.cpu.pc), ("7\n7\n", 2));

        // Run again from the breakpoint and it runs the instruction there.
        machine.run_steps(1);

        assert_eq!(machine.output, "7\n7\n7\n");
    }

    #[test]
    fn back_undoes_every_step_down_to_the_start() {
        // IN, STORE 20, OUT, HALT.
        let mut machine = machine_with(&[word(9, 0), word(2, 20), word(10, 0), word(255, 0)]);
        machine.memory.write(20, 3);
        machine.push_input(7);
        machine.push_input(8);
        let start = machine.cpu;

        machine.run_steps(10);

        assert!(machine.halted);
        assert_eq!((machine.memory.read(20), machine.output.as_str()), (7, "7\n"));

        machine.back();

        assert!(!machine.halted && machine.cpu.pc == 3);

        while machine.back() {}

        assert!(machine.cpu == start && machine.previous == start);
        assert_eq!((machine.memory.read(20), machine.output.as_str()), (3, ""));
        assert_eq!(machine.input, [7, 8]);
        assert!(!machine.can_go_back());
    }

    #[test]
    fn back_undoes_micro_steps_and_steps_by_hand_one_at_a_time() {
        let mut machine = machine_with(&[word(1, 10)]);
        machine.recording = Some(Vec::new());

        machine.micro_step();
        machine.micro_step();
        machine.manual(MicroOp::AccInc);

        machine.back();

        assert_eq!((machine.cpu.acc, machine.recording.as_deref()), (0, Some(&[][..])));

        machine.back();

        assert_eq!((machine.mc, machine.executing, machine.cpu.mar), (1, false, 0));

        // Step while IN waits changes nothing, so there is nothing to undo for it.
        let mut waiting = machine_with(&[word(9, 0)]);
        waiting.step();
        waiting.step();

        assert!(waiting.back() && !waiting.back());
    }

    #[test]
    fn back_brings_back_output_the_limit_cut_off() {
        let mut machine = machine_with(&[word(10, 0), word(7, 0)]);

        machine.run_steps(OUTPUT_LIMIT - 4);

        let output = machine.output.clone();
        machine.run_steps(20);

        assert!(machine.output.len() < output.len());

        for _ in 0..20 {
            machine.back();
        }

        assert_eq!(machine.output, output);
    }

    #[test]
    fn back_brings_back_no_output_cleared_by_hand() {
        let mut machine = machine_with(&[word(10, 0), word(7, 0)]);

        machine.run_steps(OUTPUT_LIMIT + 100);
        machine.clear_output();

        while machine.back() {}

        assert_eq!(machine.output, "");
    }

    // A step by hand while IN waited, then input sent: back there, the run reads the input.
    #[test]
    fn back_to_a_wait_with_input_sent_since_does_not_wait() {
        let mut machine = machine_with(&[word(9, 0)]);

        machine.step();
        machine.manual(MicroOp::AccInc);
        machine.push_input(5);
        machine.step();
        machine.back();
        machine.back();

        assert!(!machine.waiting && machine.input == [5]);

        machine.run_steps(1);

        assert_eq!(machine.cpu.acc, 5);
    }

    // A row of the trace: number, cell, word, ACC, what was written and what was printed.
    type Row<'a> = (u64, Option<u16>, i32, i32, Vec<(u16, i32)>, &'a str);

    fn rows(machine: &Machine) -> Vec<Row<'_>> {
        machine
            .trace
            .iter()
            .map(|row| {
                let written = row.written.clone();

                (row.number, row.cell, row.word, row.acc, written, row.printed.as_str())
            })
            .collect()
    }

    #[test]
    fn the_trace_has_a_row_for_every_instruction_however_it_was_stepped() {
        // INC 05, OUT, HALT.
        let program = [word(11, 5), word(10, 0), word(255, 0), 0, 0, 7];
        let expected = [
            (1, Some(0), word(11, 5), 8, vec![(5, 8)], ""),
            (2, Some(1), word(10, 0), 8, vec![], "8\n"),
            (3, Some(2), word(255, 0), 8, vec![], ""),
        ];

        let mut whole = machine_with(&program);
        whole.run_steps(10);

        // Micro steps, with one by hand and one taken back and redone on the way.
        let mut micro = machine_with(&program);
        while !micro.halted {
            micro.micro_step();
            micro.manual(MicroOp::DbToRam);
            micro.back();
            micro.back();
            micro.micro_step();
        }

        for machine in [&whole, &micro] {
            assert_eq!(rows(machine), expected);
            assert_eq!(machine.instructions, 3);
        }

        // Back takes the rows back, and an edit by hand keeps them.
        whole.back();
        assert_eq!((rows(&whole).len(), whole.instructions), (2, 2));
        whole.edit(9, 1);
        assert_eq!(rows(&whole).len(), 2);
        whole.reset();
        assert_eq!((rows(&whole).len(), whole.instructions), (0, 0));
    }

    #[test]
    fn waiting_input_and_a_fetch_that_halts_are_no_instructions() {
        let mut machine = machine_with(&[word(9, 0), word(255, 0)]);
        machine.step();
        machine.step();
        assert_eq!((machine.waiting, machine.instructions), (true, 0));

        machine.push_input(5);
        machine.step();
        assert_eq!(rows(&machine), [(1, Some(0), word(9, 0), 5, vec![], "")]);

        // OUT in the last cell halts past it, and the fetch after it reads nothing.
        let mut machine = machine_with(&[]);
        machine.instruction_set.format.pc_overflow = PcOverflow::Halt;
        machine.memory.write(255, word(10, 0));
        machine.cpu.pc = 255;
        machine.run_steps(5);
        assert_eq!((machine.halted, machine.instructions), (true, 1));
    }

    #[test]
    fn a_run_without_history_counts_the_same_instructions() {
        let program = [word(11, 5), word(7, 0)];
        let (mut kept, mut plain) = (machine_with(&program), machine_with(&program));
        plain.keeps_history = false;

        kept.run_steps(100);
        plain.run_steps(100);

        assert_eq!((plain.instructions, plain.cpu.acc), (100, 50));
        assert_eq!((kept.instructions, kept.cpu.acc), (100, 50));
        assert!(!plain.can_go_back() && plain.trace.is_empty());
    }

    // The countdown ends with 0 in its counter, so after Reset it had nothing to count.
    #[test]
    fn restart_puts_back_the_program_and_reset_keeps_what_it_changed() {
        let mut machine = Machine::new();
        // INC 05, HALT.
        machine.load(&[word(11, 5), word(255, 0), 0, 0, 0, 7]);
        machine.edit(5, 3);
        machine.run_steps(10);
        assert_eq!((machine.halted, machine.read(5)), (true, 4));

        machine.reset();
        assert_eq!((machine.halted, machine.read(5)), (false, 4));

        // Cells typed by hand are part of the program.
        machine.restart();
        assert_eq!(machine.read(5), 3);

        machine.clear();
        machine.restart();
        assert_eq!((machine.read(0), machine.read(5)), (0, 0));
    }

    #[test]
    fn history_is_bounded_and_forgotten_on_reset_and_on_edits() {
        let mut machine = Machine::new();
        machine.run_steps(HISTORY_LIMIT + 100);

        let mut undone = 0;

        while machine.back() {
            undone += 1;
        }

        assert_eq!(undone, HISTORY_LIMIT);

        machine.step();
        machine.edit(5, 1);

        assert!(!machine.can_go_back() && machine.memory.read(5) == 1);

        machine.step();
        machine.reset();

        assert!(!machine.can_go_back());

        // The fixed cell takes no edit at all.
        let mut cardiac = cardiac(&[]);
        cardiac.step();
        cardiac.edit(0, 5);

        assert_eq!(cardiac.memory.read(0), 0);
        assert!(cardiac.can_go_back());
    }

    // Back would put the registers from before the last step over the edit.
    #[test]
    fn history_is_forgotten_on_register_edits() {
        let mut machine = Machine::new();
        machine.step();
        assert!(machine.can_go_back());

        machine.edit_pc(7);
        assert_eq!(machine.previous.pc, 7);

        assert!(!machine.can_go_back() && machine.cpu.pc == 7);

        machine.step();
        machine.edit_acc(5);
        assert_eq!(machine.previous.acc, 5);

        assert!(!machine.can_go_back() && machine.cpu.acc == 5);
    }

    #[test]
    fn fewer_cells_bring_the_entry_point_in_and_the_fetch_reduces_the_pc() {
        let mut machine = Machine::new();
        machine.entry_point = 150;
        machine.cpu.pc = 160;
        machine.instruction_set = InstructionSet::lmc();
        machine.memory.write(60, 902);

        machine.fit_to_cells();

        assert_eq!((machine.entry_point, machine.cpu.pc), (50, 160));
        assert_eq!(machine.next_word(), 902);
    }

    const MEMORY_SIZE_FOR_TESTS: usize = crate::machine::MEMORY_SIZE + 1;
}
