use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, RichText, ScrollArea, Ui};

use super::controls;
use super::gui_state::{AppState, PRESETS};
use crate::exercise::Exercise;
use crate::gui::{entry, theme};

const HINT_CHECK: &str = "Run the program through every case, each from the start, and say which \
                          come out right. The active run is left as it is";

// The height from which the whole task is shown above the machine.
const ROOMY: f32 = 520.0;

// What the last check came to, next to the button that ran it.
fn verdict(ui: &mut Ui, state: &mut AppState) {
    let Some(results) = state.results() else {
        return;
    };

    let right = results.iter().filter(|result| result.is_ok()).count();
    let wrong = results.iter().find_map(|result| result.as_ref().err());

    match wrong {
        None => ui
            .colored_label(theme::right(ui.visuals().dark_mode), "Solved")
            .on_hover_text("Every case came out right"),
        Some(error) => ui
            .colored_label(
                ui.visuals().error_fg_color,
                format!("{right} of {} right", results.len()),
            )
            .on_hover_text(format!("The first wrong one: {error}")),
    };
}

// The title, a little larger, and the task after it.
fn task_text(ui: &Ui, exercise: &Exercise) -> LayoutJob {
    let mut job = LayoutJob::default();

    for (text, space, size, color) in [
        (&exercise.title, 0.0, 17.0, ui.visuals().strong_text_color()),
        (&exercise.task, 12.0, 15.0, ui.visuals().text_color()),
    ] {
        let format = TextFormat {
            valign: egui::Align::Center,
            ..TextFormat::simple(FontId::proportional(size), color)
        };

        job.append(text, space, format);
    }

    job
}

// Above the machine while an exercise is being solved: a card like the ones below it. A bar filled
// with colour would pass for a bus.
pub fn task_line(ui: &mut Ui, state: &mut AppState) {
    if !state.exercises.started {
        return;
    }

    // A low window has no room for more than a line: the rest of the task shows when hovered over.
    let roomy = ui.available_height() >= ROOMY;

    if roomy {
        ui.add_space(4.0);
    }

    egui::Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, if roomy { 7 } else { 0 }))
        .show(ui, |ui| {
            let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
            let from_the_right = egui::Layout::right_to_left(egui::Align::Min);

            ui.allocate_ui_with_layout(row, from_the_right, |ui| {
                if ui
                    .button("Close")
                    .on_hover_text("Hide the task; the program stays")
                    .clicked()
                {
                    state.exercises.started = false;
                }

                if ui
                    .add(egui::Button::new("Check").selected(true))
                    .on_hover_text(HINT_CHECK)
                    .clicked()
                {
                    state.check_exercise();
                }

                // Level with the buttons, also beside a task of two lines.
                let beside = egui::vec2(ui.available_width(), row.y);
                let centered = egui::Layout::right_to_left(egui::Align::Center);

                ui.allocate_ui_with_layout(beside, centered, |ui| verdict(ui, state));
                ui.add_space(8.0);

                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    let label = egui::Label::new(task_text(ui, state.exercises.current()));

                    ui.add(if roomy { label.wrap() } else { label.truncate() });
                });
            });
        });
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Exercises");

        if ui
            .button("Open Exercises")
            .on_hover_text("Load a file of exercises, such as one from a teacher")
            .clicked()
        {
            state.open_exercises();
        }

        ui.weak(format!(
            "{} of {} solved",
            state.exercises.list.iter().filter(|exercise| state.exercises.is_solved(exercise)).count(),
            state.exercises.list.len()
        ));
    });

    ui.separator();

    egui::Panel::left("exercise_list")
        .resizable(false)
        .default_size(230.0)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| list(ui, state));
        });

    ScrollArea::vertical()
        .id_salt("exercise_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(700.0));

            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 0))
                .show(ui, |ui| details(ui, state));
        });
}

fn list(ui: &mut Ui, state: &mut AppState) {
    let mut group = None;
    let mut picked = None;

    for (index, exercise) in state.exercises.list.iter().enumerate() {
        let machine = exercise
            .preset()
            .map_or("Any machine with input", |preset| PRESETS[preset].0);

        if group != Some(machine) {
            if group.is_some() {
                ui.add_space(8.0);
            }

            ui.weak(machine);
            group = Some(machine);
        }

        let mark = if state.exercises.is_solved(exercise) {
            "solved"
        } else {
            ""
        };

        if entry(ui, state.exercises.picked == index, &exercise.title, mark)
            .on_hover_text(&exercise.task)
            .clicked()
        {
            picked = Some(index);
        }
    }

    if let Some(index) = picked {
        state.exercises.pick(index);
    }
}

// Asks before Start Empty erases a program of the user's own. A menu here looked like the hint of
// the button and went unnoticed.
fn erase_dialog(ui: &mut Ui, state: &mut AppState) {
    if !state.exercises.asking {
        return;
    }

    let machine = PRESETS[state.exercise_machine()].0;
    let mut confirmed = false;

    let dialog = egui::Modal::new(egui::Id::unique("erase_program")).show(ui.ctx(), |ui| {
        ui.set_max_width(340.0);
        ui.heading("Erase the program?");
        ui.add_space(4.0);
        ui.label(format!(
            "The program on the {machine} machine and its text make room for the solution. {} on \
             the Machine tab brings them back.",
            ui.ctx().format_shortcut(&controls::UNDO)
        ));
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            confirmed = ui.button("Erase and Start").clicked();

            if ui.button("Cancel").clicked() {
                ui.close();
            }
        });
    });

    if confirmed {
        state.start_empty();
    } else if dialog.should_close() {
        state.exercises.asking = false;
    }
}

fn details(ui: &mut Ui, state: &mut AppState) {
    let exercise = state.exercises.current().clone();
    let preset = state.exercise_machine();
    let machine = PRESETS[preset].0;

    ui.heading(&exercise.title);
    ui.label(&exercise.task);
    ui.add_space(4.0);

    ui.label(match exercise.preset() {
        Some(_) => format!("Machine: {machine}"),
        None => format!("Machine: any with input and output, here {machine}"),
    });
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new("Start").selected(true))
            .on_hover_text(format!(
                "Go to the {machine} machine with the task above it. A custom program stays \
                 there, an example makes room"
            ))
            .clicked()
        {
            state.start_exercise();
        }

        if ui
            .button("Start Empty")
            .on_hover_text("The same, but with an empty memory. Asks before it erases a custom program")
            .clicked()
        {
            if state.erases_own_program() {
                state.exercises.asking = true;
            } else {
                state.start_empty();
            }
        }

        if ui.button("Check").on_hover_text(HINT_CHECK).clicked() {
            state.check_exercise();
        }

        verdict(ui, state);
    });

    erase_dialog(ui, state);

    ui.add_space(12.0);

    // The addresses as the machine it is for writes them.
    let format = if preset == state.preset {
        state.machine.instruction_set.format
    } else {
        crate::machine::InstructionSet::presets()[preset].format
    };

    let results = state.results();

    egui::Grid::new("exercise_cases")
        .striped(true)
        .num_columns(3)
        .spacing([24.0, 6.0])
        // So that long cases wrap instead of running out of the window.
        .max_col_width((ui.available_width() - 2.0 * 24.0) / 3.0)
        .show(ui, |ui| {
            for title in ["Given", "Expected", "Program"] {
                ui.weak(title);
            }

            ui.end_row();

            for (index, case) in exercise.cases.iter().enumerate() {
                ui.monospace(case.given(format));
                ui.monospace(case.expected(format));

                match results.map(|results| &results[index]) {
                    None => ui.weak("not checked"),
                    Some(Ok(steps)) => ui.colored_label(
                        theme::right(ui.visuals().dark_mode),
                        format!("right, in {steps} steps"),
                    ),
                    Some(Err(error)) => {
                        ui.label(RichText::new(error).color(ui.visuals().error_fg_color))
                    }
                };

                ui.end_row();
            }
        });

    ui.add_space(12.0);

    ui.weak(
        "Check runs the program of the previous tab, Assembly or Machine. The Guide says how to \
         write custom exercises and how to mark a folder of programs from the command line.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{gui_state::UiMode, machine_mode};

    // Draws the tab in use, and returns each text on it with its middle.
    fn frame(
        ctx: &egui::Context,
        state: &mut AppState,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1180.0, 760.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| match state.mode {
            UiMode::Exercises => show(ui, state),
            _ => machine_mode::show(ui, state),
        });
        output.textures_delta.clear();

        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_string(),
                    text.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    fn click(ctx: &egui::Context, state: &mut AppState, label: &str) {
        // A dialog takes a frame to find its place.
        frame(ctx, state, Vec::new());

        let texts = frame(ctx, state, Vec::new());
        let (_, pos) = *texts.iter().find(|(text, _)| text == label).expect(label);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };

        for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
            frame(ctx, state, vec![event]);
        }
    }

    #[test]
    fn start_empty_starts_at_once_or_asks_in_a_dialog() {
        let ctx = egui::Context::default();
        let mut state = AppState::new();

        // Only an example would go.
        state.go(UiMode::Exercises);
        click(&ctx, &mut state, "Start Empty");
        assert_eq!((state.mode, state.machine.memory.read(0)), (UiMode::Machine, 0));

        state.machine.edit(0, 123);
        state.go(UiMode::Exercises);
        click(&ctx, &mut state, "Start Empty");
        assert!(state.exercises.asking);
        assert_eq!((state.mode, state.machine.memory.read(0)), (UiMode::Exercises, 123));

        // Nothing behind the dialog takes a click; one there closes it, as Cancel does.
        click(&ctx, &mut state, "Check");
        assert!(state.results().is_none());
        assert!(!state.exercises.asking);
        click(&ctx, &mut state, "Start Empty");
        click(&ctx, &mut state, "Cancel");
        assert!(!state.exercises.asking);
        assert_eq!((state.mode, state.machine.memory.read(0)), (UiMode::Exercises, 123));

        click(&ctx, &mut state, "Start Empty");
        click(&ctx, &mut state, "Erase and Start");
        assert!(!state.exercises.asking);
        assert_eq!((state.mode, state.machine.memory.read(0)), (UiMode::Machine, 0));
    }

    // Cut short only where a second line would take the memory's rows, and never under the buttons.
    #[test]
    fn a_long_task_shows_whole_above_the_machine() {
        for (size, whole) in [
            (egui::vec2(1180.0, 760.0), true),
            (egui::vec2(854.0, 700.0), true),
            (egui::vec2(854.0, 420.0), false),
        ] {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut state = AppState::new();
            let longest = |exercise: &Exercise| exercise.task.len();
            state.exercises.picked = (0..state.exercises.list.len())
                .max_by_key(|index| longest(&state.exercises.list[*index]))
                .unwrap();
            state.start_empty();

            let mut shapes = Vec::new();

            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| machine_mode::show(ui, &mut state));
                output.textures_delta.clear();
                shapes = output.shapes;
            }

            let find = |start: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text().starts_with(start) => {
                            Some((text.visual_bounding_rect(), text.galley.elided))
                        }
                        _ => None,
                    })
                    .expect(start)
            };
            let (task, elided) = find(&state.exercises.current().title);

            assert_eq!(elided, !whole, "{size}");
            assert!(task.right() < find("Check").0.left(), "{size}");
        }
    }
}
