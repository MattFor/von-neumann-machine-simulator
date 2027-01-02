use std::collections::{HashSet, VecDeque};

use super::gui_state::{AppState, kept};
use super::source::Source;
use crate::machine::{Edit, InstructionSet};
use crate::program::Program;

// Whichever is reached first; the last change can be undone however large it is.
const MAX_CHANGES: usize = 100;
const MAX_BYTES: usize = 4 * 1024 * 1024;

// The changes made by hand on one machine, the last one at the end of each list. Every change
// holds what was there on its other side, so undoing one gives the change that redoes it.
#[derive(Default)]
pub struct History {
    undo: VecDeque<Change>,
    redo: VecDeque<Change>,

    // The last change is a cell someone is still typing or dragging, one change however many
    // words it goes through.
    open: bool,
}

enum Change {
    Cell(Edit),
    Program(Box<Replaced>),

    // The text, as Source::own gives it.
    Text(Option<String>),
}

struct Replaced {
    // As in "Undid loading Sum", and the message it left in the status bar.
    what: String,
    message: String,

    // With the set only if that changed too.
    program: Program,

    // None for a text put into the memory: the text and the breakpoints stay as they are.
    breakpoints: Option<HashSet<u16>>,

    // The text right after the change, to tell what was typed since.
    left: Option<String>,
}

impl Change {
    fn size(&self) -> usize {
        let replaced = match self {
            Self::Cell(_) => return size_of::<Self>(),
            Self::Text(text) => return size_of::<Self>() + text.as_ref().map_or(0, String::len),
            Self::Program(replaced) => replaced,
        };
        let program = &replaced.program;
        let set = program.instruction_set.as_ref().map_or(0, |set| {
            set.definitions
                .iter()
                .map(|definition| size_of_val(definition) + definition.mnemonic.len() + definition.micro.len())
                .sum()
        });

        size_of::<Self>()
            + size_of::<Replaced>()
            + size_of_val(&program.memory[..])
            + program.source.as_ref().map_or(0, String::len)
            + replaced.left.as_ref().map_or(0, String::len)
            + set
    }
}

impl History {
    fn push(&mut self, change: Change) {
        self.redo.clear();
        self.undo.push_back(change);
        self.trim();
    }

    // The oldest go first, but never the next one to undo or redo.
    fn trim(&mut self) {
        let sizes = self.undo.iter().chain(&self.redo).map(Change::size);
        let mut bytes: usize = sizes.sum();

        while bytes > MAX_BYTES || self.undo.len() + self.redo.len() > MAX_CHANGES {
            let list = if self.undo.len() > 1 { &mut self.undo } else { &mut self.redo };

            if list.len() < 2 {
                break;
            }

            bytes -= list.pop_front().map_or(0, |change| change.size());
        }
    }
}

impl AppState {
    // Puts the cells edited since the last call into the history. `ended` once nobody types or
    // drags any more, so that the next word is a change of its own.
    pub fn note_edits(&mut self, ended: bool) {
        let history = &mut self.histories[self.preset];

        for edit in std::mem::take(&mut self.machine.edited) {
            let same = matches!(history.undo.back(), Some(Change::Cell(last)) if last.address == edit.address);

            if !(history.open && same) {
                history.push(Change::Cell(edit));
                history.open = true;
            }
        }

        if ended && std::mem::take(&mut history.open) {
            // Typed back to what it was.
            history.undo.pop_back_if(|change| {
                matches!(change, Change::Cell(edit) if *edit == self.machine.cell(edit.address))
            });
        }
    }

    // Runs `change`, which puts another program onto the loaded machine, as one change to undo.
    // `text` tells whether it replaces the text and the breakpoints as well.
    pub(super) fn replace(&mut self, what: String, text: bool, change: impl FnOnce(&mut Self)) {
        self.note_edits(true);

        let mut before = self.replaced(what, text, true);
        change(self);
        let after = self.replaced(String::new(), text, true).program;
        let program = &mut before.program;

        if program.instruction_set == after.instruction_set {
            program.instruction_set = None;

            if (&program.memory, program.entry_point, &program.source)
                == (&after.memory, after.entry_point, &after.source)
                && before.breakpoints.as_ref().is_none_or(|before| *before == self.machine.breakpoints)
            {
                return;
            }
        }

        before.left = after.source;
        before.message.clone_from(&self.status_message);
        self.histories[self.preset].push(Change::Program(Box::new(before)));
    }

    fn replaced(&self, what: String, text: bool, set: bool) -> Replaced {
        let mut program = kept(&self.machine, &self.program_name, &self.source);

        if !text {
            program.source = None;
        }

        if !set {
            program.instruction_set = None;
        }

        Replaced {
            what,
            message: String::new(),
            program,
            breakpoints: text.then(|| self.machine.breakpoints.clone()),
            left: None,
        }
    }

    // The text a program left behind, if someone typed in it since.
    fn typed_over(&self) -> Option<&Option<String>> {
        match self.histories[self.preset].undo.back()? {
            Change::Program(last) if last.breakpoints.is_some() && last.left.as_deref() != self.source.own() => {
                Some(&last.left)
            }
            _ => None,
        }
    }

    // The status bar says more about the program than when it was put there.
    pub(super) fn reword_last(&mut self) {
        if let Some(Change::Program(last)) = self.histories[self.preset].undo.back_mut() {
            last.message.clone_from(&self.status_message);
        }
    }

    // What the button beside the message in the status bar undoes: only what the message tells.
    pub fn offers_undo(&self) -> Option<&str> {
        if self.typed_over().is_some() {
            return None;
        }

        match self.histories[self.preset].undo.back()? {
            Change::Program(last) if last.breakpoints.is_some() && last.message == self.status_message => {
                Some(&last.what)
            }
            _ => None,
        }
    }

    pub fn undo(&mut self) {
        self.note_edits(true);

        // What was typed goes back on its own first, not with the program it was typed over.
        if let Some(text) = self.typed_over().cloned() {
            self.histories[self.preset].undo.push_back(Change::Text(text));
        }

        if let Some(change) = self.histories[self.preset].undo.pop_back() {
            let (what, change) = self.swap(change);

            self.status_message = format!("Undid {what}");
            self.histories[self.preset].redo.push_back(change);
            self.histories[self.preset].trim();
        }
    }

    pub fn redo(&mut self) {
        self.note_edits(true);

        if let Some(change) = self.histories[self.preset].redo.pop_back() {
            let (what, change) = self.swap(change);

            self.status_message = format!("Redid {what}");
            self.histories[self.preset].undo.push_back(change);
            self.histories[self.preset].trim();
        }
    }

    // Puts back what the change holds; what it was, and the change the other way.
    fn swap(&mut self, change: Change) -> (String, Change) {
        match change {
            Change::Cell(edit) => {
                let address = self.machine.instruction_set.format.operand_text(edit.address as i32);

                (
                    format!("the change of cell {address}"),
                    Change::Cell(self.machine.put_back(edit)),
                )
            }

            Change::Program(replaced) => {
                let Replaced { what, program, breakpoints, .. } = *replaced;
                let set: Option<&InstructionSet> = program.instruction_set.as_ref();
                let mut now = self.replaced(what.clone(), breakpoints.is_some(), set.is_some());

                match breakpoints {
                    Some(breakpoints) => {
                        self.put(program);
                        self.machine.breakpoints = breakpoints;
                        now.left = self.source.own().map(str::to_string);
                    }
                    None => self.put_memory(&program),
                }

                (what, Change::Program(Box::new(now)))
            }

            Change::Text(text) => {
                let now = self.source.own().map(str::to_string);
                self.source = Source::typed(&text.unwrap_or_default());

                ("the changes to the text".to_string(), Change::Text(now))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::gui_state::UiMode;
    use crate::program::EXAMPLES;

    fn words(state: &AppState) -> Vec<i32> {
        (0..4).map(|cell| state.machine.read(cell)).collect()
    }

    fn edit(state: &mut AppState, address: usize, word: i32) {
        state.machine.edit(address, word);
        state.note_edits(true);
    }

    fn lmc() -> AppState {
        let mut state = AppState::new();
        state.switch(3);
        state
    }

    #[test]
    fn edited_cells_go_back_one_by_one_and_forth_again() {
        let mut state = lmc();

        edit(&mut state, 0, 901);
        edit(&mut state, 1, 902);
        edit(&mut state, 0, 105);

        state.undo();
        assert_eq!(state.status_message, "Undid the change of cell 00");
        assert_eq!(words(&state), [901, 902, 0, 0]);

        state.undo();
        state.undo();
        state.undo();
        assert_eq!(words(&state), [0; 4]);

        state.redo();
        state.redo();
        assert_eq!(state.status_message, "Redid the change of cell 01");
        assert_eq!(words(&state), [901, 902, 0, 0]);

        // Another change leaves nothing to redo.
        edit(&mut state, 3, 7);
        state.redo();
        assert_eq!(words(&state), [901, 902, 0, 7]);
    }

    #[test]
    fn a_number_typed_digit_by_digit_is_one_change() {
        let mut state = lmc();

        for word in [1, 12, 123] {
            state.machine.edit(0, word);
            state.note_edits(false);
        }

        state.note_edits(true);
        edit(&mut state, 0, 5);

        state.undo();
        assert_eq!(words(&state)[0], 123);
        state.undo();
        assert_eq!(words(&state)[0], 0);

        // Typed back to what it was, there is nothing to undo.
        edit(&mut state, 1, 9);
        state.machine.edit(0, 4);
        state.note_edits(false);
        edit(&mut state, 0, 0);
        state.undo();
        assert_eq!(words(&state), [0; 4]);
    }

    // The word the program left is back in the memory, but not after it has started over.
    #[test]
    fn a_cell_a_run_changed_goes_back_to_the_run_or_to_the_start() {
        for restarted in [false, true] {
            let mut state = lmc();
            edit(&mut state, 0, 5);
            state.machine.memory.write(0, 99);
            edit(&mut state, 0, 7);

            if restarted {
                state.machine.restart();
            }

            state.undo();
            assert_eq!(words(&state)[0], if restarted { 5 } else { 99 });
            assert_eq!(state.machine.original.read(0), 5);
        }
    }

    #[test]
    fn a_program_comes_back_with_its_text_name_and_breakpoints() {
        let mut state = lmc();
        let example = EXAMPLES.iter().find(|example| example.preset == 3).unwrap();

        state.source.text = "INP ; mine\nHLT\n".to_string();
        state.mode = UiMode::Assembly;
        assert!(state.assemble());
        state.program_name = Some("mine".to_string());
        state.machine.breakpoints.insert(1);
        let mine = words(&state);

        state.load(example.program());
        let loaded = words(&state);
        assert_eq!(state.offers_undo(), Some(format!("loading {}", example.program().name)).as_deref());

        state.clear();
        assert_eq!(state.offers_undo(), Some("clearing the memory"));

        state.undo();
        assert_eq!((words(&state), state.offers_undo()), (loaded.clone(), None));

        state.undo();
        assert_eq!(words(&state), mine);
        assert_eq!(state.source.own(), Some("INP ; mine\nHLT\n"));
        assert_eq!(state.program_name.as_deref(), Some("mine"));
        assert!(state.machine.breakpoints.contains(&1));

        state.redo();
        assert_eq!(words(&state), loaded);
        assert!(state.machine.breakpoints.is_empty());

        // The button would undo the cell, not what the message tells.
        state.load(EXAMPLES[0].program());
        state.switch(3);
        state.clear();
        edit(&mut state, 0, 1);
        state.status_message = "Memory cleared".to_string();
        assert_eq!(state.offers_undo(), None);
    }

    #[test]
    fn a_text_typed_after_a_load_goes_back_before_the_load_does() {
        let mut state = lmc();
        let example = EXAMPLES.iter().find(|example| example.preset == 3).unwrap();
        edit(&mut state, 0, 105);
        state.load(example.program());
        let (loaded, text) = (words(&state), state.source.text.clone());
        assert!(state.offers_undo().is_some());

        state.source.text = "INP ; mine\n".to_string();
        assert_eq!(state.offers_undo(), None);

        state.undo();
        assert_eq!(state.status_message, "Undid the changes to the text");
        assert_eq!((words(&state), &state.source.text), (loaded.clone(), &text));

        state.undo();
        assert_eq!(words(&state)[0], 105);

        state.redo();
        state.redo();
        assert_eq!((words(&state), state.source.own()), (loaded, Some("INP ; mine\n")));
    }

    #[test]
    fn a_program_loaded_again_gives_its_breakpoints_back() {
        let mut state = lmc();
        let example = EXAMPLES.iter().find(|example| example.preset == 3).unwrap();
        state.load(example.program());
        state.machine.breakpoints.insert(1);
        state.load(example.program());
        assert!(state.machine.breakpoints.is_empty());

        state.undo();
        assert!(state.machine.breakpoints.contains(&1));
    }

    // Undone cells would land in another program otherwise.
    #[test]
    fn assembling_is_a_change_that_leaves_the_text() {
        let mut state = lmc();
        edit(&mut state, 0, 105);
        state.go(UiMode::Assembly);
        state.source.text = "OUT\nHLT\n".to_string();
        assert!(state.assemble());
        assert_eq!((words(&state)[0], state.offers_undo()), (902, None));

        // The same text again is no change.
        assert!(state.assemble());

        state.undo();
        assert_eq!(state.status_message, "Undid assembling the text");
        assert_eq!((words(&state)[0], state.source.text.as_str()), (105, "OUT\nHLT\n"));

        state.undo();
        assert_eq!(words(&state)[0], 0);
    }

    #[test]
    fn every_machine_has_changes_of_its_own_and_the_first_example_is_none() {
        let mut state = AppState::new();
        state.restore(None, Some(3));
        let first = words(&state);

        state.undo();
        assert_eq!(words(&state), first);

        edit(&mut state, 0, 1);
        state.pick(1);
        let johnny = words(&state);
        state.undo();
        assert_eq!(words(&state), johnny);

        state.pick(3);
        state.undo();
        assert_eq!(words(&state), first);
    }

    // The set only goes back if the program brought another one.
    #[test]
    fn a_changed_set_stays_unless_the_program_replaced_it() {
        let mut state = lmc();
        state.machine.instruction_set.definitions[0].mnemonic = "PLUS".to_string();
        edit(&mut state, 0, 105);
        state.load(EXAMPLES.iter().find(|example| example.preset == 3).unwrap().program());
        assert_ne!(state.machine.instruction_set.definitions[0].mnemonic, "PLUS");
        state.undo();
        assert_eq!(state.machine.instruction_set.definitions[0].mnemonic, "PLUS");

        state.clear();
        state.machine.instruction_set.definitions[0].mnemonic = "SUM".to_string();
        state.undo();
        assert_eq!(state.machine.instruction_set.definitions[0].mnemonic, "SUM");
        assert_eq!(words(&state)[0], 105);
    }

    #[test]
    fn the_history_stays_within_its_limits_but_keeps_the_last_change() {
        let mut state = lmc();

        for word in 1..=150 {
            edit(&mut state, 0, word);
        }

        assert_eq!(state.histories[3].undo.len(), MAX_CHANGES);

        // Texts of 1.5 MB, then one over the limit on its own.
        for (length, left) in [(3 << 19, 2), (3 << 19, 2), (3 << 19, 2), (5 << 20, 1)] {
            state.source.text = format!(";{}", "x".repeat(length));
            state.clear();
            let history = &state.histories[3];
            let bytes: usize = history.undo.iter().map(Change::size).sum();

            assert!(history.undo.len() == 1 || bytes <= MAX_BYTES, "{bytes}");
            assert!(history.undo.len() >= left || length < 5 << 20);
        }

        state.undo();
        assert_eq!(state.source.text.len(), (5 << 20) + 1);
        state.redo();
        assert!(state.source.text.is_empty());
    }
}
