// boot must be the first import: it sets Excalidraw's asset path and
// installs the file-dialog bridge before Excalidraw's modules load.
import "./boot";
import "@excalidraw/excalidraw/index.css";
import "./styles.css";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { loadPrefs, PrefsProvider } from "./prefs";
import { applyTheme } from "./theme";

// Load preferences before the first render so the saved theme is in place
// immediately (no flash of the default theme).
void loadPrefs().then((prefs) => {
  applyTheme(prefs.theme.colors);
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <PrefsProvider initial={prefs}>
        <App />
      </PrefsProvider>
    </React.StrictMode>,
  );
});
