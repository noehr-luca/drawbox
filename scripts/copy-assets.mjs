// Copies Excalidraw's fonts into public/ so they are served locally
// (window.EXCALIDRAW_ASSET_PATH = "/"). Without this Excalidraw would fetch
// them from a CDN at runtime.
import { cpSync, existsSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "node_modules/@excalidraw/excalidraw/dist/prod/fonts");
const dst = join(root, "public/fonts");
if (!existsSync(src)) {
  console.error(`Excalidraw fonts not found at ${src}; run npm install`);
  process.exit(1);
}
rmSync(dst, { recursive: true, force: true });
cpSync(src, dst, { recursive: true });
console.log("copied Excalidraw fonts to public/fonts");
