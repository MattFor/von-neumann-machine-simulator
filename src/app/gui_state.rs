use super::history::History;
use super::source::Source;
use crate::assembler::{as_read, assemble_lines};
use crate::debugger::debug::Debug as DebugState;
use crate::exercise::{self, Exercise};
use crate::machine::InstructionSet;
use crate::machine::Machine;
use crate::program::{EXAMPLES, Example, Program, has_extension, is_ram};
use crate::utilities::{read_text, write_text};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;
use web_time::Instant;

pub const MIN_SPEED: usize = 1;
pub const MAX_SPEED: usize = 100_000;

// Name and description of every machine, in the order of InstructionSet::presets.
pub const PRESETS: [(&str, &str); 7] = [
    (
        "Standard",
        "Hex words: a byte of instruction code, then a byte of operand. 256 cells",
    ),
    (
        "Johnny",
        "Like the Johnny simulator: decimal words (two digits of instruction, three of address), \
         1000 cells and the instructions TAKE, ADD, SUB, SAVE, JMP, TST, INC, DEC, NULL, HLT",
    ),
    (
        "Bonsai",
        "Johnny's words with its minimal set: INC, DEC, JMP, TST, HLT",
    ),
    (
        "Little Man Computer",
        "Three decimal digits per mailbox, 100 mailboxes, and values from -999 to 999",
    ),
    (
        "MARIE",
        "16-bit hex words: one digit of instruction, three of address. 4096 cells and \
         two's complement numbers",
    ),
    (
        "CARDIAC",
        "Bell Labs' cardboard computer: a sign and three decimal digits per cell, 100 cells, a \
         four-digit accumulator, and cell 00 fixed at 001, the loader",
    ),
    (
        "SAP-1",
        "Ben Eater's breadboard computer: 16 bytes of a hex digit of instruction and one of \
         address, an 8-bit A register that wraps round, and carry and zero flags for JC and JZ",
    ),
];

// Which preset a set is, if it is one exactly; anything else is Custom.
pub fn preset_of(set: &InstructionSet) -> Option<usize> {
    // Asked every frame.
    static SETS: LazyLock<[InstructionSet; 7]> = LazyLock::new(InstructionSet::presets);

    SETS.iter()
        .position(|preset| preset == set)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiMode {
    Machine,
    // The machine, with the program as text in place of the memory cells.
    Assembly,
    Exercises,
    Instructions,
    Guide,

    #[cfg_attr(not(feature = "debug-mode"), allow(dead_code))]
    Debug,
}

// The exercises on the Exercises tab, the picked one, and how the last check of it went.
pub struct Exercises {
    pub list: Vec<Exercise>,
    pub picked: usize,
    // By Exercise::key, also those of other files. Kept between launches.
    pub solved: BTreeSet<String>,
    // Started: its task stays above the machine.
    pub started: bool,
    // Start Empty was pressed and asks before it erases.
    pub asking: bool,
    // With the program they are for.
    pub(super) results: Option<(Program, Vec<Result<u64, String>>)>,
}

impl Exercises {
    fn new(list: Vec<Exercise>) -> Self {
        Self {
            list,
            picked: 0,
            solved: BTreeSet::new(),
            started: false,
            asking: false,
            results: None,
        }
    }

    pub fn current(&self) -> &Exercise {
        &self.list[self.picked]
    }

    pub fn is_solved(&self, exercise: &Exercise) -> bool {
        self.solved.contains(&exercise.key())
    }

    pub fn pick(&mut self, index: usize) {
        if index != self.picked {
            self.picked = index;
            self.started = false;
            self.results = None;
        }
    }
}

// The program as it was loaded or typed, with its set and the text someone wrote.
pub(super) fn kept(machine: &Machine, name: &Option<String>, source: &Source) -> Program {
    Program {
        source: source.own().map(str::to_string),
        ..Program::from_original(name.clone().unwrap_or_default(), machine)
    }
}

fn is_example(preset: usize, machine: &Machine, source: &Source) -> bool {
    let program = Program::from_original(String::new(), machine);

    EXAMPLES
        .iter()
        .filter(|example| example.preset == preset)
        .map(Example::program)
        .any(|example| {
            program.same(&example)
                && source.own().is_none_or(|text| Some(text) == example.source.as_deref())
        })
}

pub const PROGRAM_FILES: [(&str, &str); 4] = [
    ("Program", "json"),
    ("Johnny program", "ram"),
    ("Assembly", "asm"),
    ("MARIE assembly", "mas"),
];

pub const SET_FILES: [(&str, &str); 2] = [("Instruction set", "json"), ("Johnny microcode", "mc")];

pub struct AppState {
    pub mode: UiMode,

    // Of the Assembly and Machine tabs, the first was the last one left.
    on_text: bool,

    pub machine: Machine,

    // The program of the loaded machine as text.
    pub source: Source,

    // The preset whose machine is loaded; editing its set does not make it another one's.
    pub preset: usize,

    // The machines of the other presets with their program names and texts.
    pub others: Vec<(usize, Machine, Option<String>, Source)>,

    // What Ctrl+Z takes back, by preset.
    pub(super) histories: [History; PRESETS.len()],

    pub exercises: Exercises,

    // Off shows the simple view, on shows everything.
    pub advanced: bool,

    pub running: bool,
    pub speed: usize,

    pub program_name: Option<String>,

    pub show_memory: bool,
    pub show_registers: bool,
    pub show_control_unit: bool,
    pub show_alu: bool,
    pub show_console: bool,
    // Whether the advanced view was waiting for a number in the last frame.
    asked: bool,

    pub status_message: String,

    pub debug: Option<DebugState>,

    pub last_tick: Instant,
    pub time_accumulator: f64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            mode: UiMode::Machine,
            on_text: false,

            machine: Machine::new(),
            source: Source::default(),
            preset: 0,
            others: Vec::new(),
            histories: Default::default(),

            exercises: Exercises::new(exercise::bundled()),

            advanced: false,

            running: false,
            speed: 16,

            program_name: None,

            show_memory: true,
            show_registers: true,
            show_control_unit: true,
            show_alu: true,
            show_console: true,
            asked: false,

            status_message: String::new(),

            debug: None,

            last_tick: Instant::now(),
            time_accumulator: 0.0,
        }
    }

    // To another tab.
    pub fn go(&mut self, mode: UiMode) {
        match self.mode {
            UiMode::Assembly => self.on_text = true,
            UiMode::Machine => self.on_text = false,
            _ => {}
        }

        self.mode = mode;
        self.exercises.asking = false;
    }

    // Run, Step and Check run what the Assembly tab shows, so a changed text goes into the memory
    // first; also from the Exercises tab, if that is where the user came from. False if it has
    // mistakes.
    fn ready(&mut self) -> bool {
        self.holds_text() || self.assemble()
    }

    // Whether the memory holds the text of the tab in use. The Machine tab has none.
    fn holds_text(&mut self) -> bool {
        let on_text = match self.mode {
            UiMode::Assembly => true,
            UiMode::Machine => false,
            _ => self.on_text,
        };

        if !on_text {
            return true;
        }

        self.source.follow(&self.machine);

        self.source.in_memory(&self.machine)
    }

    pub fn step(&mut self) {
        if self.ready() {
            self.machine.step();
            self.sync_running();
        }
    }

    // Starts and pauses. A halted program starts over.
    pub fn run_or_pause(&mut self) {
        if self.running {
            self.running = false;
        } else if self.ready() {
            if self.machine.halted {
                self.machine.restart();
                self.status_message.clear();
            }

            self.last_tick = Instant::now();
            self.running = true;
        }
    }

    pub fn restart(&mut self) {
        self.running = false;

        if self.ready() {
            self.machine.restart();
            self.status_message = "Started over".to_string();
        }
    }

    // Puts the text of the Assembly tab into the memory; false if it has mistakes.
    pub fn assemble(&mut self) -> bool {
        self.running = false;

        let program = match self.source.outcome(&self.machine.instruction_set) {
            Ok(program) => Program {
                name: String::new(),
                entry_point: program.entry_point,
                memory: program.memory.clone(),
                instruction_set: None,
                source: None,
            },

            Err(errors) => {
                let (line, message) = &errors[0];
                let more = match errors.len() {
                    1 => String::new(),
                    count => format!(", and {} more", count - 1),
                };

                self.status_message = format!("Could not assemble: line {line}: {message}{more}");
                return false;
            }
        };

        if let Err(error) = program.check_on(&self.machine.instruction_set) {
            self.status_message = format!("Could not assemble: {error}");
            return false;
        }

        let what = "assembling the text".to_string();
        self.replace(what, false, |state| state.put_memory(&program));

        self.status_message = "Assembled into the memory".to_string();

        true
    }

    // The same program with a line changed: its breakpoints stay.
    pub(super) fn put_memory(&mut self, program: &Program) {
        let breakpoints = std::mem::take(&mut self.machine.breakpoints);
        let ahead = self.machine.take_sent_ahead();

        program.apply(&mut self.machine);

        self.running = false;
        self.machine.breakpoints = breakpoints;
        self.machine.input = ahead;
    }

    // Runs the program through every case of the picked exercise.
    pub fn check_exercise(&mut self) {
        let preset = self.exercise_machine();

        if preset != self.preset {
            self.status_message = format!(
                "Could not check: the exercise is for the {} machine, press Start to go there",
                PRESETS[preset].0
            );
            return;
        }

        if !self.ready() {
            return;
        }

        let format = self.machine.instruction_set.format;
        let exercise = self.exercises.current().clone();
        let program = Program::from_original(String::new(), &self.machine);
        let results = exercise.check(&program);
        let right = results.iter().filter(|result| result.is_ok()).count();
        let wrong = results
            .iter()
            .zip(&exercise.cases)
            .find_map(|(result, case)| Some((case, result.as_ref().err()?)));

        if wrong.is_none() {
            self.exercises.solved.insert(exercise.key());
        }

        self.status_message = match wrong {
            None => format!("Solved: all {right} cases of {} are right", exercise.title),
            Some((case, error)) => format!(
                "{right} of {} cases are right. Given {}: {error}",
                results.len(),
                case.given(format)
            ),
        };
        self.exercises.results = Some((program, results));
    }

    // What the last check said, until the program is another one.
    pub fn results(&mut self) -> Option<&[Result<u64, String>]> {
        if self.exercises.results.is_none() || !self.holds_text() {
            return None;
        }

        let (program, results) = self.exercises.results.as_ref()?;

        program
            .same(&Program::from_original(String::new(), &self.machine))
            .then_some(results.as_slice())
    }

    // Whether the machine holds a bundled example nobody has changed.
    fn holds_example(&self) -> bool {
        is_example(self.preset, &self.machine, &self.source)
    }

    // Whether Start Empty would erase a program someone made. The machine of the exercise need not
    // be the loaded one.
    pub fn erases_own_program(&self) -> bool {
        let preset = self.exercise_machine();

        let (machine, source) = if preset == self.preset {
            (&self.machine, &self.source)
        } else {
            match self.others.iter().find(|(slot, ..)| *slot == preset) {
                Some((_, machine, _, source)) => (machine, source),
                None => return false,
            }
        };

        let empty = Program::from_original(String::new(), machine).memory.is_empty()
            && source.own().is_none_or(|text| text.trim().is_empty());

        !empty && !is_example(preset, machine, source)
    }

    pub fn exercise_machine(&self) -> usize {
        self.exercises
            .current()
            .machine_for(self.preset, &self.machine.instruction_set)
    }

    // On its machine. An example makes room for the solution, a program of the user's stays.
    pub fn start_exercise(&mut self) {
        self.switch(self.exercise_machine());

        if self.holds_example() {
            self.clear();
        }

        self.exercises.started = true;
        self.go(UiMode::Machine);
        self.status_message = format!(
            "Started {}",
            self.exercises.current().title
        );
    }

    // The same with nothing in the memory, whoever made what was there.
    pub fn start_empty(&mut self) {
        self.switch(self.exercise_machine());
        self.clear();
        self.start_exercise();
    }

    pub fn back(&mut self) {
        self.running = false;

        if self.machine.back() {
            self.status_message = "Stepped back".to_string();
        }
    }

    pub fn sync_running(&mut self) {
        if self.machine.halted {
            self.running = false;
        }
    }

    // Runs the instructions that came due since the last tick.
    pub fn tick(&mut self, now: Instant) {
        if !self.running || self.machine.waiting {
            return;
        }

        let secs_per_instruction = 1.0 / self.speed as f64;
        // Clamped so a stall (file dialog, waiting for input) is not replayed as a burst. Slow
        // speeds tick once per instruction, a little late, so the clamp is on top of one.
        let dt = (now - self.last_tick)
            .as_secs_f64()
            .min(secs_per_instruction + 0.1);
        self.last_tick = now;

        self.time_accumulator += dt;
        let steps = (self.time_accumulator / secs_per_instruction).floor() as usize;

        if self.machine.run_steps(steps) {
            self.running = false;
            let machine = &self.machine;
            let text = |cell: u16| machine.instruction_set.format.operand_text(cell as i32);

            // Off a breakpoint, the format stopped it on an instruction that kept the pc, which
            // the next fetch reads again.
            self.status_message = match machine
                .next_fetch()
                .filter(|cell| machine.breakpoints.contains(cell))
            {
                Some(cell) => format!("Breakpoint at {}", text(cell)),
                None => format!("Stopped at {}", text(machine.next_cell())),
            };
        }

        self.time_accumulator -= steps as f64 * secs_per_instruction;

        self.sync_running();
    }

    // A program that starts to wait for a number gets the console to type it in, also where the user
    // hid it. Only then, so it can be hidden again.
    pub fn show_console_when_asked(&mut self) {
        let asks = self.advanced && self.machine.waiting;

        self.show_console |= asks && !self.asked;
        self.asked = asks;
    }

    // How long until the next instruction is due, if one is.
    pub fn due(&self) -> Option<Duration> {
        let left = 1.0 / self.speed as f64 - self.time_accumulator;

        (self.running && !self.machine.waiting).then(|| Duration::from_secs_f64(left.max(0.0)))
    }

    pub fn status(&self) -> &'static str {
        if self.machine.halted {
            "Halted"
        } else if self.machine.waiting {
            "Waiting for input"
        } else if self.running {
            "Running"
        } else {
            "Ready"
        }
    }

    // Everything that decides which panels are shown and where.
    pub fn layout(&self) -> impl PartialEq + use<> {
        (
            self.mode,
            self.advanced,
            [
                self.show_memory,
                self.show_registers,
                self.show_control_unit,
                self.show_alu,
                self.show_console,
            ],
            self.preset,
            self.machine.instruction_set.format,
        )
    }

    // Each preset has its own machine, so switching back and forth loses nothing.
    pub fn switch(&mut self, preset: usize) {
        if preset == self.preset {
            return;
        }

        let (machine, name, source) =
            match self.others.iter().position(|(slot, ..)| *slot == preset) {
                Some(index) => {
                    let (_, machine, name, source) = self.others.remove(index);

                    (machine, name, source)
                }

                None => {
                    let mut machine = Machine::new();
                    machine.instruction_set = InstructionSet::presets()[preset].clone();

                    (machine, None, Source::default())
                }
            };

        let machine = std::mem::replace(&mut self.machine, machine);
        let name = std::mem::replace(&mut self.program_name, name);
        let source = std::mem::replace(&mut self.source, source);

        self.others.push((self.preset, machine, name, source));
        self.preset = preset;
        self.exercises.results = None;

        self.running = false;
        self.status_message = format!("{} machine", PRESETS[preset].0);
    }

    // The picker: another preset's machine as it was left, with an example the first time, or
    // this one's set back if it was changed.
    pub fn pick(&mut self, preset: usize) {
        if preset != self.preset {
            let first = !self.others.iter().any(|(slot, ..)| *slot == preset);

            self.switch(preset);

            if first {
                self.load_first_example();
            }
        } else if preset_of(&self.machine.instruction_set).is_none() {
            self.machine.instruction_set = InstructionSet::presets()[preset].clone();
            self.machine.fit_to_cells();
            self.running = false;
            self.status_message = format!("Restored the {} instruction set", PRESETS[preset].0);
        }
    }

    // So that a machine nobody used yet has something to run. Not a change to undo.
    pub fn load_first_example(&mut self) {
        if let Some(example) = EXAMPLES.iter().find(|example| example.preset == self.preset) {
            let program = example.program();

            self.status_message = format!("Loaded {}", program.name);
            self.put(program);
        }
    }

    // A preset's set goes to that preset's machine, any other set to a machine of its format.
    fn route(&mut self, set: &InstructionSet) {
        let presets = InstructionSet::presets();
        let target = preset_of(set).or_else(|| {
            (set.format != self.machine.instruction_set.format)
                .then(|| presets.iter().position(|preset| preset.format == set.format))
                .flatten()
        });

        if let Some(preset) = target {
            self.switch(preset);
        }
    }

    pub fn use_set(&mut self, set: InstructionSet) {
        self.route(&set);

        self.status_message = format!("Loaded the {} instruction set", set.name);
        self.machine.instruction_set = set;
        self.machine.fit_to_cells();
    }

    pub fn load(&mut self, program: Program) {
        if let Some(set) = &program.instruction_set {
            self.route(set);
        }

        self.status_message = format!("Loaded {}", program.name);
        self.replace(format!("loading {}", program.name), true, |state| state.put(program));
    }

    // The program onto the loaded machine, whatever its set.
    pub(super) fn put(&mut self, program: Program) {
        program.apply(&mut self.machine);

        self.running = false;
        self.source = Source::typed(&program.source.unwrap_or_default());
        self.program_name = Some(program.name).filter(|name| !name.is_empty());
    }

    // The programs of every machine with their sets, for the next launch.
    pub fn saved_programs(&self) -> String {
        let programs: Vec<(usize, Program)> = self
            .others
            .iter()
            .map(|(preset, machine, name, source)| (*preset, kept(machine, name, source)))
            .chain([(self.preset, kept(&self.machine, &self.program_name, &self.source))])
            .collect();

        serde_json::to_string(&programs).unwrap_or_default()
    }

    // What the last launch left: its programs, or an example on the first one, and its machine.
    pub fn restore(&mut self, programs: Option<&str>, picked: Option<usize>) {
        match programs {
            Some(programs) => self.restore_programs(programs),
            None => self.load_first_example(),
        }

        // Picking the loaded machine again would undo the changes to its set.
        if let Some(preset) = picked
            && preset < PRESETS.len()
            && preset != self.preset
        {
            self.pick(preset);
        }

        self.status_message.clear();
    }

    // Leaves out what no longer loads. A program whose set fails its check, as one left half
    // edited, gets the machine's own set back.
    fn restore_programs(&mut self, saved: &str) {
        let programs: Vec<(usize, Value)> = serde_json::from_str(saved).unwrap_or_default();

        for (preset, program) in programs {
            let Ok(mut program) = serde_json::from_value::<Program>(program) else {
                continue;
            };

            if preset < PRESETS.len() && program.check().is_err() {
                program.instruction_set = Some(InstructionSet::presets()[preset].clone());
            }

            if preset < PRESETS.len() && program.check().is_ok() {
                self.switch(preset);
                self.put(program);
            }
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.machine.reset();
        self.status_message = "Reset".to_string();
    }

    pub fn clear(&mut self) {
        self.status_message = "Memory cleared".to_string();
        self.replace("clearing the memory".to_string(), true, Self::erase);
    }

    fn erase(&mut self) {
        self.running = false;
        self.machine.clear();
        self.source = Source::default();
        self.program_name = None;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pick_file(&mut self, name: &str, extensions: &[&str], open: fn(&mut Self, &Path)) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(name, extensions)
            .pick_file()
        {
            open(self, &path);
        }
    }

    // A browser hands the file over some frames later.
    #[cfg(target_arch = "wasm32")]
    fn pick_file(&mut self, name: &str, extensions: &[&str], open: fn(&mut Self, &Path)) {
        crate::web::pick(name, extensions, open);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_file(&mut self, name: &str, kinds: &[(&str, &str)], save: fn(&mut Self, &Path)) {
        if let Some(path) = kinds
            .iter()
            .fold(rfd::FileDialog::new(), |dialog, (kind, extension)| {
                dialog.add_filter(*kind, &[*extension])
            })
            .set_file_name(format!("{name}.{}", kinds[0].1))
            .save_file()
        {
            save(self, &path);
        }
    }

    // A browser has no dialog for the name and the kind: a menu picks the kind.
    #[cfg(target_arch = "wasm32")]
    fn save_file(&mut self, name: &str, kinds: &[(&str, &str)], save: fn(&mut Self, &Path)) {
        save(self, Path::new(&format!("{name}.{}", kinds[0].1)));
    }

    pub fn open_program(&mut self) {
        self.pick_file(
            "Program",
            &["json", "ram", "asm", "mas"],
            Self::open_program_at,
        );
    }

    // A file dropped on the window or named on the command line: a program, an instruction set
    // or exercises. The three share .json and are told apart by their fields, not by which of
    // them loads, so that a mistake in a file is reported as what the file is.
    pub fn open(&mut self, path: &Path) {
        let json: Value = if has_extension(path, "json") {
            read_text(path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default()
        } else {
            Value::Null
        };
        let has = |field: &str| json.get(field).is_some();

        if has_extension(path, "mc") || has("definitions") {
            self.open_set_at(path);
        } else if json.is_array() || has("cases") || has("task") {
            self.open_exercises_at(path);
        } else {
            self.open_program_at(path);
        }
    }

    pub fn open_exercises(&mut self) {
        self.pick_file("Exercises", &["json"], Self::open_exercises_at);
    }

    pub fn open_exercises_at(&mut self, path: &Path) {
        match exercise::load(path) {
            Ok(list) => {
                self.status_message = match list.len() {
                    1 => "Opened 1 exercise".to_string(),
                    count => format!("Opened {count} exercises"),
                };
                let solved = std::mem::take(&mut self.exercises.solved);
                self.exercises = Exercises { solved, ..Exercises::new(list) };
                self.go(UiMode::Exercises);
            }

            Err(error) => {
                self.status_message = format!("Could not open exercises: {error}");
            }
        }
    }

    // The set of a preset's machine, as switching to it would find it.
    fn set_of(&self, preset: usize) -> InstructionSet {
        match self.others.iter().find(|(slot, ..)| *slot == preset) {
            Some((_, machine, ..)) => machine.instruction_set.clone(),
            None if preset == self.preset => self.machine.instruction_set.clone(),
            None => InstructionSet::presets()[preset].clone(),
        }
    }

    // An .asm file does not say which machine it is for: the one it has the fewest mistakes on,
    // the loaded one before the others.
    fn machine_of(&self, text: &str) -> usize {
        std::iter::once(self.preset)
            .chain(0..PRESETS.len())
            .min_by_key(|preset| {
                assemble_lines(text, &self.set_of(*preset)).map_or_else(|errors| errors.len(), |_| 0)
            })
            .unwrap_or(self.preset)
    }

    pub fn open_program_at(&mut self, path: &Path) {
        // Johnny's words run on any machine of them, as in Johnny, else on Johnny's, preset 1.
        let onto_johnny = is_ram(path) && !self.machine.instruction_set.format.johnny_compatible();
        let preset = if onto_johnny {
            1
        } else if has_extension(path, "asm")
            && let Ok(text) = read_text(path)
        {
            self.machine_of(&text)
        } else {
            self.preset
        };

        match Program::load(path, &self.set_of(preset)) {
            Ok(program) => {
                let moved = preset != self.preset;

                self.switch(preset);
                self.load(program);

                if moved {
                    self.status_message += &format!(" on the {} machine", PRESETS[preset].0);
                    self.reword_last();
                }
            }

            Err(error) => {
                let mas = has_extension(path, "mas");

                self.status_message = format!("Could not load program: {error}");

                // Text with mistakes opens on the Assembly tab, to be fixed there.
                if (mas || has_extension(path, "asm"))
                    && let Ok(text) = read_text(path)
                {
                    if mas {
                        self.route(&InstructionSet::marie());
                    } else {
                        self.switch(preset);
                    }

                    let name = path
                        .file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned());
                    let what = format!("opening {}", name.as_deref().unwrap_or("the file"));

                    self.status_message = format!("Could not load program: {error}");
                    self.replace(what, true, |state| {
                        state.erase();
                        state.source = Source::typed(&text);
                        state.program_name = name;
                    });
                    self.go(UiMode::Assembly);
                }
            }
        }
    }

    // Text from the Assembly tab is a text file, unless said otherwise.
    pub fn save_program(&mut self) {
        self.save_program_as(if self.mode == UiMode::Assembly { 2 } else { 0 });
    }

    // With one of PROGRAM_FILES offered first.
    pub fn save_program_as(&mut self, kind: usize) {
        let name = self
            .program_name
            .clone()
            .unwrap_or_else(|| "program".to_string());
        let mut kinds = PROGRAM_FILES;
        kinds.rotate_left(kind);

        self.save_file(&name, &kinds, Self::save_program_at);
    }

    // The program as it was loaded or typed, so a saved one runs again. Only a .ram file holds
    // the memory as it is now, as in Johnny. Text on the Assembly tab that is not in the memory
    // yet is the program there, so its words are saved and not those of the one before it.
    pub fn save_program_at(&mut self, path: &Path) {
        let name = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let marie = InstructionSet::marie();
        let set = &self.machine.instruction_set;
        let is_text = has_extension(path, "asm")
            || has_extension(path, "mas")
                && (&set.format, &set.definitions) == (&marie.format, &marie.definitions);

        let mut program = if is_ram(path) {
            Program::from_machine(name.clone(), &self.machine)
        } else {
            Program {
                source: self.source.own().map(str::to_string),
                ..Program::from_original(name.clone(), &self.machine)
            }
        };
        let mut note = "";

        if !is_ram(path)
            && !Program::from_machine(String::new(), &self.machine)
                .same(&Program::from_original(String::new(), &self.machine))
        {
            note = ", without what running it changed in the memory";
        }

        if self.mode == UiMode::Assembly {
            self.source.follow(&self.machine);

            if !self.source.in_memory(&self.machine) {
                note = match self.source.outcome(set) {
                    Ok(typed) => {
                        program.memory = as_read(&typed.memory, &set.format);
                        program.entry_point = typed.entry_point;

                        ""
                    }
                    Err(_) if is_text => "",
                    Err(_) => ", with the words of the memory, as the text has mistakes",
                };
            }
        }

        // The Assembly tab saves the text it shows, also half typed.
        let saved = if is_text && self.mode == UiMode::Assembly {
            write_text(path, &self.source.text)
        } else {
            program.save(path)
        };

        match saved {
            Ok(()) => {
                self.program_name = Some(name);
                self.status_message = format!("Saved to {}{note}", path.display());
            }

            Err(error) => {
                self.status_message = format!("Could not save program: {error}");
            }
        }
    }

    pub fn open_instruction_set(&mut self) {
        self.pick_file("Instruction set", &["json", "mc"], Self::open_set_at);
    }

    pub fn open_set_at(&mut self, path: &Path) {
        let mc = has_extension(path, "mc");
        let format = self.machine.instruction_set.format;

        // Microcode only, so it runs on this machine's words if they are Johnny's, and only if
        // their codes and cells hold its instructions.
        let loaded = InstructionSet::load(path).and_then(|mut set| {
            if mc && format.johnny_compatible() {
                set.format = format;
                set.check()?;
            }

            Ok(set)
        });

        match loaded {
            Ok(set) => {
                if mc && !format.johnny_compatible() {
                    self.route(&InstructionSet::johnny());
                }

                self.use_set(set);
            }

            Err(error) => {
                self.status_message = format!("Could not load instruction set: {error}");
            }
        }
    }

    // With one of SET_FILES offered first.
    pub fn save_set_as(&mut self, kind: usize) {
        let name = self.machine.instruction_set.name.clone();
        let mut kinds = SET_FILES;
        kinds.rotate_left(kind);

        self.save_file(&name, &kinds, Self::save_set_at);
    }

    // A name ending in .mc saves Johnny microcode, anything else JSON.
    pub fn save_set_at(&mut self, path: &Path) {
        match self.machine.instruction_set.save(path) {
            Ok(()) => {
                self.status_message = format!("Saved to {}", path.display());
            }

            Err(error) => {
                self.status_message = format!("Could not save instruction set: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utilities::temp_path;

    #[test]
    fn a_set_that_matches_no_preset_is_custom() {
        for (index, preset) in InstructionSet::presets().into_iter().enumerate() {
            assert_eq!(preset_of(&preset), Some(index), "{}", preset.name);
        }

        let mut renamed = InstructionSet::lmc();
        renamed.definitions[0].mnemonic = "PLUS".to_string();
        let mut smaller = InstructionSet::marie();
        smaller.format.cells = Some(100);

        assert_eq!(preset_of(&renamed), None);
        assert_eq!(preset_of(&smaller), None);
    }

    #[test]
    fn run_on_the_assembly_tab_runs_the_text_it_shows() {
        let mut state = AppState::new();
        state.switch(3);
        state.mode = UiMode::Assembly;
        state.source.text = "loop INP\nOUT\nBRA loop ; again".to_string();
        state.machine.breakpoints.insert(1);

        state.run_or_pause();

        assert!(state.running);
        assert_eq!(state.machine.memory.read(2), 600);
        assert!(state.machine.breakpoints.contains(&1));

        // Another comment is no other program: the run goes on where it is.
        state.running = false;
        state.machine.push_input(5);
        state.step();
        state.source.text.push_str(" and again");
        state.step();
        assert_eq!(state.machine.output, "5\n");

        // A mistake runs nothing and says where it is.
        state.source.text = "INP\nTAKE 4\nBRA x".to_string();
        state.step();
        assert_eq!((state.machine.cpu.pc, state.machine.instructions), (2, 2));
        assert_eq!(
            state.status_message,
            "Could not assemble: line 2: unknown mnemonic TAKE, and 1 more"
        );

        // The other tabs run the memory.
        state.mode = UiMode::Machine;
        state.step();
        assert_eq!(state.machine.instructions, 3);
    }

    #[test]
    fn a_halted_program_runs_again_as_it_was_loaded() {
        let mut state = AppState::new();
        state.load_first_example();

        for _ in 0..2 {
            state.run_or_pause();
            state.machine.run_steps(100);
            state.sync_running();

            assert!(state.machine.halted && !state.running);
            assert_eq!(state.machine.output, "5\n4\n3\n2\n1\n");
        }
    }

    // They were dropped, and the program waited for them again.
    #[test]
    fn numbers_sent_after_a_halt_are_read_by_the_next_run() {
        let mut state = AppState::new();
        state.switch(3);
        state.go(UiMode::Assembly);
        state.source.text = "INP\nOUT\nHLT".to_string();
        state.run_or_pause();

        // 6 is left over from the first run, and is not for the second.
        for value in [5, 6] {
            state.machine.push_input(value);
        }

        for (text, sent, output) in [
            ("INP\nOUT\nHLT", 7, "5\n"),
            ("INP\nOUT\nHLT ; the same program", 8, "7\n"),
            ("INP\nOUT\nOUT\nHLT", 9, "8\n"),
        ] {
            state.machine.run_steps(10);
            state.sync_running();
            assert_eq!((state.machine.halted, state.machine.output.as_str()), (true, output));

            state.source.text = text.to_string();
            state.machine.push_input(sent);
            state.run_or_pause();
            assert_eq!(state.machine.input, [sent], "{text}");
        }

        // Read by hand while halted, there is nothing left to keep. Reset drops the rest.
        state.machine.run_steps(10);
        state.machine.push_input(1);
        state.machine.manual(crate::machine::MicroOp::Input);
        state.machine.restart();
        assert!(state.machine.input.is_empty());
        state.machine.push_input(2);
        state.reset();
        assert!(state.machine.input.is_empty());
    }

    // Assembling the text for the run dropped them, and Restart those sent after a halt too.
    #[test]
    fn numbers_sent_before_a_new_text_runs_are_read_by_it() {
        for halted in [false, true] {
            for restarted in [false, true] {
                let mut state = AppState::new();
                state.switch(3);
                state.go(UiMode::Assembly);

                if halted {
                    state.source.text = "HLT".to_string();
                    state.machine.push_input(6);
                    state.run_or_pause();
                    state.machine.run_steps(10);
                    state.sync_running();
                    assert!(state.machine.halted);
                }

                state.source.text = "INP\nOUT\nHLT".to_string();
                state.machine.push_input(5);

                if restarted {
                    state.restart();
                    state.restart();
                }

                state.run_or_pause();
                state.machine.run_steps(10);
                assert_eq!(state.machine.output, "5\n", "halted {halted}, restarted {restarted}");
            }
        }

        // In the middle of a run, what it left unread is not for the next.
        let mut state = AppState::new();
        state.switch(3);
        state.go(UiMode::Assembly);
        state.source.text = "INP\nOUT\nHLT".to_string();

        for value in [5, 6] {
            state.machine.push_input(value);
        }

        state.step();
        state.restart();
        assert!(state.machine.input.is_empty());
    }

    #[test]
    fn a_program_is_saved_as_it_was_typed_with_its_text() {
        let mut state = AppState::new();
        state.switch(3);
        state.mode = UiMode::Assembly;
        state.source.text = "LDA n ; mine\nADD n\nSTA n\nHLT\nn DAT 4\n".to_string();
        assert!(state.assemble());
        state.machine.run_steps(10);
        state.mode = UiMode::Machine;
        assert_eq!(state.machine.memory.read(4), 8);

        for name in ["typed.asm", "typed.json"] {
            let path = temp_path(name);
            let text = state.source.text.clone();
            state.save_program_at(&path);
            assert!(state.status_message.ends_with("changed in the memory"), "{name}");
            state.source = Source::default();
            state.clear();
            state.open_program_at(&path);
            std::fs::remove_file(&path).unwrap();

            assert_eq!(state.source.text, text, "{name}: {}", state.status_message);
            assert_eq!(state.machine.memory.read(4), 4, "{name}");
            state.machine.run_steps(10);
        }

        // One that does not assemble yet is kept too, from the tab that shows it.
        let path = temp_path("half.asm");
        state.mode = UiMode::Assembly;
        state.source.text = "LDA n\nST".to_string();
        state.save_program_at(&path);
        state.mode = UiMode::Machine;
        state.open_program_at(&path);
        std::fs::remove_file(&path).unwrap();

        assert_eq!((state.mode, state.source.text.as_str()), (UiMode::Assembly, "LDA n\nST"));
        assert!(
            state.status_message.contains("line 1: unknown label n"),
            "{}",
            state.status_message
        );
    }

    // It was saved with the words of the memory, none here, under a text that looked right.
    #[test]
    fn text_not_assembled_yet_is_saved_with_its_own_words() {
        for (preset, text, name) in [
            (3, "INP\nOUT\nHLT\n", "typed-lmc.json"),
            (1, "TAKE 5\nHLT\n", "typed-johnny.ram"),
        ] {
            let mut state = AppState::new();
            state.switch(preset);
            state.go(UiMode::Assembly);
            state.source.text = text.to_string();
            let set = state.machine.instruction_set.clone();
            let path = temp_path(name);
            state.save_program_at(&path);
            let saved = Program::load(&path, &set).unwrap();
            std::fs::remove_file(&path).unwrap();

            assert!(saved.is_text(text, &set), "{name}: {:?}", saved.memory);
            assert_eq!(state.status_message, format!("Saved to {}", path.display()));
            // The run on the other tabs is left as it was.
            assert_eq!(state.machine.original.read(0), 0);
        }

        // Text with mistakes has no words, so the file says whose it holds.
        let mut state = AppState::new();
        state.switch(3);
        state.go(UiMode::Assembly);
        state.source.text = "INP\nTAKE 5\n".to_string();
        let path = temp_path("mistaken.json");
        state.save_program_at(&path);
        let saved = Program::load(&path, &InstructionSet::lmc()).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(saved.source.as_deref(), Some("INP\nTAKE 5\n"));
        assert!(
            state.status_message.ends_with("with the words of the memory, as the text has mistakes"),
            "{}",
            state.status_message
        );
    }

    #[test]
    fn a_saved_program_that_no_longer_loads_leaves_the_others() {
        let mut state = AppState::new();
        state.load_first_example();
        state.pick(3);
        state.pick(4);
        // As from a version with an instruction this one does not know.
        let saved = state.saved_programs().replacen("\"Nop\"", "\"Newer\"", 1);

        let mut next = AppState::new();
        next.restore(Some(&saved), Some(3));

        assert_eq!(next.others.iter().filter(|(preset, ..)| *preset == 4).count(), 1);
        assert_eq!(next.program_name.as_deref(), Some("Countdown"));
        assert_eq!(next.machine.instruction_set, InstructionSet::lmc());
        assert_eq!(next.preset, 3);
    }

    #[test]
    fn every_program_is_there_again_at_the_next_launch() {
        let mut state = AppState::new();
        state.load_first_example();
        state.pick(4);
        state.source.text = "Load X\nHal".to_string();
        state.machine.instruction_set.definitions[0].mnemonic = "Call".to_string();
        state.pick(6);
        state.machine.instruction_set.fetch.clear();
        let count = state.machine.memory.read(0);
        state.pick(3);
        state.machine.run_steps(5);
        state.machine.instruction_set.definitions[0].mnemonic = "PLUS".to_string();

        let mut next = AppState::new();
        next.restore(Some(&state.saved_programs()), Some(state.preset));

        assert_eq!(next.preset, 3);
        assert_eq!(next.machine.instruction_set.definitions[0].mnemonic, "PLUS");
        assert_eq!(next.program_name.as_deref(), Some("Countdown"));
        assert_eq!(next.machine.memory.read(0), 901);
        assert_eq!(next.status_message, "");

        next.pick(4);
        assert_eq!(next.source.text, "Load X\nHal");
        assert_eq!(next.machine.instruction_set.definitions[0].mnemonic, "Call");
        next.pick(6);
        assert_eq!(next.machine.instruction_set, InstructionSet::sap1());
        assert_eq!(next.machine.memory.read(0), count);
        next.pick(0);
        assert!(next.machine.memory.read(0) != 0);

        // A value from another version, or a machine that is no more, leaves the rest alone.
        for saved in ["", "[[9, {}]]", "{"] {
            next.restore(Some(saved), Some(9));
            assert_eq!(next.preset, 0);
        }

        // The first launch, and one after a version that kept only the machine.
        for (picked, preset) in [(None, 0), (Some(4), 4)] {
            let mut first = AppState::new();
            first.restore(None, picked);

            assert_eq!(first.preset, preset);
            assert!(first.machine.memory.read(0) != 0);
        }
    }

    #[test]
    fn an_exercise_is_checked_on_its_machine_with_the_text_on_the_tab() {
        let mut state = AppState::new();
        state.exercises.pick(1);
        state.pick(3);
        state.start_exercise();
        assert_eq!(state.mode, UiMode::Machine);
        state.go(UiMode::Assembly);
        // The example it came with is gone.
        assert_eq!((state.machine.memory.read(0), state.source.text.as_str()), (0, ""));
        state.source.text = "INP\nSTA a\nINP\nSUB a\nOUT\nHLT\na DAT".to_string();
        state.check_exercise();

        assert_eq!(
            state.status_message,
            "1 of 3 cases are right. Given 12, 30: printed 18 instead of 42"
        );
        assert!(state.exercises.solved.is_empty());

        state.source.text = state.source.text.replace("SUB", "ADD");
        state.check_exercise();

        assert!(state.status_message.starts_with("Solved: all 3 cases"), "{}", state.status_message);
        assert!(state.exercises.is_solved(state.exercises.current()));

        // Still so after another file was open.
        state.open_exercises_at(Path::new("assets/exercises.json"));
        let list = &state.exercises.list;
        assert_eq!(list.iter().filter(|exercise| state.exercises.is_solved(exercise)).count(), 1);
        state.exercises.pick(1);
        state.go(UiMode::Assembly);

        // From the Exercises tab, the text of the tab just left counts too.
        state.source.text = state.source.text.replace("ADD", "SUB");
        state.go(UiMode::Exercises);
        state.check_exercise();
        assert!(state.status_message.starts_with("1 of 3"), "{}", state.status_message);
        state.source.text = state.source.text.replace("SUB", "ADD");
        state.check_exercise();
        assert!(state.status_message.starts_with("Solved"), "{}", state.status_message);

        // The verdict goes with the program it is for, in the text and in the memory.
        assert!(state.results().is_some_and(|results| results.len() == 3));
        state.source.text = state.source.text.replace("ADD", "SUB");
        assert!(state.results().is_none());
        state.source.text = state.source.text.replace("SUB", "ADD");
        assert!(state.results().is_some());
        state.go(UiMode::Machine);
        state.machine.edit(0, 0);
        assert!(state.results().is_none());

        // One for any machine is not checked on one that reads no numbers.
        state.pick(1);
        state.check_exercise();
        assert!(state.status_message.contains("Little Man Computer"), "{}", state.status_message);
        state.pick(3);

        // One for Johnny.
        state.exercises.pick(16);
        state.check_exercise();
        assert_eq!(
            state.status_message,
            "Could not check: the exercise is for the Johnny machine, press Start to go there"
        );
        state.start_exercise();
        assert_eq!(state.preset, 1);

        // A program of the user's own stays.
        state.exercises.pick(0);
        state.pick(3);
        state.start_exercise();
        assert_eq!(state.machine.memory.read(3), 106);
    }

    #[test]
    fn start_empty_asks_only_before_it_erases_a_program_of_the_users_own() {
        let mut state = AppState::new();

        // The example it came with, then nothing at all.
        assert!(!state.erases_own_program());
        state.clear();
        assert!(!state.erases_own_program());

        // Text that is not in the memory yet, blank lines, and a cell typed on the Machine tab.
        state.source.text = "; mine".to_string();
        assert!(state.erases_own_program());
        state.source.text = "\n  \n".to_string();
        assert!(!state.erases_own_program());
        state.source.text.clear();
        state.machine.edit(4, 7);
        assert!(state.erases_own_program());

        // The exercise for Johnny leaves this one alone, and nobody has been there yet.
        state.exercises.pick(16);
        assert!(!state.erases_own_program());
        state.start_empty();
        assert_eq!((state.preset, state.mode), (1, UiMode::Machine));
        assert!(state.exercises.started);
        assert_eq!(state.status_message, format!("Started {}", state.exercises.current().title));

        // The program that counts is Johnny's, also seen from another machine.
        state.machine.edit(0, 1005);
        state.pick(0);
        assert_eq!(state.machine.memory.read(4), 7);
        assert!(state.erases_own_program());
        state.start_empty();
        assert_eq!((state.preset, state.machine.memory.read(0)), (1, 0));
        state.pick(0);
        assert_eq!(state.machine.memory.read(4), 7);
    }

    #[test]
    fn a_file_on_the_window_opens_as_what_it_is() {
        let mut state = AppState::new();
        let set = temp_path("dropped-set.json");
        let mut named = InstructionSet::lmc();
        named.name = "Ours".to_string();
        std::fs::write(&set, serde_json::to_string(&named).unwrap()).unwrap();

        state.open(&set);
        std::fs::remove_file(&set).unwrap();
        assert_eq!(state.machine.instruction_set.name, "Ours", "{}", state.status_message);

        state.open(Path::new("assets/exercises.json"));
        assert_eq!((state.mode, state.exercises.list.len()), (UiMode::Exercises, 21));

        // One exercise, without a list around it.
        let single = temp_path("single.json");
        std::fs::write(&single, r#"{"title": "A", "task": "", "cases": [{"output": [1]}]}"#).unwrap();
        state.go(UiMode::Machine);
        state.open(&single);
        std::fs::remove_file(&single).unwrap();
        assert_eq!((state.mode, state.exercises.list.len()), (UiMode::Exercises, 1));

        state.open(Path::new("assets/marie-echo.json"));
        assert_eq!((state.preset, state.machine.memory.read(0)), (4, 0x5000));

        // A program that carries no set.
        state.pick(0);
        state.open(Path::new("assets/countdown.json"));
        assert_eq!((state.preset, state.machine.memory.read(0)), (0, 266));
        assert_eq!(state.status_message, "Loaded countdown");

        // Text goes to the machine that knows its mnemonics, also with a mistake in it.
        state.open(Path::new("tests/programs/lmc-divide.asm"));
        assert_eq!((state.preset, state.machine.memory.read(0)), (3, 901));
        assert_eq!(
            state.status_message,
            "Loaded lmc-divide on the Little Man Computer machine"
        );

        let path = temp_path("mistake.asm");
        std::fs::write(&path, "Load X\nSubtt X\nOutput\nHalt\nX, Dec 5").unwrap();
        state.open(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!((state.preset, state.mode), (4, UiMode::Assembly));
        assert_eq!(state.source.outcome(&InstructionSet::marie()).as_ref().err().unwrap().len(), 1);

        // A mistake in a JSON file is reported as what the file is, not as a broken program.
        for (text, message) in [
            (
                r#"[{"title": "A", "task": "", "cases": [{"ouput": [1]}]}]"#,
                "Could not open exercises: exercise 1: unknown field `ouput`",
            ),
            (
                r#"{"title": "A", "task": ""}"#,
                "Could not open exercises: exercise 1: missing field `cases`",
            ),
            (
                r#"{"name": "A", "definitions": [{"code": 300, "mnemonic": "X", "opcode": "Nop"}]}"#,
                "Could not load instruction set: instruction codes must be between 0 and 255",
            ),
            (r#"{"name": "A", "memory": []}"#, "Could not load program: missing field"),
            ("{", "Could not load program: EOF"),
        ] {
            let path = temp_path("mistake.json");
            std::fs::write(&path, text).unwrap();
            state.open(&path);
            std::fs::remove_file(&path).unwrap();

            assert!(state.status_message.starts_with(message), "{}", state.status_message);
        }
    }

    #[test]
    fn every_preset_keeps_its_own_machine_and_changed_set() {
        let mut state = AppState::new();
        let sum = EXAMPLES.iter().find(|example| example.preset == 1).unwrap();

        state.load(sum.program());

        assert_eq!((state.preset, state.machine.memory.read(0)), (1, 1010));

        // Picked for the first time, a machine comes with an example.
        state.pick(3);

        assert_eq!(state.machine.instruction_set, InstructionSet::lmc());
        assert_eq!(state.machine.memory.read(0), 901);
        assert_eq!(state.program_name.as_deref(), Some("Countdown"));

        state.machine.memory.write(0, 902);
        state.machine.instruction_set.definitions[0].mnemonic = "PLUS".to_string();
        state.pick(1);

        assert_eq!(state.machine.memory.read(0), 1010);
        assert_eq!(state.program_name.as_deref(), Some("Sum of two cells"));

        state.pick(3);

        assert_eq!(state.machine.memory.read(0), 902);
        assert_eq!(preset_of(&state.machine.instruction_set), None);

        // Picked again, the machine gets its set back and keeps its memory.
        state.pick(3);

        assert_eq!(state.machine.instruction_set, InstructionSet::lmc());
        assert_eq!(state.machine.memory.read(0), 902);
        assert_eq!(state.others.len(), 2);
    }

    #[test]
    fn a_set_of_another_format_goes_to_a_machine_of_that_format() {
        let mut state = AppState::new();
        state.machine.memory.write(0, 0x0a0b);

        let microcode = InstructionSet::from_mc("mine", &"0\n".repeat(200)).unwrap();
        state.use_set(microcode);

        assert_eq!(state.preset, 1);
        assert_eq!(state.machine.instruction_set.name, "mine");

        state.pick(0);

        assert_eq!(state.machine.memory.read(0), 0x0a0b);
    }

    // As in Johnny, its files load into any machine of its words, and onto Johnny from others.
    #[test]
    fn johnny_files_load_into_a_machine_of_johnnys_words_else_onto_johnny() {
        let ram = temp_path("gui-sum.ram");
        let mc = temp_path("gui-mine.mc");
        std::fs::write(&ram, include_str!("../../assets/sum.ram")).unwrap();
        std::fs::write(&mc, "0\n".repeat(200)).unwrap();

        // Bonsai, and a Johnny-compatible format of LMC's machine, keep the file.
        let mut halting = InstructionSet::bonsai();
        halting.format.pc_overflow = crate::machine::PcOverflow::Halt;

        for (preset, set, target) in [
            (2, InstructionSet::bonsai(), 2),
            (3, halting.clone(), 3),
            (3, InstructionSet::lmc(), 1),
        ] {
            for path in [&ram, &mc] {
                let mut state = AppState::new();
                state.pick(preset);
                state.machine.instruction_set = set.clone();
                state.machine.memory.write(0, 5);

                if is_ram(path) {
                    state.open_program_at(path);
                } else {
                    state.open_set_at(path);
                }

                assert_eq!(state.preset, target, "{path:?} on {}", set.name);

                if is_ram(path) {
                    assert_eq!(state.machine.memory.read(0), 1010);
                } else {
                    assert!(state.machine.instruction_set.name.ends_with("gui-mine"));
                }

                if target == preset {
                    assert_eq!(state.machine.instruction_set.format, set.format);
                } else {
                    state.pick(preset);

                    assert_eq!(state.machine.memory.read(0), 5);
                }
            }
        }

        std::fs::remove_file(&ram).unwrap();
        std::fs::remove_file(&mc).unwrap();
    }

    // On LMC, on Johnny with signed cells, and from Standard onto that Johnny machine.
    #[test]
    fn a_file_without_a_set_is_checked_against_the_machine_it_lands_on() {
        let json = temp_path("gui-setless.json");
        let ram = temp_path("gui-signed.ram");
        std::fs::write(
            &json,
            r#"{"name":"countdown","entry_point":0,"memory":[266,2560,3082,266,2054,1793,65280,0,0,0,5]}"#,
        )
        .unwrap();
        std::fs::write(&ram, include_str!("../../assets/sum.ram")).unwrap();

        let mut signed = InstructionSet::johnny();
        signed.format.data_encoding = crate::machine::DataEncoding::Lmc;

        for (preset, set, path, from, name) in [
            (3, InstructionSet::lmc(), &json, 3, "LMC"),
            (1, signed.clone(), &ram, 1, "Johnny"),
            (1, signed, &ram, 0, "Johnny"),
        ] {
            let mut state = AppState::new();
            state.switch(preset);
            state.machine.instruction_set = set;
            state.switch(from);
            state.open_program_at(path);

            assert_eq!(
                (state.preset, state.machine.memory.read(0)),
                (from, 0),
                "{path:?} from {from}"
            );
            assert_eq!(
                state.status_message,
                format!(
                    "Could not load program: every word of the {name} set is between -999 and 999"
                )
            );
        }

        std::fs::remove_file(&json).unwrap();
        std::fs::remove_file(&ram).unwrap();
    }

    #[test]
    fn microcode_the_machines_codes_cannot_hold_is_refused() {
        // Code 15 is mc=0 alone.
        let mc = temp_path("gui-wide.mc");
        std::fs::write(&mc, format!("{}7\n", "0\n".repeat(150))).unwrap();

        let mut state = AppState::new();
        state.pick(1);
        state.machine.instruction_set.format.codes = Some(11);
        let before = state.machine.instruction_set.clone();

        state.open_set_at(&mc);
        std::fs::remove_file(&mc).unwrap();

        assert_eq!(state.machine.instruction_set, before);
        assert_eq!(
            state.status_message,
            "Could not load instruction set: instruction codes must be between 0 and 10"
        );
    }

    #[test]
    fn save_set_writes_microcode_for_mc_names_and_says_why_it_cannot() {
        let mc = temp_path("gui-saved.mc");
        let mut state = AppState::new();

        state.save_set_at(&mc);

        assert!(!mc.exists());
        assert_eq!(
            state.status_message,
            "Could not save instruction set: a .mc file holds Johnny's words: radix 10, 2 code \
             digits and 3 operand digits"
        );

        state.pick(1);
        state.save_set_at(&mc);
        let text = std::fs::read_to_string(&mc).unwrap();
        state.open_set_at(&mc);
        std::fs::remove_file(&mc).unwrap();

        assert!(text.starts_with("8\r\n2\r\n3\r\n5\r\n0\r\n"));
        assert!(text.ends_with(
            "\r\nFETCH\r\nTAKE\r\nADD\r\nSUB\r\nSAVE\r\nJMP\r\nTST\r\nINC\r\nDEC\r\nNULL\r\nHLT"
        ));
        assert_eq!(state.preset, 1);
        assert_eq!(
            state.status_message,
            format!("Loaded the {} instruction set", state.machine.instruction_set.name)
        );
    }

    // As Reset would, so Save works at once: through Open Set, the format tab and the picker.
    #[test]
    fn fewer_cells_take_the_entry_point_round_into_them() {
        let path = temp_path("gui-small.json");
        let mut small = InstructionSet::johnny();
        small.format.cells = Some(100);
        small.save(&path).unwrap();

        let mut state = AppState::new();
        state.pick(1);
        state.machine.entry_point = 510;
        state.open_set_at(&path);
        std::fs::remove_file(&path).unwrap();

        assert_eq!((state.preset, state.machine.entry_point), (1, 10));
        Program::from_machine("x".to_string(), &state.machine)
            .check()
            .unwrap();

        state.machine.entry_point = 510;
        state.machine.instruction_set.format.cells = Some(50);
        egui::Context::default()
            .run_ui(egui::RawInput::default(), |ui| {
                crate::app::instruction_mode::show(ui, &mut state);
            })
            .textures_delta
            .clear();

        assert_eq!(state.machine.entry_point, 10);

        // Bonsai's few codes leave room for a fourth operand digit, and the picker takes it back.
        state.pick(2);
        state.machine.instruction_set.format.codes = Some(6);
        state.machine.instruction_set.format.operand_digits = 4;
        state.machine.instruction_set.check().unwrap();
        state.machine.entry_point = 5010;
        state.pick(2);

        assert_eq!(state.machine.entry_point, 10);
    }

    #[test]
    fn a_slow_run_ticks_once_per_instruction_at_the_same_speed() {
        let mut state = AppState::new();
        state.speed = 1;
        state.running = true;
        let start = state.last_tick;

        state.tick(start + Duration::from_millis(400));

        let due = state.due().unwrap();

        assert_eq!(state.machine.cpu.pc, 0);
        assert!((Duration::from_millis(590)..=Duration::from_millis(600)).contains(&due));

        // Woken when it is due, the instruction runs; a long stall is not replayed as a burst.
        state.tick(start + Duration::from_millis(1001));

        assert_eq!(state.machine.cpu.pc, 1);

        state.tick(start + Duration::from_secs(10));

        assert_eq!(state.machine.cpu.pc, 2);

        state.back();

        assert_eq!((state.machine.cpu.pc, state.running, state.due()), (1, false, None));

        // Frames that come a little after the instruction was due do not slow the run down.
        let mut state = AppState::new();
        state.speed = 10;
        state.running = true;
        let start = state.last_tick;

        for frame in 1..=100 {
            state.tick(start + Duration::from_millis(108 * frame));
        }

        assert!((107..=108).contains(&state.machine.cpu.pc), "{}", state.machine.cpu.pc);
    }

    // JMP 00 in 01 keeps the PC on 00, from where the fetch reads 01 again.
    #[test]
    fn a_stop_on_an_instruction_that_keeps_the_pc_names_its_cell() {
        use crate::machine::MicroOp::*;

        let mut state = AppState::new();
        let machine = &mut state.machine;
        machine.instruction_set.fetch = vec![PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        machine.instruction_set.format.stop_when_pc_stays = true;
        machine.memory.load(&[0, 0x0700]);
        state.speed = MAX_SPEED;
        state.running = true;
        let start = state.last_tick;

        state.tick(start + Duration::from_secs(1));

        assert_eq!((state.running, state.machine.cpu.pc), (false, 0));
        assert_eq!(state.status_message, "Stopped at 01");
    }

    // NOP moves the PC on as well, so the PC never stops on the breakpoint at 3.
    #[test]
    fn a_breakpoint_is_named_by_its_cell_also_when_the_fetch_moves_the_pc_first() {
        use crate::machine::MicroOp::*;

        let mut state = AppState::new();
        state.machine.instruction_set.fetch = vec![PcInc, PcToAb, RamToDb, DbToIns, InsToMc];
        state.machine.breakpoints.insert(3);
        state.speed = MAX_SPEED;
        state.running = true;
        let start = state.last_tick;

        state.tick(start + Duration::from_secs(1));

        assert_eq!((state.running, state.machine.cpu.pc), (false, 2));
        assert_eq!(state.status_message, "Breakpoint at 03");
    }

    #[test]
    fn a_mas_file_switches_to_the_marie_machine() {
        let path = temp_path("gui-switch.mas");
        std::fs::write(&path, "Input\nOutput\nHalt\n").unwrap();

        let mut state = AppState::new();
        let program = Program::load(&path, &state.machine.instruction_set).unwrap();
        std::fs::remove_file(&path).unwrap();
        state.load(program);

        assert_eq!(PRESETS[state.preset].0, "MARIE");
        assert_eq!(state.machine.instruction_set, InstructionSet::marie());
        assert_eq!(state.machine.memory.data()[..3], [0x5000, 0x6000, 0x7000]);
    }
}
