use egui::{Align2, Button, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{data_bus_view, memory_view, radix_drag, theme};
use crate::assembler::number;
use crate::machine::{Machine, MicroOp};

const BUS_HEIGHT: f32 = 26.0;
const TRANSFER_HEIGHT: f32 = 40.0;
const ARROW_PITCH: f32 = 90.0; // room for a button label

pub const HEIGHT: f32 = BUS_HEIGHT + TRANSFER_HEIGHT;

// Each arrow connects the address bus along the top to the card below it: a downward arrow into
// `memory`, `ins->ab` up from `control_unit`, and `pc->ab` up from `pc`. None when hidden. With
// no card showing the PC, `pc->ab` rises from the control unit beside `ins->ab` instead, so its
// button stays wherever the control unit's are.
pub fn transfers(
    rect: Rect,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    pc: Option<Rect>,
) -> Vec<(Option<MicroOp>, Rect)> {
    let center_y = rect.top() + BUS_HEIGHT + TRANSFER_HEIGHT / 2.0;
    let mut cells = Vec::new();
    let control_unit_ops: &[Option<MicroOp>] = match pc {
        Some(_) => &[Some(MicroOp::InsToAb)],
        None => &[Some(MicroOp::InsToAb), Some(MicroOp::PcToAb)],
    };

    for (card, ops) in [
        (memory, &[None][..]),
        (control_unit, control_unit_ops),
        (pc, &[Some(MicroOp::PcToAb)][..]),
    ] {
        let Some(card) = card else {
            continue;
        };

        let pitch = (card.width() / ops.len() as f32).min(ARROW_PITCH);
        let offset = (ops.len() as f32 - 1.0) / 2.0;

        for (index, &op) in ops.iter().enumerate() {
            let center = pos2(card.center().x + (index as f32 - offset) * pitch, center_y);

            cells.push((op, Rect::from_center_size(center, vec2(pitch, TRANSFER_HEIGHT))));
        }
    }

    cells
}

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    machine: &mut Machine,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    pc: Option<Rect>,
) {
    let colors = theme::address_bus(ui.visuals().dark_mode);
    let ab_fed = matches!(
        machine.last_op,
        Some(MicroOp::PcToAb | MicroOp::InsToAb | MicroOp::DbToAb | MicroOp::AbLast)
    );

    let bus = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + BUS_HEIGHT));
    let format = machine.instruction_set.format;
    let digits = format.operand_digits;
    let last = format.cells() as i32 - 1;
    let mut mar = machine.cpu.mar as i32;
    let field = Rect::from_center_size(
        bus.center(),
        vec2((digits as f32 * 9.0 + 16.0).max(60.0), 20.0),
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
            "Address bus".to_string(),
            FontId::proportional(14.0),
        ),
        (
            field.right_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            match format.radix {
                10 => String::new(),
                _ => format!("= {mar}"),
            },
            FontId::monospace(14.0),
        ),
    ] {
        ui.painter().text(anchor, align, text, font, colors.bar_text);
    }

    if ui
        .put(
            field,
            radix_drag(&mut mar, format, digits)
                .range(0..=last)
                .custom_parser(move |text| number(text.trim(), format.radix).map(f64::from)),
        )
        .on_hover_text(format!(
            "The address on the address bus (MAR), {mar} in decimal; drag or double-click to set \
             it by hand, in the machine's radix or hex after 0x (ram->db and db->ram work on \
             that cell)"
        ))
        .changed()
    {
        machine.cpu.mar = mar as u16;

        // A hidden Memory card would keep the target and jump to it when shown again.
        if memory.is_some() {
            memory_view::scroll_to(ui, mar as usize);
        }
    }

    for (op, cell) in transfers(rect, memory, control_unit, pc) {
        let (down, is_active) = match op {
            None => (true, ab_fed),
            Some(op) => (false, machine.last_op == Some(op)),
        };
        let arrow_color = if is_active { colors.active } else { colors.arrow };

        ui.painter()
            .add(data_bus_view::arrow(cell, down, arrow_color));

        if let Some(op) = op {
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
}
