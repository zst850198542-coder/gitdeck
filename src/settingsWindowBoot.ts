import type { ComponentType } from "react";
import { installLocaleSync } from "./features/app/locale";
import { activate as projectTrust } from "./features/project-trust";
import { activateSettingsWindow } from "./features/settings/settingsWindow";
import { SettingsWindow } from "./features/settings/window/SettingsWindow";
import { activateSettingsPages as vcsPages } from "./features/vcs/settingsPages";
import { activateList } from "./windowBoot";

/**
 * Native Settings window of project window `parent`: only the Git & core settings pages.
 */
export function bootSettingsWindow(parent: string): ComponentType {
  activateList("settings pages", [
    ["project-trust", projectTrust],
    ["locale", installLocaleSync],
    ["settings", () => activateSettingsWindow(parent)],
    ["vcs", vcsPages],
  ]);
  return SettingsWindow;
}
