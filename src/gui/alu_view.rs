use std::ops::RangeInclusive;

use egui::{Align2, Color32, FontId, Painter, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{
    BUTTON_HEIGHT, CARD_MARGIN, REGISTER_HEIGHT, hand_ops, micro_key, register, tested_by, theme,
    tight_buttons, wire, word_drag,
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
    lamps(ui, machine, pos2(acc.right(), heading.center().y), heading.right() + 8.0);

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

    let ops = hand_ops(&machine.instruction_set, machine.recording.is_some(), &BUTTONS);
    let of = |group: &[MicroOp]| -> Vec<MicroOp> { ops.iter().copied().filter(|op| group.contains(op)).collect() };
    let top = acc.bottom() + KEYS_TOP;
    let between = ports.arithmetic + 4.0..=(ports.out - 6.0).max(ports.arithmetic + 4.0);

    let fired = ui
        .scope(|ui| {
            tight_buttons(ui);
            ui.spacing_mut().button_padding.x = 1.0; // of one width, some labels just fit

            let own = of(&BUTTONS[4..8]);
            let gap = if own.is_empty() { 0.0 } else { 6.0 };
            let console = top + own.len() as f32 * KEY_PITCH + gap;

            keys(ui, &of(&ARITHMETIC), acc.left()..=ports.arithmetic, top)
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

// What the conditional jumps test, from the right: the flags on a machine that has them, else
// whether the accumulator is zero. A set with flags may test that too, if there is room for it.
fn lamps(ui: &mut Ui, machine: &Machine, right_center: egui::Pos2, left: f32) {
    let set = &machine.instruction_set;
    let flags = set.format.flags;
    let zero_tests = tested_by(set, &[MicroOp::InsToPcIfZero, MicroOp::PcIncIfZero]);
    let mut right = right_center.x;

    for (shown, on, texts, width, hint) in [
        (
            flags,
            machine.cpu.zero,
            ["ZF 0", "ZF 1"],
            40.0,
            format!(
                "The zero flag: whether the last plus or minus gave zero, whatever the accumulator holds since{}",
                tested_by(set, &[MicroOp::InsToPcIfZeroFlag])
            ),
        ),
        (
            flags,
            machine.cpu.carry,
            ["CF 0", "CF 1"],
            40.0,
            format!(
                "The carry flag: whether the last plus went past the top, or the last minus borrowed nothing{}",
                tested_by(set, &[MicroOp::InsToPcIfCarry])
            ),
        ),
        (
            !flags || !zero_tests.is_empty(),
            machine.cpu.acc == 0,
            ["not 0", "= 0"],
            48.0,
            format!("Whether the accumulator is zero{zero_tests}"),
        ),
    ] {
        if !shown || flags && right - width < left {
            continue;
        }

        let rect = Align2::RIGHT_CENTER.anchor_size(pos2(right, right_center.y), vec2(width, 20.0));

        lamp(ui, rect, on, texts[on as usize], &hint);
        right = rect.left() - 4.0;
    }
}

// Said in words too, not only by colour.
fn lamp(ui: &mut Ui, rect: Rect, on: bool, text: &str, hint: &str) {
    let visuals = ui.visuals();
    let (color, fill, edge) = if on {
        let on = visuals.warn_fg_color;
        (on, on.gamma_multiply(0.16), on)
    } else {
        (visuals.weak_text_color(), Color32::TRANSPARENT, visuals.window_stroke.color)
    };

    ui.painter().rect(rect, 10.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), color);
    ui.interact(rect, ui.scope_id().with(("lamp", &text[..2])), Sense::hover())
        .on_hover_text(hint);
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

                for (acc, recording) in [
                    (set.format.acc_min, None),
                    (0, None),
                    (0, Some(Vec::new())),
                    (set.format.acc_max, None),
                ] {
                    machine.cpu.acc = acc;
                    machine.recording = recording;

                    // Nothing sits on the way out but the accumulator it starts from.
                    let clear = |rect: Rect| rect.bottom() <= at.acc.bottom() + 0.1 || rect.right() <= at.out - 3.0;

                    nothing_overlaps(&ctx, &format!("{} {width} {acc}", set.name), card, clear, |ui| {
                        show(ui, &mut machine, card);
                    });
                }
            }
        }
    }

    // SAP-1's JZ jumps on the flag, which LDA leaves alone: a zero just loaded lit the lamp.
    #[test]
    fn the_lamps_show_what_the_jumps_of_the_machine_test() {
        let mut both = InstructionSet::default();
        both.format.flags = true;

        for (set, width, wanted) in [
            (InstructionSet::sap1(), 150.0, "ZF 0 CF 1"),
            (InstructionSet::johnny(), 150.0, "= 0"),
            (both.clone(), 150.0, "ZF 0 CF 1"),
            (both, 210.0, "ZF 0 CF 1 = 0"),
        ] {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let card = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0));
            let mut machine = Machine::new();
            machine.instruction_set = set;
            machine.cpu.carry = true;

            let input = egui::RawInput { screen_rect: Some(card), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                ui.scope_builder(egui::UiBuilder::new().max_rect(card.shrink(CARD_MARGIN)), |ui| {
                    show(ui, &mut machine, card);
                });
            });
            output.textures_delta.clear();

            let lamps: Vec<&str> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                })
                .filter(|text| text.starts_with("ZF") || text.starts_with("CF") || text.ends_with(" 0"))
                .collect();

            assert_eq!(lamps.join(" "), wanted, "{width}");
        }

        let hint = |set: InstructionSet, op| tested_by(&set, &[op]);
        assert_eq!(hint(InstructionSet::sap1(), MicroOp::InsToPcIfZeroFlag), ". Tested by JZ");
        assert_eq!(hint(InstructionSet::lmc(), MicroOp::InsToPcIfZero), ". Tested by BRZ");
        assert_eq!(hint(InstructionSet::cardiac(), MicroOp::InsToPcIfZero), "");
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
