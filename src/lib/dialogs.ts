/**
 * Safe Tauri v2 dialog helpers (gracefully no-op outside the desktop shell).
 */
import { open, save } from "@tauri-apps/plugin-dialog";
import { isTauriEnvironment } from "./ipc.ts";

export async function pickApkFile(): Promise<string | null> {
  if (!isTauriEnvironment()) return null;
  const result = await open({
    title: "Select APK Package",
    multiple: false,
    directory: false,
    filters: [{ name: "Android Package", extensions: ["apk"] }],
  });
  return typeof result === "string" ? result : null;
}

export async function pickImageFile(): Promise<string | null> {
  if (!isTauriEnvironment()) return null;
  const result = await open({
    title: "Select Wallpaper or Screensaver Image",
    multiple: false,
    directory: false,
    filters: [
      { name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] },
    ],
  });
  return typeof result === "string" ? result : null;
}

export async function pickDiagnosticSavePath(): Promise<string | null> {
  if (!isTauriEnvironment()) return null;
  const dateTag = new Date().toISOString().slice(0, 10);
  const result = await save({
    title: "Export Diagnostic Report",
    defaultPath: `tv-studio-diagnostics-${dateTag}.json`,
    filters: [{ name: "JSON Report", extensions: ["json"] }],
  });
  return typeof result === "string" ? result : null;
}
