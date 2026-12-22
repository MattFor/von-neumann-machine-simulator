use egui::{Align2, Button, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{theme, word_drag};
use crate::machine::{Machine, MicroOp};

const TRANSFER_HEIGHT: f32 = 42.0;
const BUS_HEIGHT: f32 = 28.0;
const ARROW_HEAD_HEIGHT: f32 = 8.0;
const ARROW_PITCH: f32 = 90.0; // room for a button label

pub const HEIGHT: f32 = TRANSFER_HEIGHT + BUS_HEIGHT;

// Each transfer sits on an arrow right under the card it reaches: memory's under `memory`,
// `db->ins` under `control_unit`, and accumulator's under `acc`. All are this frame's card
// rectangles, None when hidden.
pub fn transfers(
    rect: Rect,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    acc: Option<Rect>,
) -> Vec<(MicroOp, Rect)> {
    let top = rect.top() + TRANSFER_HEIGHT / 2.0;
    let mut cells = Vec::new();

    for (card, ops) in [
        (memory, &[MicroOp::RamToDb, MicroOp::DbToRam][..]),
        (control_unit, &[MicroOp::DbToIns][..]),
        (acc, &[MicroOp::AccToDb, MicroOp::DbToAcc][..]),
    ] {
        let Some(card) = card else {
            continue;
        };

        let pitch = (card.width() / ops.len() as f32).min(ARROW_PITCH);
        let offset = (ops.len() as f32 - 1.0) / 2.0;

        for (index, &op) in ops.iter().enumerate() {
            let center = pos2(card.center().x + (index as f32 - offset) * pitch, top);

            cells.push((op, Rect::from_center_size(center, vec2(pitch, TRANSFER_HEIGHT))));
        }
    }

    cells
}

// With `by_hand` the transfers get their buttons and the bus value can be edited.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    machine: &mut Machine,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    acc: Option<Rect>,
    by_hand: bool,
) {
    let colors = theme::data_bus(ui.visuals().dark_mode);

    for (op, cell) in transfers(rect, memory, control_unit, acc) {
        let onto_bus = matches!(op, MicroOp::RamToDb | MicroOp::AccToDb);
        let arrow_color = if machine.last_op == Some(op) {
            colors.active
        } else {
            colors.arrow
        };

        ui.painter().add(arrow(cell, onto_bus, arrow_color));

        if by_hand {
            let (label, hint) = op.info();
            let button = Rect::from_center_size(cell.center(), vec2(cell.width() - 4.0, 22.0));

            if ui
                .put(button, Button::new(label))
                .on_hover_text(hint)
                .clicked()
            {
                machine.manual(op);
            }
        }
    }

    let bus = Rect::from_min_max(pos2(rect.left(), rect.top() + TRANSFER_HEIGHT), rect.max);
    let format = machine.instruction_set.format;
    let digits = format.code_digits + format.operand_digits;
    let value = machine.cpu.mbr;
    let mut word = format.word(value);
    let field = Rect::from_center_size(
        bus.center(),
        vec2((digits as f32 * 9.0 + 16.0).max(70.0), 22.0),
    );

    ui.painter().rect_filled(bus, 6.0, colors.bar_fill);
    ui.painter().rect_stroke(
        bus,
        6.0,
        Stroke::new(1.0, colors.bar_stroke),
        StrokeKind::Inside,
    );

    for (anchor, align, text, font) in [
        (
            field.left_center() - vec2(12.0, 0.0),
            Align2::RIGHT_CENTER,
            "Data bus".to_string(),
            FontId::proportional(14.0),
        ),
        (
            field.right_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            // The field shows the word in the radix; in decimal it is the number already.
            match format.radix {
                10 => String::new(),
                _ => format!("= {value}"),
            },
            FontId::monospace(14.0),
        ),
        (
            field.center(),
            Align2::CENTER_CENTER,
            if by_hand {
                String::new()
            } else {
                format.text(word, digits)
            },
            FontId::monospace(14.0),
        ),
    ] {
        ui.painter().text(anchor, align, text, font, colors.bar_text);
    }

    if by_hand
        && ui
            .put(field, word_drag(&mut word, format, machine.instruction_set.values()))
            .on_hover_text(format!(
                "The word on the data bus, {value} in decimal; drag or double-click to set it by hand"
            ))
            .changed()
    {
        machine.set_data_bus(format.value(word));
    }
}

pub(super) fn arrow(cell: Rect, down: bool, color: Color32) -> Shape {
    let center = cell.center().x;
    let half_width = 9.0;
    let (start, tip, direction) = if down {
        (cell.top(), cell.bottom(), 1.0)
    } else {
        (cell.bottom(), cell.top(), -1.0)
    };
    let shoulder = tip - direction * ARROW_HEAD_HEIGHT;

    Shape::Vec(vec![
        Shape::rect_filled(
            Rect::from_two_pos(
                pos2(center - half_width * 0.4, start),
                pos2(center + half_width * 0.4, shoulder),
            ),
            0.0,
            color,
        ),
        arrow_head(pos2(center, tip), half_width, shoulder, color),
    ])
}

fn arrow_head(tip: Pos2, half_width: f32, shoulder: f32, color: Color32) -> Shape {
    Shape::convex_polygon(
        vec![
            pos2(tip.x - half_width, shoulder),
            pos2(tip.x + half_width, shoulder),
            tip,
        ],
        color,
        Stroke::NONE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::InstructionSet;

    fn marie() -> Machine {
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::marie();

        machine
    }

    #[test]
    fn ffff_typed_on_the_marie_data_bus_reaches_the_accumulator_as_minus_one() {
        let mut machine = marie();
        let format = machine.instruction_set.format;

        // What the field's parser, then its change, do with the typed text.
        for text in ["FFFF", "-1"] {
            let word = format.word(format.parse(text).unwrap());
            machine.set_data_bus(format.value(word));
            machine.manual(MicroOp::DbToAcc);

            assert_eq!(machine.cpu.acc, -1, "{text}");
        }
    }

    #[test]
    fn a_fetched_marie_word_shows_as_its_hex_word() {
        let mut machine = marie();
        machine.memory.write(0, 0x8400);

        for op in machine.instruction_set.fetch.clone() {
            machine.manual(op);
        }

        let format = machine.instruction_set.format;

        assert_eq!(machine.cpu.mbr, -0x7c00);
        assert_eq!(format.text(format.word(machine.cpu.mbr), 4), "8400");
    }
}
