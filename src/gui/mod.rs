pub mod address_bus_view;
pub mod alu_view;
pub mod assembly_view;
pub mod console_view;
pub mod control_unit_view;
pub mod data_bus_view;
pub mod format_view;
pub mod guide_view;
pub mod instruction_set_view;
pub mod memory_view;
pub mod register_view;
pub mod theme;
pub mod trace_view;
mod wire;

use std::ops::RangeInclusive;

use egui::{
    Align2, Button, Color32, DragValue, FontId, KeyboardShortcut, Pos2, Rect, Response, Stroke, StrokeKind, TextEdit,
    TextWrapMode, Ui, vec2,
};

use crate::machine::{DataEncoding, Format, InstructionSet, MicroOp};
use theme::BusColors;

// A button that also fires on its keyboard shortcut.
pub fn action(
    ui: &mut Ui,
    enabled: bool,
    button: Button,
    hint: &str,
    shortcut: KeyboardShortcut,
) -> bool {
    let pressed = enabled && ui.input_mut(|input| input.consume_shortcut(&shortcut));
    let hint = format!("{hint} ({})", ui.ctx().format_shortcut(&shortcut));

    ui.add_enabled(enabled, button)
        .on_hover_text(&hint)
        .on_disabled_hover_text(&hint)
        .clicked()
        || pressed
}

// A text field with an edge: egui draws none, and on the page it looked like loose text.
pub fn text_field(ui: &mut Ui, field: TextEdit, width: f32) -> Response {
    let edge = Stroke::new(1.0, ui.visuals().widgets.inactive.bg_fill);
    let size = vec2(width, ui.spacing().interact_size.y);

    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_stroke = edge;
            widgets.hovered.bg_stroke = edge;

            ui.add_sized(size, field)
        })
        .inner;

    if response.has_focus() {
        let accent = Stroke::new(1.5, ui.visuals().selection.bg_fill);
        let radius = ui.visuals().widgets.inactive.corner_radius;

        ui.painter()
            .rect_stroke(response.rect, radius, accent, StrokeKind::Inside);
    }

    response
}

// Sticking to the bottom lands a frame late, so a list that grew gets one more frame, idle or not.
// Returns the length of the frame before.
pub fn settle(ui: &Ui, id: &str, length: usize) -> usize {
    let id = egui::Id::unique(id);
    let before = ui.data_mut(|data| std::mem::replace(data.get_temp_mut_or(id, 0), length));

    if before != length {
        ui.ctx().request_repaint();
    }

    before
}

// The entries of a list at the side: the whole row can be clicked.
pub fn entry(ui: &mut Ui, picked: bool, title: &str, mark: &str) -> Response {
    let width = ui.available_width();

    ui.add(
        Button::selectable(picked, title)
            .right_text(mark)
            .min_size(vec2(width, 0.0)),
    )
}

// The end of an instruction, the decoding and the plain jump: a word of an unknown code runs the
// first three, and the rest have a place on the diagram. They always get a button.
const ESSENTIAL: [MicroOp; 5] = [
    MicroOp::PcInc,
    MicroOp::McZero,
    MicroOp::Stop,
    MicroOp::InsToMc,
    MicroOp::InsToPc,
];

// Micro steps for a few machines only, which a recording does not offer to the others.
const OCCASIONAL: [MicroOp; 14] = [
    MicroOp::InsToPcIfNonNegative,
    MicroOp::InsToPcIfNegative,
    MicroOp::InsToPcIfCarry,
    MicroOp::InsToPcIfZeroFlag,
    MicroOp::PcToDb,
    MicroOp::ReturnToDb,
    MicroOp::PcIncIfPositive,
    MicroOp::PcIncIfNegative,
    MicroOp::DbToAb,
    MicroOp::AbToPc,
    MicroOp::AbLast,
    MicroOp::Shift,
    MicroOp::InputToDb,
    MicroOp::DbToOut,
];

// The micro steps of `ops` that get a button: those the set uses, in its fetch or in any of its
// instructions. While recording a new one, also the usual ones that no other uses.
pub fn hand_ops(set: &InstructionSet, recording: bool, ops: &[MicroOp]) -> Vec<MicroOp> {
    ops.iter()
        .copied()
        .filter(|op| {
            ESSENTIAL.contains(op)
                || recording && !OCCASIONAL.contains(op)
                || set.fetch.contains(op)
                || set
                    .definitions
                    .iter()
                    .any(|definition| definition.steps().contains(op))
        })
        .collect()
}

// The names of the instructions that do one of `ops`, for a hint; empty if none does.
fn tested_by(set: &InstructionSet, ops: &[MicroOp]) -> String {
    let names: Vec<&str> = set
        .definitions
        .iter()
        .filter(|definition| definition.steps().iter().any(|op| ops.contains(op)))
        .map(|definition| definition.mnemonic.as_str())
        .collect();

    match names[..] {
        [] => String::new(),
        _ => format!(". Tested by {}", names.join(", ")),
    }
}

// Drawn cards: their margin with the edge, and the height of a button and of a register.
const CARD_MARGIN: f32 = 11.0;
const BUTTON_HEIGHT: f32 = 22.0;
const REGISTER_HEIGHT: f32 = 26.0;

// Closer together than elsewhere: there are many.
fn tight_buttons(ui: &mut Ui) {
    let style = ui.style_mut();
    style.spacing.button_padding = vec2(5.0, 2.0);
    style.spacing.item_spacing.x = 5.0;
    style.wrap_mode = Some(TextWrapMode::Extend);
}

fn button_width(ui: &Ui, op: MicroOp) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(op.info().0.to_string(), font, Color32::WHITE);

    (galley.size().x + 2.0 * ui.spacing().button_padding.x).ceil()
}

fn micro_button(ui: &mut Ui, op: MicroOp, at: Pos2, align: Align2) -> Option<MicroOp> {
    micro_key(ui, op, align.anchor_size(at, vec2(button_width(ui, op), BUTTON_HEIGHT)))
}

// A button that fires a micro step by hand, as large as the rectangle.
fn micro_key(ui: &mut Ui, op: MicroOp, rect: Rect) -> Option<MicroOp> {
    let (label, hint) = op.info();

    ui.put(rect, Button::new(label))
        .on_hover_text(hint)
        .clicked()
        .then_some(op)
}

// A register drawn in the colours of the bus it works with, lit when a micro step changed it.
fn register(ui: &mut Ui, rect: Rect, font: FontId, colors: BusColors, lit: bool, field: DragValue) -> Response {
    ui.scope(|ui| {
        let style = ui.style_mut();
        style.override_font_id = Some(font);
        style.spacing.button_padding.x = 0.0;
        style.visuals.widgets.inactive.weak_bg_fill = colors.bar_fill;
        style.visuals.widgets.inactive.fg_stroke.color = colors.bar_text;
        style.visuals.widgets.inactive.bg_stroke = if lit {
            Stroke::new(2.0, colors.active)
        } else {
            Stroke::new(1.0, colors.bar_stroke)
        };

        ui.put(rect, field)
    })
    .inner
}

// A number field that shows and reads the radix of the format, padded to `width` digits.
// Its range only limits edits, so that drawing a value a smaller format left behind keeps it.
pub fn radix_drag(value: &mut i32, format: Format, width: u32) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .custom_formatter(move |number, _| format.text(number as i32, width))
        .custom_parser(move |text| format.parse(text).map(f64::from))
        .clamp_existing_to_range(false)
}

// A field for a number as the machine stores it: a whole word in its radix, so on MARIE FFFF is
// typed for -1. `word` is format.word() of the number; format.value() of it is the new number.
pub fn word_drag(word: &mut i32, format: Format, values: RangeInclusive<i32>) -> egui::DragValue<'_> {
    let words = match format.data_encoding {
        DataEncoding::TwosComplement => 0..=0xffff,
        DataEncoding::Unsigned | DataEncoding::Lmc => values,
    };

    radix_drag(word, format, format.code_digits + format.operand_digits)
        .range(words)
        // -1 can be typed as well as FFFF.
        .custom_parser(move |text| format.parse(text).map(|number| f64::from(format.word(number))))
}

pub fn listing(steps: &[MicroOp]) -> String {
    let labels: Vec<&str> = steps.iter().map(|op| op.info().0).collect();

    labels.join("  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Opcode;
    use egui::CornerRadius;

    // Every machine's set, and one with more digits than a small card has room for.
    pub fn sets() -> Vec<InstructionSet> {
        let mut long = InstructionSet::johnny();
        long.definitions.retain(|definition| definition.code < 16);
        long.format.radix = 2;
        long.format.code_digits = 4;
        long.format.operand_digits = 12;
        long.format.codes = None;
        long.format.cells = None;

        // Its JZ tests the accumulator, not the flag.
        let mut flags = InstructionSet::default();
        flags.format.flags = true;

        InstructionSet::presets().into_iter().chain([long, flags]).collect()
    }

    // What a card draws stays in it, and no button, field or text lies over another. `clear` tells
    // whether a button or field keeps off the wires.
    pub fn nothing_overlaps(
        ctx: &egui::Context,
        name: &str,
        card: Rect,
        clear: impl Fn(Rect) -> bool,
        show: impl FnOnce(&mut Ui),
    ) {
        let input = egui::RawInput { screen_rect: Some(card), ..Default::default() };
        let mut show = Some(show);
        let mut output = ctx.run_ui(input, |ui| {
            if let Some(show) = show.take() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(card.shrink(CARD_MARGIN)), show);
            }
        });
        output.textures_delta.clear();

        let shapes = || output.shapes.iter().map(|clipped| &clipped.shape);
        let texts: Vec<(&str, Rect)> = shapes()
            .filter_map(|shape| match shape {
                egui::Shape::Text(text) if !text.galley.text().is_empty() => {
                    Some((text.galley.text(), text.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
        let boxes: Vec<Rect> = shapes()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(shape) if shape.corner_radius != CornerRadius::ZERO => Some(shape.rect),
                _ => None,
            })
            .filter(|rect| rect.height() < 30.0)
            .collect();

        // Bonsai's ALU has only two buttons, beside the lamp and the accumulator.
        assert!(boxes.len() > 3, "{name}");

        for (index, rect) in boxes.iter().enumerate() {
            assert!(card.contains_rect(*rect) && clear(*rect), "{name}: {rect:?}");

            for beside in &boxes[index + 1..] {
                // A field draws its fill and its edge.
                let same = (rect.center() - beside.center()).length() < 1.0;
                assert!(same || !rect.shrink(0.5).intersects(*beside), "{name}: {rect:?} {beside:?}");
            }
        }

        for (index, (text, rect)) in texts.iter().enumerate() {
            assert!(card.contains_rect(*rect), "{name}: {text} {rect:?}");

            for (other, beside) in &texts[index + 1..] {
                assert!(!rect.intersects(*beside), "{name}: {text} over {other}");
            }
        }
    }


    #[test]
    fn every_micro_step_of_the_loaded_set_has_a_button_and_a_recording_offers_the_usual_ones() {
        let bus = [
            MicroOp::RamToDb,
            MicroOp::DbToRam,
            MicroOp::DbToIns,
            MicroOp::AccToDb,
            MicroOp::DbToAcc,
            MicroOp::InsToAb,
            MicroOp::PcToAb,
        ];
        let all = [&alu_view::BUTTONS[..], &control_unit_view::BUTTONS[..], &bus[..]].concat();

        for op in MicroOp::ALL {
            assert_eq!(all.iter().filter(|other| **other == op).count(), 1, "{op:?}");
        }

        // A fetch of its own uses its steps too.
        let mut fetching = InstructionSet::johnny();
        fetching.fetch.insert(0, MicroOp::DbToAb);

        for set in InstructionSet::presets().into_iter().chain([fetching.clone()]) {
            for recording in [false, true] {
                let shown = [
                    hand_ops(&set, recording, &alu_view::BUTTONS),
                    hand_ops(&set, recording, &control_unit_view::BUTTONS),
                    bus.to_vec(),
                ]
                .concat();
                let steps = set.definitions.iter().map(|definition| definition.steps());

                for op in steps.chain([&set.fetch[..], &ESSENTIAL]).flatten() {
                    assert!(shown.contains(op), "{} {op:?}", set.name);
                }

                for op in MicroOp::ALL {
                    assert!(!recording || shown.contains(&op) || OCCASIONAL.contains(&op), "{op:?}");
                }
            }
        }

        // A word of an unknown code runs these.
        for op in [Opcode::Nop, Opcode::Halt].iter().flat_map(|opcode| opcode.micro()) {
            assert!(ESSENTIAL.contains(op), "{op:?}");
        }

        // Recorded, an instruction keeps its buttons.
        let mut recorded = InstructionSet::johnny();
        recorded.definitions[1].micro = vec![MicroOp::Times];
        recorded.definitions[1].opcode = Opcode::Custom;
        assert!(hand_ops(&recorded, false, &alu_view::BUTTONS).contains(&MicroOp::Times));
        assert!(hand_ops(&fetching, false, &MicroOp::ALL).contains(&MicroOp::DbToAb));
    }

    // Written out by hand from what each machine's instructions do, not worked out like the code.
    #[test]
    fn every_machine_shows_the_buttons_it_should() {
        let alu = [
            ("Default", "plus minus times divide acc++ acc-- acc:=0 in->acc acc->out"),
            ("Johnny", "plus minus acc++ acc-- acc:=0"),
            ("Bonsai", "acc++ acc--"),
            ("LMC", "plus minus in->acc acc->out"),
            ("MARIE", "plus minus acc:=0 in->acc acc->out"),
            ("CARDIAC", "plus minus shift in->db db->out"),
            ("SAP-1", "plus minus acc->out"),
        ];
        let control = [
            "ins->mc ins->db ins->pc =0:ins->pc pc++ =0:pc++ mc:=0 stop",
            "ins->mc ins->pc pc++ =0:pc++ mc:=0 stop",
            "ins->mc ins->pc pc++ =0:pc++ mc:=0 stop",
            "ins->mc ins->pc =0:ins->pc >=0:ins->pc pc++ mc:=0 stop",
            "pc->db ins->mc db->ab ins->pc ab->pc pc++ =0:pc++ >0:pc++ <0:pc++ mc:=0 stop",
            "ins->mc ins->pc <0:ins->pc ret->db ab:=last pc++ mc:=0 stop",
            "ins->mc ins->db ins->pc cf:ins->pc zf:ins->pc pc++ mc:=0 stop",
        ];
        let labels = |ops: Vec<MicroOp>| ops.iter().map(|op| op.info().0).collect::<Vec<_>>().join(" ");

        for ((set, (name, alu)), control) in InstructionSet::presets().iter().zip(alu).zip(control) {
            assert_eq!(set.name, name);
            assert_eq!(labels(hand_ops(set, false, &alu_view::BUTTONS)), alu, "{name}");
            assert_eq!(labels(hand_ops(set, false, &control_unit_view::BUTTONS)), control, "{name}");
        }
    }
}
