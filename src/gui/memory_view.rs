use egui::Ui;

use super::radix_drag;
use crate::machine::{Definition, InstructionSet, Machine};

const HIGHLIGHT_DARK: egui::Color32 = egui::Color32::from_rgb(74, 56, 24);
const HIGHLIGHT_LIGHT: egui::Color32 = egui::Color32::from_rgb(255, 225, 170);
const ADDRESS_BUS_DARK: egui::Color32 = egui::Color32::from_rgb(14, 52, 48);
const ADDRESS_BUS_LIGHT: egui::Color32 = egui::Color32::from_rgb(202, 237, 230);

const SCROLL_TO: &str = "memory_scroll_to";

// Beside the numbers in their fields, so that one like MARIE's -32768 fits in the smallest window.
const PADDING: f32 = 4.0;

// The row of the next instruction.
pub fn highlight(dark: bool) -> egui::Color32 {
    if dark { HIGHLIGHT_DARK } else { HIGHLIGHT_LIGHT }
}

// The row of the cell the address bus points at.
pub fn addressed(dark: bool) -> egui::Color32 {
    if dark { ADDRESS_BUS_DARK } else { ADDRESS_BUS_LIGHT }
}

pub fn scroll_to(ui: &Ui, address: usize) {
    ui.data_mut(|data| data.insert_temp(egui::Id::unique(SCROLL_TO), address));
}

pub struct Header {
    pub label: &'static str,
    // Where the card has no room for the column that says what a cell does.
    pub short: &'static str,
    pub description: &'static str,
}

const COLUMN_HEADERS: [Header; 5] = [
    Header {
        label: "Address",
        short: "Adr",
        description: "Address (click one to toggle a breakpoint)",
    },
    Header {
        label: "Instruction",
        short: "Asm",
        description: "The instruction in this cell",
    },
    Header {
        label: "Operand",
        short: "Opnd",
        description: "Operand: usually the address the instruction works on",
    },
    Header {
        label: "Value",
        short: "Val",
        description: "The number the cell holds, negative ones included (hover a cell to read it as an instruction)",
    },
    Header {
        label: "What it does",
        short: "",
        description: "What the instruction does, worked out from its micro steps. Cells that hold 0 stay blank",
    },
];

// The widths of the columns for `room`, which has the gaps taken off. The last is 0 in a card too
// narrow to say what a cell does. `operand` and `value` are what the longest numbers need: with
// long words the names of the instructions give way, and then the columns are wider than the room.
fn columns(room: f32, address: f32, operand: f32, value: f32, gap: f32) -> [f32; 5] {
    let rest = room - address;
    let wide = [112.0, operand.max(60.0), value.max(76.0)];
    let effect = rest - wide.iter().sum::<f32>() - gap;

    if effect >= 170.0 {
        [address, wide[0], wide[1], wide[2], effect]
    } else {
        let operand = operand.max(rest * 0.23);
        let value = value.max((rest - operand) * 0.4);

        // At the least a few letters: hovered over, it shows the whole name.
        [address, (rest - operand - value).max(58.0), operand, value, 0.0]
    }
}

fn column_widths(ui: &Ui, set: &InstructionSet) -> [f32; 5] {
    let format = set.format;
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let gap = ui.spacing().item_spacing.x;
    // The digits, and the dot of a breakpoint beside them.
    let address = glyph * format.operand_digits as f32 + 26.0;
    // Which digit is the widest depends on the font.
    let operands: Vec<String> = (0..format.radix as i32)
        .map(|digit| format.text(digit, 1).repeat(format.operand_digits as usize))
        .collect();
    let values = [set.values().start().to_string(), set.values().end().to_string()];

    columns(
        ui.available_width() - 3.0 * gap,
        address.max(52.0),
        field_width(ui, &operands),
        field_width(ui, &values),
        gap,
    )
}

// The widest a number field gets that shows any of the texts.
fn field_width(ui: &Ui, texts: &[String]) -> f32 {
    let font = ui.style().drag_value_text_style.resolve(ui.style());
    let widest = texts
        .iter()
        .map(|text| ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.clone(), font.clone(), egui::Color32::WHITE)))
        .map(|galley| galley.size().x)
        .fold(0.0, f32::max);

    (widest + 2.0 * PADDING).ceil()
}

// The code and operand a fetch of the cell gives, and which definition the executor runs for them.
pub fn decode(set: &InstructionSet, cell: i32) -> (i32, i32, Option<usize>) {
    let (code, operand) = set.split(set.format.fetched(cell));
    let found = set.find_instruction(code, operand);
    let index = set
        .definitions
        .iter()
        .position(|definition| found.is_some_and(|found| std::ptr::eq(found, definition)));

    (code, operand, index)
}

// Picking an instruction keeps the operand, unless the instruction has a fixed one.
// ponytail: an instruction without one can then decode as another of its code that takes this operand.
pub fn pick(set: &InstructionSet, definition: &Definition, operand: i32) -> i32 {
    set.join(definition.code, definition.operand.unwrap_or(operand))
}

// With `by_hand` the cell the address bus points at is shown next to the heading.
pub fn show(ui: &mut Ui, machine: &mut Machine, by_hand: bool) {
    let text = by_hand.then(|| address_bus_value(machine));

    // The value sits by the heading, so the smallest window keeps room for a few rows.
    ui.horizontal_wrapped(|ui| {
        ui.heading("Memory");

        if let Some(text) = &text {
            ui.monospace(text)
                .on_hover_text("Value of the cell the address bus points at");
        }
    });

    let widths = column_widths(ui, &machine.instruction_set);
    let gaps = 3.0 * ui.spacing().item_spacing.x;
    // Only a word of many digits is, in a small card.
    let wider = widths.iter().sum::<f32>() + gaps > ui.available_width() + 0.5;

    egui::ScrollArea::new([wider, false])
        .id_salt("memory_wide")
        .show(ui, |ui| memory_grid_panel(ui, machine, widths));

    // Shown before this frame's edits, so a changed value gets a repaint instead of discarding
    // consecutive frames while dragging.
    if text.is_some_and(|text| text != address_bus_value(machine)) {
        ui.ctx().request_repaint();
    }
}

fn address_bus_value(machine: &Machine) -> String {
    let format = machine.instruction_set.format;
    let value = format.value(machine.read(machine.address(machine.cpu.mar as i32) as usize));

    match format.radix {
        10 => value.to_string(),
        _ => format!(
            "{} = {value}",
            format.text(format.word(value), format.code_digits + format.operand_digits)
        ),
    }
}

fn memory_grid_panel(ui: &mut Ui, machine: &mut Machine, widths: [f32; 5]) {
    // The cells the next fetch and ram->db use, also when a smaller format left the registers
    // outside.
    let next = machine.next_cell() as usize;
    // Marked only while it holds the word Next shows.
    let marked = machine.next_marked().map(usize::from);
    let row_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    let set = machine.instruction_set.clone();
    let (max_code, max_operand, _) = set.limits();
    let cells = set.format.cells();
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let [address_width, instruction_width, operand_width, value_width, effect_width] = widths;

    egui::Grid::new("memory_header").show(ui, |ui| {
        print_headers(ui, row_height, widths);
    });

    let scroll_height = ui.available_height().max(0.0);

    // The offset, height and rows the view was shown with last frame.
    let view_id = egui::Id::unique("memory_view");
    let (offset, height, shown_cells) = ui
        .data(|data| data.get_temp::<(f32, f32, usize)>(view_id))
        .unwrap_or((0.0, 0.0, cells));

    // Follow the next instruction only when it moves, so manual scrolling still works, and in the
    // first frame, as egui remembers how far the last launch was scrolled. With more or fewer
    // rows than last frame it waits a frame: the scroll area still has the old ones, and pulls
    // back an offset past their end over the next frames.
    let target = (shown_cells == cells)
        .then(|| {
            let pc_id = egui::Id::unique("memory_last_pc");
            let moved = ui.data_mut(|data| {
                let last = data.get_temp(pc_id);
                data.insert_temp(pc_id, next);

                last != Some(next)
            });

            // An address bus set by hand is shown once too.
            ui.data_mut(|data| data.remove_temp::<usize>(egui::Id::unique(SCROLL_TO)))
                .or(moved.then_some(next))
        })
        .flatten();

    let address_bus = machine.address(machine.cpu.mar as i32) as usize;
    let dark = ui.visuals().dark_mode;
    let (highlight, address_bus_highlight) = (highlight(dark), addressed(dark));

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("memory_scroll")
        .max_height(scroll_height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false]);

    // Set before the rows are laid out: a scroll_to request lands a frame late, so another one
    // the next frame, while running or typing an address, would be measured from the old place.
    if let Some(target) = target {
        let pitch = row_height + ui.spacing().item_spacing.y;
        let top = target as f32 * pitch;

        scroll = scroll.vertical_scroll_offset(offset.max(top + pitch - height).min(top));
    }

    let output = scroll
        .show_rows(ui, row_height, cells, |ui, rows| {
            // NOTE: only the visible slice is rendered, so grid row indices are
            // relative to `first_address`.
            let first_address = rows.start;

            ui.spacing_mut().button_padding.x = PADDING;

            egui::Grid::new("memory_grid")
                .striped(true)
                .with_row_color(move |row, _style| {
                    if Some(row + first_address) == marked {
                        Some(highlight)
                    } else if row + first_address == address_bus {
                        Some(address_bus_highlight)
                    } else {
                        None
                    }
                })
                .show(ui, |ui| {
                    for address in rows {
                        let cell = machine.read(address);
                        let fixed = machine.is_fixed(address);
                        let locked = format!(
                            "This cell always holds {}, like CARDIAC's loader, so it can't be changed",
                            set.format.text(cell, set.format.code_digits + set.format.operand_digits)
                        );

                        let (code, mut operand, decoded) = decode(&set, cell);
                        let mut value = set.format.value(cell);
                        let shown_address = set.format.operand_text(address as i32);

                        let breakpoint = machine.breakpoints.contains(&(address as u16));
                        let label = if breakpoint {
                            egui::RichText::new(shown_address).color(ui.visuals().error_fg_color)
                        } else {
                            egui::RichText::new(shown_address)
                        };

                        let mut hint = String::new();

                        if Some(address) == marked {
                            hint += "The next instruction\n";
                        }

                        if address == address_bus {
                            hint += "The cell the address bus points at\n";
                        }

                        if fixed {
                            hint += "This cell always holds the same word and can't be changed\n";
                        }

                        let address_cell = own(ui, "address", address, true, |ui| {
                            ui.add_sized(
                                [address_width, row_height],
                                egui::Label::new(label.monospace())
                                    .truncate()
                                    .selectable(false)
                                    .sense(egui::Sense::click()),
                            )
                        })
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(hint + "Click to toggle a breakpoint");

                        if Some(address) == marked {
                            let bar = egui::Rect::from_min_size(
                                address_cell.rect.min,
                                egui::vec2(3.0, row_height),
                            );

                            ui.painter().rect_filled(bar, 0.0, ui.visuals().warn_fg_color);
                        }

                        // Beside the address, which so stays in its place, and faint under the
                        // pointer to show where a click puts one.
                        if breakpoint || address_cell.hovered() {
                            ui.painter().text(
                                address_cell.rect.left_center() + egui::vec2(5.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                "\u{25CF}",
                                font.clone(),
                                if breakpoint {
                                    ui.visuals().error_fg_color
                                } else {
                                    ui.visuals().weak_text_color()
                                },
                            );
                        }

                        if address_cell.clicked() && !machine.breakpoints.remove(&(address as u16))
                        {
                            machine.breakpoints.insert(address as u16);
                        }

                        let mut picked = None;
                        // Truncated to the width left, which the button padding comes on top of.
                        let combo_response = ui
                            .scope(|ui| {
                                ui.set_max_width(
                                    instruction_width - 2.0 * ui.spacing().button_padding.x,
                                );

                                if fixed {
                                    ui.disable();
                                }

                                egui::ComboBox::from_id_salt(("opcode", address))
                                    .width(instruction_width)
                                    .truncate()
                                    .selected_text(set.mnemonic_for(code, operand))
                                    .show_ui(ui, |ui| {
                                        for (index, definition) in set.definitions.iter().enumerate() {
                                            // A fixed operand is part of the instruction, like LMC's 9.02 OUT.
                                            let shown_code = match definition.operand {
                                                Some(fixed) => format!(
                                                    "{}.{}",
                                                    set.format.code_text(definition.code),
                                                    set.format.operand_text(fixed)
                                                ),
                                                None => set.format.code_text(definition.code),
                                            };
                                            let response = ui.selectable_label(
                                                decoded == Some(index),
                                                format!("{shown_code} - {}", definition.mnemonic),
                                            );

                                            if response.clicked() {
                                                picked = Some(definition);
                                            }

                                            response.on_hover_text(format!(
                                                "{} (code {shown_code})\n{}",
                                                definition.mnemonic,
                                                definition.opcode.description(),
                                            ));
                                        }
                                    })
                            })
                            .inner;

                        let combo_response = combo_response.response.on_disabled_hover_text(&locked);

                        // The whole name, which a narrow column cuts short.
                        if let Some(index) = decoded {
                            let definition = &set.definitions[index];

                            combo_response.on_hover_text(format!(
                                "{}\n{}\n{}",
                                definition.mnemonic,
                                machine.effect(set.format.fetched(cell)),
                                definition.opcode.description()
                            ));
                        }

                        // A code past the last one has no words to give another operand.
                        let editable = code <= max_code && !fixed;
                        let operand_field = own(ui, "operand", address, editable, |ui| {
                            ui.add_sized(
                                [operand_width, row_height],
                                radix_drag(&mut operand, set.format, set.format.operand_digits)
                                    .range(0..=max_operand),
                            )
                        });
                        let operand_changed = if fixed {
                            operand_field.on_disabled_hover_text(&locked)
                        } else {
                            operand_field
                        }
                        .changed();

                        let effect = machine.effect(set.format.fetched(cell));

                        let value_field = own(ui, "value", address, !fixed, |ui| {
                            ui.add_sized(
                                [value_width, row_height],
                                egui::DragValue::new(&mut value)
                                    .range(set.values())
                                    .clamp_existing_to_range(false),
                            )
                        });
                        let value_changed = value_field
                            .on_hover_text(format!(
                                "{}\n{effect}",
                                machine.describe(set.format.fetched(cell))
                            ))
                            .on_disabled_hover_text(&locked)
                            .changed();

                        // An empty cell would say the same on every row.
                        if effect_width > 0.0 && cell != 0 {
                            let effect = egui::RichText::new(effect);
                            let coloured = Some(address) == marked || address == address_bus;

                            left(
                                ui,
                                effect_width,
                                row_height,
                                if coloured { effect } else { effect.weak() },
                            );
                        }

                        // Only an edit writes, so that just showing a cell never rewrites it.
                        if let Some(definition) = picked {
                            machine.edit(address, pick(&set, definition, operand));
                        } else if operand_changed {
                            machine.edit(address, set.join(code, operand));
                        } else if value_changed {
                            machine.edit(address, set.format.word(value));
                        }

                        ui.end_row();
                    }
                });
        });

    let shown = (output.state.clamped_offset().y, output.inner_rect.height(), cells);

    ui.data_mut(|data| data.insert_temp(view_id, shown));
}

// Part of a row under an id of its own. The ones egui gives go by order, so typing or a click would
// be lost when the view scrolls or the text beside another cell comes or goes.
fn own(
    ui: &mut Ui,
    part: &str,
    address: usize,
    enabled: bool,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let id = egui::Id::unique(("memory", part, address));

    ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
        if !enabled {
            ui.disable();
        }

        add(ui)
    })
    .inner
}

// Text at the left of a cell; add_sized would centre it.
fn left(ui: &mut Ui, width: f32, height: f32, text: egui::RichText) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(text).truncate())
        },
    )
    .inner
}

fn print_headers(ui: &mut Ui, row_height: f32, widths: [f32; 5]) {
    let wide = widths[4] > 0.0;

    for (index, (header, width)) in COLUMN_HEADERS.into_iter().zip(widths).enumerate() {
        let text = if wide { header.label } else { header.short };
        let text = egui::RichText::new(text).weak();

        // Each as its cells are: names and sentences at the left, numbers in the middle.
        let response = match index {
            4 if !wide => continue,
            1 | 4 => left(ui, width, row_height, text),
            _ => ui.add_sized([width, row_height], egui::Label::new(text).truncate()),
        };

        response.on_hover_text(header.description);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mnemonic(set: &InstructionSet, cell: i32) -> Option<&str> {
        decode(set, cell).2.map(|index| set.definitions[index].mnemonic.as_str())
    }

    #[test]
    fn cells_are_decoded_by_code_and_operand_like_the_executor() {
        let (lmc, marie) = (InstructionSet::lmc(), InstructionSet::marie());

        assert_eq!(mnemonic(&lmc, 901), Some("INP"));
        assert_eq!(mnemonic(&lmc, 902), Some("OUT"));
        assert_eq!(mnemonic(&lmc, 0), Some("HLT"));
        // Runs as no instruction, so it is not HLT.
        assert_eq!(mnemonic(&lmc, 5), None);
        assert_eq!(mnemonic(&lmc, -1), None);
        assert_eq!(mnemonic(&marie, 0x8800), Some("Skipcond >0"));
        assert_eq!(mnemonic(&marie, 0x8401), Some("Skipcond =0"));
        assert_eq!(mnemonic(&marie, 0x8000), Some("Skipcond <0"));
        assert_eq!(mnemonic(&InstructionSet::default(), 0x010a), Some("LOAD"));
    }

    fn named<'a>(set: &'a InstructionSet, name: &str) -> &'a Definition {
        set.definitions
            .iter()
            .find(|definition| definition.mnemonic == name)
            .unwrap()
    }

    #[test]
    fn picking_an_instruction_writes_its_fixed_operand() {
        let (lmc, marie) = (InstructionSet::lmc(), InstructionSet::marie());

        assert_eq!(pick(&lmc, named(&lmc, "OUT"), 0), 902);
        assert_eq!(pick(&lmc, named(&lmc, "INP"), 2), 901);
        assert_eq!(pick(&lmc, named(&lmc, "ADD"), 42), 142);
        assert_eq!(pick(&marie, named(&marie, "Skipcond =0"), 0x123), 0x8400);
        assert_eq!(mnemonic(&lmc, pick(&lmc, named(&lmc, "OUT"), 0)), Some("OUT"));
    }

    // Draws the memory view a few frames in a rect `width` wide and returns what it drew.
    fn draw(
        ctx: &egui::Context,
        machine: &mut Machine,
        width: f32,
        by_hand: bool,
        frames: usize,
    ) -> (f32, Vec<egui::epaint::ClippedShape>) {
        let mut used = 0.0;
        let mut shapes = Vec::new();

        for _ in 0..frames {
            let input = egui::RawInput {
                time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(width, 300.0));

                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    show(ui, machine, by_hand);
                    used = ui.min_rect().width();
                });
            });

            output.textures_delta.clear();
            shapes = output.shapes;
        }

        (used, shapes)
    }

    #[test]
    fn what_a_cell_does_shows_only_where_there_is_room_for_it() {
        for room in [205.0, 400.0, 500.0, 760.0, 1100.0] {
            let widths = columns(room, 52.0, 30.0, 46.0, 8.0);
            let gap = if widths[4] > 0.0 { 8.0 } else { 0.0 };

            assert!((widths.iter().sum::<f32>() + gap - room).abs() < 0.01, "{widths:?}");
            assert_eq!(widths[4] > 0.0, room >= 480.0, "{room}");
            // -32768 needs about this much.
            assert!(widths[3] >= 46.0, "{widths:?}");
        }
    }

    // MARIE in binary: twelve digits of operand pushed the value out of the card.
    #[test]
    fn a_number_of_many_digits_gets_the_width_it_needs() {
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::marie();
        machine.instruction_set.format.radix = 2;
        machine.instruction_set.format.code_digits = 4;
        machine.instruction_set.format.operand_digits = 12;
        machine.instruction_set.check().unwrap();
        machine.memory.load(&[0x8000]);

        // The memory's share of a 1180 wide window with every card shown, and of the simple view.
        for width in [358.0, 700.0] {
            let (used, shapes) = draw(&ctx, &mut machine, width, false, 3);
            let shown = |number: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == number => {
                            Some((text.visual_bounding_rect(), clipped.clip_rect))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("no {number}"))
            };
            let (value, clip) = shown("-32768");
            let (title, _) = shown(if width > 400.0 { "Value" } else { "Val" });

            assert!(used <= width + 0.5, "{width}: {used}");
            assert!(clip.contains_rect(value), "{width}: {value:?} {clip:?}");
            // Each number stands under its title.
            assert!((title.center().x - value.center().x).abs() < 2.0, "{width}: {title:?} {value:?}");
        }
    }

    // While 42 was typed, a step made an earlier cell 0, or another number than 0, and the text
    // beside it went or came. Or it scrolled the view. The 2 was lost, or went to the operand.
    #[test]
    fn typing_goes_on_when_a_step_changes_another_cell_or_scrolls_the_view() {
        for (before, after, next) in [(0, 1, 0), (1, 0, 0), (0, 0, 9)] {
            let ctx = egui::Context::default();
            let mut machine = Machine::new();
            machine.edit(5, before);

            let (_, shapes) = draw(&ctx, &mut machine, 760.0, false, 3);
            let center = |shown: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == shown => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let at = egui::pos2(center("Value").x, center("08").y);
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let frame = |machine: &mut Machine, events: Vec<egui::Event>| {
                let input = egui::RawInput {
                    time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let rect = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(760.0, 300.0));

                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        show(ui, machine, false);
                    });
                });
                output.textures_delta.clear();
            };

            frame(&mut machine, vec![egui::Event::PointerMoved(at), button(true)]);
            frame(&mut machine, vec![button(false)]);
            frame(&mut machine, Vec::new());
            frame(&mut machine, vec![egui::Event::Text("4".into())]);
            machine.edit(5, after);
            machine.cpu.pc = next;
            frame(&mut machine, Vec::new());
            frame(&mut machine, vec![egui::Event::Text("2".into())]);
            frame(&mut machine, Vec::new());

            assert_eq!(machine.read(8), 42, "{before} to {after}, {next}");
        }
    }

    // A long name like MARIE's Skipcond >0 once pushed the card past its border.
    #[test]
    fn the_memory_fits_the_width_of_the_smallest_window() {
        let ctx = egui::Context::default();
        crate::gui::theme::apply(&ctx);

        for set in InstructionSet::presets() {
            let mut machine = Machine::new();
            let words: Vec<i32> = set
                .definitions
                .iter()
                .map(|definition| pick(&set, definition, 0))
                .collect();
            machine.memory.load(&words);
            machine.instruction_set = set;

            // 249 is the memory's share of the 854 wide window with every card shown.
            for width in [249.0, 300.0] {
                for by_hand in [false, true] {
                    // The grid sizes its columns from the frame before.
                    let (used, _) = draw(&ctx, &mut machine, width, by_hand, 3);

                    assert!(used <= width + 0.5, "{} {width}: {used}", machine.instruction_set.name);
                }
            }
        }
    }

    // Whether the address shows inside the view once it has settled.
    fn shows(ctx: &egui::Context, machine: &mut Machine, address: &str) -> bool {
        let (_, shapes) = draw(ctx, machine, 300.0, true, 60);

        shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == address
                    && clipped.clip_rect.contains(text.visual_bounding_rect().center())
            }
            _ => false,
        })
    }

    // Typing 750 as the program counter moves it to 7, 75 and 750 on three frames in a row.
    #[test]
    fn the_view_lands_on_a_program_counter_that_moves_every_frame() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::johnny();

        for pc in [9, 7, 75, 750] {
            machine.cpu.pc = pc;
            draw(&ctx, &mut machine, 300.0, true, 1);
        }

        assert!(shows(&ctx, &mut machine, "750"));
    }

    // Picking Johnny again after a 16 cell format of it, with the program counter at 265.
    #[test]
    fn the_view_lands_on_the_program_counter_when_the_cells_change() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::johnny();
        machine.instruction_set.format.cells = Some(16);
        machine.cpu.pc = 265;

        draw(&ctx, &mut machine, 300.0, true, 10);
        machine.instruction_set = InstructionSet::johnny();

        assert!(shows(&ctx, &mut machine, "265"));
    }

    // egui remembers the scroll offset between launches, the app its programs: the next one opened
    // on empty cells far below the program.
    #[test]
    fn a_new_launch_shows_the_next_instruction_wherever_the_last_one_was_scrolled() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();
        machine.cpu.pc = 200;
        assert!(shows(&ctx, &mut machine, "C8"));

        for id in ["memory_last_pc", "memory_view"] {
            ctx.data_mut(|data| data.remove::<usize>(egui::Id::unique(id)));
            ctx.data_mut(|data| data.remove::<(f32, f32, usize)>(egui::Id::unique(id)));
        }

        assert!(shows(&ctx, &mut Machine::new(), "00"));
    }

    // Dragging the cell on the address bus across consecutive frames used to call request_discard
    // on every frame, triggering egui's multi-pass PERF WARNING.
    #[test]
    fn dragging_the_address_bus_cell_repaints_without_discarding() {
        let ctx = egui::Context::default();
        let mut machine = Machine::new();

        let (_, shapes) = draw(&ctx, &mut machine, 300.0, true, 3);
        let val_pos = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "0" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .max_by(|a, b| a.x.total_cmp(&b.x).then_with(|| b.y.total_cmp(&a.y)))
            .expect("row 0 Val field should be drawn");

        let step = |machine: &mut Machine, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(300.0, 300.0));

                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    show(ui, machine, true);
                });
            });

            output.textures_delta.clear();
            output
        };

        step(
            &mut machine,
            vec![
                egui::Event::PointerMoved(val_pos),
                egui::Event::PointerButton {
                    pos: val_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );

        let mut moved_pos = val_pos;

        for _ in 0..5 {
            moved_pos.x += 12.0;
            let output = step(&mut machine, vec![egui::Event::PointerMoved(moved_pos)]);

            assert!(output.platform_output.request_discard_reasons.is_empty());
        }

        assert_ne!(machine.read(0), 0);

        let release = step(
            &mut machine,
            vec![egui::Event::PointerButton {
                pos: moved_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(release.platform_output.request_discard_reasons.is_empty());

        let expected = address_bus_value(&machine);
        let next = step(&mut machine, Vec::new());
        let heading_updated = next.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => text.galley.text() == expected,
            _ => false,
        });

        assert!(heading_updated, "expected address bus value {expected:?} on next frame");
    }
}
