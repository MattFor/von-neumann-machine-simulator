use egui::{RichText, TextStyle, Ui};

use super::{register_view, settle};
use crate::machine::{Machine, Traced};

// What an instruction changed besides the accumulator: "mem[0A] = 5, prints 3".
fn changes(machine: &Machine, traced: &Traced) -> String {
    let format = machine.instruction_set.format;
    let mut parts: Vec<String> = traced
        .written
        .iter()
        .map(|&(cell, word)| {
            format!(
                "mem[{}] = {}",
                format.operand_text(cell.into()),
                format.value(word)
            )
        })
        .collect();

    let printed: Vec<&str> = traced.printed.lines().collect();

    if !printed.is_empty() {
        parts.push(format!("prints {}", printed.join(" ")));
    }

    parts.join(", ")
}

fn cell(machine: &Machine, traced: &Traced) -> String {
    traced.cell.map_or_else(String::new, |cell| {
        machine.instruction_set.format.operand_text(cell.into())
    })
}

// The whole trace with tabs between the columns, which a spreadsheet takes as cells.
fn table(machine: &Machine) -> String {
    let mut text = "Step\tAddress\tInstruction\tACC\tChanges\n".to_string();

    for traced in &machine.trace {
        text += &format!(
            "{}\t{}\t{}\t{}\t{}\n",
            traced.number,
            cell(machine, traced),
            machine.instruction(traced.word),
            traced.acc,
            changes(machine, traced)
        );
    }

    text
}

// The instructions carried out since Reset, the last one at the bottom.
pub fn show(ui: &mut Ui, machine: &Machine) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Trace").on_hover_text(
            "Every instruction carried out since Reset, with the accumulator after it and the \
             cells it wrote. Back takes the last one off again",
        );
        ui.weak(match machine.instructions {
            1 => "1 step".to_string(),
            count => format!("{count} steps"),
        });

        if ui
            .add_enabled(!machine.trace.is_empty(), egui::Button::new("Copy").small())
            .on_hover_text("Copy the table, ready to paste into a spreadsheet or a report")
            .clicked()
        {
            ui.ctx().copy_text(table(machine));
        }
    });

    let format = machine.instruction_set.format;
    let font = TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let row = ui.text_style_height(&TextStyle::Monospace).ceil() + 2.0;
    let space = ui.spacing().item_spacing.x;

    // The accumulator at its longest. The step numbers and the changes give way in a narrow card.
    let acc = register_view::acc_width(format).max(3) as f32 * glyph;
    let address = format.operand_digits.max(3) as f32 * glyph;
    let number = machine.instructions.to_string().len().max(2) as f32 * glyph;
    let room = ui.available_width() - address - acc - 2.0 * space - ui.spacing().scroll.bar_width;
    let numbered = room - number - space > 14.0 * glyph;
    let room = if numbered { room - number - space } else { room };
    let changed = room - space > 28.0 * glyph;
    let instruction = if changed { 13.0 * glyph } else { room.max(0.0) };
    let rest = (room - instruction - space).max(0.0);

    let line = |ui: &mut Ui, texts: [RichText; 5]| {
        // Exactly as high as show_rows takes it to be, whatever the text needs.
        let size = egui::vec2(ui.available_width(), row - 2.0);
        let (mut rest_of_line, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let shown = [numbered, true, true, true, changed];
        let widths = [number, address, instruction, acc, rest];
        let columns = texts.into_iter().zip(widths).zip(shown);

        for (index, ((text, width), shown)) in columns.enumerate() {
            if !shown {
                continue;
            }

            let (column, after) = rest_of_line.split_left_right_at_x(rest_of_line.left() + width);
            rest_of_line = after.with_min_x(after.left() + space);

            // Numbers line up on the right.
            let align = if matches!(index, 0 | 3) {
                egui::Align::Max
            } else {
                egui::Align::Min
            };

            ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(column)
                    .layout(egui::Layout::top_down(align)),
            )
            .add(egui::Label::new(text).truncate().selectable(false));
        }
    };

    ui.spacing_mut().item_spacing.y = 2.0;
    line(ui, ["#", "Adr", "Instruction", "ACC", "Changes"].map(|text| RichText::new(text).weak()));

    // The card scrolls, so its own height has no end; what is left of the visible part does, and
    // three rows at least. Whole rows only, or the first one shown is cut through.
    let left = ui.clip_rect().bottom().max(ui.cursor().top() + 3.0 * row) - ui.cursor().top();
    let left = (left / row).floor().max(3.0) * row - 2.0;

    settle(ui, "trace_length", machine.instructions as usize);

    if machine.trace.is_empty() {
        ui.weak("Step or run to fill it");
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("trace_scroll")
        .max_height(left)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .stick_to_bottom(true)
        .show_rows(ui, row - 2.0, machine.trace.len(), |ui, rows| {
            for traced in machine.trace.range(rows) {
                line(
                    ui,
                    [
                        RichText::new(traced.number.to_string()).weak(),
                        RichText::new(cell(machine, traced)),
                        RichText::new(machine.instruction(traced.word)),
                        RichText::new(traced.acc.to_string()),
                        RichText::new(changes(machine, traced)),
                    ]
                    .map(RichText::monospace),
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembler::assemble;
    use crate::machine::InstructionSet;

    #[test]
    fn the_copied_table_has_a_row_for_each_instruction() {
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::lmc();
        let program = "INP\nSTA a\nOUT\nHLT\na DAT";
        machine.load(&assemble(program, &machine.instruction_set).unwrap().0);
        machine.push_input(-7);
        machine.run_steps(10);

        assert_eq!(
            table(&machine),
            "Step\tAddress\tInstruction\tACC\tChanges\n\
             1\t00\tINP\t-7\t\n\
             2\t01\tSTA 04\t-7\tmem[04] = -7\n\
             3\t02\tOUT\t-7\tprints -7\n\
             4\t03\tHLT\t-7\t\n"
        );
    }
}
