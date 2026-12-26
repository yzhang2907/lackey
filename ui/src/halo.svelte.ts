import { mount } from "svelte";
import HaloWheel from "./components/HaloWheel.svelte";
import { reloadLang } from "./lib/i18n";
import { subscribe, type UiEvent } from "./lib/tauri";
import type { Halo } from "./model/keymap";

// Wheel window: state comes only from runtime events; without a halo nothing is drawn (the window is transparent).
const state = $state({ halo: null as Halo | null, selected: 0, size: 360 });
mount(HaloWheel, { target: document.body, props: state });
subscribe((e: UiEvent) => {
  if (e.kind === "haloShow") {
    reloadLang();
    state.halo = e.halo;
    state.selected = e.selected;
    state.size = e.size ?? 360;
  } else if (e.kind === "haloSelect") state.selected = e.selected;
  else if (e.kind === "haloHide") state.halo = null;
});
