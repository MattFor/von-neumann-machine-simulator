use egui::Ui;

use super::{micro_buttons, radix_drag, word_drag};
use crate::machine::{Machine, MicroOp};

// What to say in the status bar, after Set as entry point.
pub fn show(ui: &mut Ui, machine: &mut Machine) -> Option<String> {
    ui.heading("CPU");

    let format = machine.instruction_set.format;
    let mut message = None;

    ui.horizontal_wrapped(|ui| {
        ui.label("Program Counter");

        let mut pc = machine.cpu.pc as i32;
        let last = format.cells() as i32 - 1;

        if ui
            .add(radix_drag(&mut pc, format, format.operand_digits).range(0..=last))
            .on_hover_text("Address of the next instruction; drag or double-click to change it")
            .changed()
        {
            machine.edit_pc(pc as u16);
        }

        // Greyed out on the entry point, so that it shows where Reset starts.
        let here = machine.cpu.pc;
        let start = format.operand_text(machine.entry_point as i32);

        if ui
            .add_enabled(
                here != machine.entry_point,
                egui::Button::new("Set as entry point"),
            )
            .on_hover_text(format!("Reset will start the program here instead of at {start}"))
            .on_disabled_hover_text(format!("Reset starts the program here, at {start}, already"))
            .clicked()
        {
            machine.entry_point = here;
            message = Some(format!(
                "Entry point set to {}: Reset starts the program there",
                format.operand_text(here as i32)
            ));
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Accumulator");

        let acc = machine.cpu.acc;
        let mut word = format.word(acc);

        if ui
            .add(word_drag(&mut word, format, format.acc_min..=format.acc_max))
            .on_hover_text(format!(
                "Where all arithmetic happens, {acc} in decimal; drag or double-click to change it"
            ))
            .changed()
        {
            machine.edit_acc(format.value(word));
        }

        // The zero lamp: said in words too, not only by colour, and never broken over two lines.
        let lamp = if machine.cpu.acc == 0 {
            egui::RichText::new("= 0").color(ui.visuals().warn_fg_color)
        } else {
            egui::RichText::new("not 0").weak()
        };

        ui.add(egui::Label::new(lamp).extend()).on_hover_text(
            "Whether the accumulator is zero, which is what TST, JZ and the =0: micro steps test",
        );
    });

    ui.separator();

    micro_buttons(ui, machine, &BUTTONS);

    message
}

// The arithmetic and console micro steps; the ones only some machines use show with their set.
pub const BUTTONS: [MicroOp; 12] = [
    MicroOp::AccInc,
    MicroOp::AccDec,
    MicroOp::AccZero,
    MicroOp::Plus,
    MicroOp::Minus,
    MicroOp::Times,
    MicroOp::Divide,
    MicroOp::Shift,
    MicroOp::Input,
    MicroOp::InputToDb,
    MicroOp::Output,
    MicroOp::DbToOut,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{DataEncoding, InstructionSet};

    // A smaller format leaves registers outside it until the machine next touches them.
    #[test]
    fn drawing_never_changes_a_register_the_format_no_longer_holds() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::lmc();
        machine.cpu.pc = 150;
        machine.cpu.acc = -5;
        machine.cpu.mbr = -7;
        machine.instruction_set.format.acc_min = 0;
        machine.instruction_set.format.data_encoding = DataEncoding::Unsigned;

        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                show(ui, &mut machine);
                super::super::data_bus_view::show(
                    ui,
                    ui.max_rect(),
                    &mut machine,
                    None,
                    None,
                    None,
                    true,
                );
            })
            .textures_delta
            .clear();
        }

        assert_eq!((machine.cpu.pc, machine.cpu.acc, machine.cpu.mbr), (150, -5, -7));
    }

    // Set as entry point said nothing, and looked the same on the entry point as off it.
    #[test]
    fn setting_the_entry_point_says_so_and_greys_the_button_out_there() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.cpu.pc = 5;

        let frame = |machine: &mut Machine, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                time: Some(ctx.input(|input| input.time) + 0.05),
                events,
                ..Default::default()
            };
            let mut message = None;
            let mut output = ctx.run_ui(input, |ui| message = show(ui, machine));
            output.textures_delta.clear();

            (message, output.shapes)
        };
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };

        let (_, shapes) = frame(&mut machine, Vec::new());
        let button = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Set as entry point" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("the button is drawn");

        // A click off the entry point, then one on it, which does nothing.
        let click = |machine: &mut Machine| {
            frame(machine, vec![egui::Event::PointerMoved(button), press(button, true)]);
            frame(machine, vec![press(button, false)]).0
        };

        assert_eq!(
            click(&mut machine).as_deref(),
            Some("Entry point set to 05: Reset starts the program there")
        );
        assert_eq!(machine.entry_point, 5);
        assert_eq!(click(&mut machine), None);
    }
}
