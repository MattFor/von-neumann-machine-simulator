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

start().catch((error) => {
    document.getElementById("message").textContent = `The simulator could not start. ${error}`;
});
