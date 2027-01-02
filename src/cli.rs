use std::fmt::Display;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use anyhow::Context;

use crate::exercise::{self, Exercise};
use crate::machine::{InstructionSet, Machine, Stop};
use crate::program::{Program, has_extension, is_ram};

const HELP: &str = "\
Usage: von-neumann-machine-simulator [<file>]
       von-neumann-machine-simulator run <file> [options]
       von-neumann-machine-simulator convert <in> <out> [--machine <name>]
       von-neumann-machine-simulator check <exercises> <file>... [--exercise <which>] [--machine <name>]

Without a command the window opens, with the file in it if one is named. `run` runs a program
(.json, .ram, .asm or .mas) without the window, to a halt or the step limit, and prints its output
to stdout, one value per line. `convert` loads a program and saves it in the format of <out>'s
extension. `check` runs each program through the cases of an exercise and prints one line for
each: ok, or FAIL and what went wrong. docs/exercises.md describes the file of exercises.

Options:
  --machine <name>  standard, johnny, bonsai, lmc, marie, cardiac or sap1. Default: the set in
                    the file, Johnny for .ram, for check the exercise's. An .asm file needs it;
                    a .ram file runs on johnny or bonsai, a .mas file always on MARIE
  --input <values>  numbers for IN to read, separated by commas: --input 1,2,-3. 0x and 0b
                    are words in the machine's encoding, so 0xFFFF is -1 on MARIE. An empty
                    value is no input; an empty item between commas is an error
  --max-steps <n>   how many instructions to run at most (default 100000)
  --trace           print every instruction to stderr: address, word, mnemonic, accumulator
  --exercise <n>    which exercise of the file to check, by its number or title; a file with
                    one needs none
  -h, --help        print this
  -V, --version     print the version

Exit codes: 0 halted, converted or every program right, 1 bad arguments or file, 2 step limit
reached, 3 the program waited for input and none was left, 4 a checked program was wrong,
141 the reader of stdout or stderr went away, as `| head` does. A run says which on stderr.
";

// In the order of InstructionSet::presets.
pub const MACHINES: [&str; 7] = ["standard", "johnny", "bonsai", "lmc", "marie", "cardiac", "sap1"];

#[derive(PartialEq)]
enum Command {
    Run,
    Convert,
    Check,
}

struct Options {
    command: Command,
    paths: Vec<String>,
    exercise: Option<String>,
    set: Option<InstructionSet>,
    input: Vec<String>,
    max_steps: usize,
    trace: bool,
}

// The exit code of a run from the command line.
pub fn main(args: &[String]) -> i32 {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print(io::stdout(), HELP.trim_end());

        return 0;
    }

    if let [arg] = args
        && (arg == "-V" || arg == "--version")
    {
        print(io::stdout(), concat!("Von Neumann Machine Simulator ", env!("CARGO_PKG_VERSION")));

        return 0;
    }

    let result = parse(args).and_then(|options| match options.command {
        Command::Run => run(options),
        Command::Convert => convert(options),
        Command::Check => check(options),
    });

    match result {
        Ok(code) => code,

        Err(error) => {
            print(io::stderr(), format_args!("error: {error:#}\nsee --help"));

            1
        }
    }
}

fn parse(args: &[String]) -> anyhow::Result<Options> {
    let mut args = args.iter();

    // Fewest and most files.
    let (command, files, usage) = match args.next().map(String::as_str) {
        Some("run") => (Command::Run, 1..=1, "run <file>"),
        Some("convert") => (Command::Convert, 2..=2, "convert <in> <out>"),
        Some("check") => (Command::Check, 2..=usize::MAX, "check <exercises> <file>..."),
        Some(file) if Path::new(file).is_file() => anyhow::bail!(
            "the window opens {file} only by itself; to do more with it, start with run, convert \
             or check"
        ),
        Some(file) if !file.starts_with('-') && Path::new(file).extension().is_some() => {
            anyhow::bail!("there is no file {file}")
        }
        _ => anyhow::bail!("the commands are run, convert and check"),
    };

    let mut options = Options {
        command,
        paths: Vec::new(),
        exercise: None,
        set: None,
        input: Vec::new(),
        max_steps: 100_000,
        trace: false,
    };

    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| anyhow::anyhow!("{arg} needs a value"))
        };

        match arg.as_str() {
            "--machine" => {
                let name = value()?;
                let set = MACHINES
                    .into_iter()
                    .zip(InstructionSet::presets())
                    .find(|(machine, _)| machine.eq_ignore_ascii_case(name))
                    .ok_or_else(|| anyhow::anyhow!("unknown machine {name}"))?;

                options.set = Some(set.1);
            }

            // Read once the machine is known, since its encoding decides what 0xFFFF is.
            "--input" if options.command == Command::Run => {
                let raw = value()?;

                // "" is no input; an empty item among others fails in run.
                options.input = if raw.trim().is_empty() {
                    Vec::new()
                } else {
                    raw.split(',').map(str::to_string).collect()
                };
            }

            "--exercise" if options.command == Command::Check => {
                options.exercise = Some(value()?.clone());
            }

            "--max-steps" if options.command == Command::Run => {
                let raw = value()?;

                options.max_steps = raw
                    .parse()
                    .with_context(|| format!("--max-steps {raw} is not a step count"))?;
            }

            "--trace" if options.command == Command::Run => options.trace = true,

            flag if flag.starts_with('-') => anyhow::bail!("unknown option {flag}"),

            file if options.paths.len() < *files.end() => options.paths.push(file.to_string()),

            extra => anyhow::bail!("{extra} is one file too many: {usage}"),
        }
    }

    anyhow::ensure!(files.contains(&options.paths.len()), "a file is missing: {usage}");

    Ok(options)
}

// The program in `file` on --machine, else on the set it carries, Johnny for .ram.
fn load(file: &str, set: Option<InstructionSet>) -> anyhow::Result<Program> {
    let path = Path::new(file);

    let set = match set {
        Some(set) if has_extension(path, "mas") && set != InstructionSet::marie() => {
            anyhow::bail!("a .mas file is always MARIE, so --machine can only be marie")
        }
        Some(set) if is_ram(path) && !set.format.johnny_compatible() => anyhow::bail!(
            "a .ram file holds Johnny's words, so --machine can only be johnny or bonsai"
        ),
        Some(set) => Some(set),
        None if is_ram(path) => Some(InstructionSet::johnny()),
        None if has_extension(path, "asm") => {
            anyhow::bail!("an .asm file is in one machine's mnemonics, say which with --machine")
        }
        None => None,
    };

    let mut program = Program::load(path, set.as_ref().unwrap_or(&InstructionSet::default()))
        .with_context(|| file.to_string())?;
    program.instruction_set = set.or(program.instruction_set);

    // Checked again on the machine that runs it, which --machine may have changed.
    program.check().with_context(|| file.to_string())?;

    Ok(program)
}

fn convert(options: Options) -> anyhow::Result<i32> {
    let out = &options.paths[1];

    load(&options.paths[0], options.set)?
        .save(Path::new(out))
        .with_context(|| out.clone())?;

    Ok(0)
}

// The exercise of the file that --exercise names, by its number from 1 or its title.
fn pick(mut exercises: Vec<Exercise>, which: Option<&str>) -> anyhow::Result<Exercise> {
    let index = match which {
        None if exercises.len() == 1 => 0,

        None => anyhow::bail!(
            "the file holds {} exercises, say which with --exercise",
            exercises.len()
        ),

        Some(which) => which
            .parse::<usize>()
            .ok()
            .and_then(|number| number.checked_sub(1))
            .filter(|index| *index < exercises.len())
            .or_else(|| {
                exercises
                    .iter()
                    .position(|exercise| exercise.title.eq_ignore_ascii_case(which))
            })
            .ok_or_else(|| anyhow::anyhow!("the file holds no exercise {which}"))?,
    };

    Ok(exercises.swap_remove(index))
}

fn check(options: Options) -> anyhow::Result<i32> {
    let (exercises, files) = options.paths.split_first().context("a file is missing")?;
    let list = exercise::load(Path::new(exercises)).with_context(|| exercises.clone())?;
    let exercise = pick(list, options.exercise.as_deref())?;
    let set = options
        .set
        .or_else(|| Some(InstructionSet::presets()[exercise.preset()?].clone()));
    let mut wrong = 0;

    // The mark must not be the student's fault.
    anyhow::ensure!(
        set.is_some() || !files.iter().any(|file| has_extension(Path::new(file), "asm")),
        "the exercise names no machine and an .asm file does not either, say which with --machine"
    );

    for file in files {
        // One that does not load is wrong too, and the others are still checked.
        let checked = load(file, set.clone()).map(|program| {
            let format = program.instruction_set.as_ref().map_or_else(
                || InstructionSet::default().format,
                |set| set.format,
            );

            (exercise.check(&program), format)
        });

        let line = match checked {
            Err(error) => {
                wrong += 1;

                format!("FAIL  {error:#}")
            }

            Ok((results, format)) => {
                let right = results.iter().filter(|result| result.is_ok()).count();
                let first = results
                    .iter()
                    .zip(&exercise.cases)
                    .find_map(|(result, case)| Some((case, result.as_ref().err()?)));

                match first {
                    None => format!("ok    {file}: all {right} cases"),
                    Some((case, error)) => {
                        wrong += 1;

                        format!(
                            "FAIL  {file}: {right} of {} cases. Given {}: {error}",
                            results.len(),
                            case.given(format)
                        )
                    }
                }
            }
        };

        print(io::stdout(), line.replace('\n', "; "));
    }

    print(
        io::stderr(),
        format_args!("{}: {} of {} right", exercise.title, files.len() - wrong, files.len()),
    );

    Ok(if wrong == 0 { 0 } else { 4 })
}

fn run(options: Options) -> anyhow::Result<i32> {
    let mut machine = Machine::new();
    machine.keeps_history = false;
    load(&options.paths[0], options.set)?.apply(&mut machine);

    let format = machine.instruction_set.format;

    for (index, raw) in options.input.iter().enumerate() {
        anyhow::ensure!(
            !raw.trim().is_empty(),
            "--input item {} is empty",
            index + 1
        );

        let value = format
            .parse_input(raw)
            .ok_or_else(|| anyhow::anyhow!("{raw} is not a number or a word of this machine"))?;

        machine.push_input(value);
    }

    // The instruction's line first, then what it printed, such as its error. A fetch that halted
    // before it read ran no instruction.
    let stop = machine.run(options.max_steps, |machine, read| {
        if options.trace
            && let Some((cell, word)) = read
        {
            let address = format.operand_text(cell as i32);
            let instruction = machine.describe(word);
            let acc = machine.cpu.acc;

            print(io::stderr(), format_args!("{address}  {instruction}  acc {acc}"));
        }

        print_output(machine);
    });

    print_output(&mut machine);

    let at = format.operand_text(machine.cpu.pc as i32);
    // The PC stayed, so the next fetch reads the instruction that kept it again.
    let kept = format.operand_text(machine.next_cell() as i32);
    let limit = options.max_steps;
    let (code, reason) = match stop {
        Stop::Halted if machine.halted => (0, format!("halted at {at}")),
        Stop::Halted => (0, format!("stopped at {kept}, which keeps the program counter")),
        Stop::StepLimit => (2, format!("stopped at {at}: reached the step limit of {limit}")),
        Stop::NoInput => (3, format!("stopped at {at}: waiting for input and none is left")),
    };

    print(io::stderr(), reason);

    Ok(code)
}

// The machine's errors share its console with the values; only the values go to stdout.
fn print_output(machine: &mut Machine) {
    for line in std::mem::take(&mut machine.output).lines() {
        if line.starts_with("error:") {
            print(io::stderr(), line);
        } else {
            print(io::stdout(), line);
        }
    }
}

// Lines quote names and text from files others wrote. An escape code in one would reach the
// terminal, where it could draw `ok` over a FAIL, so control characters are spelled out.
fn spelled_out(line: impl Display) -> String {
    let mut text = String::new();

    for c in line.to_string().chars() {
        if c.is_control() && !matches!(c, '\n' | '\t') {
            text.extend(c.escape_default());
        } else {
            text.push(c);
        }
    }

    text
}

// A reader that went away, as `| head` does, ends the run with the 128 + SIGPIPE of other tools.
// Any other failure, like a full disk, is said on stderr if that still works.
fn print(mut out: impl Write, line: impl Display) {
    if let Err(error) = writeln!(out, "{}", spelled_out(line)) {
        if error.kind() == ErrorKind::BrokenPipe {
            std::process::exit(141);
        }

        let _ = writeln!(io::stderr(), "error: failed printing: {error}");
        std::process::exit(1);
    }
}
