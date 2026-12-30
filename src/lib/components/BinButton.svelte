<script lang="ts">
  import { openRecycleBin } from "#lib/cleanup.ts";
  import Icon from "./Icon.svelte";

  let { class: look }: { /** How the button looks where it lies. */ class: string } = $props();
  let failed = $state(false);

  async function open() {
    failed = !(await openRecycleBin());
  }
</script>

<button type="button" class={look} onclick={open}>{#if look === "item"}<Icon name="bin" />{/if}Відкрити Кошик</button>
<p role="status" class="quiet">{failed ? "Windows не відкрила Кошик." : ""}</p>

<style>
  p:empty {
    display: none;
  }
</style>
