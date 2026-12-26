"use strict";
// A Little Man Computer that moves one word at a time, with the micro steps of the simulator.
const FETCH = ["pc->ab", "ram->db", "db->ins", "ins->mc"];
const SET = {
    1: ["ADD", "ins->ab", "ram->db", "plus", "pc++"],
    3: ["STA", "ins->ab", "acc->db", "db->ram", "pc++"],
    5: ["LDA", "ins->ab", "ram->db", "db->acc", "pc++"],
    9: ["OUT", "acc->out", "pc++"],
    0: ["HLT", "stop"],
};
const PROGRAM = [505, 106, 307, 902, 0];
const two = (n) => String(n).padStart(2, "0");
const three = (n) => String(n).padStart(3, "0");

function start(a, b) {
    return { mem: [...PROGRAM, a, b, 0], pc: 0, ins: 0, acc: 0, ab: 0, db: 0, out: "", at: 0, todo: [...FETCH], last: "", halted: false };
}

function step(m) {
    const [name] = SET[Math.floor(m.ins / 100)];
    m.last = m.todo.shift();
    let said;
    switch (m.last) {
        case "pc->ab": m.at = m.ab = m.pc; said = `The program counter puts ${two(m.ab)} on the address bus.`; break;
        case "ins->ab": m.ab = m.ins % 100; said = `${name} needs cell ${two(m.ab)}, so ${two(m.ab)} goes on the address bus.`; break;
        case "ram->db": m.db = m.mem[m.ab]; said = `Memory sends back what is in cell ${two(m.ab)}: ${three(m.db)}.`; break;
        case "db->ins": m.ins = m.db; said = `${three(m.ins)} goes into the instruction register.`; break;
        case "ins->mc": m.todo = SET[Math.floor(m.ins / 100)].slice(1); said = `${three(m.ins)} is decoded: ${meaning(m.ins)}`; break;
        case "db->acc": m.acc = m.db; said = `${three(m.acc)} goes into the accumulator.`; break;
        case "plus": m.acc += m.db; said = `${m.db} is added to the accumulator, which now holds ${m.acc}.`; break;
        case "acc->db": m.db = m.acc; said = `The accumulator puts ${three(m.db)} on the data bus.`; break;
        case "db->ram": m.mem[m.ab] = m.db; said = `Memory stores ${three(m.db)} in cell ${two(m.ab)}.`; break;
        case "acc->out": m.out = String(m.acc); said = `The accumulator is printed: ${m.out}.`; break;
        case "pc++": m.pc += 1; said = `The program counter goes up to ${two(m.pc)}, the next instruction.`; break;
        case "stop": m.halted = true; said = `The machine stops. The sum is in cell 07.`; break;
    }
    if (!m.todo.length && !m.halted) m.todo = [...FETCH];
    return said;
}

function meaning(word) {
    const cell = two(word % 100);
    return {
        1: `ADD, add cell ${cell} to the accumulator.`,
        3: `STA, store the accumulator in cell ${cell}.`,
        5: `LDA, load cell ${cell} into the accumulator.`,
        9: "OUT, print the accumulator.",
        0: "HLT, stop.",
    }[Math.floor(word / 100)];
}

if (typeof document === "undefined") {
    const m = start(25, 17);
    let steps = 0;
    for (; !m.halted; steps++) step(m);
    require("assert").deepStrictEqual([m.out, m.mem[7], m.pc, steps], ["42", 42, 4, 35]);
    console.log("ok");
} else {
    const $ = (id) => document.getElementById(id);
    const rows = [...$("memory").tBodies[0].rows];
    const inputs = [$("a"), $("b")];
    // What lights up: the parts a word leaves and enters, and the wires between them.
    const LIT = {
        "pc->ab": "pc pc-ab address ab-ram", "ins->ab": "ins ins-ab address ab-ram",
        "ram->db": "ram-db data", "db->ins": "data db-ins ins", "ins->mc": "ins",
        "db->acc": "data db-acc acc", "plus": "data db-acc acc", "acc->db": "acc acc-db data",
        "db->ram": "data db-ram", "acc->out": "acc acc-out out", "pc++": "pc", "stop": "",
    };
    let m, timer = 0;

    const number = (input) => Math.min(499, Math.max(0, Math.trunc(Number(input.value)) || 0));
    const show = (said) => {
        const lit = (LIT[m.last] || "").split(" ");
        for (const part of $("machine").querySelectorAll("[data-part]")) part.classList.toggle("lit", lit.includes(part.dataset.part));
        rows.forEach((row, i) => {
            row.classList.toggle("now", i === m.at && !m.halted);
            row.classList.toggle("lit", i === m.ab && /ram|->ab/.test(m.last));
        });
        $("sum").textContent = three(m.mem[7]);
        $("pc").textContent = two(m.pc);
        $("ins").textContent = three(m.ins);
        $("acc").textContent = three(m.acc);
        $("out").textContent = m.out || "\u00a0";
        $("ab").textContent = two(m.ab);
        $("db").textContent = three(m.db);
        $("said").textContent = said;
        $("step").disabled = $("run").disabled = m.halted;
        $("run").textContent = timer ? "Pause" : "Run";
    };
    const stop = () => { clearInterval(timer); timer = 0; };
    const reset = () => {
        stop();
        m = start(...inputs.map(number));
        show("Each press of Step moves one number. The two numbers in cells 05 and 06 can be changed.");
    };
    const one = () => { const said = step(m); if (m.halted) stop(); show(said); };

    $("step").onclick = () => { stop(); one(); };
    $("run").onclick = () => { if (timer) { stop(); show($("said").textContent); } else { timer = setInterval(one, 700); one(); } };
    $("reset").onclick = reset;
    for (const input of inputs) input.onchange = () => { input.value = three(number(input)); reset(); };
    // The full-size picture in the theme that shows.
    for (const link of document.querySelectorAll(".larger")) link.onclick = () => { link.href = link.querySelector("img").currentSrc; };
    reset();
}
