<script lang="ts">
  import { whyNotMarked, type Markable, type Marks } from "#lib/marks.svelte.ts";

  let { marks, thing, list }: { marks: Marks; thing: Markable; list: Markable[] } = $props();

  let why = $derived(whyNotMarked(thing));
</script>

<label title={why || "Позначити"}>
  <input
    type="checkbox"
    aria-label="Позначити: {thing.name}"
    disabled={why !== ""}
    checked={marks.has(thing)}
    onclick={(event) => marks.press(thing, list, event.shiftKey)}
  />
</label>

<style>
  label {
    flex: none;
    width: 40px;
    min-height: 44px;
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  label:has(:disabled) {
    cursor: default;
  }

  input {
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--accent);
  }

  input:disabled {
    opacity: 0.4;
  }
</style>
