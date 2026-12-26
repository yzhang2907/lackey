import { onMount } from "svelte";
import { api, type WindowInfo } from "./tauri";

/** The open windows, read once when the calling component mounts. */
export function openWindows() {
  let list = $state<WindowInfo[]>([]);
  let error = $state("");
  onMount(async () => {
    try {
      const r = await api.listWindows();
      list = r.windows;
      error = r.error ?? "";
    } catch (e) {
      error = String(e);
    }
  });
  return {
    get list() {
      return list;
    },
    get error() {
      return error;
    },
  };
}

/** A window's title, else its class, cut to the length Rust accepts. */
export const windowName = (w: WindowInfo, max: number) =>
  [...(w.title || w.class)].slice(0, max).join("");
