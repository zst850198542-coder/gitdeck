import { auxiliaryWindow } from "./platform/auxWindow";
import { initWebRuntime } from "./platform/webBridge";
import { installCommonWindowBoot } from "./windowBoot";

await initWebRuntime();
await installCommonWindowBoot();

// Auxiliary windows (`settings-<parent>`, `comparison-<parent>-<n>`, `diff-<parent>-<n>`,
// `clone-<parent>`) load only their own module graph.
const aux = auxiliaryWindow();

if (aux) {
  const { bootAuxiliaryWindow } = await import("./auxiliaryBoot");
  await bootAuxiliaryWindow(aux);
} else {
  const { bootGitWindow } = await import("./git-app/boot");
  await bootGitWindow();
}
