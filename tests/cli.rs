use std::fs;
use std::process::{Command, Stdio};

const ADD: &str = "tests/programs/lmc-add.asm";

fn binary() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_von-neumann-machine-simulator"));
    command.current_dir(env!("CARGO_MANIFEST_DIR"));

    command
}

// stdout, stderr and the exit code of the binary.
fn call(args: &[&str]) -> (String, String, i32) {
    let output = binary().args(args).output().unwrap();

    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
        output.status.code().unwrap(),
    )
}

fn run(args: &[&str]) -> (String, String, i32) {
    call(&[&["run"], args].concat())
}

fn convert(args: &[&str]) -> (String, String, i32) {
    call(&[&["convert"], args].concat())
}

// A path in the temp directory, as a string for the arguments. The process id keeps two
// checkouts testing at once apart.
fn temp(name: &str) -> String {
    let path = std::env::temp_dir().join(format!("vnm-cli-{}-{name}", std::process::id()));

    path.to_str().unwrap().to_string()
}

// stdout and the exit code of a program from tests/programs.
fn program(file: &str, machine: &str, input: &str) -> (String, i32) {
    let path = format!("tests/programs/{file}");
    let mut args = vec![path.as_str(), "--machine", machine];

    if !input.is_empty() {
        args.extend(["--input", input]);
    }

    let (stdout, _, code) = run(&args);

    (stdout, code)
}

fn halted(stdout: &str) -> (String, i32) {
    (stdout.to_string(), 0)
}

// Johnny and Bonsai have no output, so the trace shows the result.
fn traced(file: &str, machine: &str) -> String {
    let path = format!("tests/programs/{file}");
    let (stdout, stderr, code) = run(&[&path, "--machine", machine, "--trace"]);

    assert_eq!((stdout.as_str(), code), ("", 0), "{stderr}");

    stderr
}

#[test]
fn lmc_adds_two_inputs() {
    assert_eq!(program("lmc-add.asm", "lmc", "12,30"), halted("42\n"));
}

#[test]
fn lmc_counts_down_to_zero() {
    assert_eq!(
        program("lmc-countdown.asm", "lmc", "5"),
        halted("5\n4\n3\n2\n1\n0\n")
    );
}

#[test]
fn lmc_multiplies_by_repeated_addition() {
    assert_eq!(program("lmc-multiply.asm", "lmc", "6,7"), halted("42\n"));
    assert_eq!(program("lmc-multiply.asm", "lmc", "6,0"), halted("0\n"));
}

#[test]
fn lmc_outputs_the_larger_input() {
    assert_eq!(program("lmc-max.asm", "lmc", "17,42"), halted("42\n"));
    assert_eq!(program("lmc-max.asm", "lmc", "42,17"), halted("42\n"));
    assert_eq!(program("lmc-max.asm", "lmc", "9,9"), halted("9\n"));
}

#[test]
fn lmc_divides_until_the_rest_goes_negative() {
    assert_eq!(program("lmc-divide.asm", "lmc", "17,5"), halted("3\n2\n"));
    assert_eq!(program("lmc-divide.asm", "lmc", "15,5"), halted("3\n0\n"));
}

#[test]
fn marie_adds_two_inputs() {
    assert_eq!(program("marie-add.asm", "marie", "12,30"), halted("42\n"));
}

#[test]
fn marie_sums_one_to_n() {
    assert_eq!(program("marie-sum.asm", "marie", "10"), halted("55\n"));
    assert_eq!(program("marie-sum.asm", "marie", "0"), halted("0\n"));
}

#[test]
fn marie_subroutine_returns_to_each_caller() {
    assert_eq!(
        program("marie-subroutine.asm", "marie", "21"),
        halted("42\n84\n")
    );
}

#[test]
fn marie_outputs_twos_complement_negatives() {
    assert_eq!(
        program("marie-negative.asm", "marie", ""),
        halted("-7\n-2\n-9\n")
    );
}

#[test]
fn standard_prints_fibonacci_numbers() {
    assert_eq!(
        program("standard-fibonacci.asm", "standard", "0xA"),
        halted("0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n")
    );
}

#[test]
fn sap1_multiplies_with_the_carry_flag() {
    assert_eq!(program("sap1-multiply.asm", "sap1", ""), halted("42\n"));
}

#[test]
fn johnny_multiplies_into_the_accumulator() {
    let trace = traced("johnny-multiply.asm", "johnny");

    assert!(
        trace.ends_with("009  10.000  HLT 000  acc 42\nhalted at 009\n"),
        "{trace}"
    );
}

#[test]
fn bonsai_adds_with_inc_and_dec() {
    let trace = traced("bonsai-add.asm", "bonsai");
    let incs: Vec<&str> = trace.lines().filter(|line| line.contains("INC")).collect();

    assert_eq!(incs.len(), 4, "{trace}");
    assert_eq!(incs[3], "004  01.006  INC 006  acc 7");
    assert!(trace.ends_with("halted at 002\n"), "{trace}");
}

#[test]
fn files_bring_their_own_machine() {
    assert_eq!(run(&["assets/countdown.json"]).0, "5\n4\n3\n2\n1\n");

    let (_, stderr, code) = run(&["assets/sum.ram", "--trace"]);

    assert_eq!(code, 0);
    assert!(stderr.contains("002  04.012  SAVE 012  acc 12"), "{stderr}");
}

// As in Johnny, a .ram file is words for any machine of Johnny's words, and no other.
#[test]
fn a_ram_file_runs_on_bonsai_but_not_on_lmc() {
    let args = ["assets/sum.ram", "--machine", "bonsai", "--trace", "--max-steps", "3"];
    let (_, bonsai, code) = run(&args);

    // Johnny's sum means something else in Bonsai's instructions, so it runs to the limit.
    assert_eq!(code, 2, "{bonsai}");
    assert!(bonsai.starts_with("000  01.010  INC 010"), "{bonsai}");

    let out = temp("lmc-sum.json");
    let refused = [
        run(&["assets/sum.ram", "--machine", "lmc"]),
        convert(&["assets/sum.ram", &out, "--machine", "lmc"]),
    ];

    for (stdout, stderr, code) in refused {
        assert_eq!((stdout.as_str(), code), ("", 1));
        assert!(stderr.contains("johnny or bonsai"), "{stderr}");
    }

    assert!(fs::metadata(&out).is_err());
}

// --machine decides what runs, so the file is checked against it, the same way by both.
#[test]
fn a_json_file_is_checked_against_the_machine_it_runs_on() {
    let out = temp("countdown-lmc.asm");
    let ran = run(&["assets/countdown.json", "--machine", "lmc"]);
    let converted = convert(&["assets/countdown.json", &out, "--machine", "lmc"]);

    assert_eq!((ran.0.as_str(), ran.2), ("", 1));
    assert!(ran.1.contains("every word of the LMC set is between -999 and 999"), "{}", ran.1);
    assert_eq!(ran, converted);
    assert!(fs::metadata(&out).is_err());
}

// Words past the last cell never run. An older save may hold them, so the file still runs, but
// no new file is written with them.
#[test]
fn a_program_longer_than_the_machine_runs_but_does_not_convert() {
    let (json, out) = (temp("long-sap1.json"), temp("long-sap1.asm"));
    fs::write(
        &json,
        r#"{"name":"x","entry_point":0,"memory":[29,59,118,28,224,240,77,28,46,76,96,1,0,6,7,0,0,0,0,224,240]}"#,
    )
    .unwrap();

    let ran = run(&[&json, "--machine", "sap1"]);
    let converted = convert(&[&json, &out, "--machine", "sap1"]);
    let rewritten = convert(&[&json, &json, "--machine", "sap1"]);
    fs::remove_file(&json).unwrap();

    assert_eq!((ran.0.as_str(), ran.2), ("42\n", 0));

    for refused in [converted, rewritten] {
        assert_eq!((refused.0.as_str(), refused.2), ("", 1));
        assert!(
            refused.1.contains("the program has 21 words, but the SAP-1 set has 16 cells"),
            "{}",
            refused.1
        );
    }
    assert!(fs::metadata(&out).is_err());
}

// Without a set of its own a file runs on Standard, so it is checked against it.
#[test]
fn a_json_file_without_a_set_is_checked_against_standard() {
    let path = temp("far.json");
    fs::write(&path, r#"{"name":"far","entry_point":300,"memory":[]}"#).unwrap();

    let ran = run(&[&path]);
    let on_standard = run(&[&path, "--machine", "standard"]);
    fs::remove_file(&path).unwrap();

    assert_eq!((ran.0.as_str(), ran.2), ("", 1));
    assert!(ran.1.contains("the program starts at 12C, past the last cell, FF"), "{}", ran.1);
    assert_eq!(ran, on_standard);
}

// Like output redirected to a full disk.
#[cfg(target_os = "linux")]
#[test]
fn a_failed_write_exits_with_1_without_a_panic() {
    let full = fs::OpenOptions::new().write(true).open("/dev/full").unwrap();
    let output = binary()
        .arg("--help")
        .stdout(full)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.starts_with("error: ") && !stderr.contains("panicked"), "{stderr}");
}

#[test]
fn bad_arguments_and_files_exit_with_1() {
    for args in [
        &[ADD][..],
        &[ADD, "--machine", "pdp11"],
        &[ADD, "--machine", "lmc", "--input", "1,x"],
        &[ADD, "--machine", "lmc", "--input", "0x10000"],
        &[ADD, ADD, "--machine", "lmc"],
        &[ADD, "--machine", "lmc", "--max-steps"],
        &[ADD, "--machine", "lmc", "--fast"],
        &[ADD, "--machine", "marie"],
        &["tests/programs/missing.asm", "--machine", "lmc"],
        &[],
    ] {
        let (stdout, stderr, code) = run(args);

        assert_eq!((stdout.as_str(), code), ("", 1), "{args:?}");
        assert!(stderr.starts_with("error: "), "{args:?}: {stderr}");
    }

    assert!(run(&[ADD]).1.contains("--machine"));
    assert_eq!(call(&["frob"]).2, 1);
}

#[test]
fn a_bad_ram_line_is_reported_with_its_line_and_text() {
    let path = temp("bad.ram");
    fs::write(&path, "1010\n20x1\n10000\n").unwrap();
    let (stdout, stderr, code) = run(&[&path]);
    fs::write(&path, "1\n99999999999\n").unwrap();
    let (_, large, large_code) = run(&[&path]);
    fs::remove_file(&path).unwrap();

    assert_eq!((stdout.as_str(), code), ("", 1));
    assert!(stderr.contains(".ram: line 2: 20x1 is not a number"), "{stderr}");
    assert_eq!(large_code, 1);
    assert!(large.contains(".ram: line 2: 99999999999 is out of range"), "{large}");
}

#[test]
fn an_empty_input_is_no_input() {
    let countdown = "tests/programs/lmc-countdown.asm";
    let plain = run(&[countdown, "--machine", "lmc"]);

    assert_eq!(run(&[countdown, "--machine", "lmc", "--input", ""]), plain);
}

#[test]
fn an_empty_input_item_is_named_by_its_position() {
    for (input, item) in [("1,", 2), ("1,,2", 2), (",1", 1)] {
        let (stdout, stderr, code) = run(&[ADD, "--machine", "lmc", "--input", input]);

        assert_eq!((stdout.as_str(), code), ("", 1), "{input}");
        let message = format!("error: --input item {item} is empty\n");

        assert!(stderr.starts_with(&message), "{input}: {stderr}");
    }
}

#[test]
fn input_words_are_read_in_the_machines_encoding() {
    assert_eq!(program("marie-add.asm", "marie", "0xFFFF,0b10"), halted("1\n"));
    assert_eq!(program("marie-add.asm", "marie", "-1, 2"), halted("1\n"));
    assert_eq!(program("lmc-add.asm", "lmc", "0x10,1"), halted("17\n"));
}

// What `| head` does: the reader goes away while the program still prints.
#[test]
fn a_closed_pipe_exits_with_141_without_a_panic() {
    let path = temp("forever.asm");
    fs::write(&path, "loop OUT\n BRA loop\n").unwrap();

    let args = ["run", &path, "--machine", "lmc", "--max-steps", "1000000"];
    let mut child = binary()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();

    let mut traced = binary()
        .args(args)
        .arg("--trace")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(traced.stderr.take());
    let traced = traced.wait().unwrap();
    fs::remove_file(&path).unwrap();

    let stderr = String::from_utf8(output.stderr).unwrap();

    assert_eq!((output.status.code(), stderr.as_str()), (Some(141), ""));
    assert_eq!(traced.code(), Some(141));
}

// Help and errors fit in the pipe, so its reader has to be gone before they are printed.
#[test]
fn help_and_errors_exit_with_141_on_a_closed_pipe() {
    let closed = || {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);

        writer
    };

    let help = binary().arg("--help").stdout(closed()).status().unwrap();
    let error = binary().arg("frob").stderr(closed()).status().unwrap();

    assert_eq!((help.code(), error.code()), (Some(141), Some(141)));
}

// As `run` does, convert reads a JSON program without a set as a Standard one.
#[test]
fn a_json_program_without_a_set_converts_as_standard() {
    let [json, ram, mas, asm] =
        ["json", "ram", "mas", "asm"].map(|extension| temp(&format!("setless.{extension}")));
    fs::write(
        &json,
        r#"{"name":"countdown","entry_point":0,"memory":[266,2560,3082,266,2054,1793,65280,0,0,0,5]}"#,
    )
    .unwrap();

    let refused = [&ram, &mas].map(|out| convert(&[&json, out]));
    let made = convert(&[&json, &asm]);
    let runs = [run(&[&json]).0, run(&[&asm, "--machine", "standard"]).0];

    for path in [&json, &asm] {
        fs::remove_file(path).unwrap();
    }

    let messages = ["radix 10", "MARIE's words"];

    for ((stdout, stderr, code), message) in refused.into_iter().zip(messages) {
        assert_eq!((stdout.as_str(), code), ("", 1), "{stderr}");
        assert!(stderr.contains(message), "{stderr}");
    }

    assert_eq!(made.2, 0, "{}", made.1);
    assert_eq!(runs, ["5\n4\n3\n2\n1\n"; 2]);
}

#[test]
fn convert_moves_a_program_between_formats() {
    let (asm, json, ram) = (temp("sum.asm"), temp("sum.json"), temp("sum.ram"));

    for args in [
        &["assets/sum.ram", &asm][..],
        &[&asm, &json, "--machine", "johnny"],
        &[&json, &ram],
    ] {
        assert_eq!(convert(args), (String::new(), String::new(), 0), "{args:?}");
    }

    let text = fs::read_to_string(&asm).unwrap();
    let trace = run(&[&ram, "--trace"]);

    for path in [&asm, &json, &ram] {
        fs::remove_file(path).unwrap();
    }

    assert!(text.starts_with("TAKE 10\nADD 11\nSAVE 12\nHLT\n"), "{text}");
    assert_eq!(trace, run(&["assets/sum.ram", "--trace"]));
}

#[test]
fn converted_marie_programs_run_from_mas_and_json() {
    let (mas, json) = (temp("add.mas"), temp("add.json"));

    let made = [
        convert(&["tests/programs/marie-add.asm", &mas, "--machine", "marie"]),
        convert(&[&mas, &json]),
    ];
    let runs = [&mas, &json].map(|path| run(&[path, "--input", "12,30"]).0);

    for path in [&mas, &json] {
        fs::remove_file(path).unwrap();
    }

    assert_eq!(made.map(|(_, _, code)| code), [0, 0]);
    assert_eq!(runs, ["42\n", "42\n"]);
}

#[test]
fn convert_errors_exit_with_1() {
    let out = temp("refused.ram");

    for (args, message) in [
        (&["assets/countdown.json", &out][..], "radix 10"),
        (&[ADD, &out], "--machine"),
        (&["assets/sum.ram"], "a file is missing"),
        (&["assets/sum.ram", &out, &out], "one file too many"),
        (&["assets/sum.ram", &out, "--trace"], "unknown option --trace"),
        (&["tests/programs/missing.ram", &out], "missing.ram"),
    ] {
        let (stdout, stderr, code) = convert(args);

        assert_eq!((stdout.as_str(), code), ("", 1), "{args:?}");
        assert!(stderr.starts_with("error: "), "{args:?}: {stderr}");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }

    assert!(fs::metadata(&out).is_err());
}

#[test]
fn the_step_limit_exits_with_2() {
    let (stdout, stderr, code) = run(&[
        "tests/programs/lmc-countdown.asm",
        "--machine",
        "lmc",
        "--input",
        "5",
        "--max-steps",
        "6",
    ]);

    assert_eq!((stdout.as_str(), code), ("5\n4\n", 2));
    assert!(stderr.contains("step limit of 6"), "{stderr}");
}

#[test]
fn running_out_of_input_exits_with_3() {
    let (stdout, stderr, code) = run(&[ADD, "--machine", "lmc", "--input", "12"]);

    assert_eq!((stdout.as_str(), code), ("", 3));
    assert!(stderr.contains("waiting for input"), "{stderr}");
}

#[test]
fn machine_errors_go_to_stderr() {
    let path = temp("divide-by-zero.asm");
    fs::write(&path, "IN\nOUT\nDIV 0\n").unwrap();

    let (stdout, stderr, code) = run(&[&path, "--machine", "standard", "--input", "7"]);
    fs::remove_file(&path).unwrap();

    assert_eq!((stdout.as_str(), code), ("7\n", 0));
    assert!(stderr.contains("error: division by zero"), "{stderr}");
}

// In hex, ADD and DEC are numbers too: after a directive they are its number, not an instruction.
#[test]
fn hex_numbers_spelled_like_mnemonics_after_a_directive_are_numbers() {
    let (marie, sap1) = (temp("spelled.asm"), temp("spelled-sap1.asm"));
    fs::write(&marie, "ORG ADD\nLoad DEC\nOutput\nHalt\nORG DEC\nHEX BAD\nEND ADD\n").unwrap();
    fs::write(&sap1, "DAT ADD\n").unwrap();

    let (stdout, stderr, code) = run(&[&marie, "--machine", "marie", "--trace"]);
    let refused = run(&[&sap1, "--machine", "sap1"]);
    fs::remove_file(&marie).unwrap();
    fs::remove_file(&sap1).unwrap();

    assert_eq!((stdout.as_str(), code), ("2989\n", 0), "{stderr}");
    assert!(stderr.starts_with("ADD  1.DEC  Load DEC"), "{stderr}");
    assert_eq!((refused.0.as_str(), refused.2), ("", 1));
    assert!(refused.1.contains("line 1: ADD is out of range, 0 to FF"), "{}", refused.1);
}

// With Halt past the end, an instruction in the last cell still jumps; any other halts there.
#[test]
fn a_jump_in_the_last_cell_jumps_and_anything_else_halts_there() {
    let path = temp("last-cell.json");
    let file = |last: i32| {
        // OUT and HALT at 10, the word in FF.
        let mut memory = vec![0; 256];
        memory[0x10] = 0x0A00;
        memory[0x11] = 0xFF00;
        memory[0xFF] = last;
        let set = r#"{"name":"Halt","format":{"pc_overflow":"Halt"},"definitions":[
            {"code":8,"mnemonic":"JZ","opcode":"JumpIfZero"},
            {"code":10,"mnemonic":"OUT","opcode":"Output"},
            {"code":255,"mnemonic":"HALT","opcode":"Halt"}]}"#;

        fs::write(
            &path,
            format!(r#"{{"name":"x","entry_point":255,"memory":{memory:?},"instruction_set":{set}}}"#),
        )
        .unwrap();

        run(&[&path])
    };

    let jumped = file(0x0810);
    let halted = file(0);
    fs::remove_file(&path).unwrap();

    assert_eq!((jumped.0.as_str(), jumped.2), ("0\n", 0), "{}", jumped.1);
    assert!(jumped.1.contains("halted at 11"), "{}", jumped.1);
    assert_eq!((halted.0.as_str(), halted.2), ("", 0), "{}", halted.1);
    assert!(halted.1.contains("halted at FF"), "{}", halted.1);
}

// A fetch that moves the PC on first runs the instruction after the cell the PC was on.
#[test]
fn the_trace_shows_the_cell_a_fetch_that_moves_the_pc_first_read() {
    let path = temp("moving-first.json");
    // HALT at 0, then LOAD 10, OUT and HALT; none of them moves the PC.
    let mut memory = vec![0; 17];
    memory[..4].copy_from_slice(&[0xFF00, 0x0110, 0x0A00, 0xFF00]);
    memory[0x10] = 42;
    let set = r#"{"name":"First","fetch":["PcInc","PcToAb","RamToDb","DbToIns","InsToMc"],
        "definitions":[
        {"code":1,"mnemonic":"LOAD","opcode":"Custom","micro":["InsToAb","RamToDb","DbToAcc","McZero"]},
        {"code":10,"mnemonic":"OUT","opcode":"Custom","micro":["Output","McZero"]},
        {"code":255,"mnemonic":"HALT","opcode":"Halt"}]}"#;

    fs::write(
        &path,
        format!(r#"{{"name":"x","entry_point":0,"memory":{memory:?},"instruction_set":{set}}}"#),
    )
    .unwrap();

    let (stdout, stderr, code) = run(&[&path, "--trace"]);
    fs::remove_file(&path).unwrap();

    assert_eq!((stdout.as_str(), code), ("42\n", 0), "{stderr}");
    assert_eq!(
        stderr,
        "01  01.10  LOAD 10  acc 42\n02  0A.00  OUT 00  acc 42\n03  FF.00  HALT 00  acc 42\n\
         halted at 03\n"
    );
}

// stdout, stderr and the exit code of a run of `memory` on its own `set`, from 0.
fn run_own(name: &str, memory: &[i32], set: &str, args: &[&str]) -> (String, String, i32) {
    let path = temp(name);
    let program =
        format!(r#"{{"name":"x","entry_point":0,"memory":{memory:?},"instruction_set":{set}}}"#);
    fs::write(&path, program).unwrap();

    let result = run(&[&[path.as_str()], args].concat());
    fs::remove_file(&path).unwrap();

    result
}

// The cell that reaches the instruction register is the one the last pc->ab before ram->db names.
#[test]
fn the_trace_shows_the_cell_the_read_before_db_ins_took() {
    // LOAD 10, OUT and HALT at 02, 04 and 06; none of them moves the PC.
    let mut memory = vec![0; 17];
    memory[2..7].copy_from_slice(&[0x0110, 0, 0x0A00, 0, 0xFF00]);
    memory[0x10] = 42;
    let set = r#"{"name":"Two",
        "fetch":["PcInc","PcToAb","PcInc","PcToAb","RamToDb","DbToIns","InsToMc"],
        "definitions":[
        {"code":1,"mnemonic":"LOAD","opcode":"Custom","micro":["InsToAb","RamToDb","DbToAcc","McZero"]},
        {"code":10,"mnemonic":"OUT","opcode":"Custom","micro":["Output","McZero"]},
        {"code":255,"mnemonic":"HALT","opcode":"Halt"}]}"#;

    let (stdout, stderr, code) = run_own("two-pc-ab.json", &memory, set, &["--trace"]);

    assert_eq!((stdout.as_str(), code), ("42\n", 0), "{stderr}");
    assert_eq!(
        stderr,
        "02  01.10  LOAD 10  acc 42\n04  0A.00  OUT 00  acc 42\n06  FF.00  HALT 00  acc 42\n\
         halted at 06\n"
    );
}

// Run stops on JMP 01 in 02, as the fetch moves the PC on first; the standard one on JMP 00 in 00.
#[test]
fn a_stop_on_an_instruction_that_keeps_the_pc_names_its_cell() {
    let set = |fetch: &str| {
        format!(
            r#"{{"name":"Stays","format":{{"stop_when_pc_stays":true}},{fetch}"definitions":[
            {{"code":7,"mnemonic":"JMP","opcode":"Jump"}},
            {{"code":10,"mnemonic":"OUT","opcode":"Custom","micro":["Output","McZero"]}}]}}"#
        )
    };
    let first = r#""fetch":["PcInc","PcToAb","RamToDb","DbToIns","InsToMc"],"#;

    let moving = run_own("stays-first.json", &[0, 0x0A00, 0x0701], &set(first), &[]);
    let standard = run_own("stays.json", &[0x0700], &set(""), &[]);

    assert_eq!(
        (moving.0.as_str(), moving.1.as_str(), moving.2),
        ("0\n", "stopped at 02, which keeps the program counter\n", 0)
    );
    assert_eq!(
        (standard.0.as_str(), standard.1.as_str(), standard.2),
        ("", "stopped at 00, which keeps the program counter\n", 0)
    );
}

#[test]
fn the_trace_shows_an_instruction_before_its_error() {
    let path = temp("divide-by-zero-traced.asm");
    fs::write(&path, "DIV 0\n").unwrap();

    let (_, stderr, _) = run(&[&path, "--machine", "standard", "--trace"]);
    fs::remove_file(&path).unwrap();

    assert!(
        stderr.starts_with("00  06.00  DIV 00  acc 0\nerror: division by zero\n"),
        "{stderr}"
    );
}

#[test]
fn a_mas_file_runs_only_as_marie() {
    let (mas, out) = (temp("echo.mas"), temp("echo.json"));
    fs::write(&mas, "Input\nOutput\nHalt\n").unwrap();

    let refused = [
        run(&[&mas, "--machine", "lmc", "--input", "5"]),
        convert(&[&mas, &out, "--machine", "lmc"]),
    ];
    let marie = run(&[&mas, "--machine", "MARIE", "--input", "5"]);
    fs::remove_file(&mas).unwrap();

    for (stdout, stderr, code) in refused {
        assert_eq!((stdout.as_str(), code), ("", 1));
        assert!(stderr.contains("always MARIE"), "{stderr}");
    }

    assert!(fs::metadata(&out).is_err());
    assert_eq!((marie.0.as_str(), marie.2), ("5\n", 0));
}

#[test]
fn help_is_printed() {
    let (stdout, _, code) = run(&["--help"]);

    assert_eq!(code, 0);
    assert!(stdout.contains("--max-steps"));
}

#[test]
fn version_is_printed() {
    let (stdout, _, code) = call(&["--version"]);
    let version = concat!("Von Neumann Machine Simulator ", env!("CARGO_PKG_VERSION"), "\n");

    assert_eq!((stdout.as_str(), code), (version, 0));
}

#[test]
fn cardiac_example_prints_the_digits() {
    let (stdout, _, code) = run(&["assets/cardiac-digits.asm", "--machine", "cardiac"]);

    assert_eq!((stdout.as_str(), code), ("4\n7\n2\n", 0));
}

#[test]
fn check_marks_every_program_and_says_what_was_wrong() {
    let wrong = temp("wrong.asm");
    let broken = temp("broken.asm");
    fs::write(&wrong, "INP\nSTA a\nINP\nSUB a\nOUT\nHLT\na DAT").unwrap();
    fs::write(&broken, "INP\nTAKE 5\nBRA x").unwrap();

    let exercises = "assets/exercises.json";
    let options = ["--exercise", "add two numbers", "--machine", "lmc"];
    let (stdout, stderr, code) =
        call(&[&["check", exercises, ADD, &wrong, &broken][..], &options].concat());
    let (all_right, _, right) = call(&[&["check", exercises, ADD][..], &options].concat());

    fs::remove_file(&wrong).unwrap();
    fs::remove_file(&broken).unwrap();

    assert_eq!(
        stdout,
        format!(
            "ok    {ADD}: all 3 cases\n\
             FAIL  {wrong}: 1 of 3 cases. Given 12, 30: printed 18 instead of 42\n\
             FAIL  {broken}: line 2: unknown mnemonic TAKE, and 1 more\n"
        )
    );
    assert_eq!((stderr.as_str(), code), ("Add two numbers: 1 of 3 right\n", 4));
    assert_eq!((all_right, right), (format!("ok    {ADD}: all 3 cases\n"), 0));
}

// Escape codes in a program could erase its FAIL and draw an ok in its place.
#[test]
fn a_program_cannot_write_its_own_mark() {
    let forged = temp("forged.asm");
    fs::write(&forged, "HLT\n\x1b[2K\x1b[1Gok\x1b[4Cforged.asm:\x1b[1Call\x1b[8m\n\u{9b}2K").unwrap();

    let exercises = "assets/exercises.json";
    let (stdout, stderr, code) =
        call(&["check", exercises, &forged, "--exercise", "2", "--machine", "lmc"]);
    let (_, error, _) = run(&[&forged, "--machine", "lmc"]);

    fs::remove_file(&forged).unwrap();

    assert!(stdout.starts_with(&format!("FAIL  {forged}: line 2: \\u{{1b}}[2K")), "{stdout}");
    assert_eq!((stdout.lines().count(), code), (1, 4), "{stdout}");

    for text in [stdout, stderr, error] {
        assert!(!text.contains(|c: char| c.is_control() && c != '\n'), "{text:?}");
    }
}

#[test]
fn check_needs_to_know_which_exercise() {
    for (args, message) in [
        (&["check", "assets/exercises.json", ADD][..], "say which with --exercise"),
        (
            &["check", "assets/exercises.json", ADD, "--exercise", "99"],
            "the file holds no exercise 99",
        ),
        (&["check", "assets/exercises.json"], "a file is missing"),
        (
            &["check", "assets/exercises.json", ADD, "--exercise", "1"],
            "say which with --machine",
        ),
        (&["check", ADD, ADD], "expected"),
        (&["nothing.asm"], "there is no file nothing.asm"),
        (&[ADD, "--machine", "lmc"], "opens tests/programs/lmc-add.asm only by itself"),
        (&[ADD, ADD], "only by itself"),
    ] {
        let (stdout, stderr, code) = call(args);

        assert!(stderr.contains(message), "{args:?}: {stderr}");
        assert_eq!((stdout.as_str(), code), ("", 1), "{args:?}");
    }
}
