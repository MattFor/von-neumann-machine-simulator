use std::collections::HashMap;

use crate::machine::{DataEncoding, Definition, Format, InstructionSet};

// What a mnemonic names.
enum Found<'a> {
    One(&'a Definition),
    // Instructions with fixed operands that share a first word, picked by the operand, like
    // MARIE's Skipcond 400.
    Family(Vec<&'a Definition>),
    // Mnemonics that differ only in case.
    Ambiguous(Vec<&'a Definition>),
}

// What the first word of a statement stands for.
enum Op<'a> {
    Instruction(Found<'a>),
    // Data in this radix; HEX is an unsigned word, while DEC is a signed value.
    Data(u32, DataKind),
    Org,
    End,
}

#[derive(Clone, Copy)]
enum DataKind {
    Default,
    Decimal,
    Hex,
}

struct Statement<'a> {
    line: usize,
    address: usize,
    op: Op<'a>,
    mnemonic: &'a str,
    operand: Option<&'a str>,
}

// The one place definitions are looked up, by mnemonic in any case.
fn instruction<'a>(set: &'a InstructionSet, mnemonic: &str) -> Option<Found<'a>> {
    let named = |name: &str| name.eq_ignore_ascii_case(mnemonic);
    let mut exact: Vec<&Definition> = set
        .definitions
        .iter()
        .filter(|definition| named(&definition.mnemonic))
        .collect();

    if exact.len() > 1 {
        return Some(Found::Ambiguous(exact));
    }

    if let Some(definition) = exact.pop() {
        return Some(Found::One(definition));
    }

    let family: Vec<&Definition> = set
        .definitions
        .iter()
        .filter(|definition| {
            definition.operand.is_some()
                && definition
                    .mnemonic
                    .split_whitespace()
                    .next()
                    .is_some_and(named)
        })
        .collect();

    (!family.is_empty()).then_some(Found::Family(family))
}

// A mnemonic of the set wins over a directive of the same name.
fn op<'a>(set: &'a InstructionSet, word: &str) -> Option<Op<'a>> {
    if let Some(found) = instruction(set, word) {
        return Some(Op::Instruction(found));
    }

    match word.to_ascii_uppercase().as_str() {
        "DAT" => Some(Op::Data(set.format.radix, DataKind::Default)),
        "DEC" => Some(Op::Data(10, DataKind::Decimal)),
        "HEX" => Some(Op::Data(16, DataKind::Hex)),
        "ORG" => Some(Op::Org),
        "END" => Some(Op::End),
        _ => None,
    }
}

// A number in the radix, unless 0x, 0b or 0d says otherwise. Where B or D is a digit, as in
// hex, 0B and 0D are numbers like the app shows.
pub fn number(token: &str, radix: u32) -> Option<i32> {
    let (radix, digits) = match token.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => (16, &token[2..]),
        Some("0b") if radix <= 11 => (2, &token[2..]),
        Some("0d") if radix <= 13 => (10, &token[2..]),
        _ => (radix, token),
    };

    i32::from_str_radix(digits, radix).ok()
}

// Whether `token` is a number in the radix of the directive `word`.
fn is_directive_number(set: &InstructionSet, word: &str, token: &str) -> bool {
    let radix = match op(set, word) {
        Some(Op::Data(radix, _)) => radix,
        Some(Op::Org | Op::End) => set.format.radix,
        Some(Op::Instruction(_)) | None => return false,
    };

    number(token, radix).is_some()
}

// A label starts with a letter or _, so that it never reads as a decimal number.
fn is_name(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && token.chars().all(|c| c.is_alphanumeric() || c == '_')
}

// Where the comment of a line starts, or its end. MARIE's / also covers //.
pub fn code_end(line: &str) -> usize {
    line.find([';', '#', '/']).unwrap_or(line.len())
}

// A program from text: its words from address 0, the address it starts at, and the line and
// address of every cell it fills, in the order of the lines.
pub struct Assembled {
    pub memory: Vec<i32>,
    pub entry_point: u16,
    pub cells: Vec<(usize, u16)>,
}

// The words and the start of a program, or every mistake as "line 3: ...".
pub fn assemble(text: &str, set: &InstructionSet) -> Result<(Vec<i32>, u16), Vec<String>> {
    assemble_lines(text, set)
        .map(|program| (program.memory, program.entry_point))
        .map_err(|errors| {
            errors
                .into_iter()
                .map(|(line, message)| format!("line {line}: {message}"))
                .collect()
        })
}

// Text in the set's mnemonics to a program, or every mistake with its line, counted from 1.
pub fn assemble_lines(
    text: &str,
    set: &InstructionSet,
) -> Result<Assembled, Vec<(usize, String)>> {
    let format = &set.format;
    let cells = format.cells();
    let last = format.text(cells as i32 - 1, 1);
    let fixed = format.fixed();
    let (_, max_operand, max_word) = set.limits();

    let mut labels = HashMap::new();
    let mut filled = HashMap::new();
    let mut statements = Vec::new();
    let mut errors = Vec::new();
    let mut address = 0;
    let mut end = None;

    // First pass: the address of every statement and label.
    for (index, source) in text.lines().enumerate() {
        let line = index + 1;
        let code = &source[..code_end(source)];

        let mut label = None;
        let mut rest = code;

        // name: and MARIE's name, put a label in front.
        if let Some(end) = code.find([':', ','])
            && !code[..end].trim().contains(char::is_whitespace)
        {
            label = Some(code[..end].trim());
            rest = &code[end + 1..];
        }

        let mut words: Vec<&str> = rest.split_whitespace().collect();

        // LMC marks none: a first word that is no mnemonic, even a directive's name, followed by
        // a mnemonic or directive. A directive with just a number after it, like DAT ADD in hex,
        // is that directive.
        if label.is_none()
            && words.len() > 1
            && instruction(set, words[0]).is_none()
            && op(set, words[1]).is_some()
            && !(words.len() == 2 && is_directive_number(set, words[0], words[1]))
        {
            label = Some(words.remove(0));
        }

        if let Some(name) = label {
            if !is_name(name) {
                errors.push((line, format!("{name} is not a label name")));
            } else if labels.insert(name, address).is_some() {
                errors.push((line, format!("duplicate label {name}")));
            }
        }

        let Some((&mnemonic, operands)) = words.split_first() else {
            continue;
        };

        if let Some(extra) = operands.get(1) {
            errors.push((line, format!("unexpected {extra}")));
        }

        match op(set, mnemonic) {
            None => errors.push((line, format!("unknown mnemonic {mnemonic}"))),

            Some(Op::Org) => match operands
                .first()
                .and_then(|token| number(token, format.radix))
                .filter(|target| (0..cells as i32).contains(target))
            {
                Some(target) => address = target as usize,
                None => errors.push((line, format!("ORG needs an address from 0 to {last}"))),
            },

            // Like MARIE, nothing after END is read.
            Some(Op::End) => {
                end = operands.first().map(|token| (line, *token));
                break;
            }

            Some(_) if address >= cells => {
                errors.push((line, format!("past the last cell, {last}")));
            }

            Some(op) => {
                let cell = format.text(address as i32, 1);

                if fixed.is_some_and(|(fixed, _)| fixed == address) {
                    errors.push((line, format!("cell {cell} is fixed, start after it with ORG")));
                } else if let Some(first) = filled.insert(address, line) {
                    errors.push((line, format!("cell {cell} is already filled by line {first}")));
                }

                statements.push(Statement {
                    line,
                    address,
                    op,
                    mnemonic,
                    operand: operands.first().copied(),
                });
                address += 1;
            }
        }
    }

    // Labels first, like MARIE, so a label such as A still works in hex.
    let value = |token: &str, radix: u32, min: i32, max: i32| {
        let value = match labels.get(token) {
            Some(&address) => address as i32,
            None => number(token, radix).ok_or_else(|| {
                if is_name(token) {
                    format!("unknown label {token}")
                } else {
                    format!("{token} is not a number")
                }
            })?,
        };

        if (min..=max).contains(&value) {
            Ok(value)
        } else {
            let (min, max) = (format.text(min, 1), format.text(max, 1));

            Err(format!("{token} is out of range, {min} to {max}"))
        }
    };

    // A program starts at its first statement unless END says otherwise.
    let entry_point = match end {
        Some((line, token)) => value(token, format.radix, 0, cells as i32 - 1)
            .unwrap_or_else(|message| {
                errors.push((line, message));
                0
            }),
        None => statements
            .first()
            .map_or(0, |statement| statement.address as i32),
    };

    // Second pass: the words, now that every label is known.
    // The fixed cell holds its word, as the machine reads it.
    let length = statements
        .iter()
        .map(|statement| statement.address)
        .chain(fixed.map(|(cell, _)| cell))
        .max()
        .map_or(0, |address| address + 1);
    let mut memory = vec![0; length];

    if let Some((cell, word)) = fixed {
        memory[cell] = word;
    }

    for statement in &statements {
        let mnemonic = statement.mnemonic;
        let operand = statement.operand.unwrap_or("0");

        let word = match &statement.op {
            Op::Data(radix, kind) => {
                let (min_data, max_data) = data_range(format.data_encoding, *kind, max_word);

                value(operand, *radix, min_data, max_data).map(|data| match format.data_encoding {
                    DataEncoding::TwosComplement if data < 0 => data + 0x1_0000,
                    DataEncoding::Unsigned | DataEncoding::TwosComplement => data,
                    DataEncoding::Lmc => data,
                })
            }

            Op::Instruction(Found::One(definition)) => {
                match (definition.operand, statement.operand) {
                    (Some(_), Some(_)) => Err(format!("{mnemonic} takes no operand")),
                    (Some(fixed), None) => Ok(set.join(definition.code, fixed)),
                    (None, _) => value(operand, format.radix, 0, max_operand)
                        .map(|operand| set.join(definition.code, operand)),
                }
            }

            Op::Instruction(Found::Family(definitions)) => {
                value(operand, format.radix, 0, max_operand).and_then(|operand| {
                    definitions
                        .iter()
                        .find(|definition| definition.operand == Some(operand))
                        .map(|definition| set.join(definition.code, operand))
                        .ok_or_else(|| {
                            let choices: Vec<String> = definitions
                                .iter()
                                .filter_map(|definition| definition.operand)
                                .map(|fixed| format.text(fixed, 1))
                                .collect();

                            format!("{mnemonic} needs one of {}", choices.join(", "))
                        })
                })
            }

            Op::Instruction(Found::Ambiguous(definitions)) => {
                let names: Vec<&str> = definitions
                    .iter()
                    .map(|definition| definition.mnemonic.as_str())
                    .collect();

                Err(format!("{mnemonic} is ambiguous: {}", names.join(" or ")))
            }

            Op::Org | Op::End => unreachable!("takes no cell"),
        };

        match word {
            Ok(word) => memory[statement.address] = word,
            Err(message) => errors.push((statement.line, message)),
        }
    }

    if errors.is_empty() {
        return Ok(Assembled {
            memory,
            entry_point: entry_point as u16,
            cells: statements
                .iter()
                .map(|statement| (statement.line, statement.address as u16))
                .collect(),
        });
    }

    errors.sort_by_key(|(line, _)| *line);

    Err(errors)
}

fn data_range(encoding: DataEncoding, kind: DataKind, max_word: i32) -> (i32, i32) {
    match (encoding, kind) {
        (DataEncoding::Unsigned, _) => (0, max_word),
        (DataEncoding::Lmc, DataKind::Hex) => (0, max_word),
        (DataEncoding::Lmc, _) => (-999, 999),
        (DataEncoding::TwosComplement, DataKind::Hex) => (0, max_word),
        (DataEncoding::TwosComplement, DataKind::Decimal) => {
            (i16::MIN as i32, i16::MAX as i32)
        }
        // DAT can also spell a raw word in the format's radix (for example, DAT FFE9).
        (DataEncoding::TwosComplement, DataKind::Default) => (i16::MIN as i32, max_word),
    }
}

// The words the machine reads, so the fixed cell holds its word, without the trailing zero cells.
// This is what `disassemble` reads back as.
pub fn as_read(memory: &[i32], format: &Format) -> Vec<i32> {
    let mut words = memory.to_vec();

    if let Some((cell, word)) = format.fixed() {
        words.resize(words.len().max(cell + 1), 0);
        words[cell] = word;
    }

    let length = words
        .iter()
        .rposition(|word| *word != 0)
        .map_or(0, |index| index + 1);
    words.truncate(length);

    words
}

// Memory as text that assembles back to the same words and entry point, without the trailing
// zero cells.
pub fn disassemble(memory: &[i32], entry_point: u16, set: &InstructionSet) -> String {
    let length = memory
        .iter()
        .rposition(|word| *word != 0)
        .map_or(0, |index| index + 1);

    const ZERO_GAP_THRESHOLD: usize = 4;
    let fixed = set.format.fixed().map(|(cell, _)| cell);
    // A word reads the same in any cell, so `line` tries it without the fixed one.
    let mut free = set.clone();
    free.format.fixed_cell = None;
    let mut lines = Vec::new();
    let mut address = 0;
    // Where the assembler would put the next statement.
    let mut next = 0;
    let mut first_statement = None;

    while address < length {
        let zeros = memory[address..length]
            .iter()
            .take_while(|word| **word == 0)
            .count();

        // Long zero runs and the fixed cell are skipped with an ORG.
        if zeros > ZERO_GAP_THRESHOLD || fixed == Some(address) {
            address += zeros.max(1);
            continue;
        }

        if address != next {
            lines.push(format!("ORG {}", set.format.text(address as i32, 1)));
        }

        first_statement.get_or_insert(address);
        lines.push(line(memory[address], &free));
        address += 1;
        next = address;
    }

    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }

    // A skipped leading zero run moves the first statement away from cell 0. Preserve the
    // original entry point explicitly whenever it differs from that first statement.
    if first_statement.is_some_and(|first| first != entry_point as usize)
        || first_statement.is_none() && entry_point != 0
    {
        text += &format!("END {}\n", set.format.text(entry_point.into(), 1));
    }

    text
}

// The first instruction or data line that reads back as the word.
fn line(word: i32, set: &InstructionSet) -> String {
    let format = &set.format;
    let (code, operand) = set.split(word);
    // HALT rather than HALT 0.
    let bare = operand == 0 && !set.uses_operand(code, operand);
    let operand = format.text(operand, 1);
    let data = match format.data_encoding {
        DataEncoding::Lmc if word < 0 => format!("DAT {word}"),
        DataEncoding::TwosComplement if word < 0 || word > i16::MAX as i32 => {
            format!("DEC {}", word as u16 as i16)
        }
        _ => format!("DAT {}", format.text(word, 1)),
    };

    set.definitions
        .iter()
        .filter(|definition| definition.code == code)
        .flat_map(|definition| {
            let first = definition
                .mnemonic
                .split_whitespace()
                .next()
                .unwrap_or_default();

            // As named, as MARIE's Skipcond 400, and bare like LMC's INP.
            let mut forms = [
                format!("{} {operand}", definition.mnemonic),
                format!("{first} {operand}"),
                definition.mnemonic.clone(),
            ];

            if bare {
                forms.rotate_right(1);
            }

            forms
        })
        // DEC and HEX for a set with an instruction called DAT.
        .chain([
            data.clone(),
            format!("DEC {word}"),
            format!("HEX {word:X}"),
        ])
        .find(|line| assemble(line, set).is_ok_and(|(words, _)| words == [word]))
        .unwrap_or(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;
    use crate::program::EXAMPLES;

    fn round_trip(memory: &[i32], entry_point: u16, set: &InstructionSet) {
        let text = disassemble(memory, entry_point, set);

        assert_eq!(
            assemble(&text, set),
            Ok((as_read(memory, &set.format), entry_point)),
            "{}\n{text}",
            set.name
        );
    }

    // Assembles a program, round trips it and runs it on one input.
    fn run(lines: &[&str], set: InstructionSet, input: i32) -> (Vec<i32>, u16, String) {
        let (memory, entry_point) = assemble(&lines.join("\n"), &set).unwrap();
        round_trip(&memory, entry_point, &set);

        let mut machine = Machine::new();
        machine.instruction_set = set;
        machine.memory.load(&memory);
        machine.entry_point = entry_point;
        machine.reset();
        machine.push_input(input);
        machine.run_steps(1000);

        assert!(machine.halted);
        (memory, entry_point, machine.output)
    }

    #[test]
    fn bundled_examples_round_trip_with_their_presets() {
        for example in &EXAMPLES {
            let program = example.program();
            let set = program.instruction_set.as_ref().unwrap();

            round_trip(&program.memory, program.entry_point, set);
        }
    }

    #[test]
    fn every_kind_of_word_round_trips() {
        let mut unreadable = InstructionSet::default();
        unreadable.definitions[2].mnemonic = "load".to_string();
        unreadable.definitions[3].mnemonic = "DAT".to_string();
        unreadable.definitions[4].mnemonic = "SU B".to_string();
        unreadable.definitions[5].mnemonic = String::new();

        for set in InstructionSet::presets().into_iter().chain([unreadable]) {
            let words = set.limits().2 + 1;
            let cells = set.format.cells() as i32;
            // An odd stride reaches every operand and most codes. Cell 0 is 2, not the CARDIAC
            // loader's word, which the fixed cell reads as.
            let memory: Vec<i32> = (0..cells)
                .map(|address| (address * 7919 + 2) % words)
                .collect();

            round_trip(&memory, (cells - 1) as u16, &set);
        }
    }

    #[test]
    fn words_of_no_instruction_are_data_and_trailing_zeros_are_left_out() {
        let text = disassemble(&[0x0105, 0x2000, 0x0B0D, 0, 0], 0, &InstructionSet::default());

        assert_eq!(text, "LOAD 5\nDAT 2000\nINC D\n");
    }

    #[test]
    fn instructions_with_a_fixed_operand_are_written_without_it() {
        let lmc = InstructionSet::lmc();
        let marie = InstructionSet::marie();

        assert_eq!(assemble("INP\nout\nHLT", &lmc), Ok((vec![901, 902, 0], 0)));
        assert_eq!(disassemble(&[901, 902, 0, 5], 0, &lmc), "INP\nOUT\nHLT\nDAT 5\n");

        // MARIE writes the condition as the operand.
        assert_eq!(
            assemble("Skipcond 000\nSkipcond 400\nskipcond 800", &marie),
            Ok((vec![0x8000, 0x8400, 0x8800], 0))
        );
        assert_eq!(disassemble(&[0x8400], 0, &marie), "Skipcond 400\n");
    }

    #[test]
    fn comments_and_labels_ending_in_a_colon() {
        let text = [
            "; counts down from 5",
            "start:  LOAD count   # into the accumulator",
            "        out          // print it",
            "        DEC count",
            "        JZ end",
            "        JMP start",
            "end:    HALT",
            "count:  DAT 5",
        ]
        .join("\n");

        assert_eq!(
            assemble(&text, &InstructionSet::default()),
            Ok((vec![0x0106, 0x0A00, 0x0C06, 0x0805, 0x0700, 0xFF00, 5], 0))
        );
    }

    #[test]
    fn lmc_labels_are_a_first_word_that_is_no_mnemonic() {
        let text = [
            "        LDA ONE",
            "LOOP    ADD ONE",
            "        STA COUNT",
            "        BRA LOOP",
            "ONE     DAT 1",
            "COUNT   DAT",
        ]
        .join("\n");

        assert_eq!(
            assemble(&text, &InstructionSet::lmc()),
            Ok((vec![504, 104, 305, 601, 1, 0], 0))
        );
    }

    #[test]
    fn marie_labels_end_in_a_comma_and_org_moves_on() {
        let text = [
            "        ORG 100     / the program starts here",
            "        Load X",
            "        Add Y",
            "        Store Z",
            "        Halt",
            "X,      DEC 35",
            "Y,      HEX 1F",
            "Z,      DEC 0",
        ]
        .join("\n");
        let (memory, entry_point) = assemble(&text, &InstructionSet::marie()).unwrap();

        assert_eq!(entry_point, 0x100);
        assert_eq!(memory.len(), 0x107);
        assert!(memory[..0x100].iter().all(|word| *word == 0));
        assert_eq!(memory[0x100..], [0x1104, 0x3105, 0x2106, 0x7000, 35, 0x1F, 0]);
    }

    #[test]
    fn a_textbook_lmc_program_runs() {
        let (memory, _, output) = run(
            &[
                "// counts down from the input to zero",
                "        INP",
                "LOOP    OUT",
                "        BRZ DONE    ; stop after 0",
                "        SUB ONE",
                "        BRP LOOP",
                "DONE    HLT",
                "ONE     DAT 1",
            ],
            InstructionSet::lmc(),
            3,
        );

        assert_eq!(memory, [901, 902, 705, 206, 801, 0, 1]);
        assert_eq!(output, "3\n2\n1\n0\n");
    }

    #[test]
    fn a_textbook_marie_program_runs() {
        let (memory, entry_point, output) = run(
            &[
                "/ Adds the numbers from the input down to 1 in a subroutine",
                "        ORG 100",
                "        Input",
                "        Store N",
                "Loop,   Load N",
                "        Skipcond 800    / carry on while N > 0",
                "        Jump Done",
                "        JnS AddN",
                "        Jump Loop",
                "Done,   Load Sum",
                "        Output",
                "        Halt",
                "N,      DEC 0",
                "Sum,    DEC 0",
                "One,    HEX 1",
                "AddN,   HEX 0           / JnS keeps the return address here",
                "        Load Sum",
                "        Add N",
                "        Store Sum",
                "        Load N",
                "        Subt One",
                "        Store N",
                "        JumpI AddN",
                "        END",
            ],
            InstructionSet::marie(),
            3,
        );

        assert_eq!(entry_point, 0x100);
        assert_eq!(
            memory[0x100..],
            [
                0x5000, 0x210A, 0x110A, 0x8800, 0x9107, 0x010D, 0x9102, 0x110B, 0x6000, 0x7000, 0,
                0, 1, 0, 0x110B, 0x310A, 0x210B, 0x110A, 0x410C, 0x210A, 0xC10D,
            ]
        );
        assert_eq!(output, "6\n");
    }

    #[test]
    fn a_cardiac_program_with_negative_data_round_trips_and_runs() {
        let set = InstructionSet::cardiac();
        let (memory, entry_point, output) = run(
            &[
                "; adds -42 to the input and prints it",
                "        ORG 10",
                "start   INP x",
                "        CLA x",
                "        ADD neg",
                "        STO x",
                "        OUT x",
                "        HRS start",
                "neg     DAT -42",
                "x       DAT",
            ],
            set.clone(),
            30,
        );

        assert_eq!(entry_point, 10);
        assert_eq!(memory[..2], [1, 0], "cell 0 holds the loader");
        assert_eq!(memory[10..], [17, 117, 216, 617, 517, 910, -42, 0]);
        assert!(disassemble(&memory, entry_point, &set).ends_with("HRS 10\nDAT -42\n"));
        assert_eq!(output, "-12\n");
    }

    #[test]
    fn a_sap1_program_round_trips_and_runs() {
        let set = InstructionSet::sap1();
        let (memory, entry_point, output) = run(
            &[
                "; counts down from 3 to the zero flag",
                "        LDI 3",
                "loop:   OUT",
                "        SUB one",
                "        JZ done",
                "        JMP loop",
                "done:   OUT",
                "        HLT",
                "one:    DAT 1",
            ],
            set.clone(),
            0,
        );

        assert_eq!(entry_point, 0);
        assert_eq!(memory, [0x53, 0xe0, 0x37, 0x85, 0x61, 0xe0, 0xf0, 1]);
        assert!(disassemble(&memory, entry_point, &set).starts_with("LDI 3\nOUT\nSUB 7\n"));
        assert_eq!(output, "3\n2\n1\n0\n");
    }

    #[test]
    fn numbers_are_in_the_radix_unless_a_prefix_says_otherwise() {
        let text = "a: DAT 10\nDAT 0x10\nDAT\nLOAD a";

        assert_eq!(
            assemble(text, &InstructionSet::default()),
            Ok((vec![16, 16, 0, 0x0100], 0))
        );
        let text = "DAT 10\nDAT 0x10\nDAT 0d10\nDAT 0b10\nDAT 0B11\nDEC 7";

        assert_eq!(
            assemble(text, &InstructionSet::johnny()),
            Ok((vec![10, 16, 10, 2, 3, 8007], 0))
        );
        // In hex, B and D are digits, so 0B and 0D are numbers as the app shows them.
        assert_eq!(
            assemble("LOAD 0B\nDAT 0d10\nDAT 0B11\nDAT 0x0D", &InstructionSet::default()),
            Ok((vec![0x010B, 0xD10, 0xB11, 0xD], 0))
        );
        let (memory, entry_point) =
            assemble("ORG 0B0\nLoad 0D9\nX, HEX 0D05\nDEC 0d12", &InstructionSet::marie()).unwrap();

        assert_eq!((entry_point, &memory[0xB0..]), (0xB0, &[0x10D9, 0xD05, 12][..]));
        // MARIE keeps negative data in two's complement.
        assert_eq!(
            assemble("DEC -23\nHEX FFE9", &InstructionSet::marie()),
            Ok((vec![0xFFE9, 0xFFE9], 0))
        );
        assert_eq!(assemble("DAT -5", &InstructionSet::lmc()), Ok((vec![-5], 0)));
    }

    #[test]
    fn signed_data_and_zero_gaps_round_trip_on_lmc_and_marie() {
        let lmc = InstructionSet::lmc();
        let lmc_memory = vec![901, 0, 0, 0, 0, 0, -5, 0, 123];
        let lmc_text = disassemble(&lmc_memory, 0, &lmc);

        assert!(lmc_text.contains("DAT -5\n"));
        assert!(lmc_text.contains("ORG 6\n"));
        round_trip(&lmc_memory, 0, &lmc);

        let marie = InstructionSet::marie();
        let mut marie_memory = vec![0; 0x107];
        marie_memory[0x100] = 0x1100;
        marie_memory[0x106] = 0xFFE9;
        let marie_text = disassemble(&marie_memory, 0, &marie);

        assert!(marie_text.contains("ORG 100\n"));
        assert!(marie_text.contains("ORG 106\n"));
        assert!(marie_text.contains("DEC -23\n"));
        round_trip(&marie_memory, 0, &marie);

    }

    #[test]
    fn signed_data_stays_in_the_format_range() {
        for (text, set, expected) in [
            (
                "DAT -1000",
                InstructionSet::lmc(),
                "line 1: -1000 is out of range, -999 to 999",
            ),
            (
                "DAT 1000",
                InstructionSet::lmc(),
                "line 1: 1000 is out of range, -999 to 999",
            ),
            (
                "DEC -32769",
                InstructionSet::marie(),
                "line 1: -32769 is out of range, -8000 to 7FFF",
            ),
            (
                "DEC 32768",
                InstructionSet::marie(),
                "line 1: 32768 is out of range, -8000 to 7FFF",
            ),
        ] {
            assert_eq!(assemble(text, &set), Err(vec![expected.to_string()]));
        }
    }

    #[test]
    fn mnemonics_win_over_directives_and_lmc_labels_may_be_named_like_one() {
        let mut set = InstructionSet::default();
        set.definitions[3].mnemonic = "DAT".to_string();

        assert_eq!(assemble("DAT 5\nHEX 5", &set), Ok((vec![0x0305, 5], 0)));
        assert_eq!(
            assemble("DEC     LDA DEC\n        BRA DEC", &InstructionSet::lmc()),
            Ok((vec![500, 600], 0))
        );
    }

    #[test]
    fn a_directive_with_a_number_spelled_like_a_mnemonic_is_no_label() {
        let standard = InstructionSet::default();
        let marie = InstructionSet::marie();

        assert_eq!(assemble("DAT ADD", &standard), Ok((vec![0xADD], 0)));
        assert_eq!(assemble("DAT DEC", &standard), Ok((vec![0xDEC], 0)));
        assert_eq!(assemble("HEX ADD\nHalt", &marie), Ok((vec![0xADD, 0x7000], 0)));
        assert_eq!(assemble("HEX DEC", &marie), Ok((vec![0xDEC], 0)));
        assert_eq!(assemble("Halt\nEND ADD", &marie), Ok((vec![0x7000], 0xADD)));

        let (memory, entry_point) = assemble("ORG ADD\nHalt", &marie).unwrap();

        assert_eq!((entry_point, &memory[0xADD..]), (0xADD, &[0x7000][..]));
        assert!(memory[..0xADD].iter().all(|word| *word == 0));
        assert_eq!(
            assemble("DAT ADD", &InstructionSet::sap1()),
            Err(vec!["line 1: ADD is out of range, 0 to FF".to_string()])
        );

        // A microcode set without names calls its instructions by their codes.
        let mut lines = vec!["0"; 200];
        lines[50] = "7";
        let microcode = InstructionSet::from_mc("unnamed", &lines.join("\n")).unwrap();

        assert_eq!(microcode.mnemonic_for(5, 0), "05");
        assert_eq!(assemble("DAT 05", &microcode), Ok((vec![5], 0)));

        round_trip(&[0xADD, 0xDEC], 0, &standard);
    }

    // Where the words can't be a directive and its number, the directive's name is a label: with
    // an operand after the mnemonic, in LMC's decimal, or with a colon.
    #[test]
    fn a_directive_named_label_still_works_where_its_number_cannot() {
        let standard = InstructionSet::default();
        let lmc = InstructionSet::lmc();

        assert_eq!(assemble("DAT ADD 5\nJMP DAT", &standard), Ok((vec![0x0305, 0x0700], 0)));
        assert_eq!(assemble("DAT: ADD", &standard), Ok((vec![0x0300], 0)));
        assert_eq!(assemble("DAT ADD\nBRA DAT", &lmc), Ok((vec![100, 600], 0)));

        // HEX reads hex on any machine, so ADD is its number, too large for LMC.
        assert_eq!(
            assemble("HEX ADD", &lmc),
            Err(vec!["line 1: ADD is out of range, 0 to 999".to_string()])
        );
    }

    #[test]
    fn end_sets_where_the_program_starts() {
        let set = InstructionSet::default();
        let entry = |text: &str| assemble(text, &set).map(|(_, entry_point)| entry_point);

        assert_eq!(assemble("NOP\nEND 5\nnot read", &set), Ok((vec![0], 5)));
        assert_eq!(entry("ORG 10\nstart: NOP\nNOP\nEND start"), Ok(0x10));
        assert_eq!(entry("ORG 10\nNOP\nEND"), Ok(0x10));
        assert_eq!(disassemble(&[1], 5, &set), "NOP 1\nEND 5\n");
    }

    #[test]
    fn every_mistake_is_reported_with_its_line() {
        let mut ambiguous = InstructionSet::default();
        ambiguous.definitions[2].mnemonic = "load".to_string();

        for (text, set, error) in [
            ("NOP\nFOO 1", None, "line 2: unknown mnemonic FOO"),
            ("JMP nowhere", None, "line 1: unknown label nowhere"),
            ("a: NOP\na: NOP", None, "line 2: duplicate label a"),
            ("LOAD 100", None, "line 1: 100 is out of range, 0 to FF"),
            ("DAT 10000", None, "line 1: 10000 is out of range, 0 to FFFF"),
            ("DAT -1", None, "line 1: -1 is out of range, 0 to FFFF"),
            ("ORG 100", None, "line 1: ORG needs an address from 0 to FF"),
            ("ORG FF\nNOP\nNOP", None, "line 3: past the last cell, FF"),
            ("DAT 1\nDAT 2\nORG 1\nDAT 3", None, "line 4: cell 1 is already filled by line 2"),
            ("END 100", None, "line 1: 100 is out of range, 0 to FF"),
            ("LOAD 1 2", None, "line 1: unexpected 2"),
            ("1x: NOP", None, "line 1: 1x is not a label name"),
            ("DAT 1G", None, "line 1: 1G is not a number"),
            ("LOAD 5", Some(&ambiguous), "line 1: LOAD is ambiguous: LOAD or load"),
            ("INP 5", Some(&InstructionSet::lmc()), "line 1: INP takes no operand"),
            (
                "Skipcond 100",
                Some(&InstructionSet::marie()),
                "line 1: Skipcond needs one of 0, 400, 800",
            ),
            (
                "; no ORG\nINP 20\nHRS 1",
                Some(&InstructionSet::cardiac()),
                "line 2: cell 0 is fixed, start after it with ORG",
            ),
        ] {
            let set = set.cloned().unwrap_or_default();

            assert_eq!(assemble(text, &set), Err(vec![error.to_string()]), "{text}");
        }

        assert_eq!(
            assemble("JMP nowhere\nFOO", &InstructionSet::default()),
            Err(vec![
                "line 1: unknown label nowhere".to_string(),
                "line 2: unknown mnemonic FOO".to_string(),
            ])
        );
    }
}
