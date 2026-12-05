use egui::{Align2, Button, Color32, FontId, Rect, Ui, pos2, vec2};

use super::{data_bus_view, memory_view, radix_drag};
use crate::assembler::number;
use crate::machine::{Machine, MicroOp};

const BUS_HEIGHT: f32 = 26.0;
const TRANSFER_HEIGHT: f32 = 38.0;
const ARROW_PITCH: f32 = 90.0; // room for a button label

const BAR_DARK: Color32 = Color32::from_rgb(0x28, 0x64, 0x7e);
const BAR_LIGHT: Color32 = Color32::from_rgb(0x1f, 0x6f, 0x8b);

pub const HEIGHT: f32 = BUS_HEIGHT + TRANSFER_HEIGHT;

// Each arrow connects the address bus along the top to the card below it: a downward arrow into
// `memory`, `ins->ab` up from `control_unit`, and `pc->ab` up from `pc`. None when hidden.
pub fn transfers(
    rect: Rect,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    pc: Option<Rect>,
) -> Vec<(Option<MicroOp>, Rect)> {
    let center_y = rect.top() + BUS_HEIGHT + TRANSFER_HEIGHT / 2.0;
    let mut cells = Vec::new();

    for (card, op) in [
        (memory, None),
        (control_unit, Some(MicroOp::InsToAb)),
        (pc, Some(MicroOp::PcToAb)),
    ] {
        let Some(card) = card else {
            continue;
        };

        let width = card.width().min(ARROW_PITCH);
        let cell = Rect::from_center_size(pos2(card.center().x, center_y), vec2(width, TRANSFER_HEIGHT));

        cells.push((op, cell));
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
    let color = if ui.visuals().dark_mode {
        BAR_DARK
    } else {
        BAR_LIGHT
    };
    let active = ui.visuals().warn_fg_color;
    let ink = ui.visuals().selection.stroke.color;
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

    ui.painter().rect_filled(bus, 6.0, color);

    for (anchor, align, text) in [
        (
            field.left_center() - vec2(12.0, 0.0),
            Align2::RIGHT_CENTER,
            "Address Bus".to_string(),
        ),
        (
            field.right_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            match format.radix {
                10 => String::new(),
                _ => format!("= {mar}"),
            },
        ),
    ] {
        ui.painter()
            .text(anchor, align, text, FontId::monospace(14.0), ink);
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
             it by hand (ram->db and db->ram work on that cell)"
        ))
        .changed()
    {
        machine.cpu.mar = mar as u16;
        memory_view::scroll_to(ui, mar as usize);
    }

    for (op, cell) in transfers(rect, memory, control_unit, pc) {
        let (down, is_active) = match op {
            None => (true, ab_fed),
            Some(op) => (false, machine.last_op == Some(op)),
        };
        let arrow_color = if is_active { active } else { color };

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
