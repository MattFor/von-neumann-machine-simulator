use super::{Definition, InstructionSet, MicroOp};

// About half a line of the guide. A longer sum is told in several parts.
const LONGEST: usize = 60;

// What an instruction does, worked out from its micro steps, so it also holds for recorded and
// edited ones: "ACC = ACC + mem[0A]". The operand is None for any, written n.
struct Effect<'a> {
    set: &'a InstructionSet,
    operand: Option<i32>,

    // What the registers hold so far, in terms of what they held before the instruction.
    acc: String,
    bus: String,
    address: String,

    // Where the PC goes: from here, that many cells on.
    base: String,
    moved: usize,

    parts: Vec<String>,
}

impl Effect<'_> {
    fn text(&self) -> String {
        self.operand.map_or_else(
            || "n".to_string(),
            |operand| self.set.format.operand_text(operand),
        )
    }

    fn pc(&self) -> String {
        match self.moved {
            0 => self.base.clone(),
            moved => format!("{} + {moved}", self.base),
        }
    }

    // Says what the accumulator got, before a part that is about its new value.
    fn settle(&mut self) {
        if self.acc != "ACC" {
            // The bus may still hold the old value.
            if self.bus == self.acc {
                self.bus = "ACC".to_string();
            } else if self.bus.contains("ACC") {
                self.bus = "MBR".to_string();
            }

            // So may the address bus. A jump to the old value is told before it changes.
            if self.base.contains("ACC") {
                let pc = self.pc();
                self.parts.push(format!("PC = {pc}"));
                (self.base, self.moved) = ("PC".to_string(), 0);

                for held in [&mut self.acc, &mut self.bus, &mut self.address] {
                    *held = held.replace("PC", "old PC");
                }
            }

            if self.address.contains("ACC") {
                self.address = "MAR".to_string();
            }

            self.parts.push(format!("ACC = {}", self.acc));
            self.acc = "ACC".to_string();
        }
    }

    fn arithmetic(&mut self, sign: &str) {
        // A sum in front of * or /, or anything longer than a term after -, needs brackets.
        let bracket = |term: &str, needed: bool| match term.contains(' ') && needed {
            true => format!("({term})"),
            false => term.to_string(),
        };
        let left = bracket(&self.acc, matches!(sign, "*" | "/"));

        self.acc = format!("{left} {sign} {}", bracket(&self.bus, sign != "+"));
    }

    fn jump_if(&mut self, condition: &str) {
        self.settle();

        let target = self.text();
        self.parts.push(format!("PC = {target} if {condition}"));
    }

    fn skip_if(&mut self, condition: &str) {
        self.settle();
        self.parts.push(format!("skips an instruction if {condition}"));
    }

    // False once the machine halts.
    fn step(&mut self, op: MicroOp) -> bool {
        match op {
            MicroOp::InsToAb => self.address = self.text(),
            MicroOp::PcToAb => self.address = self.pc(),
            MicroOp::DbToAb => self.address = self.bus.clone(),
            MicroOp::AbLast => {
                self.address = self
                    .set
                    .format
                    .operand_text(self.set.format.cells() as i32 - 1);
            }

            MicroOp::RamToDb => self.bus = format!("mem[{}]", self.address),
            MicroOp::InsToDb => self.bus = self.text(),
            MicroOp::PcToDb => self.bus = self.pc(),
            MicroOp::ReturnToDb => self.bus = format!("a jump to {}", self.pc()),
            MicroOp::AccToDb => {
                // Added to itself over and over, the text would double each time.
                if self.acc.len() > LONGEST {
                    self.settle();
                }

                self.bus = self.acc.clone();
            }
            MicroOp::InputToDb => self.bus = "input".to_string(),
            MicroOp::DbToRam => {
                let cell = format!("mem[{}]", self.address);

                // A cell that changes no longer stands for what was read from it.
                if self.acc != self.bus && self.acc.contains("mem[") {
                    self.settle();
                }

                self.parts.push(format!("{cell} = {}", self.bus));

                if self.bus.contains("mem[") {
                    if self.acc == self.bus {
                        self.acc.clone_from(&cell);
                    }

                    self.bus = cell;
                }
            }

            MicroOp::DbToAcc => self.acc = self.bus.clone(),
            MicroOp::AccZero => self.acc = "0".to_string(),
            MicroOp::AccInc => self.acc.push_str(" + 1"),
            MicroOp::AccDec => self.acc.push_str(" - 1"),
            MicroOp::Plus => self.arithmetic("+"),
            MicroOp::Minus => self.arithmetic("-"),
            MicroOp::Times => self.arithmetic("*"),
            MicroOp::Divide => self.arithmetic("/"),
            MicroOp::Shift => {
                let radix = self.set.format.radix as i32;

                self.acc += &self.operand.map_or_else(
                    || " shifted".to_string(),
                    |operand| {
                        format!(" shifted {} left, {} right", operand / radix, operand % radix)
                    },
                );
            }
            MicroOp::Input => self.acc = "input".to_string(),
            MicroOp::Output => {
                self.settle();
                self.parts.push("prints ACC".to_string());
            }
            MicroOp::DbToOut => self.parts.push(format!("prints {}", self.bus)),

            MicroOp::PcInc => self.moved += 1,
            MicroOp::InsToPc => (self.base, self.moved) = (self.text(), 0),
            MicroOp::AbToPc => (self.base, self.moved) = (self.address.clone(), 0),
            MicroOp::InsToPcIfZero => self.jump_if("ACC == 0"),
            MicroOp::InsToPcIfNonNegative => self.jump_if("ACC >= 0"),
            MicroOp::InsToPcIfNegative => self.jump_if("ACC < 0"),
            MicroOp::InsToPcIfCarry => self.jump_if("CF == 1"),
            MicroOp::InsToPcIfZeroFlag => self.jump_if("ZF == 1"),
            MicroOp::PcIncIfZero => self.skip_if("ACC == 0"),
            MicroOp::PcIncIfPositive => self.skip_if("ACC > 0"),
            MicroOp::PcIncIfNegative => self.skip_if("ACC < 0"),

            MicroOp::Stop => {
                self.finish();
                self.parts.push("halts".to_string());

                return false;
            }

            MicroOp::DbToIns => self.parts.push(format!("IR = {}", self.bus)),
            MicroOp::InsToMc | MicroOp::McZero => {}
        }

        true
    }

    fn finish(&mut self) {
        self.settle();

        match (self.base.as_str(), self.moved) {
            ("PC", 0 | 1) => {}
            ("PC", moved) => self.parts.push(format!("skips {}", moved - 1)),
            _ => {
                let pc = self.pc();
                self.parts.push(format!("PC = {pc}"));
            }
        }
    }
}

impl InstructionSet {
    // What an instruction does, whatever its operand is.
    pub fn effect_of(&self, definition: &Definition) -> String {
        effect(self, definition.steps(), definition.operand)
    }

    // Whether the word's operand makes any difference; HALT's does not.
    pub fn uses_operand(&self, code: i32, operand: i32) -> bool {
        let steps = self.steps_for(code, operand);

        effect(self, steps, None) != effect(self, steps, Some(operand))
    }
}

pub fn effect(set: &InstructionSet, steps: &[MicroOp], operand: Option<i32>) -> String {
    let mut effect = Effect {
        set,
        operand,
        acc: "ACC".to_string(),
        bus: "MBR".to_string(),
        address: "MAR".to_string(),
        base: "PC".to_string(),
        moved: 0,
        parts: Vec::new(),
    };

    // Either of them ends the instruction.
    let own = steps
        .iter()
        .take_while(|op| !matches!(op, MicroOp::McZero | MicroOp::InsToMc));

    if own.copied().all(|op| effect.step(op)) {
        effect.finish();
    }

    if effect.parts.is_empty() {
        "does nothing".to_string()
    } else {
        effect.parts.join("; ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every instruction of the presets, as their own documentation puts it.
    #[test]
    fn instructions_read_as_formulas() {
        let of = |set: &InstructionSet, mnemonic: &str, operand: i32| {
            let definition = set
                .definitions
                .iter()
                .find(|definition| definition.mnemonic == mnemonic)
                .unwrap_or_else(|| panic!("no {mnemonic}"));

            effect(set, definition.steps(), Some(operand))
        };

        for (set, cases) in [
            (
                InstructionSet::default(),
                &[
                    ("NOP", 0, "does nothing"),
                    ("LOAD", 10, "ACC = mem[0A]"),
                    ("STORE", 10, "mem[0A] = ACC"),
                    ("ADD", 10, "ACC = ACC + mem[0A]"),
                    ("SUB", 10, "ACC = ACC - mem[0A]"),
                    ("MUL", 10, "ACC = ACC * 0A"),
                    ("DIV", 10, "ACC = ACC / 0A"),
                    ("JMP", 10, "PC = 0A"),
                    ("JZ", 10, "PC = 0A if ACC == 0"),
                    ("IN", 0, "ACC = input"),
                    ("OUT", 0, "prints ACC"),
                    ("INC", 10, "mem[0A] = mem[0A] + 1; ACC = mem[0A]"),
                    ("NULL", 10, "mem[0A] = 0; ACC = 0"),
                    ("TST", 10, "ACC = mem[0A]; skips an instruction if ACC == 0"),
                    ("HALT", 0, "halts"),
                ][..],
            ),
            (
                InstructionSet::marie(),
                &[
                    ("JnS", 0x10, "mem[010] = PC + 1; PC = 010 + 1"),
                    ("Skipcond <0", 0, "skips an instruction if ACC < 0"),
                    ("Clear", 0, "ACC = 0"),
                    ("AddI", 0x10, "ACC = ACC + mem[mem[010]]"),
                    ("JumpI", 0x10, "PC = mem[010]"),
                    ("StoreI", 0x10, "mem[mem[010]] = ACC"),
                ][..],
            ),
            (
                InstructionSet::cardiac(),
                &[
                    ("INP", 20, "mem[20] = input"),
                    ("SFT", 13, "ACC = ACC shifted 1 left, 3 right"),
                    ("OUT", 20, "prints mem[20]"),
                    ("JMP", 20, "mem[99] = a jump to PC + 1; PC = 20"),
                    ("HRS", 20, "PC = 20; halts"),
                ][..],
            ),
            (
                InstructionSet::sap1(),
                &[("LDI", 5, "ACC = 5"), ("JC", 5, "PC = 5 if CF == 1")][..],
            ),
        ] {
            for &(mnemonic, operand, text) in cases {
                assert_eq!(of(&set, mnemonic, operand), text, "{} {mnemonic}", set.name);
            }
        }
    }

    #[test]
    fn a_recorded_instruction_reads_as_a_formula_too() {
        use MicroOp::*;

        let set = InstructionSet::johnny();
        let doubled = [InsToAb, RamToDb, DbToAcc, Plus, AccToDb, DbToRam, PcInc, McZero];
        let product = [InsToAb, RamToDb, Plus, AccInc, Times, PcInc, McZero];
        let printed = [AccToDb, AccInc, DbToRam, Output];
        // The accumulator as an address, and then another value in it.
        let pointed = [AccToDb, DbToAb, AccInc, PcToDb, Output, DbToRam];
        let jumped = [AccToDb, DbToAb, AbToPc, AccInc];
        let swapped = [AccToDb, DbToAb, PcToDb, DbToAcc, AbToPc];

        assert_eq!(
            effect(&set, &doubled, Some(7)),
            "mem[007] = mem[007] + mem[007]; ACC = mem[007]"
        );
        assert_eq!(
            effect(&set, &product, None),
            "ACC = (ACC + mem[n] + 1) * mem[n]"
        );
        assert_eq!(
            effect(&set, &printed, None),
            "mem[MAR] = ACC; ACC = ACC + 1; prints ACC"
        );
        assert_eq!(
            effect(&set, &pointed, None),
            "ACC = ACC + 1; prints ACC; mem[MAR] = PC"
        );
        assert_eq!(effect(&set, &jumped, None), "PC = ACC; ACC = ACC + 1");
        assert_eq!(effect(&set, &swapped, None), "PC = ACC; ACC = old PC");
        assert_eq!(effect(&set, &[], None), "does nothing");
    }

    // 22 doublings were a text of four million terms, and the guide took gigabytes to show it.
    #[test]
    fn a_sum_that_keeps_doubling_stays_short_and_right() {
        let steps = [MicroOp::AccToDb, MicroOp::Plus].repeat(22);
        let text = effect(&InstructionSet::default(), &steps, None);

        // Each part is a sum of as many old values as it names after its =.
        let times: usize = text
            .split("; ")
            .map(|part| part.strip_prefix("ACC = ").unwrap().split(" + ").count())
            .product();

        assert_eq!(times, 1 << 22, "{text}");
        assert!(text.len() < 1000, "{} letters", text.len());
    }
}
