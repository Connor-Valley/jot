import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import Capture from "./Capture.vue";
import { restCursor } from "./cursor";
import { showColor } from "./items";
import "./theme.css";
import "./style.css";

const isCapture = getCurrentWindow().label === "capture";
document.documentElement.classList.toggle("capture", isCapture);
// The open profile's, until it has loaded.
if (!isCapture) showColor(localStorage.getItem("color") ?? "pink");
// Before the pages add their own focus listeners.
restCursor();
createApp(isCapture ? Capture : App).mount("#app");
