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
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const EASE = "cubic-bezier(.5, 0, .15, 1)";

    // The page has a dark theme of its own, so Dark Reader need not repaint it.
    if (matchMedia("(prefers-color-scheme: dark)").matches) {
        document.head.append(Object.assign(document.createElement("meta"), { name: "darkreader-lock" }));
    }

    // Marks a part the first time it comes into view.
    const seen = new IntersectionObserver((entries) => {
        entries.filter((entry) => entry.isIntersecting).forEach(({ target }, i) => {
            target.style.setProperty("--wait", `${i * 70}ms`);
            target.classList.add("in");
            seen.unobserve(target);
        });
    }, { rootMargin: "0px 0px -25% 0px" });
    document.documentElement.classList.add("js");
    for (const part of document.querySelectorAll(".list tbody tr")) seen.observe(part);

    // The full-size picture in the theme that shows.
    for (const link of document.querySelectorAll(".larger")) link.onclick = () => { link.href = link.querySelector("img").currentSrc; };

    picture();
    machine();
    if (!still) zipper();

    // The seam between students and teachers closes while the page scrolls, then their two colours become one.
    function zipper() {
        document.documentElement.classList.add("zips");
        const both = document.querySelector(".both"), spread = document.querySelector(".spread"), one = document.querySelector(".one");
        const svg = document.querySelector(".zip"), [gap, left, right, pull] = svg.children;
        const narrow = matchMedia("(max-width: 1000px)"), MIDDLE = 60, TOOTH = 6, PITCH = 18;
        const clamp = (n) => Math.min(1, Math.max(0, n)), soft = (n) => clamp(n) ** 2 * (3 - 2 * clamp(n));
        let height = 0, now = null, frame = 0, before = 0;

        function draw([closed, merged]) {
            // Beside the columns there is room for 30 px on each side; a narrow page has a strip of its own.
            const slider = 16 + closed * (height - 62), wide = narrow.matches ? 46 : 30, reach = Math.min(240, height * .45);
            const l = [], r = [];
            for (let y = 0, side = 1; y < height; y += PITCH / 2, side = -side) {
                for (const at of [y + 1.5, Math.min(height, y + PITCH / 2 - 1.5)]) {
                    const open = wide * soft((at - slider) / reach) * soft((height - at) / reach);
                    l.push(`${(MIDDLE - open + side * TOOTH).toFixed(1)} ${at}`);
                    r.push(`${(MIDDLE + open + side * TOOTH).toFixed(1)} ${at}`);
                }
            }
            gap.setAttribute("d", `M0 0H120V${height}H0Z`);
            left.setAttribute("d", `M0 0H${MIDDLE}L${l.join("L")}L${MIDDLE} ${height}H0Z`);
            right.setAttribute("d", `M120 0H${MIDDLE}L${r.join("L")}L${MIDDLE} ${height}H120Z`);
            pull.setAttribute("transform", `translate(${MIDDLE} ${slider.toFixed(1)})`);
            one.style.opacity = merged.toFixed(3);
        }

        // Starts when the seam is low in the window. Ends when all of it is well in view and the two halves have been seen.
        function aim() {
            const top = svg.getBoundingClientRect().top, passed = .75 * innerHeight - top;
            const left = Math.max(top + height - .6 * innerHeight, spread.getBoundingClientRect().top + 40);
            return [clamp(passed / (passed + left)), clamp(.15 - left / (.3 * innerHeight))];
        }

        // Follows the scroll with a little delay, so that a mouse wheel does not make it jump.
        function follow(time) {
            const goal = aim(), pace = now ? 1 - Math.exp(-Math.max(0, time - before) / 90) : 1;
            before = time;
            now = goal.map((to, i) => !now || Math.abs(to - now[i]) < .001 ? to : now[i] + (to - now[i]) * pace);
            draw(now);
            frame = now.some((n, i) => n !== goal[i]) ? requestAnimationFrame(follow) : 0;
        }
        const wake = () => { if (!frame) { before = performance.now(); frame = requestAnimationFrame(follow); } };
        new ResizeObserver(() => {
            height = narrow.matches ? 280 : spread.offsetHeight;
            svg.style.height = `${height}px`;
            now = null;
            wake();
        }).observe(both);
        addEventListener("resize", () => { now = null; wake(); });
        addEventListener("scroll", wake, { passive: true });
    }

    // A letter zooms the picture to its part; the same letter or the picture itself zooms back.
    function picture() {
        const keys = [...$("key").children];
        const zoom = (key) => {
            const on = Boolean(key) && key.getAttribute("aria-pressed") !== "true";
            for (const other of keys) other.setAttribute("aria-pressed", String(on && other === key));
            const by = on ? (innerWidth < 700 ? 2.6 : 1.8) : 1;
            const [x, y] = on ? key.dataset.at.split(" ") : [0, 0];
            const shift = (at) => Math.min(0, Math.max(100 - 100 * by, 50 - by * at));
            $("picture").firstElementChild.style.transform = `translate(${shift(x)}%, ${shift(y)}%) scale(${by})`;
        };
        for (const key of keys) key.onclick = () => zoom(key);
        $("picture").onclick = ({ target }) => zoom(keys[[...$("picture").querySelectorAll("b")].indexOf(target)]);
    }

    function machine() {
        const rows = [...$("memory").tBodies[0].rows];
        const inputs = [$("a"), $("b")];
        const wires = Object.fromEntries([...document.querySelectorAll(".wire")].map((wire) => [wire.dataset.part, wire]));
        const shown = { pc: $("pc"), ins: $("ins"), acc: $("acc"), out: $("out"), sum: $("sum") };
        const LIT = {
            "pc->ab": "pc pc-ab ab-ram", "ins->ab": "ins ins-ab ab-ram", "ram->db": "ram-db", "db->ins": "db-ins ins", "ins->mc": "ins",
            "db->acc": "db-acc acc", "plus": "db-acc acc", "acc->db": "acc acc-db", "db->ram": "db-ram", "acc->out": "acc acc-out out", "pc++": "pc",
        };
        let m, moving = null, arrive = null, timer = 0, running = false, touched = false;

        const middle = (element) => {
            const box = element.getBoundingClientRect(), base = $("machine").getBoundingClientRect();
            return { x: box.left + box.width / 2 - base.left, y: box.top + box.height / 2 - base.top };
        };
        const cell = () => middle(rows[m.ab].cells[1]);
        const along = (bus, wire) => ({ x: middle(wires[wire]).x, y: middle($(bus)).y });
        const down = (from, wire) => ({ x: middle(wires[wire]).x, y: from.y });

        // The way of the word that moves, corner by corner. It rests on the bus until it is taken off.
        function way() {
            switch (m.last) {
                case "pc->ab": case "ins->ab": {
                    const from = middle(m.last === "pc->ab" ? shown.pc : shown.ins), wire = m.last === "pc->ab" ? "pc-ab" : "ins-ab";
                    return ["onaddress", two(m.ab), from, down(from, wire), along("address", wire), along("address", "ab-ram")];
                }
                case "ram->db": return ["ondata", three(m.db), cell(), down(cell(), "ram-db"), along("data", "ram-db"), along("data", m.todo[0] === "db->ins" ? "db-ins" : "db-acc")];
                case "acc->db": return ["ondata", three(m.db), middle(shown.acc), down(middle(shown.acc), "acc-db"), along("data", "acc-db"), along("data", "db-ram")];
                case "db->ins": return ["ondata", three(m.db), along("data", "db-ins"), middle(shown.ins)];
                case "db->acc": case "plus": return ["ondata", three(m.db), along("data", "db-acc"), down(middle(shown.acc), "db-acc"), middle(shown.acc)];
                case "db->ram": return ["ondata", three(m.db), along("data", "db-ram"), down(cell(), "db-ram"), cell()];
                case "acc->out": return ["ondata", three(m.acc), middle(shown.acc), { x: middle(shown.out).x, y: middle(shown.acc).y }];
            }
            return null;
        }

        // One path with round corners, so that the word does not stop at them.
        function path([first, ...points]) {
            const toward = (a, b) => {
                const far = Math.hypot(b.x - a.x, b.y - a.y) || 1, by = Math.min(18, far / 2) / far;
                return `${a.x + (b.x - a.x) * by} ${a.y + (b.y - a.y) * by}`;
            };
            return `M ${first.x} ${first.y}` + points.map((at, i) => {
                const before = points[i - 1] || first, after = points[i + 1];
                return after ? ` L ${toward(at, before)} Q ${at.x} ${at.y} ${toward(at, after)}` : ` L ${at.x} ${at.y}`;
            }).join("");
        }

        function move() {
            const route = way();
            if (!route) return null;
            const [id, text, ...points] = route, word = $(id), taken = /->(ins|acc|ram|out)|plus/.test(m.last);
            const far = points.slice(1).reduce((sum, at, i) => sum + Math.hypot(at.x - points[i].x, at.y - points[i].y), 0);
            word.textContent = text;
            word.style.offsetPath = `path("${path(points)}")`;
            const put = !taken && id === "ondata" || id === "onaddress";
            return word.animate([
                { offsetDistance: "0%", opacity: put ? 0 : 1, transform: put ? "scale(.6)" : "none" },
                { opacity: 1, transform: "none", offset: .15 },
                { opacity: 1, transform: "none", offset: .85 },
                { offsetDistance: "100%", opacity: taken ? 0 : 1, transform: taken ? "scale(.6)" : "none" },
            ], { duration: still ? 0 : 420 + far * .65, easing: EASE, fill: "forwards" });
        }

        function numbers() {
            const now = { pc: two(m.pc), ins: three(m.ins), acc: three(m.acc), out: m.out || "\u00a0", sum: three(m.mem[7]) };
            for (const [id, text] of Object.entries(now)) {
                if (shown[id].textContent === text) continue;
                shown[id].textContent = text;
                if (!still) shown[id].animate([{ transform: "translateY(.4em)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 320, easing: EASE });
            }
        }

        function show(said) {
            const lit = (LIT[m.last] || "").split(" ");
            for (const part of $("machine").querySelectorAll("[data-part]")) part.classList.toggle("lit", lit.includes(part.dataset.part));
            rows.forEach((row, i) => row.classList.toggle("lit", i === m.ab && /ram|->ab/.test(m.last)));
            const row = rows[m.at].getBoundingClientRect(), top = row.top - $("now").parentElement.getBoundingClientRect().top;
            Object.assign($("now").style, { height: `${row.height}px`, transform: `translateY(${top}px)`, opacity: m.halted ? 0 : 1 });
            $("said").setAttribute("aria-live", running ? "off" : "polite");
            $("said").textContent = said;
            $("step").disabled = $("run").disabled = m.halted;
            $("run").textContent = running ? "Pause" : "Run";
        }

        // Ends the move under way, so that a quick press of Step never waits.
        function settle() {
            if (!arrive) return;
            const end = arrive;
            arrive = null;
            if (moving) { moving.onfinish = null; moving.finish(); moving = null; }
            end();
        }
        function one() {
            clearTimeout(timer);
            settle();
            if (m.halted) return;
            const said = step(m);
            if (m.halted) running = false;
            show(said);
            moving = move();
            const quiet = moving ? 260 : 750;
            arrive = () => { numbers(); if (running) timer = setTimeout(one, quiet); };
            if (moving) moving.onfinish = settle; else settle();
        }
        function run(on) {
            running = on;
            clearTimeout(timer);
            if (on && !arrive) one(); else show($("said").textContent);
        }
        function reset() {
            running = false;
            clearTimeout(timer);
            settle();
            for (const id of ["onaddress", "ondata"]) for (const old of $(id).getAnimations()) old.cancel();
            m = start(...inputs.map(number));
            show("Change the numbers in cells 05 and 06 to add something else.");
            numbers();
        }
        const number = (input) => Math.min(499, Math.max(0, Math.trunc(Number(input.value)) || 0));

        $("step").onclick = () => { touched = true; running = false; one(); };
        $("run").onclick = () => { touched = true; run(!running); };
        $("reset").onclick = () => { touched = true; reset(); };
        for (const input of inputs) {
            input.onfocus = () => { touched = true; run(false); };
            input.onchange = () => { input.value = three(number(input)); reset(); };
        }
        // The places on the page have moved, so a word at rest would hang beside its bus.
        addEventListener("resize", () => { settle(); for (const id of ["onaddress", "ondata"]) for (const old of $(id).getAnimations()) old.cancel(); show($("said").textContent); });
        reset();

        // Runs once by itself while it is in view, until somebody takes over.
        if (!still) new IntersectionObserver(([entry]) => {
            if (touched || m.halted) return;
            if (!entry.isIntersecting) run(false); else { clearTimeout(timer); timer = setTimeout(() => { if (!touched) run(true); }, 1200); }
        }, { threshold: .6 }).observe($("machine"));
    }
}
