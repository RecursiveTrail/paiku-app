import { describe, expect, it } from "vitest";
import {
  DEFAULT_THEME_PRESET_ID,
  THEME_PRESETS,
  editorCssVars,
  getThemePreset,
  workbenchCssVars,
} from "./themePresets";

describe("themePresets", () => {
  it("includes the VS Code–inspired catalog with Paiku Soft default", () => {
    const ids = THEME_PRESETS.map((p) => p.id);
    expect(ids).toEqual([
      "paiku-soft",
      "light-plus",
      "quiet-light",
      "dark-plus",
      "solarized-dark",
      "monokai",
    ]);
    expect(DEFAULT_THEME_PRESET_ID).toBe("paiku-soft");
    expect(getThemePreset("default")?.id).toBe("paiku-soft");
  });

  it("maps workbench and editor tokens to CSS vars", () => {
    const soft = getThemePreset("paiku-soft")!;
    const wb = workbenchCssVars(soft.workbench);
    expect(wb["--canvas"]).toBe("#FDF8F8");
    expect(wb["--surface"]).toBe("#F1EDEC");
    expect(wb["--surface-low"]).toBe("#F7F3F2");
    expect(wb["--primary"]).toBe("#0051D5");
    expect(wb["color-scheme"]).toBe("light");
    const ed = editorCssVars(soft.editor);
    expect(ed["--editor-bg"]).toBe("#FFFFFF");
    expect(ed["--editor-fg"]).toBe("#1C1B1B");
    expect(soft.terminal).toMatchObject({
      foreground: "#1C1B1B",
      background: "#FFFFFF",
      cursor: "#0051D5",
    });
    expect(getThemePreset("light-plus")!.workbench.canvas).toBe("#f3f3f3");
    expect(getThemePreset("dark-plus")!.terminal.background).toBe("#1e1e1e");
    expect(getThemePreset("monokai")!.terminal.background).toBe("#272822");
  });

  it("dark-plus is a dark color-scheme", () => {
    expect(getThemePreset("dark-plus")!.workbench.colorScheme).toBe("dark");
  });
});
