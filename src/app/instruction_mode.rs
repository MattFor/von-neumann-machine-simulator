use egui::Ui;

use super::controls::{HINT_RESTORE, kind_menu};
use super::gui_state::{AppState, PRESETS, SET_FILES, preset_of};
use crate::machine::Definition;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    ui.heading("Instruction Set");

    // Wrapped, as in the smallest window the machines run past its edge.
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Open Set")
            .on_hover_text("Load an instruction set file, or a Johnny .mc microcode file")
            .clicked()
        {
            state.open_instruction_set();
        }

        if cfg!(target_arch = "wasm32") {
            if let Some(kind) = kind_menu(
                ui,
                "Save Set",
                "Download this instruction set, micro steps included",
                &SET_FILES,
            ) {
                state.save_set_as(kind);
            }
        } else if ui
            .button("Save Set")
            .on_hover_text(
                "Save this instruction set, micro steps included, to a file: JSON, or a Johnny \
                 .mc microcode file for a name ending in .mc",
            )
            .clicked()
        {
            state.save_set_as(0);
        }

        ui.separator();

        let free = state.machine.instruction_set.free_code();

        if ui
            .add_enabled(free.is_some(), egui::Button::new("Add Instruction"))
            .on_hover_text("Add an instruction under the next free code")
            .on_disabled_hover_text("Every code is taken")
            .clicked()
            && let Some(code) = free
        {
            state.machine.instruction_set.definitions.push(Definition {
                code,
                ..Default::default()
            });
        }

        ui.separator();

        let current = preset_of(&state.machine.instruction_set);

        // The same as the machine picker, so that this one's set can be put back here too.
        for (preset, (label, hint)) in PRESETS.into_iter().enumerate() {
            // A menu, as for Clear: it takes a second click to lose the changes to the set.
            if current.is_none() && preset == state.preset {
                ui.menu_button(format!("{label}, changed"), |ui| {
                    if ui
                        .button("Put its own set back")
                        .on_hover_text(HINT_RESTORE)
                        .clicked()
                    {
                        state.pick(preset);
                    }
                })
                .response
                .on_hover_text("This machine, with an instruction set you changed");
            } else if ui
                .add(egui::Button::new(label).selected(current == Some(preset)))
                .on_hover_text(format!("{hint}. Switches to this machine"))
                .clicked()
            {
                state.pick(preset);
            }
        }
    });

    ui.separator();

    crate::gui::format_view::show(ui, &mut state.machine.instruction_set);
    state.machine.fit_to_cells();

    ui.separator();

    crate::gui::instruction_set_view::show(ui, &mut state.machine);
}

#[cfg(test)]
mod tests {
    use super::*;

    // In the smallest window the row of machines ran past the right edge, and SAP-1 was cut.
    #[test]
    fn every_machine_button_fits_the_smallest_window() {
        fn right_of(shape: &egui::Shape, label: &str) -> Option<f32> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(shape.visual_bounding_rect().right())
                }
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| right_of(shape, label)),
                _ => None,
            }
        }

        // What the 854x480 window leaves inside its margins, as for the machine view.
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(838.0, 464.0));
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);
        let mut state = AppState::new();
        let mut shapes = Vec::new();

        // A second pass, once the first has measured the row.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };

            let mut output = ctx.run_ui(input, |ui| show(ui, &mut state));
            output.textures_delta.clear();
            shapes = output.shapes;
        }

        for (label, _) in PRESETS {
            let right = shapes
                .iter()
                .find_map(|clipped| right_of(&clipped.shape, label))
                .unwrap_or_else(|| panic!("no {label} button"));

            assert!(right <= screen.right(), "{label} ends at {right}");
        }
    }
}
