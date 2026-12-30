use egui::{Align2, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{control_unit_view, data_bus_view, memory_view, radix_drag, theme, wire};
use crate::assembler::number;
use crate::machine::{Format, Machine, MicroOp};

const BUS_HEIGHT: f32 = 26.0;
const TRANSFER_HEIGHT: f32 = 40.0;
const ARROW_PITCH: f32 = 90.0;

pub const HEIGHT: f32 = BUS_HEIGHT + TRANSFER_HEIGHT;

// Each arrow connects the address bus along the top to the card below it: a downward arrow into
// `memory`, and up from `control_unit` `ins->ab` over the operand of the instruction register and
// `pc->ab` over the program counter. None when hidden.
pub fn transfers(
    rect: Rect,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
    format: Format,
) -> Vec<(Option<MicroOp>, Rect)> {
    let center_y = rect.top() + BUS_HEIGHT + TRANSFER_HEIGHT / 2.0;
    let cell = |x: f32, width: f32| Rect::from_center_size(pos2(x, center_y), vec2(width, TRANSFER_HEIGHT));
    let mut cells = Vec::new();

    if let Some(card) = memory {
        cells.push((None, cell(card.center().x, card.width().min(ARROW_PITCH))));
    }

    if let Some(card) = control_unit {
        let ports = control_unit_view::ports(card, format);
        let [operand, pc] = [ports.operand, ports.pc].map(|port| port.center().x);
        let width = control_unit_view::TRANSFER_WIDTH
            .min(pc - operand)
            .min(2.0 * (card.right() - pc));

        cells.push((Some(MicroOp::InsToAb), cell(operand, width)));
        cells.push((Some(MicroOp::PcToAb), cell(pc, width)));
    }

    cells
}

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    machine: &mut Machine,
    memory: Option<Rect>,
    control_unit: Option<Rect>,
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

    for (op, cell) in transfers(rect, memory, control_unit, format) {
        let (down, is_active) = match op {
            None => (true, ab_fed),
            Some(op) => (false, machine.last_op == Some(op)),
        };
        let arrow_color = if is_active { colors.active } else { colors.arrow };

        let (from, to) = if down {
            (cell.center_top(), cell.center_bottom())
        } else {
            (cell.center_bottom(), cell.center_top())
        };

        wire::draw(ui.painter(), &[from, to], arrow_color, true);

        if let Some(op) = op
            && data_bus_view::transfer_button(ui, cell, op)
        {
            machine.manual(op);
        }
    }
}
