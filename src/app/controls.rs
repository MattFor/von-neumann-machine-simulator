use egui::containers::menu::{MenuButton, MenuConfig};
use egui::gui_zoom::{kb_shortcuts, zoom_in, zoom_out};
use egui::{Button, Context, Key, KeyboardShortcut, Modifiers, PopupCloseBehavior, ThemePreference, Ui, vec2};

use super::gui_state::{AppState, MAX_SPEED, MIN_SPEED, PRESETS, PROGRAM_FILES};
use crate::gui::action;
use crate::program::EXAMPLES;

const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const REDO_TOO: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
const STEP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F10);
const BACK: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F9);
const RESTART: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F6);
const RESET: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::R);

// Further in, the smallest window cuts off the View menu, and with it the way back.
pub const MAX_ZOOM: f32 = 2.0;

pub const HINT_RESTORE: &str = "Changes to the instruction set are gone for good; save the set \
                                first to keep them. The memory stays";

// A menu of the kinds of file something can be saved as.
pub fn kind_menu(ui: &mut Ui, label: &str, hint: &str, kinds: &[(&str, &str)]) -> Option<usize> {
    let menu = ui.menu_button(label, |ui| {
        let mut picked = None;

        for (index, (kind, extension)) in kinds.iter().enumerate() {
            if ui
                .button(format!("{kind} (.{extension})"))
                .on_hover_text("Goes to the downloads of the browser")
                .clicked()
            {
                picked = Some(index);
            }
        }

        picked
    });

    menu.response.on_hover_text(hint);
    menu.inner.flatten()
}

// A field someone types in undoes its own text by the same keys.
fn undo_keys(ui: &mut Ui, state: &mut AppState) {
    if ui.ctx().text_edit_focused() {
        return;
    }

    // With Shift first: the keys without it match that too.
    let redo = ui.input_mut(|input| input.consume_shortcut(&REDO_TOO) || input.consume_shortcut(&REDO));

    if redo {
        state.redo();
    } else if ui.input_mut(|input| input.consume_shortcut(&UNDO)) {
        state.undo();
    }
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    undo_keys(ui, state);

    ui.horizontal_wrapped(|ui| {
        if action(
            ui,
            true,
            Button::new("Open"),
            "Open a program file, a Johnny .ram file, an .asm text file or a MARIE .mas file",
            OPEN,
        ) {
            state.open_program();
        }

        // The browser cannot ask for a name that ends in the kind of file.
        if cfg!(target_arch = "wasm32") {
            if ui.input_mut(|input| input.consume_shortcut(&SAVE)) {
                state.save_program();
            }

            let hint = format!(
                "Download the program as a file. {} takes the usual kind of the tab",
                ui.ctx().format_shortcut(&SAVE)
            );

            if let Some(kind) = kind_menu(ui, "Save", &hint, &PROGRAM_FILES) {
                state.save_program_as(kind);
            }
        } else if action(
            ui,
            true,
            Button::new("Save"),
            "Save the program and the instruction set to a file; name it .ram for a Johnny file, .asm \
             for text or .mas for MARIE",
            SAVE,
        ) {
            state.save_program();
        }

        ui.menu_button("Example", |ui| {
            for (preset, (machine, _)) in PRESETS.into_iter().enumerate() {
                ui.menu_button(machine, |ui| {
                    for example in EXAMPLES.iter().filter(|example| example.preset == preset) {
                        if ui
                            .button(example.title)
                            .on_hover_text(format!(
                                "Load this program on the {machine} machine, in place of the one \
                                 there"
                            ))
                            .clicked()
                        {
                            state.load(example.program());
                        }
                    }
                });
            }
        })
        .response
        .on_hover_text("Load a small example program, each on its own machine");

        ui.separator();

        let halted = state.machine.halted;

        let (button, hint) = if state.running {
            (Button::new("\u{23F8} Pause"), "Pause the running program")
        } else {
            (
                Button::new("\u{25B6} Run").selected(true),
                "Run the program at the chosen speed. One that has halted starts over",
            )
        };

        // As wide for Run as for Pause, so that the buttons after it stay under the pointer.
        if action(ui, true, button.min_size(vec2(72.0, 0.0)), hint, RUN) {
            state.run_or_pause();
        }

        if action(
            ui,
            state.machine.can_go_back(),
            Button::new("\u{23EE} Back"),
            "Undo the last step or micro step: memory, registers, console and input go back to \
             how they were. Loading a program, Reset, Clear and editing memory start afresh",
            BACK,
        ) {
            state.back();
        }

        if action(
            ui,
            !halted,
            Button::new("\u{23ED} Step"),
            "Carry out one whole instruction",
            STEP,
        ) {
            state.step();
        }

        ui.separator();

        if action(
            ui,
            true,
            Button::new("Restart"),
            "Start over: the memory as it was loaded or typed, and Reset",
            RESTART,
        ) {
            state.restart();
        }

        if action(
            ui,
            true,
            Button::new("Reset"),
            "Put the registers and the console back to the start; the memory stays as the \
             program left it",
            RESET,
        ) {
            state.reset();
        }

        // A menu, so that wiping the whole memory takes a second click.
        ui.menu_button("Clear", |ui| {
            if ui
                .button("Erase all memory")
                .on_hover_text(format!(
                    "{} brings the program and its text back until the app is closed",
                    ui.ctx().format_shortcut(&UNDO)
                ))
                .clicked()
            {
                state.clear();
            }
        })
        .response
        .on_hover_text("Erase the whole memory");

        // The slider does not wrap by itself, and overflowing would widen the whole page. It is
        // short enough to share the row in the smallest window, also beside Pause.
        let mut room = ui.max_rect().right() - ui.cursor().left();

        if room < 200.0 {
            ui.end_row();
            room = ui.available_width();
        } else if room > 240.0 {
            ui.separator();
        }

        ui.horizontal(|ui| {
            ui.label("Speed");
            ui.spacing_mut().slider_width = (room - 150.0).clamp(64.0, 120.0);

            ui.add(
                egui::Slider::new(&mut state.speed, MIN_SPEED..=MAX_SPEED)
                    .logarithmic(true)
                    .suffix("/s"),
            )
            .on_hover_text("Instructions per second while running");
        });
    });
}

// Whether a step further in, of 0.1, stays within the limit.
fn zooms_in(zoom: f32, limit: f32) -> bool {
    zoom + 0.05 < limit
}

// egui zooms by these keys at the end of a frame and goes on to 500%, so at the limit they are taken
// away from it.
pub fn limit_zoom(ctx: &Context, limit: f32) {
    if !zooms_in(ctx.zoom_factor(), limit) {
        ctx.input_mut(|input| {
            input.consume_shortcut(&kb_shortcuts::ZOOM_IN);
            input.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY);
        });
    }
}

// The buttons of egui's zoom_menu_buttons, which know no other limit than its own.
fn zoom_buttons(ui: &mut Ui, limit: f32) {
    let zoom = ui.ctx().zoom_factor();
    let reset: fn(&Context) = |ctx| ctx.set_zoom_factor(1.0);

    // As high as the buttons under it and in line with their labels.
    ui.horizontal(|ui| {
        ui.add_space(ui.spacing().button_padding.x);
        ui.weak(format!("Zoom: {:.0}%", zoom * 100.0));
    });

    for (label, shortcut, enabled, change, ends) in [
        (
            "Zoom In",
            kb_shortcuts::ZOOM_IN,
            zooms_in(zoom, limit),
            zoom_in as fn(&Context),
            "No further: the zoom ends here, or the screen has no room for more",
        ),
        ("Zoom Out", kb_shortcuts::ZOOM_OUT, zoom > 0.2, zoom_out, "No further"),
        ("Reset Zoom", kb_shortcuts::ZOOM_RESET, zoom != 1.0, reset, "It is 100% already"),
    ] {
        let mut button = Button::new(label);

        // In a browser the keys zoom the page.
        if ui.ctx().options(|options| options.zoom_with_keyboard) {
            button = button.shortcut_text(ui.ctx().format_shortcut(&shortcut));
        }

        if ui
            .add_enabled(enabled, button)
            .on_disabled_hover_text(ends)
            .clicked()
        {
            change(ui.ctx());
        }
    }
}

// Which cards the advanced view shows, the zoom and the theme.
pub fn view_menu(ui: &mut Ui, state: &mut AppState, zoom_limit: f32) {
    // Open until a click outside, as several cards are often switched in a row.
    MenuButton::new("View")
        .config(MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, |ui| {
            for (shown, label, hint) in [
                (
                    &mut state.show_memory,
                    "Memory",
                    "The memory cells: the program and its data",
                ),
                (
                    &mut state.show_registers,
                    "Registers",
                    "The registers, the instruction that comes next and the trace",
                ),
                (
                    &mut state.show_control_unit,
                    "Control unit",
                    "The program counter and the micro steps inside an instruction: watch them, fire them by hand or record a custom instruction",
                ),
                (
                    &mut state.show_alu,
                    "ALU",
                    "The accumulator and the arithmetic buttons",
                ),
                (
                    &mut state.show_console,
                    "Console",
                    "What the program prints, and the numbers it reads",
                ),
            ] {
                ui.add_enabled(state.advanced, egui::Checkbox::new(shown, label))
                    .on_hover_text(hint)
                    .on_disabled_hover_text("The simple view is always the same; press Advanced");
            }

            ui.separator();
            zoom_buttons(ui, zoom_limit);
            ui.separator();

            let mut theme = ui.ctx().options(|options| options.theme_preference);

            ui.horizontal(|ui| {
                for (preference, label, hint) in [
                    (ThemePreference::System, "System", "Follow the system theme"),
                    (ThemePreference::Dark, "Dark", "Always the dark theme"),
                    (ThemePreference::Light, "Light", "Always the light theme"),
                ] {
                    ui.selectable_value(&mut theme, preference, label)
                        .on_hover_text(hint);
                }
            });

            ui.ctx().set_theme(theme);
        })
        .0
        .on_hover_text("The cards of the advanced view, the zoom and the theme");
}
