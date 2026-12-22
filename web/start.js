import start from "./simulator.js";

// These run and step the program. The browser would reload the page or go to full screen.
window.addEventListener("keydown", (event) => {
    const reset = (event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === "r";

    if (reset || ["F5", "F6", "F9", "F10", "F11"].includes(event.key) && !event.ctrlKey) {
        event.preventDefault();
    }
}, true);

start().catch((error) => {
    document.getElementById("message").textContent = `The simulator could not start. ${error}`;
});
