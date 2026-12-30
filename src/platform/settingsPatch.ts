import type { Settings } from "@/bindings";
import { call, commands } from "./ipc";

const FORBIDDEN_KEYS = new Set(["__proto__", "constructor", "prototype"]);

/**
 * Patches a single dot-separated setting key against the current global Settings
 * object and persists it via `commands.settingsSet(next)`.
 */
export async function updateSetting(key: string, value: unknown): Promise<Settings> {
  const current = await call(commands.settingsGetGlobal());
  const next = structuredClone(current) as Record<string, unknown>;
  const parts = key.split(".").filter(Boolean);
  if (!parts.length) throw new Error(`Invalid setting key: ${key}`);
  let cursor: Record<string, unknown> = next;
  for (let i = 0; i < parts.length - 1; i++) {
    const part = parts[i]!;
    if (FORBIDDEN_KEYS.has(part)) throw new Error(`Invalid setting key segment: ${part}`);
    const existing = cursor[part];
    if (typeof existing === "object" && existing !== null && !Array.isArray(existing)) {
      cursor = existing as Record<string, unknown>;
    } else {
      const child: Record<string, unknown> = {};
      cursor[part] = child;
      cursor = child;
    }
  }
  const leaf = parts[parts.length - 1]!;
  if (FORBIDDEN_KEYS.has(leaf)) throw new Error(`Invalid setting key segment: ${leaf}`);
  cursor[leaf] = value;
  await call(commands.settingsSet(next as unknown as Settings));
  return next as unknown as Settings;
}
