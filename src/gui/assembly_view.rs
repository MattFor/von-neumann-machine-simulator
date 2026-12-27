use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Button, CursorIcon, Frame, Key, KeyboardShortcut, Modifiers, Rect, Sense, Shape, TextBuffer,
    TextEdit, TextStyle, Ui, pos2, vec2,
};

use super::{action, memory_view};
use crate::app::source::Source;
use crate::assembler::code_end;
use crate::machine::Machine;

// The height of a line of text, roomier than the font's own.
const LINE: f32 = 18.0;

const ASSEMBLE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter);

fn text_id(machine_id: usize) -> egui::Id {
    egui::Id::unique(("assembly_text", machine_id))
}

// So that typing goes into the text right away.
pub fn focus(ui: &Ui, machine_id: usize) {
    ui.memory_mut(|memory| memory.request_focus(text_id(machine_id)));
}

// The program as text with its addresses beside it. `machine_id` keeps the undo steps of each
// machine's text apart. Returns whether to assemble it.
pub fn show(ui: &mut Ui, machine: &mut Machine, source: &mut Source, machine_id: usize) -> bool {
    source.follow(machine);

    let in_memory = source.in_memory(machine);
    let mut assemble = false;

    ui.horizontal_wrapped(|ui| {
        ui.heading("Assembly");

        assemble = action(
            ui,
            true,
            Button::new("Assemble"),
            "Put this text into the memory, ready to start. Run and Step do it by themselves \
             after a change",
            ASSEMBLE,
        );

        // A menu, as for Clear: it takes a second click to replace what someone typed.
        ui.add_enabled_ui(source.own().is_some(), |ui| {
            ui.menu_button("Reload", |ui| {
                if ui
                    .button("Replace the text with the memory")
                    .on_hover_text("The typed text is gone for good; save it first to keep it")
                    .clicked()
                {
                    source.write(machine);
                }
            })
            .response
            .on_hover_text(
                "Write the text anew from the memory cells, without the labels and comments",
            )
            .on_disabled_hover_text("This text is written from the memory cells and follows them");
        });

        if !in_memory {
            ui.colored_label(ui.visuals().warn_fg_color, "not in memory")
                .on_hover_text("The memory holds another program until this text is assembled");
        }
    });

    let (cells, errors) = match source.outcome(&machine.instruction_set) {
        Ok(program) => (program.cells.clone(), Vec::new()),
        Err(errors) => (Vec::new(), errors.clone()),
    };

    let row = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
    let list = (errors.len() as f32 * row).min(ui.available_height() / 3.0);
    let line = if errors.is_empty() { 0.0 } else { 10.0 };
    let height = (ui.available_height() - list - line).max(0.0);

    egui::ScrollArea::vertical()
        .id_salt(("assembly_scroll", machine_id))
        .max_height(height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            editor(ui, machine, source, machine_id, &cells, &errors, in_memory, height);
        });

    if !errors.is_empty() {
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("assembly_errors")
            .auto_shrink([false, false])
            .min_scrolled_height(0.0)
            .show(ui, |ui| {
                for (line, message) in &errors {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("line {line}: {message}"),
                    );
                }
            });
    }

    assemble
}

#[allow(clippy::too_many_arguments)]
fn editor(
    ui: &mut Ui,
    machine: &mut Machine,
    source: &mut Source,
    machine_id: usize,
    cells: &[(usize, u16)],
    errors: &[(usize, String)],
    in_memory: bool,
    height: f32,
) {
    let format = machine.instruction_set.format;
    let font = TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let digits = |count: usize| count.to_string().len().max(2) as f32;

    // A dot for a breakpoint, the line number and the address.
    let numbers = glyph * (2.0 + digits(source.text.lines().count()));
    let gutter = numbers + glyph * (format.operand_digits as f32 + 3.5);

    let (text, comment) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
    let code_font = font.clone();
    let mut layouter = move |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;

        for line in buffer.as_str().split_inclusive('\n') {
            let (code, rest) = line.split_at(code_end(line));

            for (part, color) in [(code, text), (rest, comment)] {
                let format = TextFormat {
                    line_height: Some(LINE),
                    ..TextFormat::simple(code_font.clone(), color)
                };

                job.append(part, 0.0, format);
            }
        }

        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };

    // Filled in once the lines have their places, but painted under them.
    let backdrop = ui.painter().add(Shape::Noop);
    let area = ui.available_rect_before_wrap();

    let output = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(gutter);

            TextEdit::multiline(&mut source.text)
                .id(text_id(machine_id))
                .code_editor()
                .frame(Frame::NONE)
                .desired_width(f32::INFINITY)
                .min_size(vec2(0.0, height - ui.spacing().item_spacing.y))
                .hint_text("Type a program, one instruction on each line")
                .layouter(&mut layouter)
                .show(ui)
        })
        .inner;

    // Top and bottom of each line; a long one takes several rows.
    let mut lines: Vec<(f32, f32)> = Vec::new();
    let mut starts = true;

    for row in &output.galley.rows {
        let rect = row.rect().translate(output.galley_pos.to_vec2());

        match lines.last_mut() {
            Some(line) if !starts => line.1 = rect.bottom(),
            _ => lines.push((rect.top(), rect.bottom())),
        }

        starts = row.ends_with_newline;
    }

    let address_of = |line: usize| {
        cells
            .iter()
            .find(|(number, _)| *number == line)
            .map(|(_, address)| *address)
    };

    // Followed only when it moves, so that scrolling away by hand still works.
    let marked = machine.next_marked().filter(|_| in_memory);
    let line = cells.iter().find(|(_, address)| Some(*address) == marked);
    let seen = egui::Id::unique(("assembly_marked", machine_id));
    let moved = ui.data_mut(|data| {
        let old = data.get_temp::<Option<u16>>(seen);
        data.insert_temp(seen, marked);

        old != Some(marked)
    });

    if let Some((top, bottom)) = line.and_then(|(line, _)| lines.get(line - 1)) {
        let rect = Rect::from_x_y_ranges(area.x_range(), *top..=*bottom);
        let fill = memory_view::highlight(ui.visuals().dark_mode);

        let bar = Rect::from_min_size(rect.min, vec2(3.0, rect.height()));

        ui.painter().set(
            backdrop,
            Shape::Vec(vec![
                Shape::rect_filled(rect, 2.0, fill),
                Shape::rect_filled(bar, 0.0, ui.visuals().warn_fg_color),
            ]),
        );

        if moved {
            ui.scroll_to_rect(rect, None);
        }
    }

    let visible = ui.clip_rect().y_range();
    let error_of = |line: usize| errors.iter().find(|(number, _)| *number == line);

    for (index, (top, bottom)) in lines.iter().enumerate() {
        if *bottom < visible.min || *top > visible.max {
            continue;
        }

        let line = index + 1;
        let painter = ui.painter();
        let color = if error_of(line).is_some() {
            ui.visuals().error_fg_color
        } else {
            comment
        };

        // The middle of the first row of the line.
        let middle = top + LINE / 2.0;

        painter.text(
            pos2(area.left() + numbers, middle),
            Align2::RIGHT_CENTER,
            line,
            font.clone(),
            color,
        );

        if let Some(address) = address_of(line) {
            painter.text(
                pos2(area.left() + gutter - glyph * 1.5, middle),
                Align2::RIGHT_CENTER,
                format.operand_text(address.into()),
                font.clone(),
                text,
            );

            if machine.breakpoints.contains(&address) {
                painter.text(
                    pos2(area.left() + 4.0, middle),
                    Align2::LEFT_CENTER,
                    "\u{25CF}",
                    font.clone(),
                    ui.visuals().error_fg_color,
                );
            }
        }
    }

    let strip = Rect::from_min_size(area.min, vec2(gutter, output.response.rect.height()));
    let strip = ui.interact(strip, ui.scope_id().with("assembly_gutter"), Sense::click());
    let pointed = strip.hover_pos().and_then(|pointer| {
        let line = lines
            .iter()
            .position(|(top, bottom)| (*top..*bottom).contains(&pointer.y))?;

        Some(line + 1)
    });

    let Some(line) = pointed else {
        return;
    };

    if let Some((_, message)) = error_of(line) {
        strip.on_hover_text_at_pointer(message);
    } else if let Some(address) = address_of(line) {
        if strip.clicked() && !machine.breakpoints.remove(&address) {
            machine.breakpoints.insert(address);
        }

        let word = if in_memory {
            machine.original.read(address.into())
        } else {
            return;
        };

        strip
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text_at_pointer(format!(
                "Cell {}: {}\n{}\nClick to toggle a breakpoint",
                format.operand_text(address.into()),
                format.text(word, format.code_digits + format.operand_digits),
                machine.effect(format.fetched(word))
            ));
    }
}
