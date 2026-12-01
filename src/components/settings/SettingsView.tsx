// Settings, shown as a tab in the main content area.
import { About } from "./About";
import { Appearance } from "./Appearance";
import { ShortcutsPanel } from "./ShortcutsPanel";
import { Icon } from "../icons";

export type SettingsSection = "appearance" | "shortcuts" | "about";

const SECTIONS: { id: SettingsSection; label: string; icon: typeof Icon.Palette }[] = [
  { id: "appearance", label: "Appearance", icon: Icon.Palette },
  { id: "shortcuts", label: "Shortcuts", icon: Icon.Keyboard },
  { id: "about", label: "About", icon: Icon.Info },
];

type Props = { active: boolean; section: SettingsSection; onSection: (s: SettingsSection) => void };

export function SettingsView({ active, section, onSection }: Props) {
  return (
    <div className="settings" style={{ display: active ? undefined : "none" }}>
      <nav className="settings-nav" aria-label="Settings sections">
        <div className="settings-nav-title">Settings</div>
        {SECTIONS.map((s) => (
          <button
            key={s.id}
            className={`settings-nav-item ${section === s.id ? "active" : ""}`}
            aria-current={section === s.id ? "page" : undefined}
            onClick={() => onSection(s.id)}
          >
            <s.icon width={16} height={16} />
            {s.label}
          </button>
        ))}
      </nav>
      <div className="settings-content" key={section}>
        {section === "appearance" && <Appearance />}
        {section === "shortcuts" && <ShortcutsPanel />}
        {section === "about" && <About />}
      </div>
    </div>
  );
}
