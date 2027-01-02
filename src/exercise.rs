use std::path::Path;

use serde::Deserialize;

use crate::cli::MACHINES;
use crate::machine::{Format, InstructionSet, Machine, MicroOp, Stop};
use crate::program::Program;
use crate::utilities::read_text;

// A task and the cases a program has to get right. The files are written by hand, so a
// misspelled field is an error instead of a case that always passes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub title: String,
    pub task: String,

    // A name as --machine takes it; without one the exercise is for any machine.
    #[serde(default)]
    pub machine: Option<String>,

    #[serde(default = "most_steps")]
    pub max_steps: usize,

    pub cases: Vec<Case>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Case {
    pub input: Vec<i32>,
    pub output: Vec<i32>,

    // Cells and their numbers, for machines without IN or OUT: set before the run, and expected
    // after it. Addresses are decimal.
    pub before: Vec<(u16, i32)>,
    pub after: Vec<(u16, i32)>,
}

impl Exercise {
    // What a solved exercise is remembered by. Titles alone repeat, across machines and files.
    pub fn key(&self) -> String {
        format!("{}\n{}\n{}", self.machine.as_deref().unwrap_or_default(), self.title, self.task)
    }
}

fn most_steps() -> usize {
    100_000
}

// Check runs in the window's own thread, so a program that never halts must not hold it for long.
const STEP_LIMIT: usize = 10_000_000;

// A file holds one exercise or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum Saved {
    Many(Vec<serde_json::Value>),
    One(serde_json::Value),
}

pub fn bundled() -> Vec<Exercise> {
    parse(include_str!("../assets/exercises.json")).expect("the bundled exercises are valid")
}

pub fn load(path: &Path) -> anyhow::Result<Vec<Exercise>> {
    parse(&read_text(path)?)
}

fn parse(text: &str) -> anyhow::Result<Vec<Exercise>> {
    let values = match serde_json::from_str(text)? {
        Saved::Many(values) => values,
        Saved::One(value) => vec![value],
    };

    anyhow::ensure!(!values.is_empty(), "the file holds no exercise");

    values
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            let number = index + 1;
            let exercise: Exercise = serde_json::from_value(value)
                .map_err(|error| anyhow::anyhow!("exercise {number}: {error}"))?;

            anyhow::ensure!(
                !exercise.cases.is_empty(),
                "exercise {number} has no cases to check"
            );

            anyhow::ensure!(
                (1..=STEP_LIMIT).contains(&exercise.max_steps),
                "exercise {number}: max_steps must be between 1 and {STEP_LIMIT}"
            );

            if let Some(name) = &exercise.machine {
                anyhow::ensure!(
                    exercise.preset().is_some(),
                    "exercise {number}: unknown machine {name}, it is one of {}",
                    MACHINES.join(", ")
                );
            }

            Ok(exercise)
        })
        .collect()
}

fn list(values: impl IntoIterator<Item = impl ToString>) -> String {
    let values: Vec<String> = values.into_iter().map(|value| value.to_string()).collect();

    if values.is_empty() {
        "nothing".to_string()
    } else {
        values.join(", ")
    }
}

fn cells(cells: &[(u16, i32)], format: Format) -> impl Iterator<Item = String> {
    cells.iter().map(move |&(cell, value)| {
        format!("cell {} = {value}", format.operand_text(cell.into()))
    })
}

impl Case {
    // With the addresses as the machine writes them.
    pub fn given(&self, format: Format) -> String {
        list(self.input.iter().map(i32::to_string).chain(cells(&self.before, format)))
    }

    pub fn expected(&self, format: Format) -> String {
        list(self.output.iter().map(i32::to_string).chain(cells(&self.after, format)))
    }
}

impl Exercise {
    // Its machine, by its place in InstructionSet::presets.
    pub fn preset(&self) -> Option<usize> {
        let name = self.machine.as_ref()?;

        MACHINES
            .iter()
            .position(|machine| machine.eq_ignore_ascii_case(name))
    }

    // Its machine; for any machine the picked one, or LMC when that has no input or output.
    pub fn machine_for(&self, picked: usize, set: &InstructionSet) -> usize {
        let has = |ops: [MicroOp; 2]| {
            set.definitions
                .iter()
                .any(|definition| definition.steps().iter().any(|op| ops.contains(op)))
        };
        let talks = has([MicroOp::Input, MicroOp::InputToDb])
            && has([MicroOp::Output, MicroOp::DbToOut]);

        self.preset().unwrap_or(if talks { picked } else { 3 })
    }

    // For each case, how many instructions the program took, or what it got wrong. Every case
    // starts from the program as it was loaded.
    pub fn check(&self, program: &Program) -> Vec<Result<u64, String>> {
        self.cases
            .iter()
            .map(|case| self.check_case(case, program))
            .collect()
    }

    fn check_case(&self, case: &Case, program: &Program) -> Result<u64, String> {
        let mut machine = Machine::new();
        machine.keeps_history = false;
        program.apply(&mut machine);

        let format = machine.instruction_set.format;
        let keeps = machine.instruction_set.input_values();

        if let Some(value) = case.input.iter().find(|value| !keeps.contains(value)) {
            let (min, max) = (keeps.start(), keeps.end());

            return Err(format!("the input {value} does not fit this machine: {min} to {max} do"));
        }

        if let Some((cell, _)) = case
            .before
            .iter()
            .chain(&case.after)
            .find(|(cell, _)| usize::from(*cell) >= format.cells())
        {
            return Err(format!("this machine has no cell {}", format.text((*cell).into(), 1)));
        }

        // A number cut to fit, or one a fixed cell drops, would fail a right program.
        let holds = machine.instruction_set.values();

        if let Some((cell, value)) = case
            .before
            .iter()
            .chain(&case.after)
            .find(|(_, value)| !holds.contains(value))
        {
            let (cell, min, max) = (format.operand_text((*cell).into()), holds.start(), holds.end());

            return Err(format!("cell {cell} cannot hold {value} on this machine: {min} to {max} fit"));
        }

        if let Some((cell, _)) = case.before.iter().find(|(cell, _)| machine.is_fixed((*cell).into())) {
            let cell = format.operand_text((*cell).into());

            return Err(format!("cell {cell} is fixed on this machine, so it cannot be set"));
        }

        for &(cell, value) in &case.before {
            machine.edit(cell.into(), format.word(value));
        }

        for &value in &case.input {
            machine.push_input(value);
        }

        // Taken after every step, before the console cuts it.
        let mut output = String::new();
        let stop = machine.run(self.max_steps, |machine, _| {
            output.push_str(&std::mem::take(&mut machine.output));
        });

        if let Some(error) = output.lines().find_map(|line| line.strip_prefix("error: ")) {
            return Err(error.to_string());
        }

        let printed: Vec<&str> = output.lines().collect();
        let right = printed
            .iter()
            .copied()
            .eq(case.output.iter().map(i32::to_string).collect::<Vec<_>>());

        match stop {
            Stop::StepLimit => {
                return Err(format!("still running after {} instructions", self.max_steps));
            }
            Stop::NoInput if right => {
                return Err("waits for another number instead of halting".to_string());
            }
            Stop::NoInput => {
                return Err(format!("waits for more than the {} numbers given", case.input.len()));
            }
            Stop::Halted => {}
        }

        if !right {
            // Enough to see where it went wrong.
            const SHOWN: usize = 12;
            let more = if printed.len() > SHOWN { ", ..." } else { "" };
            let printed = list(printed.iter().take(SHOWN));

            return Err(format!("printed {printed}{more} instead of {}", list(&case.output)));
        }

        for &(cell, value) in &case.after {
            let found = format.value(machine.read(cell.into()));

            if found != value {
                let cell = format.operand_text(cell.into());

                return Err(format!("cell {cell} holds {found} instead of {value}"));
            }
        }

        Ok(machine.instructions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exercise_for_any_machine_starts_on_one_with_input_and_output() {
        let exercise = &bundled()[0];

        for (preset, set) in InstructionSet::presets().iter().enumerate() {
            // Johnny, Bonsai and SAP-1 read no numbers.
            let expected = if matches!(preset, 1 | 2 | 6) { 3 } else { preset };

            assert_eq!(exercise.machine_for(preset, set), expected, "{}", set.name);
            assert_eq!(bundled()[16].machine_for(preset, set), 1);
        }
    }

    fn program(text: &str, set: InstructionSet) -> Program {
        let mut program = Program::from_asm("x", text, &set).unwrap();
        program.instruction_set = Some(set);

        program
    }

    fn adding() -> Exercise {
        parse(
            r#"{"title": "Add", "task": "Add them.", "machine": "LMC", "max_steps": 50,
                "cases": [{"input": [12, 30], "output": [42]}, {"input": [0, -5], "output": [-5]}]}"#,
        )
        .unwrap()
        .remove(0)
    }

    #[test]
    fn a_right_program_passes_every_case_from_a_fresh_start() {
        let exercise = adding();
        // Counts on `sum` being 0, which it is not after a run.
        let right = "INP\nADD sum\nSTA sum\nINP\nADD sum\nOUT\nSTA sum\nHLT\nsum DAT";

        assert_eq!(exercise.preset(), Some(3));
        assert_eq!(
            exercise.check(&program(right, InstructionSet::lmc())),
            [Ok(8), Ok(8)]
        );
    }

    #[test]
    fn a_wrong_program_is_told_what_it_did() {
        let exercise = adding();

        for (text, first) in [
            ("INP\nOUT\nHLT", "printed 12 instead of 42"),
            ("HLT", "printed nothing instead of 42"),
            ("loop BRA loop", "still running after 50 instructions"),
            ("INP\nINP\nINP\nHLT", "waits for more than the 2 numbers given"),
            (
                "INP\nSTA a\nINP\nADD a\nOUT\nINP\na DAT",
                "waits for another number instead of halting",
            ),
            (
                "loop INP\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nOUT\nHLT",
                "printed 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, ... instead of 42",
            ),
        ] {
            let checked = exercise.check(&program(text, InstructionSet::lmc()));

            assert_eq!(checked[0], Err(first.to_string()), "{text}");
        }

        let divided = program("IN\nDIV 0\nHALT", InstructionSet::default());
        assert_eq!(exercise.check(&divided)[0], Err("division by zero".to_string()));
        assert_eq!(
            exercise.check(&divided)[1],
            Err("the input -5 does not fit this machine: 0 to 19999 do".to_string())
        );
    }

    #[test]
    fn cells_stand_in_for_input_and_output() {
        let exercise = &parse(
            r#"[{"title": "Add", "task": "", "cases":
                [{"before": [[100, 6], [101, 7]], "after": [[102, 13]]}]}]"#,
        )
        .unwrap()[0];
        let johnny = |text| program(text, InstructionSet::johnny());

        assert_eq!(exercise.cases[0].given(Format::johnny()), "cell 100 = 6, cell 101 = 7");
        assert_eq!(exercise.cases[0].expected(Format::johnny()), "cell 102 = 13");
        assert_eq!(
            exercise.check(&johnny("TAKE 100\nADD 101\nSAVE 102\nHLT")),
            [Ok(4)]
        );
        assert_eq!(
            exercise.check(&johnny("TAKE 100\nSAVE 102\nHLT")),
            [Err("cell 102 holds 6 instead of 13".to_string())]
        );
        assert_eq!(
            exercise.check(&program("HLT", InstructionSet::lmc())),
            [Err("this machine has no cell 100".to_string())]
        );
    }

    // A number cut to fit, or dropped by a fixed cell, once failed right programs.
    #[test]
    fn a_case_the_machine_cannot_hold_says_so() {
        for (cases, set, message) in [
            (
                r#"{"before": [[50, 5000]]}"#,
                InstructionSet::lmc(),
                "cell 50 cannot hold 5000 on this machine: -999 to 999 fit",
            ),
            (
                r#"{"after": [[14, -1]]}"#,
                InstructionSet::sap1(),
                "cell E cannot hold -1 on this machine: 0 to 255 fit",
            ),
            (
                r#"{"before": [[0, 5]]}"#,
                InstructionSet::cardiac(),
                "cell 00 is fixed on this machine, so it cannot be set",
            ),
        ] {
            let text = format!(r#"{{"title": "A", "task": "", "cases": [{cases}]}}"#);
            let halts = Program::from_machine("x".to_string(), &Machine::new());
            let program = Program {
                instruction_set: Some(set),
                ..halts
            };

            assert_eq!(parse(&text).unwrap()[0].check(&program), [Err(message.to_string())]);
        }
    }

    // A program for each bundled exercise, so that every case has a right answer.
    const SOLVED: [&str; 21] = [
        "INP\nOUT\nHLT",
        "INP\nSTA a\nINP\nADD a\nOUT\nHLT\na DAT",
        "INP\nSTA a\nINP\nSTA b\nLDA a\nSUB b\nOUT\nHLT\na DAT\nb DAT",
        "INP\nloop OUT\nBRZ done\nSUB one\nBRA loop\ndone HLT\none DAT 1",
        "INP\nSTA n\nloop LDA i\nADD one\nSTA i\nOUT\nSUB n\nBRZ done\nBRA loop\ndone HLT\n\
         n DAT\ni DAT\none DAT 1",
        "INP\nSTA a\nINP\nSTA b\nSUB a\nBRP second\nLDA a\nOUT\nHLT\nsecond LDA b\nOUT\nHLT\n\
         a DAT\nb DAT",
        "loop INP\nBRZ done\nADD sum\nSTA sum\nBRA loop\ndone LDA sum\nOUT\nHLT\nsum DAT",
        "INP\nSTA a\nINP\nloop BRZ done\nSUB one\nSTA b\nLDA p\nADD a\nSTA p\nLDA b\nBRA loop\n\
         done LDA p\nOUT\nHLT\na DAT\nb DAT\np DAT\none DAT 1",
        "INP\nSTA r\nINP\nSTA d\nloop LDA r\nSUB d\nBRP fits\nLDA q\nOUT\nLDA r\nOUT\nHLT\n\
         fits STA r\nLDA q\nADD one\nSTA q\nBRA loop\nr DAT\nd DAT\nq DAT\none DAT 1",
        "INP\nloop STA n\nSUB two\nBRP loop\nLDA n\nOUT\nHLT\nn DAT\ntwo DAT 2",
        "INP\nloop BRZ done\nSTA n\nADD sum\nSTA sum\nLDA n\nSUB one\nBRA loop\n\
         done LDA sum\nOUT\nHLT\nn DAT\nsum DAT\none DAT 1",
        "loop INP\nBRZ done\nSTA x\nSUB max\nBRP new\nBRA loop\nnew LDA x\nSTA max\nBRA loop\n\
         done LDA max\nOUT\nHLT\nx DAT\nmax DAT",
        "INP\nloop BRZ done\nSUB one\nSTA n\nLDA p\nADD p\nSTA p\nLDA n\nBRA loop\n\
         done LDA p\nOUT\nHLT\nn DAT\np DAT 1\none DAT 1",
        "INP\nloop BRZ done\nSUB one\nSTA n\nLDA a\nOUT\nADD b\nSTA t\nLDA b\nSTA a\nLDA t\n\
         STA b\nLDA n\nBRA loop\ndone HLT\nn DAT\nt DAT\na DAT 0\nb DAT 1\none DAT 1",
        "INP\nSTA a\nINP\nSTA b\nloop LDA a\nSUB b\nBRZ done\nBRP big\nLDA b\nSUB a\nSTA b\n\
         BRA loop\nbig STA a\nBRA loop\ndone LDA a\nOUT\nHLT\na DAT\nb DAT",
        "INP\nSTA a\nINP\nSTA b\nINP\nSTA c\nLDA b\nSUB a\nBRP two\nLDA a\nSTA t\nLDA b\n\
         STA a\nLDA t\nSTA b\ntwo LDA c\nSUB b\nBRP three\nLDA b\nSTA t\nLDA c\nSTA b\n\
         LDA t\nSTA c\nthree LDA b\nSUB a\nBRP done\nLDA a\nSTA t\nLDA b\nSTA a\nLDA t\n\
         STA b\ndone LDA a\nOUT\nLDA b\nOUT\nLDA c\nOUT\nHLT\na DAT\nb DAT\nc DAT\nt DAT",
        "TAKE 100\nADD 101\nSAVE 102\nHLT",
        "loop: TST 101\nJMP more\nHLT\nmore: TAKE 102\nADD 100\nSAVE 102\nDEC 101\nJMP loop",
        "loop: TST 101\nJMP more\nHLT\nmore: DEC 101\nINC 100\nJMP loop",
        "Loop, Load Sum\nAddI Ptr\nStore Sum\nLoad Ptr\nAdd One\nStore Ptr\nLoad N\nSubt One\n\
         Store N\nSkipcond 400\nJump Loop\nLoad Sum\nOutput\nHalt\n\
         Sum, Dec 0\nPtr, Hex 100\nN, Dec 5\nOne, Dec 1",
        "LDA E\nADD F\nOUT\nHLT",
    ];

    #[test]
    fn every_bundled_exercise_can_be_solved() {
        let exercises = bundled();
        assert_eq!(exercises.len(), SOLVED.len());

        for (exercise, text) in exercises.iter().zip(SOLVED) {
            // The ones for any machine on LMC.
            let set = InstructionSet::presets()[exercise.preset().unwrap_or(3)].clone();
            let checked = exercise.check(&program(text, set));

            assert!(checked.iter().all(Result::is_ok), "{}: {checked:?}", exercise.title);
        }
    }

    // A program for LMC that never reads its input must fail each of them.
    #[test]
    fn no_bundled_exercise_is_solved_by_doing_nothing() {
        for exercise in bundled() {
            let preset = exercise.preset().unwrap_or(3);
            let halt = ["HALT", "HLT", "HLT", "HLT", "Halt", "HRS", "HLT"][preset];
            let set = InstructionSet::presets()[preset].clone();
            let checked = exercise.check(&program(halt, set));

            assert!(checked.iter().any(Result::is_err), "{}", exercise.title);
        }
    }

    #[test]
    fn a_mistake_in_a_file_is_named() {
        for (text, message) in [
            ("[]", "the file holds no exercise"),
            (
                r#"{"title": "A", "task": "", "cases": []}"#,
                "exercise 1 has no cases to check",
            ),
            (
                r#"{"title": "A", "task": "", "max_steps": 10000001, "cases": [{}]}"#,
                "exercise 1: max_steps must be between 1 and 10000000",
            ),
            (
                r#"[{"title": "A", "task": "", "machine": "PDP", "cases": [{}]}]"#,
                "exercise 1: unknown machine PDP, it is one of standard, johnny, bonsai, lmc, \
                 marie, cardiac, sap1",
            ),
            (
                r#"{"title": "A", "task": "", "cases": [{"ouput": [1]}]}"#,
                "exercise 1: unknown field `ouput`, expected one of `input`, `output`, `before`, \
                 `after`",
            ),
        ] {
            assert_eq!(parse(text).unwrap_err().to_string(), message);
        }
    }
}
