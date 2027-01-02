pub mod controls;
pub mod debug_mode;
pub mod exercise_mode;
pub mod gui_state;
pub mod history;
pub mod instruction_mode;
pub mod machine_mode;
pub mod source;
#[cfg(not(target_arch = "wasm32"))]
mod window;

use eframe::egui;
use std::path::Path;
use std::time::Duration;
use web_time::Instant;

use crate::debugger::debug::Debug;
use gui_state::{AppState, MAX_SPEED, MIN_SPEED, PRESETS, UiMode, preset_of};

const FRAME: Duration = Duration::from_micros(16_667);

// The smallest window the layout is made for, at a zoom of 1.
pub const MIN_SIZE: egui::Vec2 = egui::vec2(854.0, 480.0);

// The room machine_bar needs with the longest machine name.
const MACHINE_BAR: f32 = 310.0;

// Room for the button after a message, which a long one would push out of sight.
const UNDO_WIDTH: f32 = 60.0;

const CUSTOM: (&str, &str) = (
    "Custom",
    "The instruction set or its format matches none of the machines; pick the machine again \
     to get its set back",
);

// Remembered between launches: speed, the memory, registers, ALU, console and control unit
// toggles, then the advanced view and whether the words are Johnny's, for older builds.
type Settings = (usize, bool, bool, bool, bool, bool, bool, bool);

// The picked machine, under a key of its own so that older settings still load; so are the
// programs of every machine, the zoom and the solved exercises.
const PRESET_KEY: &str = "preset";
const PROGRAMS_KEY: &str = "programs";
const ZOOM_KEY: &str = "zoom";
const SOLVED_KEY: &str = "solved";

pub struct VnmApp {
    pub state: AppState,
    // The one picked, as of the last frame: save has no context to ask.
    zoom: f32,
    // The one last set by fit.
    fitted: f32,
    // How far in the window can go.
    zoom_limit: f32,
    #[cfg(not(target_arch = "wasm32"))]
    window: window::WindowSize,
    // The field typed into, as of the last frame.
    focused: Option<egui::Id>,
}

impl VnmApp {
    // `file` is opened too, as if dropped on the window.
    pub fn new(cc: &eframe::CreationContext<'_>, file: Option<&Path>) -> Self {
        let mut state = AppState::new();

        crate::gui::theme::apply(&cc.egui_ctx);

        let mut picked = cc
            .storage
            .and_then(|storage| eframe::get_value::<usize>(storage, PRESET_KEY));

        let programs = cc.storage.and_then(|storage| storage.get_string(PROGRAMS_KEY));

        if let Some(zoom) = cc
            .storage
            .and_then(|storage| eframe::get_value::<f32>(storage, ZOOM_KEY))
        {
            cc.egui_ctx.set_zoom_factor(zoom.clamp(0.5, controls::MAX_ZOOM));
        }

        if let Some((speed, memory, registers, alu, console, control_unit, advanced, johnny)) = cc
            .storage
            .and_then(|storage| eframe::get_value::<Settings>(storage, eframe::APP_KEY))
        {
            state.speed = speed.clamp(MIN_SPEED, MAX_SPEED);
            state.show_memory = memory;
            state.show_registers = registers;
            state.show_alu = alu;
            state.show_console = console;
            state.show_control_unit = control_unit;
            state.advanced = advanced;

            // Settings from before the picker only said whether it was Johnny mode, preset 1.
            picked = picked.or(johnny.then_some(1));
        }

        if let Some(solved) = cc.storage.and_then(|storage| eframe::get_value(storage, SOLVED_KEY)) {
            state.exercises.solved = solved;
        }

        state.restore(programs.as_deref(), picked);

        if let Some(file) = file {
            state.open(file);
        }

        Self::with(state, cc.egui_ctx.zoom_factor())
    }

    fn with(state: AppState, zoom: f32) -> Self {
        Self {
            state,
            zoom,
            fitted: 0.0,
            zoom_limit: controls::MAX_ZOOM,
            #[cfg(not(target_arch = "wasm32"))]
            window: window::WindowSize::default(),
            focused: None,
        }
    }
}

impl eframe::App for VnmApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let state = &self.state;
        let settings: Settings = (
            state.speed,
            state.show_memory,
            state.show_registers,
            state.show_alu,
            state.show_console,
            state.show_control_unit,
            state.advanced,
            state.machine.instruction_set.format.johnny_compatible(),
        );

        eframe::set_value(storage, eframe::APP_KEY, &settings);
        eframe::set_value(storage, PRESET_KEY, &state.preset);
        eframe::set_value(storage, ZOOM_KEY, &self.zoom);
        eframe::set_value(storage, SOLVED_KEY, &state.exercises.solved);
        storage.set_string(PROGRAMS_KEY, state.saved_programs());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.zoom_limit = self.window.follow(ui.ctx(), _frame);
        }

        self.draw(ui);
    }
}

impl VnmApp {
    // Zooms out where the smallest window does not fit, as on a phone, and back in where it does.
    fn fit(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();

        if zoom != self.fitted {
            self.zoom = zoom;
        }

        // The page at a zoom of 1.
        let shown = ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.0);
        let room = ctx.content_rect().size() * shown / MIN_SIZE;

        // A hidden page has no size, which would ask for a zoom of 0.
        if room.min_elem() <= 0.0 {
            return;
        }

        let fitted = self.zoom.min(room.min_elem());

        // Rounding must not ask for a new frame forever.
        if (fitted - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(fitted);
            self.fitted = fitted;
        }
    }

    // At the right of the top bar: Advanced, the machine and the View menu.
    fn machine_bar(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            controls::view_menu(ui, &mut self.state, self.zoom_limit);

            let current = preset_of(&self.state.machine.instruction_set);
            let (label, hint) = current.map_or(CUSTOM, |preset| PRESETS[preset]);

            egui::ComboBox::from_id_salt("machine_picker")
                .selected_text(label)
                .height(300.0)
                .show_ui(ui, |ui| {
                    for (preset, (name, hint)) in PRESETS.into_iter().enumerate() {
                        // Says what it does, as the changes to the set are gone after it.
                        let restores = current.is_none() && preset == self.state.preset;
                        let (name, hint) = if restores {
                            (format!("{name}: put its set back"), controls::HINT_RESTORE)
                        } else {
                            (name.to_string(), hint)
                        };

                        if ui
                            .selectable_label(current == Some(preset), name)
                            .on_hover_text(hint)
                            .clicked()
                        {
                            self.state.pick(preset);
                        }
                    }

                    if current.is_none() {
                        ui.selectable_label(true, CUSTOM.0).on_hover_text(CUSTOM.1);
                    }
                })
                .response
                .on_hover_text(format!(
                    "The machine to simulate. {hint}. Each machine keeps its own program, \
                     so switching loses nothing"
                ));

            // Framed, so that it reads as a switch and not as text.
            if ui
                .add(egui::Button::new("Advanced").selected(self.state.advanced))
                .on_hover_text(
                    "Show everything: the control unit with its micro steps, the buttons \
                     to drive the machine by hand",
                )
                .clicked()
            {
                self.state.advanced = !self.state.advanced;
            }
        });
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        self.draw_at(ui, Instant::now());
    }

    // A frame at `now`: tests pass their own clock, so a busy computer does not change what runs.
    fn draw_at(&mut self, ui: &mut egui::Ui, now: Instant) {
        controls::limit_zoom(ui.ctx(), self.zoom_limit);

        // A window has a smallest size and grows with the zoom, a page does not.
        if cfg!(target_arch = "wasm32") {
            self.fit(ui.ctx());
        } else {
            self.zoom = ui.ctx().zoom_factor();
        }

        #[cfg(not(target_arch = "wasm32"))]
        for file in ui.input(|input| input.raw.dropped_files.clone()) {
            self.state.open(file.path());
        }

        #[cfg(target_arch = "wasm32")]
        crate::web::open_arrived(ui.ctx(), &mut self.state);

        // Before drawing, so the frame shows the instructions it ran.
        self.state.tick(now);

        let layout = self.state.layout();

        egui::Panel::top("top_menu").show(ui, |ui| {
            let row = ui.horizontal(|ui| {
                for (mode, label, hint) in [
                    (UiMode::Machine, "Machine", "The memory cells, the registers and the console"),
                    (
                        UiMode::Assembly,
                        "Assembly",
                        "The same machine with the program as text: type it, assemble it and \
                         watch it run line by line",
                    ),
                    (
                        UiMode::Exercises,
                        "Exercises",
                        "Tasks to program, with a check that tests the program",
                    ),
                    (
                        UiMode::Instructions,
                        "Instruction Set",
                        "The instructions and their micro steps, and what the words look like",
                    ),
                    (UiMode::Guide, "Guide", "How everything here works"),
                ] {
                    if ui
                        .selectable_label(self.state.mode == mode, label)
                        .on_hover_text(hint)
                        .clicked()
                    {
                        self.state.go(mode);
                    }
                }

                #[cfg(feature = "debug-mode")]
                if ui
                    .selectable_label(self.state.mode == UiMode::Debug, "Debug")
                    .clicked()
                {
                    self.state.go(UiMode::Debug);
                }

                let fits = ui.available_width() >= MACHINE_BAR;

                if fits {
                    self.machine_bar(ui);
                }

                fits
            });

            // Zoomed in, the tabs would run under it.
            if !row.inner {
                ui.horizontal(|ui| self.machine_bar(ui));
            }
        });

        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let status = self.state.status();
                let color = match status {
                    "Running" => ui.visuals().selection.bg_fill,
                    "Waiting for input" => ui.visuals().warn_fg_color,
                    _ => ui.visuals().text_color(),
                };

                ui.colored_label(color, egui::RichText::new(status).strong());
                ui.separator();

                let message = &self.state.status_message;

                // One too long for the window ends in ... and shows whole when hovered over.
                if !message.is_empty() {
                    let mut text = egui::RichText::new(message);

                    if message.starts_with("Could not") {
                        text = text.color(ui.visuals().error_fg_color);
                    }

                    let undoes = self.state.offers_undo().map(str::to_string);
                    let button = if undoes.is_some() { UNDO_WIDTH } else { 0.0 };
                    let room = (ui.available_width() - button).max(0.0);

                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        ui.add(egui::Label::new(text).truncate());
                    });

                    if let Some(what) = undoes {
                        let keys = ui.ctx().format_shortcut(&controls::UNDO);

                        if ui
                            .small_button("Undo")
                            .on_hover_text(format!("Undo {what} ({keys})"))
                            .clicked()
                        {
                            self.state.undo();
                        }
                    }

                    ui.separator();
                }

                let set = &self.state.machine.instruction_set;

                // A set that fails its check still runs as far as it can: say why it may not.
                match set.check() {
                    Ok(()) => ui.label(format!("Set: {}", set.name)),
                    Err(error) => ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Set: {}, {error}", set.name),
                    ),
                };

                if let Some(name) = &self.state.program_name {
                    ui.separator();
                    ui.label(format!("Program: {name}"));
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.state.mode {
            UiMode::Machine | UiMode::Assembly => {
                machine_mode::show(ui, &mut self.state);
            }

            UiMode::Exercises => {
                exercise_mode::show(ui, &mut self.state);
            }

            UiMode::Instructions => {
                instruction_mode::show(ui, &mut self.state);
            }

            UiMode::Guide => {
                crate::gui::guide_view::show(ui, &self.state.machine);
            }

            UiMode::Debug => {
                let mut debug = self.state.debug.take().unwrap_or_else(Debug::new);
                debug_mode::show(ui, &mut self.state, &mut debug);
                self.state.debug = Some(debug);
            }
        });

        // After drawing, so that Run pressed in this frame is seen. Fast runs catch up in tick, so
        // they need no more frames than a 60 Hz screen shows.
        if let Some(due) = self.state.due() {
            ui.ctx().request_repaint_after(due.max(FRAME));
        }

        self.state.show_console_when_asked();

        // Each field and each drag is a change of its own to undo.
        let focused = ui.ctx().memory(|memory| memory.focused());
        let typing = focused.is_some() && focused == self.focused;
        self.focused = focused;
        self.state.note_edits(!typing && !ui.ctx().egui_is_using_pointer());

        // A toggle drawn after the panels it moves would leave them a frame behind, so the
        // pass is run again from the new state before anything is shown.
        if self.state.layout() != layout {
            ui.ctx().request_discard("the layout changed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::MicroOp;
    use crate::program::Program;
    use std::time::Duration;

    // The keys on the program and in a field, which has its own undo, then the button.
    #[test]
    fn undo_keys_leave_the_program_alone_while_someone_types() {
        let ctx = egui::Context::default();
        let mut app = VnmApp::with(AppState::new(), 1.0);
        app.state.restore(None, Some(3));

        let first = app.state.machine.read(0);
        let field = egui::Id::unique("a field");
        let mut text = String::new();

        let mut frame = |app: &mut VnmApp, typing: bool, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, MIN_SIZE)),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.draw(ui);

                if typing {
                    ui.put(
                        egui::Rect::from_min_size(egui::pos2(300.0, 300.0), egui::vec2(50.0, 20.0)),
                        egui::TextEdit::singleline(&mut text).id(field),
                    )
                    .request_focus();
                }
            });
            output.textures_delta.clear();

            output.shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Undo" => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
        };
        let key = |key, modifiers| {
            vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]
        };
        let ctrl = egui::Modifiers::COMMAND;

        assert_eq!(frame(&mut app, false, vec![]), None);
        app.state.clear();

        for _ in 0..3 {
            frame(&mut app, true, vec![]);
        }

        frame(&mut app, true, key(egui::Key::Z, ctrl));
        assert_eq!(app.state.machine.read(0), 0);

        // The field gone, its focus goes with it.
        for _ in 0..3 {
            frame(&mut app, false, vec![]);
        }

        for (pressed, modifiers, word) in [
            (egui::Key::Z, ctrl, first),
            (egui::Key::Z, ctrl.plus(egui::Modifiers::SHIFT), 0),
            (egui::Key::Z, ctrl, first),
            (egui::Key::Y, ctrl, 0),
        ] {
            frame(&mut app, false, key(pressed, modifiers));
            assert_eq!(app.state.machine.read(0), word, "{pressed:?} {modifiers:?}");
        }

        // Beside a message too long for the window.
        app.state.undo();
        app.state.status_message = "x".repeat(500);
        let long = app.state.status_message.clone();
        app.state.replace("clearing".to_string(), true, |state| {
            state.machine.clear();
            state.status_message = long;
        });

        let button = frame(&mut app, false, vec![]).expect("the button");
        assert!(button.right() < MIN_SIZE.x && button.bottom() < MIN_SIZE.y, "{button}");

        for pressed in [true, false] {
            let pos = button.center();
            let click = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };

            frame(&mut app, false, vec![egui::Event::PointerMoved(pos), click]);
        }

        assert_eq!(app.state.machine.read(0), first);
        assert_eq!(app.state.status_message, "Undid clearing");
    }

    // The repaint each frame asks for, over a few frames of no input a second apart, so that
    // egui's own animations end. The run's clock moves on one 60 Hz frame a frame, however long
    // drawing takes.
    fn repaints(app: &mut VnmApp, frames: usize, size: egui::Vec2) -> Vec<Duration> {
        let ctx = egui::Context::default();
        let start = app.state.last_tick;

        (0..frames)
            .map(|frame| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(frame as f64),
                    ..Default::default()
                };
                let now = start + FRAME * frame as u32;
                let mut output = ctx.run_ui(input, |ui| app.draw_at(ui, now));
                output.textures_delta.clear();

                output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            })
            .collect()
    }

    #[test]
    fn a_page_smaller_than_the_smallest_window_is_zoomed_out_until_it_fits() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();

        // A phone upright, on its side, a big page, then a zoom picked there that a phone undoes,
        // and a hidden page, which leaves the zoom alone.
        for (width, height, picked, expected) in [
            (390.0, 844.0, None, 390.0 / 854.0),
            (844.0, 390.0, None, 390.0 / 480.0),
            (1708.0, 960.0, None, 1.0),
            (1708.0, 960.0, Some(1.5), 1.5),
            (390.0, 844.0, None, 390.0 / 854.0),
            (0.0, 0.0, None, 390.0 / 854.0),
            (1708.0, 960.0, None, 1.5),
        ] {
            if let Some(picked) = picked {
                ctx.set_zoom_factor(picked);
            }

            for _ in 0..4 {
                let size = egui::vec2(width, height) / ctx.zoom_factor();
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.fit(ui.ctx()));
                output.textures_delta.clear();
            }

            assert!((ctx.zoom_factor() - expected).abs() < 0.002, "{width} {expected}");
        }

        assert_eq!(app.zoom, 1.5);
    }

    // Hidden, it left only the status bar to say that the program waits. The field takes the number
    // right away, each time.
    #[test]
    fn a_program_that_asks_for_a_number_brings_the_console_back() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();

        app.state.advanced = true;
        app.state.show_console = false;

        // Whether the console shows, and whether its field has the keyboard.
        let frame = |app: &mut VnmApp| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
            output.textures_delta.clear();

            let shown = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text() == "waiting for input",
                _ => false,
            });

            (shown, ctx.memory(|memory| memory.focused().is_some()))
        };

        assert_eq!(frame(&mut app), (false, false));

        for _ in 0..2 {
            app.state.machine.manual(MicroOp::Input);
            assert!(app.state.machine.waiting);
            assert_eq!(frame(&mut app), (true, true));

            // Hidden while it waits, it stays hidden until the next time.
            app.state.show_console = false;
            assert!(!frame(&mut app).0);
            assert!(!frame(&mut app).0);

            app.state.reset();
            assert!(!frame(&mut app).0);
        }
    }

    // For a moment, and not for longer: an idle window draws no frames.
    #[test]
    fn the_input_field_pulses_when_a_program_starts_to_wait() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();

        // Whether the edge lights up in a time, and whether every frame of it asks for the next one: the
        // blinking cursor asks for a few.
        let mut time = 0.0;
        let mut watch = |app: &mut VnmApp, seconds: f64, typed: &str| {
            let (mut brightest, mut goes_on) = (0, true);
            let mut events = vec![egui::Event::Text(typed.to_string())];

            for _ in 0..(seconds * 20.0) as usize {
                time += 0.05;

                let input = egui::RawInput {
                    time: Some(time),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.draw(ui));
                output.textures_delta.clear();

                let edge = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.stroke.width == 3.0 => Some(rect.stroke.color.a()),
                    _ => None,
                });

                brightest = brightest.max(edge.max().unwrap_or(0));
                goes_on &= output.viewport_output[&egui::ViewportId::ROOT].repaint_delay.is_zero();
            }

            (brightest > 200, goes_on)
        };

        assert_eq!(watch(&mut app, 1.0, ""), (false, false));

        app.state.machine.manual(MicroOp::Input);
        assert_eq!(watch(&mut app, 1.0, ""), (true, true));
        watch(&mut app, 2.0, "");
        assert_eq!(watch(&mut app, 1.0, ""), (false, false));

        // The next number asks again, until something is typed.
        app.state.machine.push_input(5);
        app.state.machine.manual(MicroOp::Input);
        watch(&mut app, 0.1, "");
        app.state.machine.manual(MicroOp::Input);
        assert_eq!(watch(&mut app, 1.0, ""), (true, true));
        watch(&mut app, 0.1, "7");
        assert!(!watch(&mut app, 0.5, "").0);
    }

    // An emptied fetch makes Step do nothing, which the Machine tab would otherwise not explain.
    #[test]
    fn a_set_that_fails_its_check_says_why_in_the_status_bar() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();
        let why = "the fetch needs at least one micro step";

        for (emptied, said) in [(false, false), (true, true)] {
            if emptied {
                app.state.machine.instruction_set.fetch.clear();
            }

            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
            output.textures_delta.clear();

            let says = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text().contains(why),
                _ => false,
            });

            assert_eq!(says, said, "{emptied}");
        }
    }

    // The smallest window, with every view and the console: the memory keeps three whole rows and
    // no text runs past the side of its card.
    #[test]
    fn the_smallest_window_shows_three_memory_rows_and_cuts_no_line_short() {
        // Side by side, as each machine is drawn a few hundred times.
        std::thread::scope(|scope| {
            for (preset, mode) in (0..PRESETS.len())
                .flat_map(|preset| [(preset, UiMode::Machine), (preset, UiMode::Assembly)])
            {
                scope.spawn(move || {
                    let mut app = VnmApp::with(AppState::new(), 1.0);
                    let ctx = egui::Context::default();
                    crate::gui::theme::apply(&ctx);

                    // Without its example, which may start further down.
                    app.state.switch(preset);
                    app.state.mode = mode;
                    app.state.exercises.started = true;

                    // The text has no rows of cells, so it needs only the most crowded views. A few
                    // wider windows, where the cards come out at other fractions of a point.
                    let views = if mode == UiMode::Machine { 0..64 } else { 60..64 };
                    let wider = [1.5, 4.0, 5.0].into_iter().flat_map(|extra| [(11, extra), (61, extra)]);

                    for (mask, extra) in views.map(|mask| (mask, 0.0)).chain(wider) {
                        let state = &mut app.state;
                        state.advanced = mask & 1 != 0;
                        state.show_memory = mask & 2 != 0;
                        state.show_registers = mask & 4 != 0;
                        state.show_control_unit = mask & 8 != 0;
                        state.show_alu = mask & 16 != 0;
                        state.show_console = mask & 32 != 0;

                        let mut shapes = Vec::new();

                        for frame in 0..3 {
                            let input = egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(854.0 + extra, 480.0),
                                )),
                                time: Some(frame as f64),
                                ..Default::default()
                            };
                            let mut output = ctx.run_ui(input, |ui| app.draw(ui));

                            output.textures_delta.clear();
                            shapes = output.shapes;
                        }

                        let format = app.state.machine.instruction_set.format;
                        let mut rows = Vec::new();

                        for clipped in &shapes {
                            // A card that something in it stretches loses its right edge.
                            if let egui::Shape::Rect(card) = &clipped.shape
                                && card.corner_radius == egui::CornerRadius::same(8)
                            {
                                assert!(
                                    card.rect.right() <= clipped.clip_rect.right() - 0.5,
                                    "{preset} {mode:?} {mask} {:?}",
                                    card.rect
                                );
                            }

                            let egui::Shape::Text(text) = &clipped.shape else {
                                continue;
                            };

                            if text.galley.text().is_empty() {
                                continue;
                            }

                            let bounds = text.visual_bounding_rect();

                            assert!(
                                bounds.right() <= clipped.clip_rect.right() + 0.5,
                                "{preset} {mask} {:?}",
                                text.galley.text()
                            );

                            // The label of a micro step in a button too narrow for it.
                            let label = text.galley.text();
                            let broken = MicroOp::ALL.iter().any(|op| op.info().0 == label) && text.galley.rows.len() > 1;
                            assert!(!broken, "{preset} {mask} {label}");

                            if clipped.clip_rect.contains_rect(bounds) {
                                rows.push(text.galley.text().to_string());
                            }
                        }

                        let memory =
                            mode == UiMode::Machine && (!app.state.advanced || app.state.show_memory);
                        let shown = (0..3).all(|address| rows.contains(&format.operand_text(address)));

                        assert!(!memory || shown, "{preset} {mask}");
                    }
                });
            }
        });
    }

    // By key and in the View menu alike, without a frame past the limit. In the smallest window too
    // the menu stays in reach there, for the way back.
    #[test]
    fn the_zoom_stops_at_its_limit() {
        for by_key in [true, false] {
            let mut app = VnmApp::with(AppState::new(), 1.0);
            let ctx = egui::Context::default();
            crate::gui::theme::apply(&ctx);
            ctx.set_zoom_factor(controls::MAX_ZOOM - 0.2);
            let mut shapes = Vec::new();

            let mut press = |label: &str, key: Option<egui::Key>| {
                let at = shapes.iter().find_map(|clipped: &egui::epaint::ClippedShape| {
                    match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    }
                });
                // The first frame is yet to be drawn.
                assert!(at.is_some() || label == "View", "no {label}");

                let pos = at.unwrap_or_default();
                let size = MIN_SIZE / ctx.zoom_factor();
                assert!(pos.x < size.x && pos.y < size.y, "{label} at {pos}");

                let event = |pressed| match key {
                    Some(key) => egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::COMMAND,
                    },
                    None => egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                };

                let moved = egui::Event::PointerMoved(pos);

                // The last ones let a menu open and settle at the new zoom.
                for event in [
                    moved.clone(),
                    event(true),
                    event(false),
                    moved.clone(),
                    moved.clone(),
                    moved,
                ] {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            MIN_SIZE / ctx.zoom_factor(),
                        )),
                        events: vec![event],
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| app.draw(ui));
                    output.textures_delta.clear();
                    shapes = output.shapes;

                    assert!(ctx.zoom_factor() <= controls::MAX_ZOOM, "{}", ctx.zoom_factor());
                }

                ctx.zoom_factor()
            };

            // The first one draws the window for the second to find the button.
            press("View", None);
            press("View", None);

            for key in [egui::Key::Plus, egui::Key::Equals].repeat(2) {
                press("Zoom In", by_key.then_some(key));
            }

            assert_eq!(press("Zoom In", None), controls::MAX_ZOOM, "by key: {by_key}");
            // The menu says how far that is.
            press("Zoom: 200%", None);
            press("Zoom Out", by_key.then_some(egui::Key::Minus));
            assert_eq!(press("View", None), controls::MAX_ZOOM - 0.1, "by key: {by_key}");
        }
    }

    // Zoomed in, Advanced lay over the Guide tab.
    #[test]
    fn the_top_bar_never_covers_a_tab() {
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);

        for width in (500..1290).step_by(10).map(|width| width as f32) {
            let mut app = VnmApp::with(AppState::new(), 1.0);
            // The longest name.
            app.state.pick(3);

            let mut shapes = Vec::new();

            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 480.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.draw(ui));
                output.textures_delta.clear();
                shapes = output.shapes;
            }

            let bounds = |label: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            Some(text.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("no {label} at {width}"))
            };

            for tab in ["Machine", "Assembly", "Exercises", "Instruction Set", "Guide"] {
                let covered = bounds(tab).expand(4.0).intersects(bounds("Advanced"));
                assert!(!covered, "{tab} at {width}");
            }
        }
    }

    // Zoomed in, the data bus lay over the console, and the second row of the top bar pushed it
    // further down.
    #[test]
    fn no_card_or_bus_covers_the_console_in_a_low_window() {
        // 1180x760 and the smallest window, at zooms of 1 to 2.
        for (width, height) in [
            (1180.0, 760.0),
            (787.0, 507.0),
            (590.0, 380.0),
            (854.0, 480.0),
            (569.0, 320.0),
            (427.0, 240.0),
        ] {
            for advanced in [false, true] {
                let mut app = VnmApp::with(AppState::new(), 1.0);
                app.state.advanced = advanced;

                let ctx = egui::Context::default();
                crate::gui::theme::apply(&ctx);
                let mut shapes = Vec::new();

                for frame in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        time: Some(frame as f64),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| app.draw(ui));
                    output.textures_delta.clear();
                    shapes = output.shapes;
                }

                // The bus is drawn also where it is scrolled out of sight: what counts is what shows.
                let shown = |label: &str| {
                    shapes
                        .iter()
                        .find_map(|clipped| match &clipped.shape {
                            egui::Shape::Text(text) if text.galley.text() == label => {
                                Some(text.visual_bounding_rect().intersect(clipped.clip_rect))
                            }
                            _ => None,
                        })
                        .unwrap_or(egui::Rect::NOTHING)
                };
                let console = shown("Console");

                assert!(console.is_positive(), "{width}x{height} {advanced}");

                for label in ["Memory", "Registers", "Data bus"] {
                    let part = shown(label);

                    assert!(
                        !part.is_positive() || part.bottom() < console.top(),
                        "{label} at {width}x{height} {advanced}"
                    );
                }
            }
        }
    }

    // Sticking to the bottom lands a frame late, and after the last step no other frame came.
    #[test]
    fn the_trace_shows_its_last_row_once_the_app_is_idle() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);

        let idle = |app: &mut VnmApp| {
            for frame in 0..30 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1180.0, 640.0),
                    )),
                    time: Some(frame as f64),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.draw(ui));
                output.textures_delta.clear();

                let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;

                if delay == Duration::MAX {
                    return output.shapes;
                }
            }

            panic!("never idle");
        };

        // The last one on its own, as at the end of a run: a HALT, which moves nothing else.
        app.state.load_first_example();
        app.state.machine.run_steps(25);
        idle(&mut app);
        app.state.machine.run_steps(1);
        assert!(app.state.machine.halted);

        let last = app.state.machine.instructions.to_string();
        let shown = idle(&mut app).iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == last
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
            }
            _ => false,
        });

        assert!(shown, "row {last}");
    }

    // The cases of an exercise once ran out of the smallest window, and what they expect with them.
    #[test]
    fn the_smallest_window_shows_every_case_of_every_exercise() {
        let mut app = VnmApp::with(AppState::new(), 1.0);
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);
        app.state.go(UiMode::Exercises);

        for index in 0..app.state.exercises.list.len() {
            app.state.exercises.pick(index);
            let cases = app.state.exercises.current().cases.len();
            let printed = "printed 250, 250, 250, 250, 250, 250, 250, 250, 250, ... instead of 750";
            let program = Program::from_original(String::new(), &app.state.machine);
            app.state.exercises.results = Some((program, vec![Err(printed.to_string()); cases]));

            let mut shapes = Vec::new();

            for frame in 0..3 {
                let size = egui::vec2(854.0, 480.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some((index * 3 + frame) as f64),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.draw(ui));

                output.textures_delta.clear();
                shapes = output.shapes;
            }

            for clipped in &shapes {
                // An empty text has no bounds.
                if let egui::Shape::Text(text) = &clipped.shape
                    && !text.galley.text().is_empty()
                {
                    assert!(
                        text.visual_bounding_rect().right() <= clipped.clip_rect.right() + 0.5,
                        "{index} {:?}",
                        text.galley.text()
                    );
                }
            }
        }
    }

    #[test]
    fn a_paused_machine_asks_for_no_repaints_and_a_slow_one_for_one_per_instruction() {
        let mut app = VnmApp::with(AppState::new(), 1.0);

        let size = egui::vec2(1180.0, 760.0);

        for preset in 0..PRESETS.len() {
            app.state.pick(preset);

            for advanced in [false, true] {
                app.state.advanced = advanced;

                for size in [size, egui::vec2(700.0, 500.0)] {
                    let delays = repaints(&mut app, 6, size);

                    assert_eq!(delays[3..], [Duration::MAX; 3], "{preset} {advanced} {size:?}");
                }
            }
        }

        app.state.speed = 1;
        app.state.running = true;
        app.state.last_tick = Instant::now();

        let delays = repaints(&mut app, 6, size);

        assert!(
            delays[3..].iter().all(|delay| *delay > Duration::from_millis(500)),
            "{delays:?}"
        );

        // A fast one runs many instructions a frame, not a frame per instruction. egui's own
        // animations (the memory view following the PC) may still ask for one right away.
        app.state.speed = MAX_SPEED;

        let delays = repaints(&mut app, 6, size);

        assert!(delays[3..].iter().all(|delay| delay.is_zero() || *delay >= FRAME), "{delays:?}");
    }
}
