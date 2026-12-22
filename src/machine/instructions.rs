use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{DataEncoding, Format, UnknownCode};
use crate::utilities::read_text;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opcode {
    #[default]
    Nop,
    Load,
    Store,
    Add,
    Sub,
    Mul,
    Div,

    Jump,
    JumpIfZero,

    Input,
    Output,

    Inc,
    Dec,
    Null,
    Tst,

    Halt,

    // Runs the micro steps stored in its definition.
    Custom,
}

// One elementary move inside the machine; every instruction is a list of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicroOp {
    DbToRam,
    RamToDb,
    DbToIns,
    InsToAb,
    InsToDb,
    InsToPc,
    InsToPcIfZero,
    InsToPcIfNonNegative,
    InsToPcIfNegative,
    InsToPcIfCarry,
    InsToPcIfZeroFlag,
    InsToMc,
    McZero,
    PcToAb,
    PcToDb,
    ReturnToDb,
    PcInc,
    PcIncIfZero,
    PcIncIfPositive,
    PcIncIfNegative,
    DbToAb,
    AbToPc,
    AbLast,
    AccZero,
    AccInc,
    AccDec,
    Plus,
    Minus,
    Times,
    Divide,
    Shift,
    AccToDb,
    DbToAcc,
    Input,
    InputToDb,
    Output,
    DbToOut,
    Stop,
}

// The standard fetch: what the control unit does before every instruction, unless the set has
// a fetch of its own.
pub const FETCH: [MicroOp; 4] = [
    MicroOp::PcToAb,
    MicroOp::RamToDb,
    MicroOp::DbToIns,
    MicroOp::InsToMc,
];

impl MicroOp {
    pub const ALL: [MicroOp; 38] = [
        MicroOp::DbToRam,
        MicroOp::RamToDb,
        MicroOp::DbToIns,
        MicroOp::InsToAb,
        MicroOp::InsToDb,
        MicroOp::InsToPc,
        MicroOp::InsToPcIfZero,
        MicroOp::InsToPcIfNonNegative,
        MicroOp::InsToPcIfNegative,
        MicroOp::InsToPcIfCarry,
        MicroOp::InsToPcIfZeroFlag,
        MicroOp::InsToMc,
        MicroOp::McZero,
        MicroOp::PcToAb,
        MicroOp::PcToDb,
        MicroOp::ReturnToDb,
        MicroOp::PcInc,
        MicroOp::PcIncIfZero,
        MicroOp::PcIncIfPositive,
        MicroOp::PcIncIfNegative,
        MicroOp::DbToAb,
        MicroOp::AbToPc,
        MicroOp::AbLast,
        MicroOp::AccZero,
        MicroOp::AccInc,
        MicroOp::AccDec,
        MicroOp::Plus,
        MicroOp::Minus,
        MicroOp::Times,
        MicroOp::Divide,
        MicroOp::Shift,
        MicroOp::AccToDb,
        MicroOp::DbToAcc,
        MicroOp::Input,
        MicroOp::InputToDb,
        MicroOp::Output,
        MicroOp::DbToOut,
        MicroOp::Stop,
    ];

    // The number a micro step has in a Johnny microcode file.
    fn from_johnny(id: u32) -> Option<MicroOp> {
        Some(match id {
            1 => MicroOp::DbToRam,
            2 => MicroOp::RamToDb,
            3 => MicroOp::DbToIns,
            4 => MicroOp::InsToAb,
            5 => MicroOp::InsToMc,
            7 => MicroOp::McZero,
            8 => MicroOp::PcToAb,
            9 => MicroOp::PcInc,
            10 => MicroOp::PcIncIfZero,
            11 => MicroOp::InsToPc,
            12 => MicroOp::AccZero,
            13 => MicroOp::Plus,
            14 => MicroOp::Minus,
            15 => MicroOp::AccToDb,
            16 => MicroOp::AccInc,
            17 => MicroOp::AccDec,
            18 => MicroOp::DbToAcc,
            19 => MicroOp::Stop,
            _ => return None,
        })
    }

    // The other way round; None for the steps Johnny does not have.
    fn to_johnny(self) -> Option<u32> {
        (1..=19).find(|&id| Self::from_johnny(id) == Some(self))
    }

    // Button label, then what it does.
    pub const fn info(self) -> (&'static str, &'static str) {
        match self {
            MicroOp::DbToRam => (
                "db->ram",
                "Write the data bus into the memory cell the address bus points at",
            ),
            MicroOp::RamToDb => (
                "ram->db",
                "Read the memory cell the address bus points at onto the data bus",
            ),
            MicroOp::DbToIns => ("db->ins", "Copy the data bus into the instruction register"),
            MicroOp::InsToAb => (
                "ins->ab",
                "Put the operand of the instruction register on the address bus",
            ),
            MicroOp::InsToDb => (
                "ins->db",
                "Put the operand of the instruction register on the data bus",
            ),
            MicroOp::InsToPc => (
                "ins->pc",
                "Jump: copy the operand of the instruction register into the program counter",
            ),
            MicroOp::InsToPcIfZero => ("=0:ins->pc", "Jump only if the accumulator is zero"),
            MicroOp::InsToPcIfNonNegative => (
                ">=0:ins->pc",
                "Jump only if the accumulator is zero or positive",
            ),
            MicroOp::InsToPcIfNegative => ("<0:ins->pc", "Jump only if the accumulator is negative"),
            MicroOp::InsToPcIfCarry => (
                "cf:ins->pc",
                "Jump only if the carry flag is set: the last plus overflowed, or the last minus \
                 borrowed nothing",
            ),
            MicroOp::InsToPcIfZeroFlag => (
                "zf:ins->pc",
                "Jump only if the zero flag is set: the last plus or minus gave zero",
            ),
            MicroOp::InsToMc => (
                "ins->mc",
                "Decode: carry on with the micro steps of the instruction in the instruction register",
            ),
            MicroOp::McZero => (
                "mc:=0",
                "End of the instruction: the next micro step starts a new fetch",
            ),
            MicroOp::PcToAb => ("pc->ab", "Put the program counter on the address bus"),
            MicroOp::PcToDb => ("pc->db", "Put the program counter on the data bus"),
            MicroOp::ReturnToDb => (
                "ret->db",
                "Put a jump back on the data bus: the code of the instruction register with the \
                 program counter as operand, like CARDIAC's JMP leaves in cell 99",
            ),
            MicroOp::PcInc => ("pc++", "Move the program counter to the next cell"),
            MicroOp::PcIncIfZero => (
                "=0:pc++",
                "Move the program counter on only if the accumulator is zero (skips an instruction)",
            ),
            MicroOp::PcIncIfPositive => (
                ">0:pc++",
                "Move the program counter on only if the accumulator is positive",
            ),
            MicroOp::PcIncIfNegative => (
                "<0:pc++",
                "Move the program counter on only if the accumulator is negative",
            ),
            MicroOp::DbToAb => ("db->ab", "Put the data bus on the address bus"),
            MicroOp::AbToPc => ("ab->pc", "Copy the address bus into the program counter"),
            MicroOp::AbLast => ("ab:=last", "Point the address bus at the last memory cell"),
            MicroOp::AccZero => ("acc:=0", "Set the accumulator to zero"),
            MicroOp::AccInc => ("acc++", "Add one to the accumulator"),
            MicroOp::AccDec => ("acc--", "Subtract one from the accumulator"),
            MicroOp::Plus => (
                "plus",
                "Add the data bus to the accumulator; on a machine with flags it sets carry and zero",
            ),
            MicroOp::Minus => (
                "minus",
                "Subtract the data bus from the accumulator; on a machine with flags it sets carry \
                 and zero",
            ),
            MicroOp::Times => ("times", "Multiply the accumulator by the data bus"),
            MicroOp::Divide => (
                "divide",
                "Divide the accumulator by the data bus; halts if the data bus is zero",
            ),
            MicroOp::Shift => (
                "shift",
                "Shift the accumulator left by the operand's first digit, then right by its last; \
                 digits shifted out of the accumulator are lost, the sign stays",
            ),
            MicroOp::AccToDb => ("acc->db", "Copy the accumulator onto the data bus"),
            MicroOp::DbToAcc => ("db->acc", "Copy the data bus into the accumulator"),
            MicroOp::Input => (
                "in->acc",
                "Take the next console input into the accumulator; waits if there is none",
            ),
            MicroOp::InputToDb => (
                "in->db",
                "Take the next console input onto the data bus; waits if there is none",
            ),
            MicroOp::Output => ("acc->out", "Print the accumulator on the console"),
            MicroOp::DbToOut => ("db->out", "Print the data bus on the console"),
            MicroOp::Stop => ("stop", "Halt the machine"),
        }
    }
}

// Workaround for iterating through enums
impl Opcode {
    const ALL: [Opcode; 17] = [
        Opcode::Nop,
        Opcode::Load,
        Opcode::Store,
        Opcode::Add,
        Opcode::Sub,
        Opcode::Mul,
        Opcode::Div,
        Opcode::Jump,
        Opcode::JumpIfZero,
        Opcode::Input,
        Opcode::Output,
        Opcode::Inc,
        Opcode::Dec,
        Opcode::Null,
        Opcode::Tst,
        Opcode::Halt,
        Opcode::Custom,
    ];

    pub fn iter() -> impl Iterator<Item = Opcode> {
        Self::ALL.iter().copied()
    }

    pub const fn description(self) -> &'static str {
        match self {
            Opcode::Nop => "No operation",
            Opcode::Load => {
                "Read the value stored at the memory address pointed to by the operand and copy it into the accumulator"
            }
            Opcode::Store => {
                "Copy the current value from the accumulator into the memory address given by the operand"
            }
            Opcode::Add => {
                "Add the value stored at the memory address given by the operand to the accumulator"
            }
            Opcode::Sub => {
                "Subtract the value stored at the memory address given by the operand from the accumulator"
            }
            Opcode::Mul => "Multiply the accumulator by the operand value",
            Opcode::Div => "Divide the accumulator by the operand value",
            Opcode::Jump => {
                "Set the program counter to the address given by the operand and continue execution from there"
            }
            Opcode::JumpIfZero => {
                "If the accumulator is zero, set the program counter to the address given by the operand"
            }
            Opcode::Input => "Read a value from input into the accumulator",
            Opcode::Output => "Write the current value of the accumulator to the output",
            Opcode::Inc => {
                "Increment the value stored at the memory address given by the operand (it passes through the accumulator)"
            }
            Opcode::Dec => {
                "Decrement the value stored at the memory address given by the operand (it passes through the accumulator)"
            }
            Opcode::Null => {
                "Set the value stored at the memory address given by the operand, and the accumulator, to zero"
            }
            Opcode::Tst => {
                "Load the value at the memory address given by the operand into the accumulator; if it is zero, skip the next instruction"
            }
            Opcode::Halt => "Stop the program and halt execution",
            Opcode::Custom => "Your own list of micro steps",
        }
    }

    // The micro steps that carry the operation out once it is fetched.
    pub const fn micro(self) -> &'static [MicroOp] {
        use MicroOp::*;

        match self {
            Opcode::Nop => &[PcInc, McZero],
            Opcode::Load => &[InsToAb, RamToDb, DbToAcc, PcInc, McZero],
            Opcode::Store => &[InsToAb, AccToDb, DbToRam, PcInc, McZero],
            Opcode::Add => &[InsToAb, RamToDb, Plus, PcInc, McZero],
            Opcode::Sub => &[InsToAb, RamToDb, Minus, PcInc, McZero],
            Opcode::Mul => &[InsToDb, Times, PcInc, McZero],
            Opcode::Div => &[InsToDb, Divide, PcInc, McZero],
            Opcode::Jump => &[InsToPc, McZero],
            Opcode::JumpIfZero => &[PcInc, InsToPcIfZero, McZero],
            Opcode::Input => &[Input, PcInc, McZero],
            Opcode::Output => &[Output, PcInc, McZero],
            Opcode::Inc => &[
                InsToAb, RamToDb, DbToAcc, AccInc, AccToDb, DbToRam, PcInc, McZero,
            ],
            Opcode::Dec => &[
                InsToAb, RamToDb, DbToAcc, AccDec, AccToDb, DbToRam, PcInc, McZero,
            ],
            Opcode::Null => &[InsToAb, AccZero, AccToDb, DbToRam, PcInc, McZero],
            Opcode::Tst => &[InsToAb, RamToDb, DbToAcc, PcIncIfZero, PcInc, McZero],
            Opcode::Halt => &[Stop, McZero],
            Opcode::Custom => &[],
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    pub code: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operand: Option<i32>,
    // With a mask, `operand` is the value the decoded operand must match under that mask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operand_mask: Option<i32>,
    pub mnemonic: String,
    pub opcode: Opcode,

    // Only used by Opcode::Custom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub micro: Vec<MicroOp>,
}

impl Definition {
    pub fn steps(&self) -> &[MicroOp] {
        if self.opcode == Opcode::Custom {
            &self.micro
        } else {
            self.opcode.micro()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedSet")]
pub struct InstructionSet {
    pub name: String,
    pub definitions: Vec<Definition>,
    pub format: Format,

    // Left out of files while it is the standard one, so they stay as they were.
    #[serde(skip_serializing_if = "is_standard_fetch")]
    pub fetch: Vec<MicroOp>,
}

fn is_standard_fetch(fetch: &[MicroOp]) -> bool {
    fetch == FETCH
}

fn standard_fetch() -> Vec<MicroOp> {
    FETCH.to_vec()
}

// Sets saved before there was a format only said whether they were Johnny's.
#[derive(Deserialize)]
struct SavedSet {
    name: String,
    definitions: Vec<Definition>,
    #[serde(default)]
    johnny: bool,
    format: Option<Format>,
    #[serde(default = "standard_fetch")]
    fetch: Vec<MicroOp>,
}

impl From<SavedSet> for InstructionSet {
    fn from(saved: SavedSet) -> Self {
        let legacy = if saved.johnny {
            Format::johnny()
        } else {
            Format::default()
        };

        Self {
            name: saved.name,
            definitions: saved.definitions,
            format: saved.format.unwrap_or(legacy),
            fetch: saved.fetch,
        }
    }
}

impl InstructionSet {
    pub fn find(&self, code: i32) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|definition| definition.code == code)
    }

    pub fn find_instruction(&self, code: i32, operand: i32) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|definition| {
                definition.code == code
                    && definition.operand_mask.is_none()
                    && definition.operand == Some(operand)
            })
            .or_else(|| {
                self.definitions.iter().find(|definition| {
                    definition.code == code
                        && definition
                            .operand_mask
                            .zip(definition.operand)
                            .is_some_and(|(mask, expected)| operand & mask == expected & mask)
                })
            })
            .or_else(|| {
                self.definitions
                    .iter()
                    .find(|definition| definition.code == code && definition.operand.is_none())
            })
    }

    pub fn steps_for(&self, code: i32, operand: i32) -> &[MicroOp] {
        let unknown = match self.format.unknown_code {
            UnknownCode::Nop => Opcode::Nop,
            UnknownCode::Halt => Opcode::Halt,
        };

        self.find_instruction(code, operand)
            .map_or(unknown.micro(), Definition::steps)
    }

    pub fn mnemonic_for(&self, code: i32, operand: i32) -> String {
        self.find_instruction(code, operand).map_or_else(
            || format!("{} - ?", self.format.code_text(code)),
            |definition| definition.mnemonic.clone(),
        )
    }

    // The number of operands, which is also what one code is worth in a word.
    fn operands(&self) -> i32 {
        self.format.span(self.format.operand_digits) as i32
    }

    // A word is code * operands + operand: 0x12.34 on the standard machine, 12.345 on Johnny.
    pub fn split(&self, word: i32) -> (i32, i32) {
        (word / self.operands(), word % self.operands())
    }

    pub fn join(&self, code: i32, operand: i32) -> i32 {
        code * self.operands() + operand
    }

    // The largest code, operand and word.
    pub fn limits(&self) -> (i32, i32, i32) {
        let format = &self.format;
        let codes = format.codes.unwrap_or_else(|| format.span(format.code_digits)) as i32;

        (codes - 1, self.operands() - 1, codes * self.operands() - 1)
    }

    // The numbers IN keeps as typed: the accumulator's, as in->acc takes them, also by hand, and
    // the data bus's too when a step of the set puts input there. Others are cut to fit.
    pub fn input_values(&self) -> RangeInclusive<i32> {
        let format = &self.format;
        let (mut min, mut max) = (format.acc_min, format.acc_max);
        let to_bus = self
            .fetch
            .iter()
            .chain(self.definitions.iter().flat_map(Definition::steps))
            .any(|op| *op == MicroOp::InputToDb);

        if to_bus {
            let bus = format.bus_values();
            (min, max) = (min.max(*bus.start()), max.min(*bus.end()));
        }

        min..=max
    }

    // The numbers a cell holds, the way a read puts them on the data bus.
    pub fn values(&self) -> RangeInclusive<i32> {
        match self.format.data_encoding {
            DataEncoding::Unsigned => 0..=self.limits().2,
            DataEncoding::TwosComplement => i16::MIN as i32..=i16::MAX as i32,
            DataEncoding::Lmc => -999..=999,
        }
    }

    pub fn free_code(&self) -> Option<i32> {
        (0..=self.limits().0).find(|code| self.find(*code).is_none())
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = read_text(path)?;

        if is_mc(path) {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();

            return Self::from_mc(&name, &text);
        }

        let set: Self = serde_json::from_str(&text)?;
        set.check()?;

        Ok(set)
    }

    // The editor clamps a code out of range, which could make it hide another instruction.
    pub fn check(&self) -> anyhow::Result<()> {
        self.format.check()?;

        let max = self.limits().0;

        anyhow::ensure!(
            self.definitions
                .iter()
                .all(|definition| (0..=max).contains(&definition.code)),
            "instruction codes must be between 0 and {max}"
        );

        let max_operand = self.limits().1;
        anyhow::ensure!(
            self.definitions.iter().all(|definition| definition
                .operand
                .is_none_or(|operand| (0..=max_operand).contains(&operand))),
            "fixed instruction operands must be between 0 and {max_operand}"
        );

        anyhow::ensure!(
            self.definitions.iter().all(|definition| {
                definition.operand_mask.is_none_or(|mask| {
                    definition.operand.is_some_and(|operand| operand & mask == operand)
                        && (0..=max_operand).contains(&mask)
                })
            }),
            "operand masks need a fixed operand and must be between 0 and {max_operand}"
        );

        // Without one, every step would end before it began.
        anyhow::ensure!(
            !self.fetch.is_empty(),
            "the fetch needs at least one micro step"
        );

        Ok(())
    }

    // A Johnny microcode file: 200 micro step numbers, ten for the fetch, then ten per
    // instruction code, then the names.
    pub fn from_mc(name: &str, text: &str) -> anyhow::Result<Self> {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut set = Self::preset(name, Format::johnny(), &[(0, "NOP", Opcode::Nop)]);

        let block = |code: usize| -> anyhow::Result<Vec<MicroOp>> {
            let mut micro = Vec::new();

            // A long instruction may run on into the next block.
            for line in lines.iter().take(200).skip(code * 10) {
                // Blank reads as 0, like in a .ram file.
                let id = match *line {
                    "" => 0,
                    line => line.parse()?,
                };

                let Some(op) = MicroOp::from_johnny(id) else {
                    break;
                };

                micro.push(op);

                // Johnny leaves the block at either, so what follows is not part of it.
                if matches!(op, MicroOp::McZero | MicroOp::InsToMc) {
                    break;
                }
            }

            Ok(micro)
        };

        // An empty fetch block is the standard fetch: files of only zeros exist, and a machine
        // that never fetches does nothing.
        let fetch = block(0)?;

        if !fetch.is_empty() {
            set.fetch = fetch;
        }

        for code in 1..20 {
            let micro = block(code)?;

            if !micro.is_empty() {
                let mnemonic = lines.get(200 + code).copied().unwrap_or_default();

                set.definitions.push(Definition {
                    code: code as i32,
                    operand: None,
                    operand_mask: None,
                    mnemonic: if mnemonic.is_empty() {
                        format!("{code:02}")
                    } else {
                        mnemonic.to_string()
                    },
                    opcode: Opcode::Custom,
                    micro,
                });
            }
        }

        Ok(set)
    }

    // What Johnny writes: 200 micro step numbers, then the names from FETCH to the last code,
    // joined by CRLF. A set that would not load back the same is refused.
    pub fn to_mc(&self) -> anyhow::Result<String> {
        self.check()?;

        anyhow::ensure!(
            self.format.johnny_compatible(),
            "a .mc file holds Johnny's words: radix 10, 2 code digits and 3 operand digits"
        );

        let code_text = |code: i32| self.format.code_text(code);
        let label = |definition: &Definition| match definition.mnemonic.as_str() {
            "" => format!("the instruction at code {}", code_text(definition.code)),
            mnemonic => format!("{mnemonic} at code {}", code_text(definition.code)),
        };

        let mut definitions: Vec<&Definition> = self.definitions.iter().collect();
        definitions.sort_by_key(|definition| definition.code);

        for definition in &definitions {
            anyhow::ensure!(
                definition.operand.is_none(),
                "{} has a fixed operand, which a .mc file cannot hold",
                label(definition)
            );
            anyhow::ensure!(
                definition.code < 20,
                "{} is above code 19, the last a .mc file holds",
                label(definition)
            );
        }

        // Block 0 is the fetch, and every .mc file loads NOP at code 0.
        match definitions.first() {
            Some(first) if first.code == 0 => anyhow::ensure!(
                first.mnemonic == "NOP" && first.steps() == Opcode::Nop.micro(),
                "{} is where a .mc file keeps the fetch: only NOP (pc++ mc:=0) can be at code 00",
                label(first)
            ),
            _ => anyhow::bail!(
                "a .mc file keeps the fetch at code 00 and loads NOP there, so the set needs NOP \
                 at code 00"
            ),
        }

        for pair in definitions.windows(2) {
            anyhow::ensure!(
                pair[0].code != pair[1].code,
                "{} and {} both have code {}, but a .mc file holds one instruction per code",
                pair[0].mnemonic,
                pair[1].mnemonic,
                code_text(pair[0].code)
            );
        }

        for definition in &definitions {
            let name = definition.mnemonic.as_str();

            anyhow::ensure!(
                !name.is_empty(),
                "{} has no name, which a .mc file needs",
                label(definition)
            );
            anyhow::ensure!(
                !name.contains(['\r', '\n']),
                "{} has a line break in its name, which a .mc file cannot hold",
                label(definition)
            );
            anyhow::ensure!(
                name.trim() == name,
                "{} has spaces around its name, which a .mc file drops",
                label(definition)
            );
        }

        // The fetch first, then the instructions, each from the start of its block of ten.
        let blocks: Vec<(usize, String, &[MicroOp])> =
            std::iter::once((0, "the fetch".to_string(), &self.fetch[..]))
                .chain(definitions.iter().skip(1).map(|definition| {
                    (definition.code as usize, label(definition), definition.steps())
                }))
                .collect();

        for (start, name, steps) in &blocks {
            let room = 200 - start * 10;

            anyhow::ensure!(
                !steps.is_empty(),
                "{name} has no micro steps, so a .mc file would lose it"
            );

            if let Some(op) = steps.iter().find(|op| op.to_johnny().is_none()) {
                anyhow::bail!("{name} uses {}, which Johnny does not have", op.info().0);
            }

            anyhow::ensure!(
                !steps[..steps.len() - 1].contains(&MicroOp::McZero),
                "{name} has micro steps after mc:=0, which a .mc file drops"
            );
            anyhow::ensure!(
                !steps[..steps.len() - 1].contains(&MicroOp::InsToMc),
                "{name} has micro steps after ins->mc, which a .mc file drops"
            );
            anyhow::ensure!(
                steps.len() <= room,
                "{name} has {} micro steps, but from code {} a .mc file holds {room}",
                steps.len(),
                code_text(*start as i32)
            );
        }

        let mut slots = [0; 200];
        let mut owners: [Option<usize>; 200] = [None; 200];

        for (index, (start, name, steps)) in blocks.iter().enumerate() {
            for (step, op) in steps.iter().enumerate() {
                let slot = start * 10 + step;
                let id = op.to_johnny().unwrap_or_default();

                match owners[slot] {
                    // A long instruction runs on into the next block, as from_mc reads it.
                    Some(owner) if slots[slot] != id => anyhow::bail!(
                        "{} runs on past its 10 micro steps into those of {name}",
                        blocks[owner].1
                    ),
                    Some(_) => {}
                    None => {
                        slots[slot] = id;
                        owners[slot] = Some(index);
                    }
                }
            }
        }

        let last = definitions.last().map_or(0, |definition| definition.code);
        let names = (1..=last).map(|code| {
            definitions
                .iter()
                .find(|definition| definition.code == code)
                .map_or("", |definition| definition.mnemonic.as_str())
        });

        let text = slots
            .iter()
            .map(u32::to_string)
            .chain(std::iter::once("FETCH".to_string()))
            .chain(names.map(str::to_string))
            .collect::<Vec<_>>()
            .join("\r\n");

        // Read back, all that can still differ is a block that runs on into the next one.
        let loaded = Self::from_mc(&self.name, &text)?;
        let owner = |slot: usize| {
            owners
                .get(slot)
                .copied()
                .flatten()
                .map_or_else(String::new, |owner| blocks[owner].1.clone())
        };

        anyhow::ensure!(
            loaded.fetch == self.fetch,
            "the fetch does not end with mc:=0, so a .mc file would run it on into the micro \
             steps of {}",
            owner(self.fetch.len())
        );

        for code in 1..20 {
            let wanted = definitions
                .iter()
                .copied()
                .find(|definition| definition.code == code);
            let start = code as usize * 10;

            match (wanted, loaded.find(code)) {
                (None, None) => {}
                (None, Some(_)) => anyhow::bail!(
                    "{} runs on past its 10 micro steps, and a .mc file would load the rest as \
                     an instruction at code {}",
                    owner(start),
                    code_text(code)
                ),
                (Some(wanted), Some(got))
                    if (&got.mnemonic, got.steps()) == (&wanted.mnemonic, wanted.steps()) => {}
                (Some(wanted), Some(got))
                    if got.steps().len() > wanted.steps().len()
                        && got.steps().starts_with(wanted.steps()) =>
                {
                    anyhow::bail!(
                        "{} does not end with mc:=0, so a .mc file would run it on into the micro \
                         steps of {}",
                        label(wanted),
                        owner(start + wanted.steps().len())
                    )
                }
                (Some(wanted), _) => anyhow::bail!(
                    "{} would not load back the same from a .mc file",
                    label(wanted)
                ),
            }
        }

        // Johnny moves on to the next slot after every step but these two, stop included, and
        // halts with an error on a slot that holds none.
        for (start, name, steps) in &blocks {
            let last = steps[steps.len() - 1];
            let end = if *start == 0 { "ins->mc" } else { "mc:=0" };

            anyhow::ensure!(
                matches!(last, MicroOp::McZero | MicroOp::InsToMc),
                "{name} ends with {}, after which Johnny runs on to the next micro step, finds \
                 none and stops with an error: end it with {end}",
                last.info().0
            );
        }

        Ok(text)
    }

    // JSON, or Johnny microcode for a name ending in .mc, as load reads them. A set that would
    // not load back is not written.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        self.check()?;

        let text = if is_mc(path) {
            self.to_mc()?
        } else {
            serde_json::to_string_pretty(self)?
        };

        fs::write(path, text)?;

        Ok(())
    }
}

fn is_mc(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mc"))
}

impl InstructionSet {
    fn preset(name: &str, format: Format, table: &[(i32, &str, Opcode)]) -> Self {
        Self {
            name: name.to_string(),
            format,
            fetch: standard_fetch(),

            definitions: table
                .iter()
                .map(|&(code, mnemonic, opcode)| Definition {
                    code,
                    operand: None,
                    operand_mask: None,
                    mnemonic: mnemonic.to_string(),
                    opcode,
                    micro: Vec::new(),
                })
                .collect(),
        }
    }

    // The built-in sets: standard, Johnny, Bonsai, LMC, MARIE, CARDIAC and SAP-1.
    pub fn presets() -> [Self; 7] {
        [
            Self::default(),
            Self::johnny(),
            Self::bonsai(),
            Self::lmc(),
            Self::marie(),
            Self::cardiac(),
            Self::sap1(),
        ]
    }

    // The names and codes of the Johnny simulator.
    pub fn johnny() -> Self {
        Self::preset(
            "Johnny",
            Format::johnny(),
            &[
                (0, "NOP", Opcode::Nop),
                (1, "TAKE", Opcode::Load),
                (2, "ADD", Opcode::Add),
                (3, "SUB", Opcode::Sub),
                (4, "SAVE", Opcode::Store),
                (5, "JMP", Opcode::Jump),
                (6, "TST", Opcode::Tst),
                (7, "INC", Opcode::Inc),
                (8, "DEC", Opcode::Dec),
                (9, "NULL", Opcode::Null),
                (10, "HLT", Opcode::Halt),
            ],
        )
    }

    // Johnny's minimal "bonsai" set.
    pub fn bonsai() -> Self {
        Self::preset(
            "Bonsai",
            Format::johnny(),
            &[
                (0, "NOP", Opcode::Nop),
                (1, "INC", Opcode::Inc),
                (2, "DEC", Opcode::Dec),
                (3, "JMP", Opcode::Jump),
                (4, "TST", Opcode::Tst),
                (5, "HLT", Opcode::Halt),
            ],
        )
    }

    pub fn lmc() -> Self {
        use MicroOp::*;

        let mut set = Self::preset(
            "LMC",
            Format::lmc(),
            &[
                (1, "ADD", Opcode::Add),
                (2, "SUB", Opcode::Sub),
                (3, "STA", Opcode::Store),
                (5, "LDA", Opcode::Load),
                (6, "BRA", Opcode::Jump),
                (7, "BRZ", Opcode::JumpIfZero),
            ],
        );

        set.definitions.extend([
            Definition {
                code: 0,
                operand: Some(0),
                operand_mask: None,
                mnemonic: "HLT".to_string(),
                opcode: Opcode::Halt,
                micro: Vec::new(),
            },
            Definition {
                code: 8,
                operand: None,
                operand_mask: None,
                mnemonic: "BRP".to_string(),
                opcode: Opcode::Custom,
                micro: vec![PcInc, InsToPcIfNonNegative, McZero],
            },
            Definition {
                code: 9,
                operand: Some(1),
                operand_mask: None,
                mnemonic: "INP".to_string(),
                opcode: Opcode::Custom,
                micro: vec![Input, PcInc, McZero],
            },
            Definition {
                code: 9,
                operand: Some(2),
                operand_mask: None,
                mnemonic: "OUT".to_string(),
                opcode: Opcode::Custom,
                micro: vec![Output, PcInc, McZero],
            },
        ]);

        set
    }

    pub fn marie() -> Self {
        use MicroOp::*;

        let mut set = Self::preset(
            "MARIE",
            Format::marie(),
            &[
                (1, "Load", Opcode::Load),
                (2, "Store", Opcode::Store),
                (3, "Add", Opcode::Add),
                (4, "Subt", Opcode::Sub),
                (5, "Input", Opcode::Input),
                (6, "Output", Opcode::Output),
                (7, "Halt", Opcode::Halt),
                (9, "Jump", Opcode::Jump),
            ],
        );

        set.definitions.extend([
            Definition {
                code: 0,
                operand: None,
                operand_mask: None,
                mnemonic: "JnS".to_string(),
                opcode: Opcode::Custom,
                micro: vec![PcInc, PcToDb, InsToAb, DbToRam, InsToPc, PcInc, McZero],
            },
            Definition {
                code: 8,
                operand: Some(0x000),
                operand_mask: Some(0xc00),
                mnemonic: "Skipcond <0".to_string(),
                opcode: Opcode::Custom,
                micro: vec![PcIncIfNegative, PcInc, McZero],
            },
            Definition {
                code: 8,
                operand: Some(0x400),
                operand_mask: Some(0xc00),
                mnemonic: "Skipcond =0".to_string(),
                opcode: Opcode::Custom,
                micro: vec![PcIncIfZero, PcInc, McZero],
            },
            Definition {
                code: 8,
                operand: Some(0x800),
                operand_mask: Some(0xc00),
                mnemonic: "Skipcond >0".to_string(),
                opcode: Opcode::Custom,
                micro: vec![PcIncIfPositive, PcInc, McZero],
            },
            Definition {
                code: 10,
                operand: None,
                operand_mask: None,
                mnemonic: "Clear".to_string(),
                opcode: Opcode::Custom,
                micro: vec![AccZero, PcInc, McZero],
            },
            Definition {
                code: 11,
                operand: None,
                operand_mask: None,
                mnemonic: "AddI".to_string(),
                opcode: Opcode::Custom,
                micro: vec![InsToAb, RamToDb, DbToAb, RamToDb, Plus, PcInc, McZero],
            },
            Definition {
                code: 12,
                operand: None,
                operand_mask: None,
                mnemonic: "JumpI".to_string(),
                opcode: Opcode::Custom,
                micro: vec![InsToAb, RamToDb, DbToAb, AbToPc, McZero],
            },
            Definition {
                code: 13,
                operand: None,
                operand_mask: None,
                mnemonic: "LoadI".to_string(),
                opcode: Opcode::Custom,
                micro: vec![InsToAb, RamToDb, DbToAb, RamToDb, DbToAcc, PcInc, McZero],
            },
            Definition {
                code: 14,
                operand: None,
                operand_mask: None,
                mnemonic: "StoreI".to_string(),
                opcode: Opcode::Custom,
                micro: vec![InsToAb, RamToDb, DbToAb, AccToDb, DbToRam, PcInc, McZero],
            },
        ]);

        set
    }

    // Bell Labs' cardboard computer.
    pub fn cardiac() -> Self {
        use MicroOp::*;

        let mut set = Self::preset(
            "CARDIAC",
            Format::cardiac(),
            &[
                (1, "CLA", Opcode::Load),
                (2, "ADD", Opcode::Add),
                (6, "STO", Opcode::Store),
                (7, "SUB", Opcode::Sub),
            ],
        );

        for (code, mnemonic, micro) in [
            (0, "INP", vec![InsToAb, InputToDb, DbToRam, PcInc, McZero]),
            (3, "TAC", vec![PcInc, InsToPcIfNegative, McZero]),
            (4, "SFT", vec![Shift, PcInc, McZero]),
            (5, "OUT", vec![InsToAb, RamToDb, DbToOut, PcInc, McZero]),
            (8, "JMP", vec![PcInc, AbLast, ReturnToDb, DbToRam, InsToPc, McZero]),
            (9, "HRS", vec![InsToPc, Stop, McZero]),
        ] {
            set.definitions.push(Definition {
                code,
                mnemonic: mnemonic.to_string(),
                opcode: Opcode::Custom,
                micro,
                ..Default::default()
            });
        }

        set.definitions.sort_by_key(|definition| definition.code);
        set
    }

    // Ben Eater's SAP-1, with the conditional jumps from the end of his series.
    pub fn sap1() -> Self {
        use MicroOp::*;

        let mut set = Self::preset(
            "SAP-1",
            Format::sap1(),
            &[
                (0, "NOP", Opcode::Nop),
                (1, "LDA", Opcode::Load),
                (2, "ADD", Opcode::Add),
                (3, "SUB", Opcode::Sub),
                (4, "STA", Opcode::Store),
                (6, "JMP", Opcode::Jump),
                (14, "OUT", Opcode::Output),
                (15, "HLT", Opcode::Halt),
            ],
        );

        for (code, mnemonic, micro) in [
            (5, "LDI", vec![InsToDb, DbToAcc, PcInc, McZero]),
            (7, "JC", vec![PcInc, InsToPcIfCarry, McZero]),
            (8, "JZ", vec![PcInc, InsToPcIfZeroFlag, McZero]),
        ] {
            set.definitions.push(Definition {
                code,
                mnemonic: mnemonic.to_string(),
                opcode: Opcode::Custom,
                micro,
                ..Default::default()
            });
        }

        set.definitions.sort_by_key(|definition| definition.code);
        set
    }
}

impl Default for InstructionSet {
    fn default() -> Self {
        Self::preset(
            "Default",
            Format::default(),
            &[
                (0, "NOP", Opcode::Nop),
                (1, "LOAD", Opcode::Load),
                (2, "STORE", Opcode::Store),
                (3, "ADD", Opcode::Add),
                (4, "SUB", Opcode::Sub),
                (5, "MUL", Opcode::Mul),
                (6, "DIV", Opcode::Div),
                (7, "JMP", Opcode::Jump),
                (8, "JZ", Opcode::JumpIfZero),
                (9, "IN", Opcode::Input),
                (10, "OUT", Opcode::Output),
                (11, "INC", Opcode::Inc),
                (12, "DEC", Opcode::Dec),
                (13, "NULL", Opcode::Null),
                (14, "TST", Opcode::Tst),
                (255, "HALT", Opcode::Halt),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str, text: &str) -> anyhow::Result<InstructionSet> {
        let path = crate::utilities::temp_path(&format!("set-{name}"));
        fs::write(&path, text).unwrap();

        let set = InstructionSet::load(&path);
        fs::remove_file(&path).unwrap();

        set
    }

    #[test]
    fn set_files_with_codes_out_of_range_are_refused() {
        let text = r#"{"name":"s","johnny":true,
            "definitions":[{"code":255,"mnemonic":"HLT","opcode":"Halt"}]}"#;

        assert!(load("set.json", text).is_err());
    }

    #[test]
    fn set_files_from_before_the_format_load_by_their_johnny_switch() {
        for (switch, format) in [
            (r#","johnny":true"#, Format::johnny()),
            (r#","johnny":false"#, Format::default()),
            ("", Format::default()),
        ] {
            let text = format!(r#"{{"name":"s"{switch},"definitions":[]}}"#);

            assert_eq!(load("old-set.json", &text).unwrap().format, format, "{switch}");
        }
    }

    #[test]
    fn every_preset_saves_its_format_and_loads_it_back() {
        for preset in InstructionSet::presets() {
            let path = crate::utilities::temp_path(&format!("preset-{}.json", preset.name));

            preset.save(&path).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            let set = InstructionSet::load(&path).unwrap();
            fs::remove_file(&path).unwrap();

            assert!(text.contains(r#""format": {"#) && !text.contains(r#""johnny""#));
            assert_eq!(set.format, preset.format);
        }
    }

    #[test]
    fn definitions_with_fixed_operands_are_selected_by_both_fields() {
        let lmc = InstructionSet::lmc();
        let marie = InstructionSet::marie();

        assert_eq!(lmc.mnemonic_for(9, 1), "INP");
        assert_eq!(lmc.mnemonic_for(9, 2), "OUT");
        assert!(lmc.find_instruction(9, 3).is_none());
        assert_eq!(marie.mnemonic_for(8, 0x000), "Skipcond <0");
        assert_eq!(marie.mnemonic_for(8, 0x400), "Skipcond =0");
        assert_eq!(marie.mnemonic_for(8, 0x800), "Skipcond >0");
        assert_eq!(marie.mnemonic_for(8, 0x100), "Skipcond <0");
    }

    #[test]
    fn set_files_with_a_format_the_registers_cannot_hold_are_refused() {
        let text = r#"{"name":"s","format":{"radix":16,"operand_digits":3},"definitions":[]}"#;

        assert!(load("wide.json", text).is_err());
    }

    #[test]
    fn a_set_that_would_not_load_back_is_not_saved() {
        let path = crate::utilities::temp_path("no-fetch.json");
        let mut set = InstructionSet::default();
        set.fetch.clear();

        let error = set.save(&path).unwrap_err();

        assert_eq!(error.to_string(), "the fetch needs at least one micro step");
        assert!(!path.exists());
    }

    #[test]
    fn upper_case_mc_files_are_read_as_microcode() {
        assert_eq!(
            load("upper.MC", &"0\r\n".repeat(200)).unwrap().format,
            Format::johnny()
        );
    }

    #[test]
    fn blank_lines_in_a_microcode_file_read_as_zero() {
        let mut lines = vec![""; 200];
        lines[10..15].copy_from_slice(&["4", "2", "18", "9", "7"]);

        let set = InstructionSet::from_mc("blank", &lines.join("\r\n")).unwrap();

        assert_eq!(set.steps_for(1, 0), Opcode::Load.micro());
    }

    // The microcode Johnny starts with, and its Bonsai mode's, as its script.js and bonsai.js
    // have them. Johnny saves them joined by CRLF.
    const JOHNNY_MC: &str = "\
        8;2;3;5;0;0;0;0;0;0;4;2;18;9;7;0;0;0;0;0;4;2;13;9;7;0;0;0;0;0;4;2;14;9;7;0;0;0;0\
        ;0;4;15;1;9;7;0;0;0;0;0;11;7;0;0;0;0;0;0;0;0;4;2;18;10;9;7;0;0;0;0;4;2;18;16;15;\
        1;9;7;0;0;4;2;18;17;15;1;9;7;0;0;4;12;15;1;9;7;0;0;0;0;19;7;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;FETCH;TAKE;ADD;SUB;SAVE;JMP;TST;INC;DEC;NULL;HLT";
    const BONSAI_MC: &str = "\
        8;2;3;5;0;0;0;0;0;0;4;2;18;16;15;1;9;7;0;0;4;2;18;17;15;1;9;7;0;0;11;7;0;0;0;0;0\
        ;0;0;0;4;2;18;10;9;7;0;0;0;0;19;7;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;\
        0;0;0;0;0;FETCH;INC;DEC;JMP;TST;HLT";

    fn custom(code: i32, mnemonic: &str, micro: Vec<MicroOp>) -> Definition {
        Definition {
            code,
            mnemonic: mnemonic.to_string(),
            opcode: Opcode::Custom,
            micro,
            ..Default::default()
        }
    }

    #[test]
    fn every_micro_step_johnny_has_keeps_its_number_both_ways() {
        for id in 0..=20 {
            let op = MicroOp::from_johnny(id);

            assert_eq!(op.and_then(MicroOp::to_johnny), op.map(|_| id), "{id}");
        }

        assert_eq!(MicroOp::from_johnny(6), None);
        assert_eq!(MicroOp::Input.to_johnny(), None);
    }

    #[test]
    fn the_johnny_and_bonsai_presets_save_as_the_microcode_johnny_starts_with() {
        for (preset, johnny) in [
            (InstructionSet::johnny(), JOHNNY_MC),
            (InstructionSet::bonsai(), BONSAI_MC),
        ] {
            assert_eq!(preset.to_mc().unwrap(), johnny.replace(';', "\r\n"), "{}", preset.name);
        }
    }

    #[test]
    fn upper_case_mc_names_are_saved_as_microcode() {
        let path = crate::utilities::temp_path("upper-save.MC");

        InstructionSet::johnny().save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();

        assert_eq!(text, JOHNNY_MC.replace(';', "\r\n"));
    }

    #[test]
    fn a_microcode_file_saved_and_loaded_again_is_the_same_set() {
        // Johnny's own, and one whose instruction 11 runs on into block 12, as Johnny lets it.
        let mut lines: Vec<String> = JOHNNY_MC.split(';').map(str::to_string).collect();

        for (slot, id) in [4, 2, 18, 16, 16, 16, 16, 16, 16, 16, 9, 7].into_iter().enumerate() {
            lines[110 + slot] = id.to_string();
        }

        lines.push("LONG".to_string());

        for text in [JOHNNY_MC.replace(';', "\r\n"), lines.join("\n")] {
            let path = crate::utilities::temp_path("round-trip.mc");
            fs::write(&path, text).unwrap();

            let set = InstructionSet::load(&path).unwrap();
            set.save(&path).unwrap();
            let again = InstructionSet::load(&path);
            fs::remove_file(&path).unwrap();

            assert_eq!(again.unwrap(), set);
        }
    }

    #[test]
    fn sets_a_microcode_file_cannot_hold_are_refused_and_nothing_is_written() {
        use MicroOp::*;

        let with = |change: &dyn Fn(&mut InstructionSet)| {
            let mut set = InstructionSet::johnny();
            change(&mut set);

            set
        };
        let long = [vec![PcInc; 11], vec![McZero]].concat();

        for (set, reason) in [
            (
                InstructionSet::default(),
                "a .mc file holds Johnny's words: radix 10, 2 code digits and 3 operand digits",
            ),
            (
                with(&|set| set.definitions[2].operand = Some(5)),
                "ADD at code 02 has a fixed operand, which a .mc file cannot hold",
            ),
            (
                with(&|set| {
                    set.format.codes = Some(30);
                    set.definitions[3].code = 25;
                }),
                "SUB at code 25 is above code 19, the last a .mc file holds",
            ),
            (
                with(&|set| set.definitions[0].mnemonic = "NOOP".to_string()),
                "NOOP at code 00 is where a .mc file keeps the fetch: only NOP (pc++ mc:=0) can \
                 be at code 00",
            ),
            (
                with(&|set| {
                    set.definitions.remove(0);
                }),
                "a .mc file keeps the fetch at code 00 and loads NOP there, so the set needs NOP \
                 at code 00",
            ),
            (
                with(&|set| set.definitions[2].code = 1),
                "TAKE and ADD both have code 01, but a .mc file holds one instruction per code",
            ),
            (
                with(&|set| set.definitions[2].mnemonic.clear()),
                "the instruction at code 02 has no name, which a .mc file needs",
            ),
            (
                with(&|set| set.definitions[2].mnemonic = "AD\nD".to_string()),
                "has a line break in its name, which a .mc file cannot hold",
            ),
            (
                with(&|set| set.definitions[2].mnemonic = " ADD".to_string()),
                " ADD at code 02 has spaces around its name, which a .mc file drops",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", vec![]))),
                "MY at code 11 has no micro steps, so a .mc file would lose it",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", vec![Input, McZero]))),
                "MY at code 11 uses in->acc, which Johnny does not have",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", vec![McZero, PcInc]))),
                "MY at code 11 has micro steps after mc:=0, which a .mc file drops",
            ),
            (
                with(&|set| set.definitions.push(custom(19, "MY", vec![PcInc; 11]))),
                "MY at code 19 has 11 micro steps, but from code 19 a .mc file holds 10",
            ),
            (
                with(&|set| {
                    set.definitions.push(custom(11, "MY", long.clone()));
                    set.definitions.push(custom(12, "ME", vec![AccInc, McZero]));
                }),
                "MY at code 11 runs on past its 10 micro steps into those of ME at code 12",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", long.clone()))),
                "MY at code 11 runs on past its 10 micro steps, and a .mc file would load the \
                 rest as an instruction at code 12",
            ),
            (
                with(&|set| {
                    set.definitions.push(custom(11, "MY", vec![PcInc; 10]));
                    set.definitions.push(custom(12, "ME", vec![AccInc, McZero]));
                }),
                "MY at code 11 does not end with mc:=0, so a .mc file would run it on into the \
                 micro steps of ME at code 12",
            ),
            (
                with(&|set| set.fetch.insert(0, Input)),
                "the fetch uses in->acc, which Johnny does not have",
            ),
            (
                with(&|set| set.fetch = vec![PcInc; 11]),
                "the fetch runs on past its 10 micro steps into those of TAKE at code 01",
            ),
            (
                with(&|set| set.fetch = vec![PcInc; 10]),
                "the fetch does not end with mc:=0, so a .mc file would run it on into the micro \
                 steps of TAKE at code 01",
            ),
            (
                with(&|set| set.fetch.clear()),
                "the fetch needs at least one micro step",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", vec![Stop]))),
                "MY at code 11 ends with stop, after which Johnny runs on to the next micro step, \
                 finds none and stops with an error: end it with mc:=0",
            ),
            (
                with(&|set| set.definitions.push(custom(11, "MY", vec![PcInc; 10]))),
                "MY at code 11 ends with pc++, after which Johnny runs on to the next micro step, \
                 finds none and stops with an error: end it with mc:=0",
            ),
            (
                with(&|set| set.definitions.push(custom(19, "MY", vec![PcInc; 10]))),
                "MY at code 19 ends with pc++, after which Johnny runs on to the next micro step, \
                 finds none and stops with an error: end it with mc:=0",
            ),
            (
                with(&|set| set.fetch = vec![PcToAb, RamToDb, DbToIns, PcInc]),
                "the fetch ends with pc++, after which Johnny runs on to the next micro step, \
                 finds none and stops with an error: end it with ins->mc",
            ),
        ] {
            let path = crate::utilities::temp_path("refused.mc");
            fs::write(&path, "kept").unwrap();

            let error = set.save(&path).unwrap_err().to_string();
            let text = fs::read_to_string(&path).unwrap();
            fs::remove_file(&path).unwrap();

            assert!(error.ends_with(reason), "{error}");
            assert_eq!(text, "kept");
        }
    }

    #[test]
    fn a_changed_fetch_in_a_microcode_file_is_kept_and_saved_back() {
        use MicroOp::*;

        // A fetch that moves the program counter on by itself.
        let text = JOHNNY_MC.replacen("8;2;3;5;0", "8;2;3;9;5", 1).replace(';', "\r\n");
        let set = InstructionSet::from_mc("own", &text).unwrap();

        assert_eq!(set.fetch, [PcToAb, RamToDb, DbToIns, PcInc, InsToMc]);
        assert_eq!(set.to_mc().unwrap(), text);
    }

    #[test]
    fn a_full_block_that_ends_with_ins_mc_does_not_run_on_into_the_next() {
        use MicroOp::*;

        let full = [vec![AccInc; 9], vec![InsToMc]].concat();
        let mut set = InstructionSet::johnny();
        set.fetch = [vec![PcToAb, RamToDb, DbToIns], vec![AccInc; 6], vec![InsToMc]].concat();
        set.definitions.push(custom(11, "FULL", full.clone()));
        set.definitions.push(custom(12, "NEXT", vec![PcInc, McZero]));

        let loaded = InstructionSet::from_mc(&set.name, &set.to_mc().unwrap()).unwrap();

        assert_eq!(loaded.fetch, set.fetch);
        assert_eq!(loaded.find(1).unwrap().steps(), set.find(1).unwrap().steps());
        assert_eq!(loaded.find(11).unwrap().steps(), full);
        assert_eq!(loaded.find(12).unwrap().steps(), [PcInc, McZero]);
    }

    #[test]
    fn micro_steps_after_ins_mc_are_not_saved_as_microcode() {
        use MicroOp::*;

        let mut fetch = InstructionSet::johnny();
        fetch.fetch.push(McZero);

        let mut instruction = InstructionSet::johnny();
        instruction.definitions.push(custom(11, "AGAIN", vec![PcInc, InsToMc, AccInc, McZero]));

        for (set, reason) in [
            (fetch, "the fetch has micro steps after ins->mc, which a .mc file drops"),
            (instruction, "AGAIN at code 11 has micro steps after ins->mc, which a .mc file drops"),
        ] {
            assert_eq!(set.to_mc().unwrap_err().to_string(), reason);
        }

        // A file that has them loads without them, as Johnny never reaches them.
        let text = JOHNNY_MC.replacen("8;2;3;5;0", "8;2;3;5;9", 1).replace(';', "\r\n");
        let loaded = InstructionSet::from_mc("dead", &text).unwrap();

        assert_eq!(loaded.fetch, InstructionSet::johnny().fetch);
    }

    #[test]
    fn blocks_that_end_where_johnny_ends_them_are_saved() {
        use MicroOp::*;

        // Ten steps that fill a block, the last block too, a decode again, and a fetch that
        // never decodes.
        let ten = [vec![AccInc; 9], vec![McZero]].concat();
        let mut set = InstructionSet::johnny();
        set.definitions.push(custom(11, "TEN", ten.clone()));
        set.definitions.push(custom(13, "AGAIN", vec![PcInc, PcToAb, RamToDb, DbToIns, InsToMc]));
        set.definitions.push(custom(19, "LAST", ten));

        let loaded = InstructionSet::from_mc(&set.name, &set.to_mc().unwrap()).unwrap();

        for code in 0..20 {
            let steps = |set: &InstructionSet| set.find(code).map(|found| found.steps().to_vec());

            assert_eq!(steps(&loaded), steps(&set), "{code}");
        }

        set.fetch = vec![PcToAb, RamToDb, DbToIns, PcInc, McZero];

        assert!(set.to_mc().is_ok());
    }

    #[test]
    fn an_empty_fetch_block_reads_as_the_standard_fetch() {
        let mut lines = vec!["0"; 200];
        lines[10..13].copy_from_slice(&["11", "7", "0"]);

        let set = InstructionSet::from_mc("empty", &lines.join("\n")).unwrap();

        assert_eq!(set.fetch, FETCH);
        assert_eq!(set.steps_for(1, 0), Opcode::Jump.micro());
    }

    #[test]
    fn a_fetch_of_its_own_is_saved_and_the_standard_one_left_out() {
        let mut own = InstructionSet::johnny();
        own.fetch.push(MicroOp::Stop);

        let saved = serde_json::to_string_pretty(&own).unwrap();
        let loaded = load("own-fetch.json", &saved).unwrap();

        assert!(saved.contains(r#""fetch": ["#));
        assert_eq!(loaded, own);

        for preset in InstructionSet::presets() {
            assert!(!serde_json::to_string(&preset).unwrap().contains("fetch"));
        }
    }

    #[test]
    fn set_files_with_an_empty_fetch_are_refused() {
        let text = r#"{"name":"s","definitions":[],"fetch":[]}"#;

        assert_eq!(
            load("no-fetch.json", text).unwrap_err().to_string(),
            "the fetch needs at least one micro step"
        );
    }

    #[test]
    fn a_full_set_has_no_free_code() {
        let mut set = InstructionSet::johnny();

        for code in 11..=19 {
            set.definitions.push(Definition {
                code,
                ..Default::default()
            });
        }

        assert_eq!(set.free_code(), None);
    }
}
