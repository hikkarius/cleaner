<script lang="ts">
  import type { Marks } from "#lib/marks.svelte.ts";

  let { marks, disabled }: { marks: Marks; disabled: boolean } = $props();
</script>

<button type="button" class="btn" {disabled} onclick={() => marks.turn(!marks.on)}>
  {marks.on ? "Закінчити вибір" : "Вибрати кілька"}
</button>
