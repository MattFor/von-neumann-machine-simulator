use crate::assembler::{Assembled, as_read, assemble_lines};
use crate::machine::{InstructionSet, Machine};
use crate::program::Program;

pub type Outcome = Result<Assembled, Vec<(usize, String)>>;

// The program of a machine as text: typed, from an .asm file, or written from the memory.
#[derive(Default)]
pub struct Source {
    pub text: String,

    // The text last written from the memory, and the program it was written from.
    written: Option<(String, Program)>,

    // What came of the last text assembled, and the set that was for.
    outcome: Option<(String, InstructionSet, Outcome)>,
}

impl Source {
    pub fn typed(text: &str) -> Self {
        Self {
            text: text.replace("\r\n", "\n"),
            ..Self::default()
        }
    }

    // Text someone wrote, which a save keeps; not the memory written out as text.
    pub fn own(&self) -> Option<&str> {
        let written = self
            .written
            .as_ref()
            .map_or("", |(written, _)| written.as_str());

        (self.text != written).then_some(self.text.as_str())
    }

    // The program assembled, or every mistake. Kept until the text or the set changes.
    pub fn outcome(&mut self, set: &InstructionSet) -> &Outcome {
        let kept = self
            .outcome
            .take()
            .filter(|(text, made_for, _)| *text == self.text && made_for == set);

        let (.., outcome) = self.outcome.insert(kept.unwrap_or_else(|| {
            let outcome = assemble_lines(&self.text, set);

            (self.text.clone(), set.clone(), outcome)
        }));

        outcome
    }

    // Whether the text is the program of the memory. Neither what running it changed nor a new
    // comment counts.
    pub fn in_memory(&mut self, machine: &Machine) -> bool {
        let loaded = Program::from_original(String::new(), machine);
        let format = &machine.instruction_set.format;

        self.outcome(&machine.instruction_set)
            .as_ref()
            .is_ok_and(|program| {
                program.entry_point == loaded.entry_point
                    && as_read(&program.memory, format) == as_read(&loaded.memory, format)
            })
    }

    // The memory as text, over whatever is there.
    pub fn write(&mut self, machine: &Machine) {
        let program = Program::from_original(String::new(), machine);

        self.text = program.to_asm(&machine.instruction_set);
        self.written = Some((self.text.clone(), program));
    }

    // Text nobody wrote follows the memory.
    pub fn follow(&mut self, machine: &Machine) {
        if self.own().is_some() {
            return;
        }

        let program = Program::from_original(String::new(), machine);

        if !self.written.as_ref().is_some_and(|(_, from)| from.same(&program)) {
            self.write(machine);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_nobody_wrote_follows_the_memory_and_typed_text_stays() {
        let mut machine = Machine::new();
        let mut source = Source::default();

        source.follow(&machine);
        assert_eq!((source.text.as_str(), source.own()), ("", None));

        machine.edit(0, 0x0105);
        source.follow(&machine);
        assert_eq!((source.text.as_str(), source.own()), ("LOAD 5\n", None));
        assert!(source.in_memory(&machine));

        // What the program does to the memory while it runs is not part of it.
        machine.memory.write(1, 0x0a00);
        source.follow(&machine);
        assert_eq!(source.text, "LOAD 5\n");

        // A renamed instruction is written under its new name.
        machine.instruction_set.definitions[1].mnemonic = "TAKE".to_string();
        source.follow(&machine);
        assert_eq!(source.text, "TAKE 5\n");

        source.text.push_str("; mine\n");
        source.follow(&machine);
        assert_eq!(source.own(), Some("TAKE 5\n; mine\n"));
        assert!(source.in_memory(&machine));

        // Edited by hand, the memory no longer holds it.
        machine.edit(0, 0);
        source.follow(&machine);
        assert_eq!(source.own(), Some("TAKE 5\n; mine\n"));
        assert!(!source.in_memory(&machine));

        // Emptied on purpose, it stays empty.
        source.text.clear();
        source.follow(&machine);
        assert_eq!(source.own(), Some(""));
    }

    #[test]
    fn mistakes_are_kept_until_the_text_or_the_set_changes() {
        let mut set = InstructionSet::lmc();
        let mut source = Source::typed("INP\r\nTAKE 5\r\nOUT\r\nBRA nowhere");
        assert_eq!(source.text, "INP\nTAKE 5\nOUT\nBRA nowhere");

        let errors = source.outcome(&set).as_ref().err().unwrap();
        assert_eq!(
            errors[..],
            [
                (2, "unknown mnemonic TAKE".to_string()),
                (4, "unknown label nowhere".to_string())
            ]
        );

        set.definitions[3].mnemonic = "TAKE".to_string();
        assert_eq!(source.outcome(&set).as_ref().err().unwrap().len(), 1);

        source.text = "\nstart INP ; read\n\n BRA start".to_string();
        let Ok(program) = source.outcome(&set) else {
            panic!("it does not assemble");
        };

        assert_eq!((&program.memory[..], program.entry_point), (&[901, 600][..], 0));
        assert_eq!(program.cells, [(2, 0), (4, 1)]);
    }
}
