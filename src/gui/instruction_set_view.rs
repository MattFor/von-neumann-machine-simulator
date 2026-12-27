use egui::Ui;
use egui::containers::menu::MenuButton;

use super::{listing, radix_drag, text_field};
use crate::machine::{Definition, InstructionSet, Machine, MicroOp, Opcode};

// Room for the longest name of a preset, MARIE's `Skipcond <0`.
const MNEMONIC_WIDTH: f32 = 110.0;

// Whether two definitions are tried for the same words at the same step of decoding, so that the
// later one loses them. A fixed operand is tried before a mask, and both before none at all.
fn overlap(a: &Definition, b: &Definition, max_operand: i32) -> bool {
    let masked = |definition: &Definition| definition.operand_mask.zip(definition.operand);

    a.code == b.code
        && match (masked(a), masked(b)) {
            (Some((mask_a, a)), Some((mask_b, b))) => (0..=max_operand)
                .any(|operand| operand & mask_a == a & mask_a && operand & mask_b == b & mask_b),
            (None, None) => a.operand == b.operand,
            _ => false,
        }
}

// For each definition, whether another one takes some of its words.
pub fn duplicates(set: &InstructionSet) -> Vec<bool> {
    let max_operand = set.limits().1;
    let definitions = &set.definitions;

    (0..definitions.len())
        .map(|index| {
            (0..definitions.len()).any(|other| {
                other != index && overlap(&definitions[index], &definitions[other], max_operand)
            })
        })
        .collect()
}

// For each definition, whether another one has its mnemonic, ignoring case, so that an .asm
// program cannot name either. Blank mnemonics are not counted: they name nothing anyway.
fn same_names(set: &InstructionSet) -> Vec<bool> {
    let definitions = &set.definitions;
    let name = |index: usize| definitions[index].mnemonic.as_str();

    (0..definitions.len())
        .map(|index| {
            !name(index).trim().is_empty()
                && (0..definitions.len())
                    .any(|other| other != index && name(other).eq_ignore_ascii_case(name(index)))
        })
        .collect()
}

// For each definition, the words that warn of what is wrong with it, and why, in full.
fn warnings(set: &InstructionSet) -> Vec<(String, String)> {
    let duplicates = duplicates(set);
    let same_names = same_names(set);

    set.definitions
        .iter()
        .enumerate()
        .map(|(index, definition)| {
            let (labels, hints): (Vec<&str>, Vec<&str>) = [
                (
                    duplicates[index],
                    "duplicate",
                    "Another instruction matches the same words, and only the first one in the \
                     list runs for them",
                ),
                (
                    same_names[index],
                    "same name",
                    "Another instruction has this mnemonic, ignoring case: the memory shows them \
                     alike, and a program saved as .asm writes their words as DAT lines, as it \
                     cannot name either",
                ),
                (
                    definition.mnemonic.trim().is_empty(),
                    "no name",
                    "Without a mnemonic the memory shows this instruction blank, and a program \
                     saved as .asm writes its words as DAT lines",
                ),
            ]
            .into_iter()
            .filter(|(warned, ..)| *warned)
            .map(|(_, label, hint)| (label, hint))
            .unzip();

            (labels.join(", "), hints.join("\n"))
        })
        .collect()
}

// A click on a step removes it, + adds one at the end.
fn edit_steps(ui: &mut Ui, steps: &mut Vec<MicroOp>) {
    let mut removed = None;

    for (step, op) in steps.iter().enumerate() {
        let (label, hint) = op.info();

        if ui
            .small_button(label)
            .on_hover_text(format!("{hint}\nClick to remove this step"))
            .clicked()
        {
            removed = Some(step);
        }
    }

    if let Some(step) = removed {
        steps.remove(step);
    }

    ui.menu_button("+", |ui| {
        for op in MicroOp::ALL {
            let (label, hint) = op.info();

            if ui.button(label).on_hover_text(hint).clicked() {
                steps.push(op);
            }
        }
    })
    .response
    .on_hover_text("Add a micro step at the end");
}

pub fn show(ui: &mut Ui, machine: &mut Machine) {
    ui.horizontal(|ui| {
        ui.label("Name");

        text_field(ui, egui::TextEdit::singleline(&mut machine.instruction_set.name), 176.0)
            .on_hover_text("The name the set is saved under");
    });

    ui.horizontal(|ui| {
        ui.label("Fetch").on_hover_text(
            "What the control unit does before every instruction: read the cell the program \
             counter points at into the instruction register, then ins->mc hands over to that \
             instruction's steps",
        );

        edit_steps(ui, &mut machine.instruction_set.fetch);
    });

    // Such a set would not load back, nor save with a program.
    if let Err(error) = machine.instruction_set.check() {
        ui.colored_label(ui.visuals().error_fg_color, error.to_string());
    }

    ui.separator();

    let mut removed = None;
    let warnings = warnings(&machine.instruction_set);

    egui::ScrollArea::vertical()
        .id_salt("instruction_set_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("instruction_set_grid")
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Code").on_hover_text(
                        "The code part of a memory word that selects this instruction",
                    );
                    ui.label("Operand").on_hover_text(
                        "Ticked, the operand is part of the instruction too, like LMC's INP (901) \
                         and OUT (902); picking it in the memory writes this operand",
                    );
                    ui.label("Mask").on_hover_text(
                        "Ticked, only the operand bits under the mask have to match, like MARIE's \
                         Skipcond, which only looks at the top two bits",
                    );
                    ui.label("Mnemonic")
                        .on_hover_text("The name shown in the memory view");
                    ui.label("Operation").on_hover_text(
                        "What the instruction does; Custom allows editing its micro steps",
                    );
                    ui.label("");
                    ui.label("");
                    ui.label("Micro steps")
                        .on_hover_text("What the control unit does, in order, after the fetch");
                    ui.end_row();

                    let format = machine.instruction_set.format;
                    let (max_code, max_operand, _) = machine.instruction_set.limits();

                    for (index, definition) in
                        machine.instruction_set.definitions.iter_mut().enumerate()
                    {
                        ui.add(
                            radix_drag(&mut definition.code, format, format.code_digits)
                                .range(0..=max_code),
                        );

                        // Always added, only greyed out: fields that come and go shift widget ids.
                        let mut operand = definition.operand.unwrap_or(0);
                        let mut fixed = definition.operand.is_some();

                        ui.horizontal(|ui| {
                            ui.add(egui::Checkbox::without_text(&mut fixed))
                                .on_hover_text("Make the operand part of this instruction");
                            ui.add_enabled(
                                fixed,
                                radix_drag(&mut operand, format, format.operand_digits)
                                    .range(0..=max_operand),
                            );
                        });

                        definition.operand = fixed.then_some(operand);

                        // A mask needs a fixed operand to compare with.
                        let mut mask = definition.operand_mask.unwrap_or(max_operand);
                        let mut masked = fixed && definition.operand_mask.is_some();

                        ui.horizontal(|ui| {
                            ui.add_enabled(fixed, egui::Checkbox::without_text(&mut masked))
                                .on_hover_text("Compare only the operand bits under the mask");
                            ui.add_enabled(
                                masked,
                                radix_drag(&mut mask, format, format.operand_digits)
                                    .range(0..=max_operand),
                            );
                        });

                        definition.operand_mask = masked.then_some(mask);

                        // Sized here: a grid cell would cut the field to the width of its heading.
                        text_field(
                            ui,
                            egui::TextEdit::singleline(&mut definition.mnemonic),
                            MNEMONIC_WIDTH,
                        );

                        let before = definition.opcode;
                        let operation_response = egui::ComboBox::from_id_salt(("operation", index))
                            .width(110.0)
                            .selected_text(format!("{:?}", definition.opcode))
                            .show_ui(ui, |ui| {
                                for candidate in Opcode::iter() {
                                    let response = ui.selectable_value(
                                        &mut definition.opcode,
                                        candidate,
                                        format!("{candidate:?}"),
                                    );

                                    response.on_hover_text(candidate.description());
                                }
                            });

                        operation_response
                            .response
                            .on_hover_text(definition.opcode.description());

                        // Custom starts from the steps of the operation it replaces.
                        if definition.opcode == Opcode::Custom && before != Opcode::Custom {
                            definition.micro = before.micro().to_vec();
                        }

                        // A menu, as for Clear: nothing brings an instruction back.
                        let name = &definition.mnemonic;

                        let mut by_key = false;

                        let menu = MenuButton::from_button(
                            egui::Button::new("Remove").frame_when_inactive(false),
                        )
                        .ui(ui, |ui| {
                            let remove = ui
                                .button(format!("Remove {name}"))
                                .on_hover_text("Delete it now. The memory stays");

                            if remove.clicked() {
                                removed = Some(index);
                                by_key = !remove.clicked_by(egui::PointerButton::Primary);
                                // Only a click of the mouse closes it by itself. Left open by
                                // Enter, it would be the menu of the next instruction.
                                ui.close();
                            }
                        })
                        .0
                        .on_hover_text("Delete this instruction from the set");

                        // Back to the row, not to the top of the window.
                        if by_key {
                            menu.request_focus();
                        }

                        // Always added: a label that comes and goes shifts widget ids and steals focus.
                        let (warning, hint) = &warnings[index];

                        ui.colored_label(ui.visuals().warn_fg_color, warning)
                            .on_hover_text(hint);

                        ui.horizontal(|ui| {
                            if definition.opcode == Opcode::Custom {
                                edit_steps(ui, &mut definition.micro);
                            } else {
                                ui.weak(listing(definition.steps()));
                            }
                        });

                        ui.end_row();
                    }
                });
        });

    if let Some(index) = removed {
        machine.instruction_set.definitions.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(mut set: InstructionSet, definition: Definition) -> Vec<bool> {
        set.definitions.push(definition);

        duplicates(&set)
    }

    #[test]
    fn only_definitions_that_match_the_same_words_are_duplicates() {
        for preset in InstructionSet::presets() {
            assert!(!duplicates(&preset).contains(&true), "{}", preset.name);
        }

        // A second ADD with no fixed operand, then one for every code 9 word but INP's and OUT's.
        let add = with(InstructionSet::lmc(), Definition {
            code: 1,
            ..Default::default()
        });
        let catch_all = with(InstructionSet::lmc(), Definition {
            code: 9,
            ..Default::default()
        });

        assert_eq!(add.iter().filter(|duplicate| **duplicate).count(), 2);
        assert!(!catch_all.contains(&true));

        // Bit 0x400 set: what Skipcond =0 matches too, but not <0 or >0.
        let marie = InstructionSet::marie();
        let skipcond = with(marie.clone(), Definition {
            code: 8,
            operand: Some(0x400),
            operand_mask: Some(0x400),
            ..Default::default()
        });
        let flagged: Vec<&str> = marie
            .definitions
            .iter()
            .map(|definition| definition.mnemonic.as_str())
            .chain([""])
            .zip(skipcond)
            .filter(|(_, duplicate)| *duplicate)
            .map(|(mnemonic, _)| mnemonic)
            .collect();

        assert_eq!(flagged, ["Skipcond =0", ""]);
    }

    // The menu stayed open on the next instruction, and each further Enter removed one more. Closed,
    // it left the keyboard at the top of the window.
    #[test]
    fn enter_removes_one_instruction_and_stays_in_the_row() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        let names = |machine: &Machine| -> Vec<String> {
            let definitions = machine.instruction_set.definitions.iter();

            definitions.map(|definition| definition.mnemonic.clone()).collect()
        };
        let before = names(&machine);

        // Draws a frame, then a few more for what it changed, and returns the last one's texts.
        let frame = |machine: &mut Machine, events: Vec<egui::Event>| {
            let mut texts = Vec::new();

            for events in [events, Vec::new(), Vec::new()] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1600.0, 900.0),
                    )),
                    time: Some(ctx.input(|input| input.time) + 0.1),
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| show(ui, machine));
                output.textures_delta.clear();
                texts = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => Some((
                            text.galley.text().to_string(),
                            text.visual_bounding_rect().center(),
                        )),
                        _ => None,
                    })
                    .collect();
            }

            texts
        };
        let key = |key| {
            [true, false]
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .to_vec()
        };

        // The third one's menu, opened with the mouse, then Tab until what is in it has the focus.
        let texts = frame(&mut machine, Vec::new());
        let (_, at) = texts.iter().filter(|(text, _)| text == "Remove").nth(2).unwrap();
        let button = |pressed| egui::Event::PointerButton {
            pos: *at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut machine, vec![egui::Event::PointerMoved(*at), button(true), button(false)]);

        let inside = format!("Remove {}", before[2]);
        let focused = |at: egui::Pos2| {
            ctx.memory(|memory| memory.focused())
                .and_then(|id| ctx.read_response(id))
                .is_some_and(|response| response.rect.contains(at))
        };
        let reached = (0..300).any(|_| {
            let texts = frame(&mut machine, key(egui::Key::Tab));
            let (_, item) = texts.iter().find(|(text, _)| *text == inside).unwrap();

            focused(*item)
        });
        assert!(reached, "{inside}");

        let texts = frame(&mut machine, key(egui::Key::Enter));
        assert!(!texts.iter().any(|(text, _)| text.starts_with("Remove ")), "{texts:?}");
        assert!(focused(*at));

        // They only open and close the next one's menu.
        for _ in 0..4 {
            frame(&mut machine, key(egui::Key::Enter));
        }

        let mut left = before;
        left.remove(2);
        assert_eq!(names(&machine), left);
    }

    // Renamed OUT to Halt and blanked INC: names the memory shows alike or blank, and .asm loses.
    #[test]
    fn mnemonics_that_are_blank_or_alike_in_any_case_are_warned_of() {
        for preset in InstructionSet::presets() {
            let warned: Vec<String> = warnings(&preset)
                .into_iter()
                .map(|(warning, _)| warning)
                .filter(|warning| !warning.is_empty())
                .collect();

            assert!(warned.is_empty(), "{}: {warned:?}", preset.name);
        }

        let mut set = InstructionSet::default();
        let named = |set: &InstructionSet, mnemonic: &str| {
            set.definitions
                .iter()
                .position(|definition| definition.mnemonic == mnemonic)
                .unwrap()
        };
        let (out, halt, inc, dec) = (
            named(&set, "OUT"),
            named(&set, "HALT"),
            named(&set, "INC"),
            named(&set, "DEC"),
        );

        set.definitions[out].mnemonic = "Halt".into();
        set.definitions[inc].mnemonic = " ".into();
        set.definitions[dec].mnemonic = String::new();

        let found = warnings(&set);

        for (index, warning) in [
            (out, "same name"),
            (halt, "same name"),
            (inc, "no name"),
            (dec, "no name"),
        ] {
            assert_eq!(found[index].0, warning, "{}", set.definitions[index].mnemonic);
            assert!(!found[index].1.is_empty());
        }

        let warned = found.iter().filter(|(warning, _)| !warning.is_empty()).count();
        assert_eq!(warned, 4);

        // The same words under the same name: both warnings, and the reasons for both.
        set.definitions.push(set.definitions[halt].clone());
        let both = &warnings(&set)[halt];

        assert_eq!(both.0, "duplicate, same name");
        assert_eq!(both.1.lines().count(), 2);
    }
}
