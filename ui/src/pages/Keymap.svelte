<script lang="ts">
  import AppEditor from "../components/AppEditor.svelte";
  import DevicePage from "../components/DevicePage.svelte";
  import GestureCard from "../components/GestureCard.svelte";
  import Palette from "../components/Palette.svelte";
  import { assignAction, libraryItems, select, type Draft } from "../model/draft";
  import type { Gesture } from "../model/keymap";

  let {
    draft = $bindable(),
    activeLayers = [],
    onEditHalo,
    onEditMacro,
  }: {
    draft: Draft;
    activeLayers?: number[];
    onEditHalo?: (id: string | null) => void;
    onEditMacro?: (id: string | null) => void;
  } = $props();
  // The app editor is a dialog on this page; a newly created app is assigned to the selected gesture.
  let appEditing = $state<{ id: string | null } | null>(null);
  function closeApp(savedId: string | null) {
    if (appEditing && appEditing.id === null && savedId)
      draft = assignAction(draft, { library: { _0: savedId } });
    appEditing = null;
  }
  const map = $derived(draft.map);
  const pick = (index: number, gesture: Gesture) => {
    draft = select(draft, { layer: draft.selection.layer, index, gesture });
  };
</script>

<DevicePage
  bind:draft
  {activeLayers}
  selectedIndex={draft.selection.index}
  onPick={(i) => pick(i, "press")}
>
  {#snippet cards()}
    {#if map}
      {#each [3, 0, 1, 2] as const as index}
        <GestureCard {map} selection={draft.selection} {index} onPick={pick} />
      {/each}
    {/if}
  {/snippet}
  {#if map}
    <Palette
      bind:draft
      halos={map.halos ?? []}
      apps={libraryItems(map, "application")}
      macros={libraryItems(map, "macro")}
      {onEditHalo}
      onEditApp={(id) => (appEditing = { id })}
      {onEditMacro}
    />
  {/if}
  {#if appEditing}<AppEditor bind:draft itemId={appEditing.id} onClose={closeApp} />{/if}
</DevicePage>
