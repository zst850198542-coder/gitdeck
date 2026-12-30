/**
 * Lightweight non-text viewers for GitDeck: images, media, binary/hex files, and SVG preview.
 * Heavy Markdown/MDX/MathJax/Mermaid rich editors are intentionally excluded to keep the bundle small.
 */
import { registerActions, type Action } from "@/platform/actions";
import { call, commands, isErrorKind } from "@/platform/ipc";
import { openWithSystemApp } from "@/platform/fileManager";
import { onFileTypesChange } from "@/platform/fileTypes";
import { basename, useProject } from "@/platform/project";
import { fileIconName, lazyComponent } from "@/ui";
import {
  defaultTextEditorWrapperFor,
  editorService,
  registerEditorKind,
  registerExternalFileOpenHandler,
  registerFileEditorProvider,
  registerTextEditorWrapper,
  useTextEditorWrappers,
  type EditorInput,
} from "@/workbench/contributions";
import {
  BINARY_KIND,
  IMAGE_KIND,
  MEDIA_KIND,
  associatedApplication,
  binaryInput,
  imageInput,
  mediaInput,
  isImagePath,
  isSvgPath,
  wantsHexView,
} from "./fileKinds";
import { ImageViewer, toggleChessboard, toggleGrid, useImageViewers } from "./ImageViewer";
import { HexViewer } from "./HexViewer";
import { MediaViewer } from "./MediaViewer";
import { isMediaPath, MAX_MEDIA_SIZE } from "./previewMedia";
import { registerSvgLiveSource } from "./svg/live";
import { SvgLayoutActions, svgModes } from "./svg/SvgEditor";

const titleOf = (input: EditorInput) => basename(input.path ?? input.key);
const iconOf = (input: EditorInput) => fileIconName(titleOf(input));

const isPoint = (arg: unknown): arg is { x: number; y: number } =>
  typeof arg === "object" &&
  arg !== null &&
  typeof (arg as { x?: unknown }).x === "number" &&
  typeof (arg as { y?: unknown }).y === "number";

function imageActions(): Action[] {
  const image = (id: string, title: string, run: (arg: unknown) => void, extra: Partial<Action> = {}): Action => ({
    id,
    title,
    category: "Image",
    when: "imageViewerActive",
    keyWhen: "imageViewerFocus",
    run: ({ arg }) => run(arg),
    ...extra,
  });
  const active = () => useImageViewers.getState().active;
  return [
    image("image.zoomIn", "Zoom In", () => active()?.zoom(1), { icon: "zoom-in" }),
    image("image.zoomOut", "Zoom Out", () => active()?.zoom(-1), { icon: "zoom-out" }),
    image("image.actualSize", "Actual Size", () => active()?.actualSize(), { icon: "actual-size" }),
    image("image.fitToWindow", "Fit Zoom to Window", () => active()?.fit(), { icon: "maximize" }),
    image("image.copyImage", "Copy Image", () => active()?.copyImage(), { icon: "copy" }),
    image("image.showColorPicker", "Show Color Picker", (arg) => active()?.showColorPicker(isPoint(arg) ? arg : undefined), {
      icon: "eyedropper",
      keywords: ["color", "colour", "pixel", "eyedropper"],
    }),
    image("image.toggleChessboard", "Show Chessboard", toggleChessboard, {
      icon: "chessboard",
      keywords: ["transparency", "background"],
      toggled: () => useImageViewers.getState().chessboard,
    }),
    image("image.toggleGrid", "Show Grid", toggleGrid, {
      icon: "grid",
      keywords: ["pixel", "pixels", "lines"],
      toggled: () => useImageViewers.getState().grid,
    }),
  ];
}

export function activate(): () => void {
  const disposers = [
    onFileTypesChange(() =>
      useTextEditorWrappers.setState((w) => ({
        wrappers: new Map(w.wrappers),
      })),
    ),
    registerExternalFileOpenHandler({
      id: "viewers.associatedApps",
      order: 1,
      matches: (path) =>
        associatedApplication(path, useProject.getState().settings?.files?.associatedApplications ?? []),
      open: openWithSystemApp,
    }),
    registerEditorKind({ kind: IMAGE_KIND, restorable: true, component: ImageViewer, title: titleOf, icon: iconOf }),
    registerEditorKind({ kind: BINARY_KIND, restorable: true, component: HexViewer, title: titleOf, icon: iconOf }),
    registerEditorKind({ kind: MEDIA_KIND, restorable: true, component: MediaViewer, title: titleOf, icon: iconOf }),
    registerFileEditorProvider({
      id: "viewers.image",
      order: 10,
      matches: (path) =>
        isImagePath(path) && !defaultTextEditorWrapperFor(useTextEditorWrappers.getState().wrappers, path),
      resolve: imageInput,
    }),
    registerFileEditorProvider({
      id: "viewers.media",
      order: 20,
      matches: isMediaPath,
      resolve: async (path, ctx) => {
        const { size } = await ctx.probe();
        return size <= MAX_MEDIA_SIZE ? mediaInput(path, size) : null;
      },
    }),
    registerFileEditorProvider({
      id: "viewers.hex",
      order: 50,
      resolve: async (path, ctx) => {
        const found = await ctx.probe().catch((e: unknown) => {
          if (isErrorKind(e, "notFound")) return null;
          throw e;
        });
        return found && wantsHexView(found) ? binaryInput(path, found) : null;
      },
    }),
    registerTextEditorWrapper({
      id: "viewers.svg",
      title: "SVG image",
      fallback: true,
      matches: isSvgPath,
      component: lazyComponent(() => import("./svg/SvgEditor").then((m) => m.SvgEditor)),
      tabActions: SvgLayoutActions,
      useSourceHidden: svgModes.useSourceHidden,
    }),
    registerSvgLiveSource(),
    registerActions([
      ...imageActions(),
      {
        id: "viewers.openInHex",
        title: "Open in Hex View",
        category: "View",
        hidden: true,
        run: async ({ arg }) => {
          const target =
            typeof arg === "string"
              ? { path: arg }
              : typeof arg === "object" && arg !== null && typeof (arg as { path?: unknown }).path === "string"
                ? (arg as { path: string; size?: number; binary?: boolean })
                : null;
          if (!target) return;
          const probe =
            typeof target.size === "number" && typeof target.binary === "boolean"
              ? { size: target.size, binary: target.binary, tooLarge: true }
              : await call(commands.fsProbe(target.path));
          await editorService().openInput(binaryInput(target.path, probe));
        },
      },
    ]),
  ];
  return () => disposers.reverse().forEach((d) => d());
}
