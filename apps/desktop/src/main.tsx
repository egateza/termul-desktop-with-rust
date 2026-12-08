import { createRoot } from "react-dom/client";
import { App } from "./App";
import { disableBrowserShortcuts } from "./browser";
import { allowXtermStyles } from "./csp";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-700.css";
import "@xterm/xterm/css/xterm.css";
import "./styles.css";

allowXtermStyles();
disableBrowserShortcuts();

const root = document.getElementById("root");
if (!root) {
  throw new Error("Elemen #root tidak ditemukan");
}

createRoot(root).render(<App />);
