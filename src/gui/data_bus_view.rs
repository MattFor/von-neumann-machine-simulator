use egui::{Align2, Button, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{alu_view, control_unit_view, theme, wire, word_drag};
use crate::machine::{Format, Machine, MicroOp};

const TRANSFER_HEIGHT: f32 = 42.0;
const BUS_HEIGHT: f32 = 28.0;
const ARROW_PITCH: f32 = 90.0; // room for a button label

pub const HEIGHT: f32 = TRANSFER_HEIGHT + BUS_HEIGHT;

// Each transfer sits on an arrow right under the card it reaches: the memory's, `db->ins` where
// its way into the instruction register starts, and the accumulator's where the ALU draws the rest
// of their ways, or under the registers when it is hidden. `cards` are this frame's, as laid out.
pub fn transfers(
    rect: Rect,
    [memory, registers, control_unit, alu]: [Option<Rect>; 4],
    format: Format,
) -> Vec<(MicroOp, Rect)> {
    let top = rect.top() + TRANSFER_HEIGHT / 2.0;
    let mut cells = Vec::new();

    for (card, ops) in [
        (memory, &[MicroOp::RamToDb, MicroOp::DbToRam][..]),
        (registers.filter(|_| alu.is_none()), &[MicroOp::DbToAcc, MicroOp::AccToDb][..]),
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

    let mut under = |op, x: f32, room: f32| {
        let width = room.min(control_unit_view::TRANSFER_WIDTH);

        cells.push((op, Rect::from_center_size(pos2(x, top), vec2(width, TRANSFER_HEIGHT))));
    };

    if let Some(card) = control_unit {
        let x = control_unit_view::ports(card, format).feed;

        under(MicroOp::DbToIns, x, 2.0 * (x - card.left()));
    }

    if let Some(card) = alu {
        let ports = alu_view::ports(card);
        let edges = (ports.feed - card.left()).min(card.right() - ports.out);
        let room = (2.0 * edges).min(ports.out - ports.feed);

        under(MicroOp::DbToAcc, ports.feed, room);
        under(MicroOp::AccToDb, ports.out, room);
    }

    cells
}

// With `by_hand` the transfers get their buttons and the bus value can be edited.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    machine: &mut Machine,
    cards: [Option<Rect>; 4],
    by_hand: bool,
) {
    let colors = theme::data_bus(ui.visuals().dark_mode);

    let [.., alu] = cards;

    for (op, cell) in transfers(rect, cards, machine.instruction_set.format) {
        let onto_bus = matches!(op, MicroOp::RamToDb | MicroOp::AccToDb);
        // The arithmetic takes its operand up the way of db->acc.
        let arithmetic = op == MicroOp::DbToAcc
            && alu.is_some()
            && machine.last_op.is_some_and(|last| alu_view::ARITHMETIC.contains(&last));
        let arrow_color = if machine.last_op == Some(op) || arithmetic {
            colors.active
        } else {
            colors.arrow
        };

        let (from, to) = if onto_bus {
            (cell.center_top(), cell.center_bottom())
        } else {
            (cell.center_bottom(), cell.center_top())
        };

        // The control unit and the ALU draw the rest of the way in, and the arrow head at its end.
        let goes_on = op == MicroOp::DbToIns || op == MicroOp::DbToAcc && alu.is_some();
        wire::draw(ui.painter(), &[from, to], arrow_color, !goes_on);

        if by_hand && transfer_button(ui, cell, op) {
            machine.manual(op);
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

// The button in the middle of a transfer's arrow, on either bus.
pub(super) fn transfer_button(ui: &mut Ui, cell: Rect, op: MicroOp) -> bool {
    let (label, hint) = op.info();
    let button = Rect::from_center_size(cell.center(), vec2(cell.width() - 4.0, 22.0));

    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 1.0;
        ui.put(button, Button::new(label)).on_hover_text(hint).clicked()
    })
    .inner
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
