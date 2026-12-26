"use strict";
// Little Man Computer: 1 ADD, 2 SUB, 3 STA, 5 LDA, 6 BRA, 7 BRZ, 8 BRP, 901 INP, 902 OUT, 000 HLT.
const SOURCE = [
    ["loop", "LDA", "a"], ["", "OUT", ""], ["", "ADD", "b"], ["", "STA", "next"],
    ["", "LDA", "b"], ["", "STA", "a"], ["", "LDA", "next"], ["", "STA", "b"],
    ["", "SUB", "limit"], ["", "BRP", "end"], ["", "BRA", "loop"], ["end", "HLT", ""],
    ["a", "DAT", "1"], ["b", "DAT", "1"], ["next", "DAT", "0"], ["limit", "DAT", "100"],
];
const CODES = { ADD: 100, SUB: 200, STA: 300, LDA: 500, BRA: 600, BRZ: 700, BRP: 800, OUT: 902, HLT: 0 };

function assemble(source) {
    const at = (label) => source.findIndex((line) => line[0] === label);
    return source.map(([, op, arg]) => op === "DAT" ? Number(arg) : CODES[op] + (arg ? at(arg) : 0));
}

function start() {
    return { mem: assemble(SOURCE), pc: 0, acc: 0, steps: 0, out: [], halted: false, wrote: -1, did: "" };
}

function step(m) {
    const at = m.pc, word = m.mem[at], box = word % 100;
    m.pc += 1; m.steps += 1; m.wrote = -1;
    switch (Math.floor(word / 100)) {
        case 1: m.acc += m.mem[box]; m.did = `Added box ${two(box)}: ${m.mem[box]}.`; break;
        case 2: m.acc -= m.mem[box]; m.did = `Subtracted box ${two(box)}: ${m.mem[box]}.`; break;
        case 3: m.mem[box] = m.acc; m.wrote = box; m.did = `Stored ${m.acc} in box ${two(box)}.`; break;
        case 5: m.acc = m.mem[box]; m.did = `Loaded ${m.acc} from box ${two(box)}.`; break;
        case 6: m.pc = box; m.did = `Went to box ${two(box)}.`; break;
        case 7: if (m.acc === 0) m.pc = box; m.did = m.acc === 0 ? `Zero, so it went to box ${two(box)}.` : "Not zero, so it went on."; break;
        case 8: if (m.acc >= 0) m.pc = box; m.did = m.acc >= 0 ? `Not negative, so it went to box ${two(box)}.` : "Negative, so it went on."; break;
        case 9: m.out.push(m.acc); m.did = `Printed ${m.acc}.`; break;
        default: m.halted = true; m.pc = at; m.did = `Halted after ${m.steps} steps.`;
    }
}

const two = (n) => String(n).padStart(2, "0");
const three = (n) => (n < 0 ? "-" : "") + String(Math.abs(n)).padStart(3, "0");

if (typeof document === "undefined") {
    const m = start();
    while (!m.halted) step(m);
    console.assert(m.out.join() === "1,1,2,3,5,8,13,21,34,55", m.out);
    console.log(m.out.join(" "), m.did);
} else {
    const $ = (id) => document.getElementById(id);
    let m = start(), timer = 0;
    $("list").innerHTML = SOURCE.map(([label, op, arg], i) => `<tr><td>${two(i)}</td><td></td><td>${label}</td><td>${op}</td><td>${arg}</td></tr>`).join("");
    const rows = [...$("list").rows];

    const show = () => {
        rows.forEach((row, i) => {
            row.className = i === m.pc ? "now" : "";
            row.cells[1].textContent = three(m.mem[i]);
            row.cells[1].className = i === m.wrote ? "new" : "";
        });
        $("pc").textContent = two(m.pc);
        $("acc").textContent = three(m.acc);
        $("n").textContent = m.steps;
        $("does").textContent = m.did || "Ready. The yellow line runs next.";
        $("out").textContent = m.out.join(" ");
        $("step").disabled = $("run").disabled = m.halted;
        $("run").textContent = timer ? "Stop" : "Run";
    };
    const stop = () => { clearInterval(timer); timer = 0; };
    const one = () => { step(m); if (m.halted) stop(); show(); };

    $("step").onclick = () => { stop(); one(); };
    $("run").onclick = () => { if (timer) stop(); else timer = setInterval(one, 220); show(); };
    $("reset").onclick = () => { stop(); m = start(); show(); };
    show();
}
