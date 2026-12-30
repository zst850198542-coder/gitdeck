/// <reference types="vitest/config" />
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import process from "node:process";
import { asciiSourcePlugin } from "./scripts/ascii-source.ts";
import { linkedSourceMapsPlugin } from "./scripts/linked-source-maps.ts";

/**
 * Splits the icon SVG strings into a small core set used by the first frame and the rest,
 * loaded after start-up. Bundling all ~1300 SVGs into the entry eagerly costs every window
 * parsing ~1.5 MB of scripts before it can paint.
 */
function iconsPlugin(eager: boolean): Plugin {
  const root = fileURLToPath(new URL("./src/ui", import.meta.url));
  const walk = (dir: string, out: string[] = []): string[] => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(file, out);
      else if (entry.name.endsWith(".svg")) out.push(file);
    }
    return out;
  };
  const directories = ["expui", "openidea"];
  const core = [
    "expui/nodes/",
    "expui/toolwindows/",
    "expui/general/",
    "openidea/nodes/",
    "openidea/toolwindows/",
    "openidea/general/",
    "openidea/projects/",
  ];
  const coreFiles = new Set(["expui/fileTypes/text.svg", "expui/fileTypes/unknown.svg"]);
  return {
    name: "openidea:icons",
    resolveId(id) {
      return id === "virtual:icons-core" || id.startsWith("virtual:icons-rest") ? `\0${id}` : null;
    },
    load(id) {
      const REST = "\0virtual:icons-rest";
      if (id !== "\0virtual:icons-core" && !id.startsWith(REST)) return null;
      // In core mode every icon is synchronous (tests, dev); in production the rest load by folder.
      const inCore = (rel: string) => eager || core.some((prefix) => rel.startsWith(prefix)) || coreFiles.has(rel);
      const all = directories
        .flatMap((directory) => walk(path.join(root, directory)))
        .map((file) => path.relative(root, file).split(path.sep).join("/"));
      const folderOf = (rel: string) => rel.slice(0, rel.lastIndexOf("/"));
      if (id === REST) {
        const folders = [...new Set(all.filter((rel) => !inCore(rel)).map(folderOf))].sort();
        const entries = folders.map(
          (folder) => `${JSON.stringify(folder)}: () => import(${JSON.stringify(`virtual:icons-rest/${folder}`)})`,
        );
        return `export default { ${entries.join(", ")} };`;
      }
      const folder = id.startsWith(`${REST}/`) ? id.slice(REST.length + 1) : null;
      const icons: Record<string, string> = {};
      for (const rel of all) {
        if (folder === null ? inCore(rel) : !inCore(rel) && folderOf(rel) === folder)
          icons[`./${rel}`] = readFileSync(path.join(root, rel), "utf8");
      }
      return `export default ${JSON.stringify(icons)};`;
    },
  };
}

const host = process.env.TAURI_DEV_HOST;
const webServer = process.env.OPENIDEA_WEB_SERVER;

export default defineConfig(({ mode }) => ({
  // Relative asset URLs keep both desktop bundles and reverse-proxied web deployments subpath-agnostic.
  base: "./",
  // WebKit needs the phone viewport before it paints the splash or measures the safe areas.
  define: {
    "import.meta.env.VITE_VIEWPORT": JSON.stringify(
      process.env.VITE_OPENIDEA_PHONE
        ? "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover"
        : "width=device-width, initial-scale=1.0",
    ),
  },
  plugins: [
    iconsPlugin(mode !== "production" && mode !== "perf"),
    react(),
    asciiSourcePlugin(),
    linkedSourceMapsPlugin(),
  ],
  resolve: {
    alias: [
      { find: "@", replacement: fileURLToPath(new URL("./src", import.meta.url)) },
      // `invoke` with remote-development routing (src/platform/tauriCore.ts).
      {
        find: /^@tauri-apps\/api\/core$/,
        replacement: fileURLToPath(new URL("./src/platform/tauriCore.ts", import.meta.url)),
      },
    ],
  },
  // Tauri: keep Rust errors visible, fixed port, don't watch the backend.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host } : undefined,
    ...(webServer
      ? {
          proxy: {
            "/api": {
              target: webServer,
              ws: true,
            },
          },
        }
      : {}),
    watch: {
      ignored: [
        "**/src-tauri/**",
        "**/crates/**",
        "**/target/**",
        // The packages' sources and builds (not `src/features/plugins`).
        `${fileURLToPath(new URL("./plugins", import.meta.url))}/**`,
      ],
    },
  },
  // The app's own entry only: plugins' web pages (`plugins/**/web-src`) are
  // separate projects with their own dependencies, never part of this bundle.
  optimizeDeps: {
    entries: ["index.html"],
  },
  build: {
    target: "safari15.4",
    // Preloading adds a `<link>` for every chunk a dynamic import needs, about 800 while the
    // features start. The files are local, so it saves nothing. Styles still load with their chunk.
    modulePreload: false,
    // No source maps in the shipped bundle: Tauri embeds every file in `dist/`,
    // and the maps added ~17 MB (brotli-compressed) to the app for no runtime benefit.
    sourcemap: false,
  },
  test: {
    pool: "threads",
    // Loaded CI runners occasionally push an unchanged test past the 5 s default (issue #11780).
    testTimeout: 15_000,
    environment: "jsdom",
    globals: false,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}", "perf/**/*.test.ts", "scripts/**/*.test.ts"],
  },
}));
