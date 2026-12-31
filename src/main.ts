import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import Capture from "./Capture.vue";
import "./theme.css";
import "./style.css";

const isCapture = getCurrentWindow().label === "capture";
document.documentElement.classList.toggle("capture", isCapture);
createApp(isCapture ? Capture : App).mount("#app");
