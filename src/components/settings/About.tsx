import { useEffect, useState } from "react";
import { getName, getVersion } from "@tauri-apps/api/app";
import { appConfigDir, appDataDir } from "@tauri-apps/api/path";
import { Icon } from "../icons";

const TECH: { name: string; version: string; role: string; href: string }[] = [
  { name: "Excalidraw", version: __BUILD_INFO__.excalidraw, role: "Drawing editor", href: "https://github.com/excalidraw/excalidraw" },
  { name: "Tauri", version: __BUILD_INFO__.tauri, role: "Desktop shell (Rust + system webview)", href: "https://tauri.app" },
  { name: "React", version: __BUILD_INFO__.react, role: "Interface", href: "https://react.dev" },
  { name: "Vite", version: __BUILD_INFO__.vite, role: "Frontend build", href: "https://vite.dev" },
  { name: "rmcp", version: __BUILD_INFO__.rmcp, role: "Model Context Protocol server SDK", href: "https://github.com/modelcontextprotocol/rust-sdk" },
];

export function About() {
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [dirs, setDirs] = useState<{ config: string; data: string } | null>(null);

  useEffect(() => {
    void Promise.all([getName(), getVersion(), appConfigDir(), appDataDir()]).then(([n, v, config, data]) => {
      setName(n);
      setVersion(v);
      setDirs({ config, data });
    });
  }, []);

  return (
    <div className="settings-section about">
      <div className="about-hero">
        <img src="/app-icon.svg" alt="" width={72} height={72} />
        <div>
          <h1>{name || " "}</h1>
          <p className="about-version">Version {version}</p>
          <p>A local-first workspace for Excalidraw drawings, with an MCP server so AI agents can work on the same files.</p>
        </div>
      </div>

      <section className="settings-group">
        <h2>Built with</h2>
        <div className="about-table">
          {TECH.map((t) => (
            <a key={t.name} className="about-row" href={t.href}>
              <span className="about-name">{t.name}</span>
              <span className="about-role">{t.role}</span>
              <span className="about-ver">{t.version}</span>
              <Icon.External width={13} height={13} />
            </a>
          ))}
        </div>
      </section>

      <section className="settings-group">
        <h2>Excalidraw</h2>
        <p className="about-text">
          The drawing editor is the unmodified <strong>@excalidraw/excalidraw</strong> package by the Excalidraw team and
          contributors, used under the MIT License. Drawings are standard <code>.excalidraw</code> files that open on{" "}
          <a href="https://excalidraw.com">excalidraw.com</a>. Excalidraw’s hand-drawn fonts (Excalifont, Virgil and
          others) are bundled with the app and carry their own open licenses, mostly the SIL Open Font License 1.1.
        </p>
      </section>

      <section className="settings-group">
        <h2>Licenses</h2>
        <ul className="about-list">
          <li>
            <strong>{name || "This app"}</strong> — MIT License
          </li>
          <li>
            <strong>Excalidraw</strong> — MIT License, © Excalidraw
          </li>
          <li>
            <strong>Tauri</strong> — Apache-2.0 or MIT
          </li>
          <li>
            <strong>React</strong> — MIT License, © Meta Platforms, Inc.
          </li>
          <li>
            <strong>rmcp</strong> (MCP Rust SDK) — Apache-2.0
          </li>
          <li>
            <strong>Bundled fonts</strong> — SIL Open Font License 1.1 and MIT, see the Excalidraw repository
          </li>
          <li>
            Full list: <code>THIRD_PARTY_NOTICES.md</code> in the{" "}
            <a href={__BUILD_INFO__.homepage}>source repository</a>
          </li>
        </ul>
      </section>

      <section className="settings-group">
        <h2>Project</h2>
        <div className="about-kv">
          <span>Repository</span>
          <a href={__BUILD_INFO__.homepage}>{__BUILD_INFO__.homepage.replace(/^https:\/\//, "")}</a>
          <span>Report a problem</span>
          <a href={`${__BUILD_INFO__.homepage}/issues`}>GitHub issues</a>
          {dirs && (
            <>
              <span>Settings</span>
              <code>{dirs.config}</code>
              <span>App data</span>
              <code>{dirs.data}</code>
            </>
          )}
        </div>
      </section>
    </div>
  );
}
