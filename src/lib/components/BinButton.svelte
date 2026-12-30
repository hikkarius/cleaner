<script lang="ts">
  import { openRecycleBin } from "#lib/cleanup.ts";

  let failed = $state(false);

  async function open() {
    failed = !(await openRecycleBin());
  }
</script>

<button type="button" class="btn" onclick={open}>Відкрити Кошик</button>
<p role="status" class="quiet">{failed ? "Windows не відкрила Кошик." : ""}</p>

<style>
  p:empty {
    display: none;
  }
</style>
