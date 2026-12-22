use egui::Ui;

use super::trace_view;
use crate::machine::{Format, Machine};

// A register's number in the radixes a lesson uses, binary in groups of four.
fn bases(value: i32, shown: i32, format: Format) -> String {
    let word = if format.radix == 10 { value } else { shown };
    let sign = if word < 0 { "-" } else { "" };
    let bits = format!("{:b}", word.unsigned_abs());
    let bits: Vec<&str> = bits
        .as_bytes()
        .rchunks(4)
        .rev()
        .map(|group| std::str::from_utf8(group).unwrap_or_default())
        .collect();

    format!(
        "decimal {value}\nhex {sign}{:X}\nbinary {sign}{}",
        word.unsigned_abs(),
        bits.join(" ")
    )
}

// The characters of the longest accumulator, so that a column does not change its width in a run.
pub fn acc_width(format: Format) -> usize {
    let longest = [format.acc_min, format.acc_max].map(|acc| acc.to_string().len());

    longest[0].max(longest[1])
}

pub fn show(ui: &mut Ui, machine: &Machine) {
    ui.heading("Registers");

    // Decimal is always there; a machine in another radix gets a column for it too.
    let format = machine.instruction_set.format;
    let radix = format.radix != 10;

    // In a card too narrow for three roomy columns they close up, or the last would be cut.
    let column = ui.spacing().interact_size.x;
    let columns = if radix { 3.0 } else { 2.0 };
    let roomy = columns * column + (columns - 1.0) * ui.spacing().item_spacing.x;
    // A wide one has room to say what the letters stand for.
    let named = ui.available_width() >= roomy + 180.0;
    let column = if ui.available_width() < roomy { 0.0 } else { column };

    egui::Grid::new("register_grid")
        .striped(true)
        .min_col_width(column)
        .show(ui, |ui| {
            ui.weak("Reg");
            ui.weak("Dec");

            if radix {
                ui.weak(if format.radix == 16 {
                    "Hex".to_string()
                } else {
                    format!("Base {}", format.radix)
                });
            }

            ui.end_row();

            for (name, description, value, previous, shown, digits) in rows(machine) {
                // Registers the last step changed stand out.
                let color = if value != previous {
                    ui.visuals().warn_fg_color
                } else {
                    ui.visuals().text_color()
                };
                let text = |text: String| egui::RichText::new(text).monospace().color(color);

                ui.monospace(name).on_hover_text(description);
                ui.label(text(format!("{value:<width$}", width = acc_width(format))))
                    .on_hover_text(bases(value, shown, format));
                if radix {
                    ui.label(text(format.text(shown, digits)))
                        .on_hover_text(bases(value, shown, format));
                }

                if named {
                    let (long, _) = description.split_once(':').unwrap_or((description, ""));

                    ui.weak(long).on_hover_text(description);
                }

                ui.end_row();
            }
        });

    ui.separator();

    ui.label(format!(
        "State: {}",
        if machine.halted {
            "halted"
        } else if machine.waiting {
            "waiting for input"
        } else {
            "ready"
        }
    ));

    ui.label(format!("Next: {}", machine.current_instruction()))
        .on_hover_text(
            "The instruction that runs next: the one the program counter points at, or the one \
             the fetch reads when it moves the program counter first",
        );
    ui.label(machine.effect(machine.next_word()))
        .on_hover_text("What it will do, worked out from its micro steps");

    ui.separator();

    trace_view::show(ui, machine);
}

// Name, description, value, value before the last step, the word shown in the radix, its digits.
type Row = (&'static str, &'static str, i32, i32, i32, u32);

// The registers, then the flags on a machine that has them.
fn rows(machine: &Machine) -> Vec<Row> {
    let format = machine.instruction_set.format;
    let (cpu, old) = (&machine.cpu, &machine.previous);
    let word = format.code_digits + format.operand_digits;
    let flags = [
        (
            "CF",
            "Carry flag: the last plus went past the top, or the last minus borrowed nothing; JC \
             and cf:ins->pc jump on it",
            cpu.carry as i32,
            old.carry as i32,
            cpu.carry as i32,
            1,
        ),
        (
            "ZF",
            "Zero flag: the last plus or minus gave zero; JZ and zf:ins->pc jump on it",
            cpu.zero as i32,
            old.zero as i32,
            cpu.zero as i32,
            1,
        ),
    ];

    // Numbers are shown in the radix as the word that holds them, so -1 is FFFF on MARIE.
    [
        (
            "ACC",
            "Accumulator: where all arithmetic happens",
            cpu.acc,
            old.acc,
            format.word(cpu.acc),
            word,
        ),
        (
            "PC",
            "Program counter: address of the next instruction",
            cpu.pc as i32,
            old.pc as i32,
            cpu.pc as i32,
            format.operand_digits,
        ),
        (
            "IR",
            "Instruction register: the instruction being carried out",
            cpu.ir as i32,
            old.ir as i32,
            cpu.ir as i32,
            word,
        ),
        (
            "MAR",
            "Memory address register: the address bus, it picks a memory cell",
            cpu.mar as i32,
            old.mar as i32,
            cpu.mar as i32,
            format.operand_digits,
        ),
        (
            "MBR",
            "Memory buffer register: the data bus, it carries a value to or from memory",
            cpu.mbr,
            old.mbr,
            format.word(cpu.mbr),
            word,
        ),
    ]
    .into_iter()
    .chain(flags.into_iter().filter(|_| format.flags))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{InstructionSet, MicroOp};

    #[test]
    fn a_register_reads_in_every_base() {
        assert_eq!(
            bases(-1, 0xffff, Format::marie()),
            "decimal -1\nhex FFFF\nbinary 1111 1111 1111 1111"
        );
        assert_eq!(bases(-18, -18, Format::lmc()), "decimal -18\nhex -12\nbinary -1 0010");
    }

    #[test]
    fn flags_show_on_a_machine_with_flags_and_stand_out_when_they_change() {
        let mut machine = Machine::new();
        machine.instruction_set = InstructionSet::sap1();
        machine.set_acc(255);
        machine.cpu.mbr = 1;
        machine.manual(MicroOp::Plus);

        let flags: Vec<_> = rows(&machine)
            .into_iter()
            .filter(|row| row.0.ends_with('F'))
            .map(|(name, _, value, previous, ..)| (name, value, previous))
            .collect();

        assert_eq!(flags, [("CF", 1, 0), ("ZF", 1, 0)]);

        machine.instruction_set = InstructionSet::lmc();

        assert_eq!(rows(&machine).len(), 5);
    }
}
