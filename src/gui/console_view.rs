use std::f64::consts::TAU;

use egui::{Rect, RichText, Stroke, StrokeKind, Ui};

use super::{settle, text_field};
use crate::machine::{Format, InstructionSet, Machine};

// Numbers as the command line's --input reads them, so 0xFFFF is -1 on MARIE.
fn parse(format: &Format, input: &str) -> Option<Vec<i32>> {
    input
        .split_whitespace()
        .map(|raw| format.parse_input(raw))
        .collect()
}

// Why typed input is not sent.
#[derive(Debug, PartialEq)]
enum Refused {
    NotNumbers,
    // A number IN would cut to fit, like 5000 on LMC, which reads as 999.
    Outside(i32),
}

// The numbers to queue for IN, unless one is no number or one IN would not keep as typed.
fn read(set: &InstructionSet, input: &str) -> Result<Vec<i32>, Refused> {
    let values = parse(&set.format, input).ok_or(Refused::NotNumbers)?;
    let keeps = set.input_values();

    match values.iter().find(|value| !keeps.contains(value)) {
        Some(&value) => Err(Refused::Outside(value)),
        None => Ok(values),
    }
}

// The numbers IN has yet to read, of a long queue the first ones.
fn queue_text(machine: &Machine) -> String {
    const SHOWN: usize = 50;

    let queued = machine.queued();
    let more = queued.len().saturating_sub(SHOWN);
    let numbers: Vec<String> = queued.take(SHOWN).map(|value| value.to_string()).collect();
    let rest = if more > 0 { format!(" and {more} more") } else { String::new() };

    format!("Queued: {}{rest}", numbers.join(" "))
}

// Room for the button after the queue, which a long one would push out of sight.
const DISCARD_WIDTH: f32 = 80.0;

// Seconds the edge of the field takes to light up and fade, and how often it does.
const PULSE: f64 = 0.6;
const PULSES: f64 = 4.0;

// Lights the edge of the field up a few times from `since` on, in the colour of a machine that waits.
fn pulse(ui: &Ui, field: Rect, since: f64) {
    let pulses = (ui.input(|input| input.time) - since) / PULSE;

    if pulses >= PULSES {
        return;
    }

    let light = 0.5 - 0.5 * (pulses * TAU).cos();
    let color = ui.visuals().warn_fg_color.gamma_multiply(light as f32);
    let radius = ui.visuals().widgets.inactive.corner_radius;

    ui.painter().rect_stroke(field, radius, Stroke::new(3.0, color), StrokeKind::Middle);
    ui.ctx().request_repaint();
}

// Whether the last frame showed a machine that waits for a number.
fn waited() -> egui::Id {
    egui::Id::unique("console_waited")
}

// In place of show: back in sight, the console takes the number right away.
pub fn hidden(ui: &Ui) {
    ui.data_mut(|data| data.insert_temp(waited(), false));
}

pub fn show(ui: &mut Ui, machine: &mut Machine) {
    ui.horizontal(|ui| {
        ui.heading("Console");

        if ui
            .button("Clear")
            .on_hover_text("Clear the console output")
            .clicked()
        {
            machine.clear_output();
        }

        if machine.waiting {
            ui.colored_label(ui.visuals().warn_fg_color, "waiting for input");
        }

        // On the heading's row, so the smallest window keeps a line of output.
        ui.separator();

        let id = egui::Id::unique("console_input");
        let mut input: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();

        let field = text_field(
            ui,
            egui::TextEdit::singleline(&mut input).hint_text("numbers, then Enter"),
            176.0,
        );

        // A program that starts to wait for a number gets one typed right away.
        let before = ui.data_mut(|data| {
            std::mem::replace(data.get_temp_mut_or(waited(), machine.waiting), machine.waiting)
        });

        let since = egui::Id::unique("console_asked");

        if machine.waiting && !before {
            let now = ui.input(|input| input.time);

            field.request_focus();
            ui.data_mut(|data| data.insert_temp(since, now));
        }

        // Until the first digit, which shows that it was seen.
        if machine.waiting
            && input.is_empty()
            && let Some(since) = ui.data(|data| data.get_temp(since))
        {
            pulse(ui, field.rect, since);
        }

        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let values = read(&machine.instruction_set, &input);
        let clicked = ui
            .add_enabled(values.is_ok(), egui::Button::new("Send"))
            .on_hover_text("Queue these numbers for IN to read")
            .clicked();

        if enter {
            field.request_focus();
        }

        // Bad input stays in the field to be fixed instead of being dropped.
        match values {
            Ok(values) if clicked || enter => {
                for value in values {
                    machine.push_input(value);
                }

                input.clear();
            }

            Err(Refused::NotNumbers) => {
                ui.colored_label(ui.visuals().error_fg_color, "numbers only");
            }

            Err(Refused::Outside(value)) => {
                let keeps = machine.instruction_set.input_values();
                let (min, max) = (keeps.start(), keeps.end());

                ui.colored_label(ui.visuals().error_fg_color, format!("{min} to {max} only"))
                    .on_hover_text(format!(
                        "IN keeps numbers from {min} to {max} on this machine, and would cut \
                         {value} to fit"
                    ));
            }

            _ => {}
        }

        // Sent ahead, they left the field and nothing said that they wait there.
        if machine.queued().len() > 0 {
            let room = (ui.available_width() - DISCARD_WIDTH).max(0.0);

            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(RichText::new(queue_text(machine)).weak()).truncate())
                    .on_hover_text("IN reads these numbers next, from the left");
            });

            if ui
                .button("Discard")
                .on_hover_text("Take back all the queued numbers, to send others")
                .clicked()
            {
                machine.discard_queued();
                field.request_focus();
            }
        }

        ui.data_mut(|data| data.insert_temp(id, input));
    });

    let before = settle(ui, "console_length", machine.output.len());

    // Output cut at its limit is shorter than the text the scroll offset was set for, so this
    // pass would show past its end, a blank console: egui lays it out again from the new end.
    if machine.output.len() < before {
        ui.ctx().request_discard("the console output was cut");
    }

    egui::ScrollArea::vertical()
        .id_salt("console_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height().max(0.0))
        .min_scrolled_height(0.0)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            if machine.output.is_empty() {
                ui.weak("(no output)");
            } else {
                ui.monospace(&machine.output);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    // What a finished run left unread is not for the next one, so it is not shown as queued.
    #[test]
    fn the_queue_shows_what_in_reads_next() {
        let mut machine = Machine::new();

        for value in [5, -7] {
            machine.push_input(value);
        }

        assert_eq!(queue_text(&machine), "Queued: 5 -7");

        machine.halted = true;
        assert_eq!(machine.queued().len(), 0);

        machine.push_input(9);
        assert_eq!(queue_text(&machine), "Queued: 9");

        for _ in 0..60 {
            machine.push_input(1);
        }

        assert!(queue_text(&machine).ends_with(" 1 and 11 more"));
    }

    // Also with a queue far too long for the window.
    #[test]
    fn a_wrong_number_can_be_taken_back() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();

        for _ in 0..200 {
            machine.push_input(12345);
        }

        let frame = |machine: &mut Machine, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(854.0, 200.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| show(ui, machine));
            output.textures_delta.clear();

            output.shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Discard" => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
        };

        let button = frame(&mut machine, vec![]).expect("the button");
        assert!(button.right() < 854.0, "{button}");

        for pressed in [true, false] {
            let pos = button.center();
            let click = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };

            frame(&mut machine, vec![egui::Event::PointerMoved(pos), click]);
        }

        assert_eq!(machine.queued().len(), 0);
        assert_eq!(frame(&mut machine, vec![]), None);
        assert!(ctx.memory(|memory| memory.focused().is_some()), "the field takes the next ones");
    }

    #[test]
    fn typed_input_is_read_in_the_machines_encoding() {
        assert_eq!(parse(&Format::marie(), "0xFFFF 12 -3"), Some(vec![-1, 12, -3]));
        assert_eq!(parse(&Format::default(), "0xFFFF"), Some(vec![0xffff]));
        assert_eq!(parse(&Format::marie(), "1 x"), None);
    }

    // 5000 typed on LMC was sent, and IN read it as 999.
    #[test]
    fn input_in_would_cut_to_fit_is_not_sent() {
        let (standard, lmc) = (InstructionSet::default(), InstructionSet::lmc());
        let (marie, cardiac) = (InstructionSet::marie(), InstructionSet::cardiac());

        assert_eq!(read(&lmc, "-999 999"), Ok(vec![-999, 999]));
        assert_eq!(read(&lmc, "5 5000 -5000"), Err(Refused::Outside(5000)));
        assert_eq!(read(&lmc, "5 x"), Err(Refused::NotNumbers));

        // The accumulator's limits, not the word's.
        assert_eq!(read(&standard, "19999"), Ok(vec![19999]));
        assert_eq!(read(&standard, "0xFFFF"), Err(Refused::Outside(0xffff)));
        assert_eq!(read(&standard, "-1"), Err(Refused::Outside(-1)));

        assert_eq!(read(&marie, "0xFFFF -32768"), Ok(vec![-1, -32768]));

        // CARDIAC's INP puts input on the data bus, which keeps three digits and a sign.
        assert_eq!(cardiac.input_values(), -999..=999);
        assert_eq!(read(&cardiac, "1000"), Err(Refused::Outside(1000)));
    }

    // A fast run that prints and halts left the console a frame short of its last lines.
    #[test]
    fn new_output_gets_a_frame_to_scroll_to_it() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        // A second apart, so that egui's own animations end.
        let frame = |machine: &mut Machine| {
            let input = egui::RawInput {
                time: Some(ctx.input(|input| input.time) + 1.0),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| show(ui, machine));
            output.textures_delta.clear();

            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };

        for _ in 0..3 {
            frame(&mut machine);
        }

        machine.print("1\n");

        let delays = [0; 4].map(|_| frame(&mut machine));

        assert_eq!(delays[0], std::time::Duration::ZERO);
        assert_eq!(delays[3], std::time::Duration::MAX);
    }

    // Past its limit the output loses its older half; the frame that shows the shorter text
    // scrolled as far as the longer one was, past its end, and the console went blank.
    #[test]
    fn the_console_shows_its_last_line_in_the_frame_the_output_is_cut() {
        fn shows(shapes: &[egui::epaint::ClippedShape], line: &str) -> bool {
            fn text(shape: &egui::Shape, line: &str) -> bool {
                match shape {
                    egui::Shape::Text(text) => text.galley.text().contains(line),
                    egui::Shape::Vec(shapes) => shapes.iter().any(|shape| text(shape, line)),
                    _ => false,
                }
            }

            shapes.iter().any(|clipped| text(&clipped.shape, line))
        }

        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 300.0));
        let frame = |machine: &mut Machine| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(ctx.input(|input| input.time) + 1.0),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| show(ui, machine));
            output.textures_delta.clear();

            output.shapes
        };

        // Just short of the limit, scrolled to its end.
        for _ in 0..2730 {
            machine.print("12345\n");
        }

        for _ in 0..3 {
            frame(&mut machine);
        }

        let before = machine.output.len();
        machine.print("12345\n12345\n67890\n");

        assert!(machine.output.len() < before, "the output was not cut");
        assert!(shows(&frame(&mut machine), "67890"));
    }
}
