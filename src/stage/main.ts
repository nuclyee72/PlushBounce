import { api, imageUrl, onAudioFrame, onConfigChanged, onCursor, onRuntimeChanged, onTyping } from "../shared/api";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StageRenderer } from "./renderer";

async function main() {
  const canvas = document.getElementById("stage") as HTMLCanvasElement;
  const [cfg, dir, runtime] = await Promise.all([api.getConfig(), api.imagesDir(), api.getRuntime()]);

  const renderer = new StageRenderer(canvas, {
    imageUrl: (file) => imageUrl(dir, file),
    onEdit: (c) => void api.setConfig(c),
  });
  renderer.setConfig(cfg);
  renderer.setEditing(runtime.editMode);

  await onAudioFrame((f) => renderer.onFrame(f));
  const self = getCurrentWindow().label;
  await onConfigChanged((c) => {
    if (c.origin !== self) renderer.setConfig(c.config);
  });
  await onRuntimeChanged((r) => renderer.setEditing(r.editMode));
  await onCursor((p) => renderer.setMouse(p));
  await onTyping((r) => renderer.setTyping(r));

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") void api.setEditMode(false);
    // 화면 편집 중의 되돌리기 / 다시 하기 (조작 창과 같은 기록).
    if ((e.ctrlKey || e.metaKey) && !e.altKey) {
      const k = e.key.toLowerCase();
      if (k === "z" && !e.shiftKey) void api.undo();
      else if ((k === "z" && e.shiftKey) || k === "y") void api.redo();
    }
  });
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

void main();
