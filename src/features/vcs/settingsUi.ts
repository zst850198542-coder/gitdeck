/** Writing Version Control settings in place (tool window menus), as the Settings page would. */
import type { SettingsScope } from "@/bindings";
import { updateSetting } from "@/platform/settingsPatch";
import { useProject } from "@/platform/project";

/**
 * Writes one setting, defaulting to the open project's settings when available,
 * and rejects if persisting fails.
 */
export async function saveVcsSettingOrThrow(
  key: string,
  value: unknown,
  _scope: SettingsScope = useProject.getState().project ? "project" : "global",
) {
  const settings = await updateSetting(key, value);
  useProject.setState({ settings });
}

/**
 * Writes one setting, defaulting to the open project's settings when available.
 * A failure keeps the previous value.
 */
export async function saveVcsSetting(
  key: string,
  value: unknown,
  scope: SettingsScope = useProject.getState().project ? "project" : "global",
) {
  await saveVcsSettingOrThrow(key, value, scope).catch(() => null);
}
