use super::{
    controls, exercise_mode,
    gui_state::{AppState, UiMode},
};
use crate::gui::{
    address_bus_view, alu_view, assembly_view, console_view, control_unit_view, data_bus_view, memory_view,
    register_view,
};
use egui::{Rect, Ui, pos2};

const CONSOLE_HEIGHT: f32 = 120.0;
// Its heading row with the input, and a line of output.
const MIN_CONSOLE_HEIGHT: f32 = 60.0;
// The memory's heading, column names, and three rows.
const MIN_CARD_HEIGHT: f32 = 168.0;
// What the smallest window leaves a card with the task of an exercise above it.
const LOWEST_CARD_HEIGHT: f32 = 152.0;

// A card filling the rectangle it is given; debug builds outline it in red.
fn panel(ui: &mut Ui, rect: egui::Rect, add: impl FnOnce(&mut Ui)) {
    let stroke = if cfg!(feature = "debug-mode") {
        egui::Stroke::new(1.0, egui::Color32::RED)
    } else {
        ui.visuals().window_stroke
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        // Contents that do not fit are cut off instead of running into the next card. A pixel to
        // spare: zoomed, the edge of the card can come out on the one beside it.
        ui.shrink_clip_rect(rect.expand(1.0 / ui.pixels_per_point()));

        egui::Frame::new()
            .fill(ui.visuals().window_fill)
            .stroke(stroke)
            .corner_radius(8)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                add(ui);
            });
    });
}

fn scrolling(ui: &mut Ui, rect: egui::Rect, id: &str, add: impl FnOnce(&mut Ui)) {
    panel(ui, rect, |ui| {
        egui::ScrollArea::vertical().id_salt(id).show(ui, add);
    });
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    controls::show(ui, state);
    exercise_mode::task_line(ui, state);

    let advanced = state.advanced;

    ui.add_space(4.0);

    let address_bus_height = if advanced { address_bus_view::HEIGHT } else { 0.0 };
    let buses = data_bus_view::HEIGHT + address_bus_height;

    if state.show_console || !advanced {
        // The console gives way first, so the cards keep the memory's few rows.
        let room = ui.available_height() - MIN_CARD_HEIGHT - buses;

        egui::Panel::bottom("console_panel")
            .resizable(true)
            .default_size(CONSOLE_HEIGHT)
            .min_size(MIN_CONSOLE_HEIGHT)
            .max_size(room.max(MIN_CONSOLE_HEIGHT))
            .show(ui, |ui| {
                console_view::show(ui, &mut state.machine);
            });
    } else {
        console_view::hidden(ui);
    }

    // Zoomed in, a window can be too low for the cards. They scroll then, or the data bus would lie
    // over the console, which stays in sight for the numbers a program asks for.
    egui::ScrollArea::vertical()
        .id_salt("cards_scroll")
        .auto_shrink([false, false])
        // Its own least height would lie over the console where even less is left.
        .min_scrolled_height(0.0)
        .show(ui, |ui| {
            let height = ui.available_height().max(LOWEST_CARD_HEIGHT + buses);
            let size = egui::vec2(ui.available_width(), height);
            let rect = Rect::from_min_size(ui.cursor().min, size);

            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                cards(ui, state);
            });
        });
}

fn cards(ui: &mut Ui, state: &mut AppState) {
    let advanced = state.advanced;
    let assembly = state.mode == UiMode::Assembly;

    // The simple view is always the memory next to the registers.
    let [memory, registers, control_unit, alu] = if advanced {
        [
            state.show_memory || assembly,
            state.show_registers,
            state.show_control_unit,
            state.show_alu,
        ]
    } else {
        [true, true, false, false]
    };

    let (address_bus, cards, data_bus) = layout(
        ui.available_rect_before_wrap(),
        [memory, registers, control_unit, alu],
        ui.spacing().item_spacing.x,
        advanced,
    );
    let [memory, registers, control_unit, alu] = cards;

    if let Some(rect) = address_bus {
        address_bus_view::show(ui, rect, &mut state.machine, memory, control_unit);
    }

    data_bus_view::show(ui, data_bus, &mut state.machine, cards, advanced);

    if let Some(rect) = memory {
        panel(ui, rect, |ui| {
            if !assembly {
                memory_view::show(ui, &mut state.machine, advanced);
            } else if assembly_view::show(ui, &mut state.machine, &mut state.source, state.preset) {
                state.assemble();
            }
        });
    }

    if let Some(rect) = registers {
        scrolling(ui, rect, "registers_scroll", |ui| {
            register_view::show(ui, &state.machine);
        });
    }

    if let Some(rect) = control_unit {
        panel(ui, rect, |ui| {
            if let Some(message) = control_unit_view::show(ui, &mut state.machine, rect) {
                state.status_message = message;
            }
        });
    }

    if let Some(rect) = alu {
        panel(ui, rect, |ui| {
            alu_view::show(ui, &mut state.machine, rect);
        });
    }
}

// The optional address bus along the top, the data bus along the bottom of `area`, and the shown
// cards side by side between them, the memory widest: memory, registers, control unit, ALU. The
// arrows are placed from these same rectangles, so they cannot point at a card from another frame
// or at one that is hidden.
pub fn layout(
    area: Rect,
    shown: [bool; 4],
    gap: f32,
    address_bus: bool,
) -> (Option<Rect>, [Option<Rect>; 4], Rect) {
    let weights = [1.4, 0.77, 1.25, 0.78];
    let cards_top = if address_bus {
        (area.top() + address_bus_view::HEIGHT).min(area.bottom())
    } else {
        area.top()
    };
    let bus_top = (area.bottom() - data_bus_view::HEIGHT).max(cards_top);
    let count = shown.iter().filter(|shown| **shown).count();
    let total: f32 = (0..4)
        .filter(|index| shown[*index])
        .map(|index| weights[index])
        .sum();
    let width = (area.width() - gap * count.saturating_sub(1) as f32).max(0.0);

    let mut left = area.left();
    let cards = std::array::from_fn(|index| {
        shown[index].then(|| {
            let right = left + width * weights[index] / total;
            // On whole points: egui rounds what is in a card up, which hid the card's right edge.
            let card = Rect::from_min_max(pos2(left.floor(), cards_top), pos2(right.floor(), bus_top));

            left = right + gap;
            card
        })
    });

    (
        address_bus.then(|| Rect::from_min_max(area.min, pos2(area.right(), cards_top))),
        cards,
        Rect::from_min_max(pos2(area.left(), bus_top), area.max),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::gui_state::PRESETS;
    use crate::machine::{Format, InstructionSet, Machine, MicroOp};
    use egui::vec2;

    // Those of the machines, and one with more digits than a small card has room for.
    fn formats() -> impl Iterator<Item = Format> {
        let long = Format {
            radix: 2,
            code_digits: 4,
            operand_digits: 12,
            ..Format::default()
        };

        InstructionSet::presets().into_iter().map(|set| set.format).chain([long])
    }

    #[test]
    fn every_arrow_meets_a_shown_card_and_no_card_covers_another_or_the_bus() {
        // The fourth is what the 854x480 window leaves the cards and buses once the console gives way.
        let smallest = vec2(
            838.0,
            MIN_CARD_HEIGHT + address_bus_view::HEIGHT + data_bus_view::HEIGHT,
        );

        for size in [
            vec2(300.0, 150.0),
            vec2(830.0, 260.0),
            vec2(1160.0, 500.0),
            smallest,
            vec2(2500.0, 1400.0),
        ] {
            let area = Rect::from_min_size(pos2(8.0, 90.0), size);

            for (show_ab, format) in [false, true].into_iter().flat_map(|ab| formats().map(move |format| (ab, format))) {
                for mask in 0..16 {
                    let shown: [bool; 4] = std::array::from_fn(|index| mask & (1 << index) != 0);
                    let (address_bus, cards, data_bus) = layout(area, shown, 8.0, show_ab);
                    let [memory, registers, control_unit, alu] = cards;
                    let acc = alu.or(registers);

                    assert_eq!(address_bus.is_some(), show_ab);
                    assert!(
                        area.contains_rect(data_bus)
                            && (data_bus.height() - data_bus_view::HEIGHT).abs() < 0.01
                    );
                    assert!(
                        size.y < smallest.y
                            || memory.is_none_or(|memory| memory.height() >= MIN_CARD_HEIGHT - 0.01)
                    );

                    for (index, card) in cards.iter().enumerate() {
                        assert_eq!(card.is_some(), shown[index], "{mask} {size:?}");

                        let Some(card) = card else {
                            continue;
                        };

                        assert!(
                            area.expand(0.01).contains_rect(*card)
                                && address_bus.is_none_or(|ab| card.top() >= ab.bottom() - 0.01)
                                && card.bottom() <= data_bus.top() + 0.01
                        );

                        for other in cards[index + 1..].iter().flatten() {
                            assert!(!card.intersects(*other), "{mask} {size:?}");
                        }
                    }

                    let data_arrows = data_bus_view::transfers(data_bus, cards, format);

                    assert_eq!(
                        data_arrows.len(),
                        2 * memory.is_some() as usize
                            + control_unit.is_some() as usize
                            + 2 * acc.is_some() as usize
                    );

                    for (op, arrow) in data_arrows {
                        let card = match op {
                            MicroOp::RamToDb | MicroOp::DbToRam => memory,
                            MicroOp::DbToIns => control_unit,
                            _ => acc,
                        }
                        .unwrap();

                        assert!(arrow.left() >= card.left() - 0.01 && arrow.right() <= card.right() + 0.01);
                        assert!(arrow.top() >= data_bus.top() && arrow.bottom() <= data_bus.bottom());
                    }

                    if let Some(ab) = address_bus {
                        let ab_arrows = address_bus_view::transfers(ab, memory, control_unit, format);

                        assert_eq!(
                            ab_arrows.len(),
                            memory.is_some() as usize
                                + 2 * control_unit.is_some() as usize
                        );

                        for (index, (op, arrow)) in ab_arrows.iter().enumerate() {
                            let card = match op {
                                None => memory,
                                Some(MicroOp::InsToAb | MicroOp::PcToAb) => control_unit,
                                _ => unreachable!(),
                            }
                            .unwrap();

                            // Arrows may touch side by side, but not overlap.
                            for (_, other) in &ab_arrows[index + 1..] {
                                assert!(arrow.intersect(*other).width() < 0.01, "{mask} {size:?}");
                            }

                            assert!(
                                arrow.left() >= card.left() - 0.01
                                    && arrow.right() <= card.right() + 0.01
                            );
                            assert!(arrow.top() >= ab.top() && arrow.bottom() <= ab.bottom());
                        }
                    }
                }
            }
        }
    }

    // The micro steps the machine does when it runs every code with these operands, seen from outside.
    fn done_by(set: &InstructionSet) -> Vec<MicroOp> {
        let (codes, operands, _) = set.limits();
        let mut done = Vec::new();

        for code in 0..=codes {
            for operand in [0, 1, 2, 3, 0x400, 0x800].into_iter().filter(|operand| *operand <= operands) {
                let mut machine = Machine::new();
                machine.instruction_set = set.clone();
                // Past the cell that is fixed on CARDIAC.
                machine.load(&[0, set.join(code, operand)]);
                machine.entry_point = 1;
                machine.reset();
                machine.push_input(1);

                while machine.instructions == 0 && !machine.halted {
                    machine.micro_step();
                    done.extend(machine.last_op.filter(|op| !done.contains(op)));
                }

                // The end of the instruction, after a stop.
                if machine.halted && !done.contains(&MicroOp::McZero) {
                    done.push(MicroOp::McZero);
                }
            }
        }

        done
    }

    // The buttons of micro steps in the window. The list of steps names them in another font.
    fn drawn(ctx: &egui::Context, state: &mut AppState, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<(MicroOp, egui::Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| show(ui, state));
        output.textures_delta.clear();

        let texts = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text),
            _ => None,
        });

        texts
            .filter(|text| text.galley.job.sections[0].format.font_id.family == egui::FontFamily::Proportional)
            .filter_map(|text| {
                let op = MicroOp::ALL.into_iter().find(|op| op.info().0 == text.galley.text())?;

                Some((op, text.visual_bounding_rect().center()))
            })
            .collect()
    }

    // Neither missing nor one too many, and each does what it says.
    #[test]
    fn the_buttons_are_the_steps_each_machine_does_and_each_fires_its_own() {
        for (preset, set) in InstructionSet::presets().into_iter().enumerate() {
            let mut wanted: Vec<&str> = done_by(&set).iter().map(|op| op.info().0).collect();
            wanted.sort_unstable();

            for size in [vec2(854.0, 1000.0), vec2(1180.0, 1000.0), vec2(2500.0, 1000.0)] {
                let ctx = egui::Context::default();
                crate::gui::theme::apply(&ctx);

                let fresh = || {
                    let mut state = AppState::new();
                    state.switch(preset);
                    state.advanced = true;
                    state.machine.push_input(1);
                    state
                };
                let mut state = fresh();

                for _ in 0..2 {
                    drawn(&ctx, &mut state, size, Vec::new());
                }

                let buttons = drawn(&ctx, &mut state, size, Vec::new());
                let mut shown: Vec<&str> = buttons.iter().map(|(op, _)| op.info().0).collect();
                shown.sort_unstable();
                assert_eq!(shown, wanted, "{} {size}", set.name);

                // Clicking them all is slow, so it is done in one window.
                if size.x != 1180.0 {
                    continue;
                }

                for (op, pos) in buttons {
                    let mut state = fresh();
                    drawn(&ctx, &mut state, size, vec![egui::Event::PointerMoved(pos)]);

                    for pressed in [true, false] {
                        let button = egui::PointerButton::Primary;
                        let modifiers = egui::Modifiers::NONE;
                        let click = egui::Event::PointerButton { pos, button, pressed, modifiers };

                        drawn(&ctx, &mut state, size, vec![click]);
                    }

                    assert_eq!(state.machine.last_op, Some(op), "{} {size} {}", set.name, op.info().0);
                }
            }
        }
    }

    // Draws the tabs without a window for every view of every machine, so none of them panics.
    #[test]
    fn every_view_of_every_machine_draws() {
        let ctx = egui::Context::default();
        let mut state = AppState::new();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1180.0, 760.0))),
            ..Default::default()
        };
        let draw = |state: &mut AppState, tab: fn(&mut Ui, &mut AppState)| {
            ctx.run_ui(input.clone(), |ui| tab(ui, state))
                .textures_delta
                .clear();
        };

        // Every preset, then a binary machine with 12-digit words.
        for preset in 0..=PRESETS.len() {
            if preset < PRESETS.len() {
                state.pick(preset);
            } else {
                state.pick(0);

                let set = &mut state.machine.instruction_set;
                set.definitions.retain(|definition| definition.code < 16);
                set.format.radix = 2;
                set.format.code_digits = 4;
                set.format.operand_digits = 8;
                set.check().unwrap();
            }

            state.machine.memory.write(0, -1);

            for mask in 0..32 {
                state.advanced = mask & 1 != 0;
                state.show_memory = mask & 2 != 0;
                state.show_registers = mask & 4 != 0;
                state.show_control_unit = mask & 8 != 0;
                state.show_alu = mask & 16 != 0;

                draw(&mut state, show);
            }

            state.mode = UiMode::Assembly;
            state.exercises.started = true;
            draw(&mut state, show);
            state.source.text.push_str("\nnonsense ; here");
            draw(&mut state, show);
            state.source.text.clear();
            draw(&mut state, show);
            state.exercises.started = false;
            state.mode = UiMode::Machine;

            draw(&mut state, super::super::exercise_mode::show);
            draw(&mut state, super::super::instruction_mode::show);
            draw(&mut state, |ui, state| crate::gui::guide_view::show(ui, &state.machine));
        }
    }
}
