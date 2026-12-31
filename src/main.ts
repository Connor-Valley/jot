import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import Capture from "./Capture.vue";
import { restCursor } from "./cursor";
import "./theme.css";
import "./style.css";

const isCapture = getCurrentWindow().label === "capture";
document.documentElement.classList.toggle("capture", isCapture);
// Before the pages add their own focus listeners.
restCursor();
createApp(isCapture ? Capture : App).mount("#app");
