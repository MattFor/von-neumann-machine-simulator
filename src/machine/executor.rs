use super::{DataEncoding, Machine, PcOverflow, instructions::MicroOp};

pub fn execute(machine: &mut Machine, op: MicroOp) {
    let operand = machine.instruction_set.split(machine.cpu.ir as i32).1 as u16;
    let (acc, mbr) = (machine.cpu.acc, machine.cpu.mbr);

    // Past the last cell under Halt there is no cell for the PC to name.
    if machine.past_end
        && machine.instruction_set.format.pc_overflow == PcOverflow::Halt
        && matches!(op, MicroOp::PcToAb | MicroOp::PcToDb | MicroOp::ReturnToDb)
    {
        machine.halted = true;
        return;
    }

    match op {
        MicroOp::DbToRam => machine.write_data_bus(),
        MicroOp::RamToDb => {
            let address = machine.address(machine.cpu.mar as i32);
            machine.cpu.mar = address;
            let value = machine.read(address as usize);

            machine.memory_to_data_bus(value);
        }

        MicroOp::DbToIns => machine.cpu.ir = mbr as u16,
        MicroOp::InsToAb => machine.cpu.mar = machine.address(operand as i32),
        MicroOp::InsToDb => machine.set_data_bus(operand as i32),
        MicroOp::InsToPc => jump(machine, operand as i32),
        MicroOp::InsToPcIfZero => {
            if acc == 0 {
                jump(machine, operand as i32);
            }
        }
        MicroOp::InsToPcIfNonNegative => {
            if acc >= 0 {
                jump(machine, operand as i32);
            }
        }
        MicroOp::InsToPcIfNegative => {
            if acc < 0 {
                jump(machine, operand as i32);
            }
        }
        MicroOp::InsToPcIfCarry => {
            if machine.cpu.carry {
                jump(machine, operand as i32);
            }
        }
        MicroOp::InsToPcIfZeroFlag => {
            if machine.cpu.zero {
                jump(machine, operand as i32);
            }
        }

        MicroOp::InsToMc => {
            machine.executing = true;
            machine.mc = 0;
        }

        MicroOp::McZero => {
            machine.executing = false;
            machine.mc = 0;

            // Run past the last cell and did not jump: the instruction is over, so it halts.
            if std::mem::take(&mut machine.past_end)
                && machine.instruction_set.format.pc_overflow == PcOverflow::Halt
            {
                machine.halted = true;
            }
        }

        MicroOp::PcToAb => {
            machine.normalize_pc();
            machine.cpu.mar = machine.cpu.pc;
        }
        MicroOp::PcToDb => {
            machine.normalize_pc();
            machine.set_data_bus(machine.cpu.pc as i32);
        }
        MicroOp::ReturnToDb => {
            machine.normalize_pc();
            let set = &machine.instruction_set;
            let word = set.join(set.split(machine.cpu.ir as i32).0, machine.cpu.pc as i32);

            machine.set_data_bus(set.format.value(word));
        }
        MicroOp::PcInc => next_pc(machine),
        MicroOp::PcIncIfZero => {
            if acc == 0 {
                next_pc(machine);
            }
        }
        MicroOp::PcIncIfPositive => {
            if acc > 0 {
                next_pc(machine);
            }
        }
        MicroOp::PcIncIfNegative => {
            if acc < 0 {
                next_pc(machine);
            }
        }
        MicroOp::DbToAb => machine.cpu.mar = machine.address(mbr),
        MicroOp::AbToPc => {
            let mar = machine.cpu.mar;
            jump(machine, mar as i32);
        }
        MicroOp::AbLast => machine.cpu.mar = machine.address(-1),

        MicroOp::AccZero => machine.set_acc(0),
        MicroOp::AccInc => machine.set_arithmetic_acc(i64::from(acc) + 1),
        MicroOp::AccDec => machine.set_arithmetic_acc(i64::from(acc) - 1),
        MicroOp::Plus => {
            let sum = i64::from(acc) + i64::from(mbr);

            machine.set_arithmetic_acc(sum);
            machine.set_flags(sum > i64::from(machine.instruction_set.format.acc_max));
        }
        MicroOp::Minus => {
            let difference = i64::from(acc) - i64::from(mbr);

            machine.set_arithmetic_acc(difference);
            // Carry means nothing was borrowed, as the adder works out A + !B + 1.
            machine.set_flags(difference >= i64::from(machine.instruction_set.format.acc_min));
        }
        MicroOp::Times => machine.set_arithmetic_acc(i64::from(acc) * i64::from(mbr)),
        MicroOp::Divide => {
            if mbr == 0 {
                machine.print("error: division by zero\n");
                machine.halted = true;
            } else {
                machine.set_arithmetic_acc(i64::from(acc) / i64::from(mbr));
            }
        }
        MicroOp::Shift => {
            let format = machine.instruction_set.format;
            let radix = i64::from(format.radix);
            let operand = i64::from(operand);
            let widest = i64::from(format.acc_max).max(-i64::from(format.acc_min));
            let mut span = 1;
            let mut value = i64::from(acc);

            // The accumulator holds the digits of its widest value; whatever leaves them is lost.
            while span <= widest {
                span *= radix;
            }

            for _ in 0..operand / radix {
                value = value * radix % span;
            }

            for _ in 0..operand % radix {
                value /= radix;
            }

            machine.set_arithmetic_acc(value);
        }

        // A sign and three digits; CARDIAC's STO keeps the low ones of its wider accumulator.
        MicroOp::AccToDb if machine.instruction_set.format.data_encoding == DataEncoding::Lmc => {
            machine.set_data_bus(acc % 1000)
        }
        MicroOp::AccToDb => machine.set_data_bus(acc),
        MicroOp::DbToAcc => machine.set_acc(mbr),

        MicroOp::Input | MicroOp::InputToDb => match machine.pop_input() {
            Some(value) if op == MicroOp::Input => machine.set_acc(value),
            Some(value) => machine.set_data_bus(value),

            // The step is not counted, so it is tried again once a value arrives.
            None => machine.waiting = true,
        },

        MicroOp::Output => machine.print(&format!("{acc}\n")),
        MicroOp::DbToOut => machine.print(&format!("{mbr}\n")),
        MicroOp::Stop => machine.halted = true,
    }
}

// A new PC from the instruction, so it no longer runs past the last cell.
fn jump(machine: &mut Machine, address: i32) {
    machine.cpu.pc = machine.address(address);
    machine.past_end = false;
}

// Only the cells of the format exist; what comes after the last one is up to the format too.
// Halt waits for the end of the instruction, which may still jump.
fn next_pc(machine: &mut Machine) {
    let format = machine.instruction_set.format;
    let last = (format.cells().max(1) - 1) as u16;
    machine.normalize_pc();
    let pc = machine.cpu.pc;

    if pc < last {
        machine.cpu.pc = pc + 1;
        return;
    }

    match format.pc_overflow {
        PcOverflow::Wrap => machine.cpu.pc = 0,
        PcOverflow::Stay => machine.cpu.pc = last,
        PcOverflow::Halt => machine.past_end = true,
    }
}
