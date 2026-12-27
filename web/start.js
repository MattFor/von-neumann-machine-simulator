import start from "./simulator.js";

// These run and step the program. The browser would reload the page or go to full screen, which
// they still do while the message is there: the simulator is loading or could not start.
window.addEventListener("keydown", (event) => {
    if (document.getElementById("message")) {
        return;
    }

    // By its code, as the browser does: the key is another letter on a Cyrillic or Greek layout.
    const reset = (event.ctrlKey || event.metaKey) && !event.shiftKey && event.keyCode === 82;

    if (reset || ["F5", "F6", "F9", "F10", "F11"].includes(event.key) && !event.ctrlKey) {
        event.preventDefault();
    }
}, true);

const loading = document.getElementById("loading"), cells = document.getElementById("cells").children;
let arrived = 0, filled = 0, word = 0, before = performance.now();

// A cell for each percent of the download, at most all of them in half a second.
function fill(now) {
    if (!loading.isConnected) {
        return;
    }

    const goal = Math.min(arrived / loading.dataset.size, 1) * cells.length;
    // The time of a first frame can lie before the start of this script.
    const next = Math.min(goal, filled + Math.max(0, now - before) / 5);

    for (let i = Math.floor(filled); i < Math.floor(next); i++) {
        // What the memory shows is from the file itself.
        cells[i].textContent = String((word + i * 37) % 1000).padStart(3, "0");
        cells[i].className = "in";
    }
    filled = next;
    before = now;
    document.getElementById("percent").textContent = `${Math.floor(filled)}%`;

    if (filled < cells.length) {
        requestAnimationFrame(fill);
    }
}
requestAnimationFrame(fill);

loading.addEventListener("transitionend", (event) => {
    if (event.target === loading) {
        loading.remove();
    }
});

// The size in the page is that of the unpacked file, and so are the bytes counted here.
async function count(reader) {
    for (let part = await reader.read(); !part.done; part = await reader.read()) {
        arrived += part.value.length;
        word = part.value[0] * 256 + part.value.at(-1);
    }
}

async function download() {
    const response = await fetch(new URL("simulator_bg.wasm", import.meta.url));

    if (!response.ok) {
        throw new Error(`The download failed: ${response.status}.`);
    }

    // A copy: from the response itself a browser keeps the compiled simulator for the next visit.
    count(response.clone().body.getReader()).catch(() => {});

    return response;
}

start({ module_or_path: download() }).catch((error) => {
    document.getElementById("message").textContent = `The simulator could not start. ${error}`;
});
