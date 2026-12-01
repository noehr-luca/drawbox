// The app must work without a network: the webview may only load its own
// bundle, data:/blob: URLs and Tauri IPC. This guards the CSP against
// accidental loosening.
import { describe, expect, it } from "vitest";
import conf from "../../src-tauri/tauri.conf.json";
import boot from "../boot.ts?raw";

const csp: Record<string, string> = conf.app.security.csp;

describe("content security policy", () => {
  it("allows no remote origins", () => {
    for (const [directive, value] of Object.entries(csp)) {
      const remote = value
        .split(/\s+/)
        .filter((src) => /^(https?:|wss?:|\*)/.test(src) && src !== "http://ipc.localhost");
      expect(remote, directive).toEqual([]);
    }
  });

  it("blocks frames, plugins and inline scripts", () => {
    expect(csp["frame-src"]).toBe("'none'");
    expect(csp["object-src"]).toBe("'none'");
    const scriptSrc = csp["script-src"].split(/\s+/);
    expect(scriptSrc).not.toContain("'unsafe-inline'");
    expect(scriptSrc).not.toContain("'unsafe-eval'");
    expect(csp["default-src"]).toBeDefined();
  });

  it("serves Excalidraw's fonts from the app itself", () => {
    expect(boot).toMatch(/EXCALIDRAW_ASSET_PATH = "\/"/);
  });
});
