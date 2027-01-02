use egui::{
    Align2, Button, Color32, CornerRadius, FontId, Key, KeyboardShortcut, Modifiers, Painter, Rect, Sense, Stroke,
    StrokeKind, TextWrapMode, Ui, pos2, vec2,
};

use super::{
    BUTTON_HEIGHT, CARD_MARGIN as MARGIN, REGISTER_HEIGHT, action, button_width, hand_ops, listing, micro_button,
    radix_drag, register, text_field, theme, tight_buttons, wire,
};
use crate::machine::{Definition, Format, Machine, MicroOp, Opcode};

const MICRO_STEP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F11);

// Every micro step but the bus transfers and the ALU's; the ones only some machines use show
// with their set.
pub const BUTTONS: [MicroOp; 19] = [
    MicroOp::PcToDb,
    MicroOp::InsToMc,
    MicroOp::InsToDb,
    MicroOp::DbToAb,
    MicroOp::InsToPc,
    MicroOp::InsToPcIfZero,
    MicroOp::InsToPcIfNonNegative,
    MicroOp::InsToPcIfNegative,
    MicroOp::InsToPcIfCarry,
    MicroOp::InsToPcIfZeroFlag,
    MicroOp::ReturnToDb,
    MicroOp::AbToPc,
    MicroOp::AbLast,
    MicroOp::PcInc,
    MicroOp::PcIncIfZero,
    MicroOp::PcIncIfPositive,
    MicroOp::PcIncIfNegative,
    MicroOp::McZero,
    MicroOp::Stop,
];

// Those with a place of their own: on an arrow, under the program counter or in the table.
const CONDITIONAL_JUMPS: [MicroOp; 5] = [
    MicroOp::InsToPcIfZero,
    MicroOp::InsToPcIfNonNegative,
    MicroOp::InsToPcIfNegative,
    MicroOp::InsToPcIfCarry,
    MicroOp::InsToPcIfZeroFlag,
];
const COUNTS: [MicroOp; 4] = [
    MicroOp::PcInc,
    MicroOp::PcIncIfZero,
    MicroOp::PcIncIfPositive,
    MicroOp::PcIncIfNegative,
];
const ENDS: [MicroOp; 2] = [MicroOp::McZero, MicroOp::Stop];

const WIDEST: f32 = 440.0; // in a wider card the registers would drift apart
const REGISTERS_TOP: f32 = 39.0;
const BUTTON_PITCH: f32 = 24.0;
const STEP_HEIGHT: f32 = 18.0;

// The room a bus arrow has for its button.
pub const TRANSFER_WIDTH: f32 = 60.0;

// Where the registers sit in the card, unscrolled. The bus arrows meet them there.
#[derive(Clone, Copy, Debug)]
pub struct Ports {
    pub feed: f32, // the way up from the data bus
    pub code: Rect,
    pub operand: Rect,
    pub pc: Rect,
    roomy: bool, // for ins->pc on its arrow
    scale: f32,  // below 1 where the digits need more than the card has
}

pub fn ports(card: Rect, format: Format) -> Ports {
    const START: f32 = 38.0; // the feed and its arrow head
    const JUMP: f32 = 74.0; // ins->pc and what shows of its arrow

    let inner = card.shrink(MARGIN);
    let right = inner.right().min(inner.left() + WIDEST);
    let squeeze = (inner.width() / 120.0).clamp(0.0, 1.0);
    let room = (right - inner.left() - START * squeeze).max(0.0);
    let width = |digits: u32| digits as f32 * 8.0 + 14.0;
    let (code, operand) = (width(format.code_digits), width(format.operand_digits));
    let pc = operand.max(40.0);
    let cells = code + operand + pc;
    let roomy = cells + JUMP <= room;
    let scale = if roomy { 1.0 } else { ((room - 18.0 * squeeze) / cells).clamp(0.0, 1.0) };
    // With room to spare the arrow gets some of it, the way into the register the rest.
    let shift = (room - cells * scale - 94.0).clamp(0.0, 60.0);
    let left = inner.left() + START * squeeze + shift;
    let cell = |x: f32, width: f32| {
        Rect::from_min_size(pos2(x, inner.top() + REGISTERS_TOP), vec2(width * scale, REGISTER_HEIGHT))
    };

    Ports {
        feed: inner.left() + (TRANSFER_WIDTH / 2.0 - MARGIN) * squeeze,
        code: cell(left, code),
        operand: cell(left + code * scale, operand),
        pc: cell(right - pc * scale, pc),
        roomy,
        scale,
    }
}

// The way of an instruction through the control unit: from the data bus into the instruction
// register, its code down to the micro steps, its operand on to the address bus or the program
// counter. Every micro step sits on the way it opens. Returns a message for the status bar.
pub fn show(ui: &mut Ui, machine: &mut Machine, card: Rect) -> Option<String> {
    let last = machine.last_op;
    let around = ui.painter().clone(); // reaches the card's edges, where the bus arrows go on
    let ports = ports(card, machine.instruction_set.format);

    let area = egui::ScrollArea::vertical()
        .id_salt("control_unit_scroll")
        .show(ui, |ui| diagram(ui, machine, card, ports, &around));

    // Over the scrolled contents, which fade out at the bottom of a low card.
    let colors = theme::data_bus(ui.visuals().dark_mode);
    let y = ports.code.center().y - area.state.clamped_offset().y;
    let color = if last == Some(MicroOp::DbToIns) { colors.active } else { colors.arrow };

    let inside = around.clip_rect().with_min_y(card.top() + MARGIN);

    wire::draw(
        &around.with_clip_rect(inside),
        &[pos2(ports.feed, card.bottom()), pos2(ports.feed, y), pos2(ports.code.left(), y)],
        color,
        true,
    );

    area.inner
}

fn diagram(ui: &mut Ui, machine: &mut Machine, card: Rect, ports: Ports, around: &Painter) -> Option<String> {
    let format = machine.instruction_set.format;
    let scrolled = vec2(0.0, ui.max_rect().top() - card.top() - MARGIN);
    let [code, operand, pc] = [ports.code, ports.operand, ports.pc].map(|rect| rect.translate(scrolled));
    let right = pc.right();
    let middle = pos2((operand.right() + pc.left()) / 2.0, code.center().y);

    // The way up to the address bus passes the heading, for which a narrow card has less room.
    let title = "Control Unit";
    let font = egui::TextStyle::Heading.resolve(ui.style());
    let title_width = ui.painter().layout_no_wrap(title.to_string(), font, Color32::WHITE).size().x;
    let fits = ui.max_rect().left() + title_width + 8.0 <= operand.center().x;
    let heading = ui.heading(if fits { title } else { "Control" }).rect;

    let step = Rect::from_center_size(pos2(middle.x, heading.center().y), vec2(84.0, BUTTON_HEIGHT));
    ui.scope_builder(egui::UiBuilder::new().max_rect(step), |ui| {
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);

        if action(
            ui,
            !machine.halted,
            Button::new("Micro Step"),
            "Carry out only the marked micro step",
            MICRO_STEP,
        ) {
            machine.micro_step();
        }
    });

    let dark = ui.visuals().dark_mode;
    let address = theme::address_bus(dark);
    let last = machine.last_op;
    let moved = machine.previous.pc != machine.cpu.pc;
    let jumped = last == Some(MicroOp::InsToPc) || moved && last.is_some_and(|op| CONDITIONAL_JUMPS.contains(&op));
    let counted = moved && last.is_some_and(|op| COUNTS.contains(&op));
    let grey = ui.visuals().widgets.inactive.bg_fill;
    let text = ui.visuals().text_color();
    let lit = |on: bool, color: Color32| if on { address.active } else { color };

    // A recording adds buttons after the others. All have their places kept, so that none moves.
    let recording = machine.recording.is_some();
    let used = hand_ops(&machine.instruction_set, false, &BUTTONS);
    let all = hand_ops(&machine.instruction_set, true, &BUTTONS);
    let of = |group: &[MicroOp]| -> Vec<MicroOp> {
        let mut ops: Vec<MicroOp> = all.iter().copied().filter(|op| group.contains(op)).collect();
        ops.sort_by_key(|op| !used.contains(op));
        ops
    };
    let shown = |op: &MicroOp| recording || used.contains(op);
    let counts = of(&COUNTS);
    let mut jumps = if ports.roomy { of(&CONDITIONAL_JUMPS) } else { Vec::new() };
    // The longest beside pc++, the shortest of the other column.
    jumps.sort_by_key(|op| (!used.contains(op), std::cmp::Reverse(op.info().0.len())));
    let (rest, more): (Vec<MicroOp>, Vec<MicroOp>) = all
        .iter()
        .copied()
        .filter(|op| *op != MicroOp::InsToMc && !ENDS.contains(op) && !counts.contains(op) && !jumps.contains(op))
        .filter(|op| !(ports.roomy && *op == MicroOp::InsToPc))
        .partition(|op| used.contains(op));

    let under = counts.len().max(jumps.len()) as f32 * BUTTON_PITCH;
    let table_top = code.bottom() + (under + 10.0).max(48.0);

    // Teal carries addresses and grey the code, as the blue of the data bus carries words.
    for (rect, op) in [(operand, MicroOp::InsToAb), (pc, MicroOp::PcToAb)] {
        let x = rect.center().x;
        let color = lit(last == Some(op), address.arrow);

        wire::draw(around, &[pos2(x, rect.top()), pos2(x, card.top())], color, false);
    }

    let painter = ui.painter().clone();
    let down = pos2(code.center().x, table_top);
    wire::draw(&painter, &[operand.right_center(), pc.left_center()], lit(jumped, address.arrow), true);
    wire::draw(&painter, &[code.center_bottom(), down], lit(last == Some(MicroOp::InsToMc), grey), true);

    // The instruction register, cut where the machine cuts it.
    let (ir_code, ir_operand) = machine.instruction_set.split(machine.cpu.ir as i32);
    let digits = FontId::monospace(14.0 * ports.scale);
    let ir = machine.describe(machine.cpu.ir as i32);

    for (rect, corners, fill, edge, color, digit, name, hint) in [
        (
            code,
            CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 },
            ui.visuals().widgets.inactive.weak_bg_fill,
            grey,
            text,
            format.code_text(ir_code),
            "code",
            "Its code picks the micro steps below",
        ),
        (
            operand,
            CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 },
            address.bar_fill,
            address.bar_stroke,
            address.bar_text,
            format.operand_text(ir_operand),
            "operand",
            "Its operand is what they work on: an address, or where to jump",
        ),
    ] {
        painter.rect(rect, corners, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, digit, digits.clone(), color);
        ui.interact(rect, ui.scope_id().with(name), Sense::hover())
            .on_hover_text(format!("The instruction register: {ir}. {hint}"));
    }

    // Beside the ways up, not under them.
    for (at, align, name) in [
        (code.left_top() + vec2(2.0, -2.0), Align2::LEFT_BOTTOM, "IR"),
        (pc.center_top() - vec2(7.0, 2.0), Align2::RIGHT_BOTTOM, "PC"),
    ] {
        painter.text(at, align, name, FontId::proportional(12.0), ui.visuals().weak_text_color());
    }

    let mut address_of_next = machine.cpu.pc as i32;
    let last_cell = format.cells() as i32 - 1;
    let field = radix_drag(&mut address_of_next, format, format.operand_digits).range(0..=last_cell);

    // JumpI's way in is the address bus.
    let from_bus = last == Some(MicroOp::AbToPc);

    if register(ui, pc, digits, address, jumped || counted || from_bus, field)
        .on_hover_text("The program counter: the address of the next instruction; drag or double-click to change it")
        .changed()
    {
        machine.edit_pc(address_of_next as u16);
    }

    let mut fired = None;

    ui.scope(|ui| {
        tight_buttons(ui);

        // A one-digit code in a narrow card is close to the way in.
        let clear = ports.feed + 5.0 + button_width(ui, MicroOp::InsToMc) / 2.0;
        let on_arrow = pos2(down.x.max(clear), (code.bottom() + table_top) / 2.0);
        fired = fired.or(micro_button(ui, MicroOp::InsToMc, on_arrow, Align2::CENTER_CENTER));

        if ports.roomy {
            fired = fired.or(micro_button(ui, MicroOp::InsToPc, middle, Align2::CENTER_CENTER));
        }

        // Both columns in the same rows, a jump no further right than the count beside it begins.
        let row = |index: usize| code.bottom() + 5.0 + index as f32 * BUTTON_PITCH;

        for (index, op) in counts.iter().enumerate().filter(|(_, op)| shown(op)) {
            fired = fired.or(micro_button(ui, *op, pos2(right, row(index)), Align2::RIGHT_TOP));
        }

        for (index, op) in jumps.iter().enumerate().filter(|(_, op)| shown(op)) {
            let count = counts.get(index).map_or(0.0, |op| button_width(ui, *op) + 4.0);
            let edge = (middle.x + button_width(ui, *op) / 2.0).min(right - count);
            fired = fired.or(micro_button(ui, *op, pos2(edge, row(index)), Align2::RIGHT_TOP));
        }
    });

    let left = ports.feed + 12.0;
    let table = Rect::from_min_max(pos2(left, table_top), pos2(right.max(left), table_top));
    let (bottom, ended) = steps_table(ui, machine, table);
    fired = fired.or(ended);

    let below = Rect::from_min_max(pos2(left, bottom + 6.0), pos2(right.max(left), f32::INFINITY));
    let message = ui
        .scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
            tight_buttons(ui);

            let message = ui.horizontal_wrapped(|ui| {
                let mut buttons = |ui: &mut Ui, ops: Vec<MicroOp>| {
                    for op in ops {
                        let (label, hint) = op.info();

                        if ui.button(label).on_hover_text(hint).clicked() {
                            fired = Some(op);
                        }
                    }
                };

                buttons(ui, rest);

                let message = entry_button(ui, machine);

                // The name and its button stay together.
                if ui.available_size_before_wrap().x < 140.0 {
                    ui.end_row();
                }

                let message = record(ui, machine).or(message);

                if recording {
                    buttons(ui, more);
                }

                message
            });

            if let Some(steps) = &machine.recording {
                let steps = egui::RichText::new(format!("Recording: {}", listing(steps))).color(ui.visuals().warn_fg_color);
                ui.add(egui::Label::new(steps).wrap());
            }

            message.inner
        })
        .inner;

    if let Some(op) = fired {
        machine.manual(op);
    }

    message
}

// The fetch beside the instruction, with the next step marked like the next cell in the memory.
// While fetching, the instruction about to be fetched is previewed. As high as the longest
// instruction needs, so that nothing under it moves. Returns its bottom and a button pressed.
fn steps_table(ui: &mut Ui, machine: &Machine, top: Rect) -> (f32, Option<MicroOp>) {
    let set = &machine.instruction_set;
    let (code, operand) = set.split(machine.upcoming_word());
    // Under the fetch are two buttons.
    let rows = set.definitions.iter().map(|definition| definition.steps().len());
    let rows = rows.fold(set.fetch.len() + 2, usize::max);
    let table = top.with_max_y(top.top() + 24.0 + rows as f32 * STEP_HEIGHT + 4.0);
    let split = (table.width() * 0.46).max(104.0).min(table.width() * 0.6);
    let visuals = ui.visuals().clone();
    let line = visuals.window_stroke;

    ui.painter().rect(table, 6.0, visuals.faint_bg_color, line, StrokeKind::Inside);
    ui.painter().vline(table.left() + split, table.shrink(1.0).y_range(), line);

    for (column, left, width, title, steps, active) in [
        (0, table.left(), split, "Fetch".to_string(), &set.fetch[..], !machine.executing),
        (
            1,
            table.left() + split,
            table.width() - split,
            set.mnemonic_for(code, operand),
            set.steps_for(code, operand),
            machine.executing,
        ),
    ] {
        let (strong, text) = if active {
            (visuals.strong_text_color(), visuals.text_color())
        } else {
            (visuals.weak_text_color(), visuals.weak_text_color())
        };
        let title = egui::WidgetText::from(title).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            (width - 12.0).max(0.0),
            FontId::proportional(14.0),
        );
        ui.painter().galley(pos2(left + 8.0, table.top() + 4.0), title, strong);

        for (index, op) in steps.iter().enumerate() {
            let (label, hint) = op.info();
            let top = table.top() + 24.0 + index as f32 * STEP_HEIGHT;
            let row = Rect::from_min_size(pos2(left + 1.0, top), vec2((width - 2.0).max(0.0), STEP_HEIGHT));

            if active && index == machine.mc {
                let mark = row.with_max_x(row.left() + 3.0);
                ui.painter().rect_filled(row, 0.0, visuals.warn_fg_color.gamma_multiply(0.24));
                ui.painter().rect_filled(mark, 0.0, visuals.warn_fg_color);
            }

            // The longest steps need more than the narrowest column has.
            let size = ((width - 12.0) / label.len() as f32 / 0.6).clamp(1.0, 13.0);

            ui.painter().text(
                pos2(left + 8.0, row.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::monospace(size),
                text,
            );
            ui.interact(row, ui.scope_id().with(("step", column, index)), Sense::hover())
                .on_hover_text(hint);
        }
    }

    let mut fired = None;

    ui.scope(|ui| {
        tight_buttons(ui);

        let mut at = table.left_bottom() + vec2(5.0, -5.0);

        for op in ENDS {
            fired = fired.or(micro_button(ui, op, at, Align2::LEFT_BOTTOM));
            at.x += button_width(ui, op) + 4.0;
        }
    });

    (table.bottom(), fired)
}

// Greyed out on the entry point, so that it shows where Reset starts.
fn entry_button(ui: &mut Ui, machine: &mut Machine) -> Option<String> {
    let here = machine.cpu.pc;
    let format = machine.instruction_set.format;
    let [at, start] = [here, machine.entry_point].map(|address| format.operand_text(address as i32));

    ui.add_enabled(here != machine.entry_point, Button::new("Set entry"))
        .on_hover_text(format!("Make {at}, the program counter, the entry point: Reset starts at {start} now"))
        .on_disabled_hover_text(format!("Reset starts the program here, at {start}, already"))
        .clicked()
        .then(|| {
            machine.entry_point = here;
            format!("Entry point set to {at}: Reset starts the program there")
        })
}

fn record(ui: &mut Ui, machine: &mut Machine) -> Option<String> {
    let mut message = None;

    ui.horizontal(|ui| {
        let id = egui::Id::unique("record_name");
        let mut name: String = ui
            .data(|data| data.get_temp(id))
            .unwrap_or_else(|| "NEW".to_string());

        text_field(ui, egui::TextEdit::singleline(&mut name), 76.0)
            .on_hover_text("Name of the instruction to record");

        let recording = machine.recording.is_some();
        let label = if recording {
            "Finish"
        } else {
            "Record"
        };

        if ui
            .add(Button::new(label).selected(recording))
            .on_hover_text(
                "Record a new instruction: every micro step button pressed is noted down, \
                 and Finish adds them to the instruction set. End with pc++, then mc:=0. \
                 Until then the steps no other instruction uses have buttons too",
            )
            .clicked()
        {
            let free = machine.instruction_set.free_code();

            match (machine.recording.take(), free) {
                (None, _) => machine.recording = Some(Vec::new()),

                (Some(micro), _) if micro.is_empty() => {
                    message = Some("Nothing recorded".to_string());
                }

                (Some(_), None) => {
                    message = Some("No free code left, nothing recorded".to_string());
                }

                (Some(micro), Some(code)) => {
                    message = Some(format!(
                        "Recorded {name} as instruction {}",
                        machine.instruction_set.format.code_text(code)
                    ));
                    machine.instruction_set.definitions.push(Definition {
                        code,
                        operand: None,
                        operand_mask: None,
                        mnemonic: name.clone(),
                        opcode: Opcode::Custom,
                        micro,
                    });
                }
            }
        }

        ui.data_mut(|data| data.insert_temp(id, name));
    });

    message
}

#[cfg(test)]
mod tests {
    use super::super::tests::{nothing_overlaps, sets};
    use super::*;
    use crate::machine::InstructionSet;
    use egui::Pos2;

    // What the card draws, in the window of the smallest size, of the usual one and a wide one.
    #[test]
    fn nothing_in_the_card_lies_over_anything_else() {
        for set in sets() {
            for width in [242.0, 337.0, 900.0] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);

                let card = Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0));
                let mut machine = Machine::new();
                machine.instruction_set = set.clone();

                // Through a fetch and an instruction, while recording in the second half.
                for step in 0..8 {
                    machine.recording = (step >= 4).then(|| vec![MicroOp::PcInc; step]);

                    let feed = ports(card, set.format).feed;

                    nothing_overlaps(
                        &ctx,
                        &format!("{} {width}", set.name),
                        card,
                        |rect| rect.left() >= feed + 3.0,
                        |ui| {
                            show(ui, &mut machine, card);
                        },
                    );

                    machine.micro_step();
                }
            }
        }
    }

    // Pressing Record twice must not press another button the second time.
    #[test]
    fn a_recording_adds_buttons_and_moves_none() {
        for set in sets() {
            for width in [242.0, 337.0, 900.0] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);

                let card = Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0));
                let mut machine = Machine::new();
                machine.instruction_set = set.clone();

                let [before, during] = [None, Some(Vec::new())].map(|recording| {
                    machine.recording = recording;

                    let input = egui::RawInput { screen_rect: Some(card), ..Default::default() };
                    let mut output = ctx.run_ui(input, |ui| {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(card.shrink(MARGIN)), |ui| {
                            show(ui, &mut machine, card);
                        });
                    });
                    output.textures_delta.clear();

                    let texts = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => {
                            Some((text.galley.text().to_string(), text.visual_bounding_rect().left_top()))
                        }
                        _ => None,
                    });

                    texts.collect::<Vec<_>>()
                });

                for (text, at) in before {
                    let now = if text == "Record" { "Finish" } else { &text };
                    let stayed = during.iter().any(|(other, to)| other == now && (*to - at).length() < 1.5);

                    assert!(stayed, "{} {width}: {text}", set.name);
                }
            }
        }
    }

    // It changed the program counter without lighting it up.
    #[test]
    fn every_step_that_sets_the_program_counter_lights_it_up() {
        for op in [MicroOp::AbToPc, MicroOp::InsToPc, MicroOp::PcInc, MicroOp::PcToAb] {
            let ctx = egui::Context::default();
            let card = Rect::from_min_size(Pos2::ZERO, vec2(337.0, 600.0));
            let mut machine = Machine::new();
            machine.instruction_set = InstructionSet::marie();
            machine.cpu.mar = 7;
            machine.cpu.ir = 0x9008;
            machine.manual(op);

            let input = egui::RawInput { screen_rect: Some(card), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                show(ui, &mut machine, card);
            });
            output.textures_delta.clear();

            let active = theme::address_bus(ctx.global_style().visuals.dark_mode).active;
            let lit = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => shape.stroke == Stroke::new(2.0, active),
                _ => false,
            });

            assert_eq!(lit, op != MicroOp::PcToAb, "{op:?}");
        }
    }

    #[test]
    fn the_registers_stay_in_the_card_and_in_order() {
        for set in sets() {
            for width in [70.0, 242.0, 337.0, 2500.0] {
                let card = Rect::from_min_size(pos2(8.0, 90.0), vec2(width, 200.0));
                let at = ports(card, set.format);

                assert!(card.left() < at.feed && at.feed < at.code.left(), "{} {width}", set.name);
                assert!(at.code.right() <= at.operand.left() + 0.01, "{} {width}", set.name);
                assert!(at.operand.right() < at.pc.left(), "{} {width}", set.name);
                assert!(at.pc.right() < card.right(), "{} {width}", set.name);
            }
        }
    }

    // Set entry said nothing, and looked the same on the entry point as off it.
    #[test]
    fn setting_the_entry_point_says_so_and_greys_the_button_out_there() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.cpu.pc = 5;
        let card = Rect::from_min_size(Pos2::ZERO, vec2(337.0, 403.0));

        let frame = |machine: &mut Machine, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(card),
                time: Some(ctx.input(|input| input.time) + 0.05),
                events,
                ..Default::default()
            };
            let mut message = None;
            let mut output = ctx.run_ui(input, |ui| message = show(ui, machine, card));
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
                egui::Shape::Text(text) if text.galley.text() == "Set entry" => {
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
