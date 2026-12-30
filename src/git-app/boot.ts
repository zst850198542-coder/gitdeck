/**
 * Lightweight boot sequence for standalone OpenIDEA Git mode.
 * Activates only VCS, CodeMirror diff/editor core, viewers (image diff),
 * project trust, settings, and minimal window shell hooks.
 */
import { setLocale } from "@/platform/i18n";
import { isTauri } from "@/platform/ipc";
import { installKeyboardDispatcher } from "@/platform/keymap";
import { loadSettings, useProject } from "@/platform/project";
import { releaseStartupSplash } from "@/platform/startupSplash";
import { mountWindowRoot } from "@/windowBoot";
import { activateWorkbench } from "@/workbench/activate";
import { GitAppShell } from "./GitAppShell";

export async function bootGitWindow(): Promise<void> {
  if (isTauri()) {
    try {
      if (!useProject.getState().settings) await loadSettings();
      await setLocale(useProject.getState().settings?.appearance?.locale);
    } catch (error) {
      console.warn("cannot load startup settings", error);
    }
  }

  activateWorkbench();

  // 按依赖顺序仅激活 Git 必需的模块，跳过 LSP / DAP / Terminal / DB / HTTP / Agents 等重型 feature。
  const [trustMod, editorMod, viewersMod, vcsMod, settingsMod, appLocale, appAppearance, appTitle, appCloseGuard] =
    await Promise.all([
      import("@/features/project-trust"),
      import("@/editor/core"),
      import("@/features/viewers"),
      import("@/features/vcs"),
      import("@/features/settings"),
      import("@/features/app/locale"),
      import("@/features/app/appearance"),
      import("@/features/app/title"),
      import("@/features/app/closeGuard"),
    ]);

  const safeActivate = (name: string, fn: () => unknown) => {
    try {
      fn();
    } catch (e) {
      console.error(`openidea-git: failed to activate ${name}`, e);
    }
  };

  safeActivate("locale", () => appLocale.installLocaleSync());
  safeActivate("appearance", () => appAppearance.installAppearanceSync());
  safeActivate("project-trust", () => trustMod.activate());
  safeActivate("editor-core", () => editorMod.activate());
  safeActivate("viewers", () => viewersMod.activate());
  safeActivate("vcs", () => vcsMod.activate());
  safeActivate("settings", () => settingsMod.activate());
  safeActivate("window-title", () => appTitle.installWindowTitle());
  safeActivate("close-guard", () => appCloseGuard.installCloseGuard());

  installKeyboardDispatcher();
  releaseStartupSplash();

  mountWindowRoot(GitAppShell, { prefetchLazy: false });
}
