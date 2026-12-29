<script lang="ts">
  import type { At } from "#lib/pick.ts";
  import Icon from "./Icon.svelte";

  let { name, onopen }: { /** What the menu is about. */ name: string; onopen: (at: At) => void } = $props();

  function open(event: MouseEvent & { currentTarget: HTMLElement }) {
    const { left, bottom } = event.currentTarget.getBoundingClientRect();
    onopen({ x: left, y: bottom + 4 });
  }
</script>

<button type="button" aria-label="Дії: {name}" title="Дії" aria-haspopup="menu" onclick={open}>
  <Icon name="other" />
</button>

<style>
  button {
    /* Above the size bar of its row. */
    position: relative;
    flex: none;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  button:hover {
    background: var(--hover);
    color: var(--text);
  }
</style>
