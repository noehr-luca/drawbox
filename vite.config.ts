import { readFileSync } from "node:fs";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const pkgVersion = (name: string) =>
  JSON.parse(readFileSync(new URL(`./node_modules/${name}/package.json`, import.meta.url), "utf8")).version as string;

const cargoLock = readFileSync(new URL("./Cargo.lock", import.meta.url), "utf8");
const crateVersion = (name: string) =>
  cargoLock.match(new RegExp(`name = "${name}"\\nversion = "([^"]+)"`))?.[1] ?? "?";

// Versions shown on the Settings › About page.
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { homepage: string };

const buildInfo = {
  homepage: pkg.homepage,
  excalidraw: pkgVersion("@excalidraw/excalidraw"),
  react: pkgVersion("react"),
  tauriApi: pkgVersion("@tauri-apps/api"),
  vite: pkgVersion("vite"),
  tauri: crateVersion("tauri"),
  rmcp: crateVersion("rmcp"),
};

// https://tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  define: {
    // Excalidraw reads this; keep it out of production builds.
    "process.env.IS_PREACT": JSON.stringify("false"),
    __BUILD_INFO__: JSON.stringify(buildInfo),
  },
  build: {
    target: "es2022",
    chunkSizeWarningLimit: 4000,
  },
});
