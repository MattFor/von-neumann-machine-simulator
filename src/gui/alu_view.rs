use std::ops::RangeInclusive;

use egui::{Align2, Color32, FontId, Painter, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{
    BUTTON_HEIGHT, CARD_MARGIN, REGISTER_HEIGHT, hand_ops, micro_key, register, theme, tight_buttons,
    wire, word_drag,
};
use crate::machine::{Machine, MicroOp};

// The arithmetic and console micro steps; the ones only some machines use show with their set.
pub const BUTTONS: [MicroOp; 12] = [
    MicroOp::Plus,
    MicroOp::Minus,
    MicroOp::Times,
    MicroOp::Divide,
    MicroOp::AccInc,
    MicroOp::AccDec,
    MicroOp::AccZero,
    MicroOp::Shift,
    MicroOp::Input,
    MicroOp::Output,
    MicroOp::InputToDb,
    MicroOp::DbToOut,
];

// Those that work out the accumulator from itself and the data bus.
pub const ARITHMETIC: [MicroOp; 4] = [MicroOp::Plus, MicroOp::Minus, MicroOp::Times, MicroOp::Divide];

const WIDEST: f32 = 280.0; // in a wider card the parts would drift apart
const ACC_TOP: f32 = 39.0; // level with the registers of the control unit
const KEYS_TOP: f32 = 14.0; // under the accumulator, past the arrow head
const KEY_PITCH: f32 = 26.0;

// Where the parts sit in the card, unscrolled. The arrows of the data bus meet the ways there.
#[derive(Clone, Copy, Debug)]
pub struct Ports {
    pub feed: f32, // the way up from the data bus, in the middle of the arithmetic
    pub out: f32,  // and the way back down
    arithmetic: f32, // the right edge of its buttons
    acc: Rect,
}

pub fn ports(card: Rect) -> Ports {
    let inner = card.shrink(CARD_MARGIN);
    let right = inner.right().min(inner.left() + WIDEST).max(inner.left());
    let width = right - inner.left();
    let squeeze = (width / 126.0).min(1.0);
    let arithmetic = (width * 0.34).max(47.0 * squeeze);

    Ports {
        feed: inner.left() + arithmetic / 2.0,
        out: right - (width * 0.12).clamp(17.0 * squeeze, 19.0),
        arithmetic: inner.left() + arithmetic,
        acc: Rect::from_min_max(
            pos2(inner.left(), inner.top() + ACC_TOP),
            pos2(right, inner.top() + ACC_TOP + REGISTER_HEIGHT),
        ),
    }
}

// The way of a number through the accumulator: up from the data bus, as it is or by the arithmetic
// that sits on the way, and back down onto the bus. The other micro steps are between.
pub fn show(ui: &mut Ui, machine: &mut Machine, card: Rect) {
    let last = machine.last_op;
    let around = ui.painter().clone(); // reaches the card's edges, where the bus arrows go on
    let ports = ports(card);

    let area = egui::ScrollArea::vertical()
        .id_salt("alu_scroll")
        .show(ui, |ui| diagram(ui, machine, card, ports, &around));

    // Over the scrolled contents, which fade out at the bottom of a low card.
    let inside = around.clip_rect().with_min_y(card.top() + CARD_MARGIN);
    let colors = theme::data_bus(ui.visuals().dark_mode);
    let color = if last == Some(MicroOp::AccToDb) { colors.active } else { colors.arrow };
    let from = pos2(ports.out, ports.acc.bottom() - area.state.clamped_offset().y);

    wire::draw(&around.with_clip_rect(inside), &[from, pos2(ports.out, card.bottom())], color, false);
}

fn diagram(ui: &mut Ui, machine: &mut Machine, card: Rect, ports: Ports, around: &Painter) {
    let format = machine.instruction_set.format;
    let acc = ports.acc.translate(vec2(0.0, ui.max_rect().top() - card.top() - CARD_MARGIN)); // scrolled
    let colors = theme::data_bus(ui.visuals().dark_mode);
    let last = machine.last_op;

    let heading = ui.heading("ALU").rect;
    zero_lamp(ui, machine.cpu.acc == 0, pos2(acc.right(), heading.center().y));

    ui.painter().text(
        acc.center_top() - vec2(0.0, 2.0),
        Align2::CENTER_BOTTOM,
        "ACC",
        FontId::proportional(12.0),
        ui.visuals().weak_text_color(),
    );

    // As large as the longest number lets the digits be.
    let digits = format.code_digits + format.operand_digits;
    let longest = [format.acc_min, format.acc_max]
        .map(|value| format.text(format.word(value), digits).len())
        .into_iter()
        .fold(1, usize::max);
    let font = FontId::monospace(14.0 * ((acc.width() - 8.0) / (longest as f32 * 8.5)).clamp(0.1, 1.0));
    let value = machine.cpu.acc;
    let mut word = format.word(value);
    let changes = |op: MicroOp| BUTTONS.contains(&op) || op == MicroOp::DbToAcc;
    let changed = machine.previous.acc != value && last.is_some_and(changes);
    let field = word_drag(&mut word, format, format.acc_min..=format.acc_max);

    if register(ui, acc, font, colors, changed, field)
        .on_hover_text(format!(
            "The accumulator, where all arithmetic happens: {value} in decimal; drag or double-click to change it"
        ))
        .changed()
    {
        machine.edit_acc(format.value(word));
    }

    // Under the buttons that sit on it.
    let fed = last.is_some_and(|op| op == MicroOp::DbToAcc || ARITHMETIC.contains(&op));
    let color = if fed { colors.active } else { colors.arrow };
    wire::draw(around, &[pos2(ports.feed, card.bottom()), pos2(ports.feed, acc.bottom())], color, true);

    let ops = hand_ops(&machine.instruction_set, &BUTTONS);
    let of = |group: &[MicroOp]| -> Vec<MicroOp> { ops.iter().copied().filter(|op| group.contains(op)).collect() };
    let top = acc.bottom() + KEYS_TOP;
    let between = ports.arithmetic + 4.0..=(ports.out - 6.0).max(ports.arithmetic + 4.0);

    let fired = ui
        .scope(|ui| {
            tight_buttons(ui);
            ui.spacing_mut().button_padding.x = 1.0; // of one width, some labels just fit

            let own = of(&BUTTONS[4..8]);
            let console = top + own.len() as f32 * KEY_PITCH + 6.0;

            keys(ui, &ARITHMETIC, acc.left()..=ports.arithmetic, top)
                .or(keys(ui, &own, between.clone(), top))
                .or(keys(ui, &of(&BUTTONS[8..]), between, console))
        })
        .inner;

    if let Some(op) = fired {
        machine.manual(op);
    }
}

// Buttons of one width under each other. Returns the one pressed.
fn keys(ui: &mut Ui, ops: &[MicroOp], x: RangeInclusive<f32>, top: f32) -> Option<MicroOp> {
    let mut fired = None;

    for (index, op) in ops.iter().enumerate() {
        let y = top + index as f32 * KEY_PITCH;
        let key = Rect::from_x_y_ranges(x.clone(), y..=y + BUTTON_HEIGHT);

        fired = fired.or(micro_key(ui, *op, key));
    }

    fired
}

// Said in words too, not only by colour.
fn zero_lamp(ui: &mut Ui, zero: bool, right_center: egui::Pos2) {
    let visuals = ui.visuals();
    let (text, color, fill, edge) = if zero {
        let on = visuals.warn_fg_color;
        ("= 0", on, on.gamma_multiply(0.16), on)
    } else {
        ("not 0", visuals.weak_text_color(), Color32::TRANSPARENT, visuals.window_stroke.color)
    };
    let lamp = Align2::RIGHT_CENTER.anchor_size(right_center, vec2(48.0, 20.0));

    ui.painter().rect(lamp, 10.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().text(lamp.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), color);
    ui.interact(lamp, ui.scope_id().with("zero_lamp"), Sense::hover()).on_hover_text(
        "Whether the accumulator is zero, which is what TST, JZ and the =0: micro steps test",
    );
}

#[cfg(test)]
mod tests {
    use super::super::tests::{nothing_overlaps, sets};
    use super::*;
    use crate::machine::{DataEncoding, InstructionSet};

    // In the smallest window, the usual one and a wide one, after every step the card can fire.
    #[test]
    fn nothing_in_the_card_lies_over_anything_else() {
        for set in sets() {
            for width in [150.0, 210.0, 600.0] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);

                let card = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0));
                let at = ports(card);
                let mut machine = Machine::new();
                machine.instruction_set = set.clone();

                for acc in [set.format.acc_min, 0, set.format.acc_max] {
                    machine.cpu.acc = acc;

                    // Nothing sits on the way out but the accumulator it starts from.
                    let clear = |rect: Rect| rect.bottom() <= at.acc.bottom() + 0.1 || rect.right() <= at.out - 3.0;

                    nothing_overlaps(&ctx, &format!("{} {width} {acc}", set.name), card, clear, |ui| {
                        show(ui, &mut machine, card);
                    });
                }
            }
        }
    }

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
                show(ui, &mut machine, ui.max_rect());
                super::super::data_bus_view::show(
                    ui,
                    ui.max_rect(),
                    &mut machine,
                    [None; 4],
                    true,
                );
            })
            .textures_delta
            .clear();
        }

        assert_eq!((machine.cpu.pc, machine.cpu.acc, machine.cpu.mbr), (150, -5, -7));
    }
}
