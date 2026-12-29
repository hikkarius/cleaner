<script lang="ts">
  import { SAFETY_LABELS, type Class } from "#lib/classes.ts";

  let { of }: { of: Class } = $props();
</script>

<span class={["mark", of.safety]} title={of.what}>
  <span class="dot" aria-hidden="true"></span>{SAFETY_LABELS[of.safety]}
</span>

<style>
  .mark {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 12px;
    white-space: nowrap;
    background: var(--bg);
    color: var(--muted);
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }

  .safe {
    color: var(--safe);
  }
  .safe .dot {
    background: var(--safe);
  }

  .review {
    color: var(--warn);
  }
  .review .dot {
    background: var(--warn);
  }

  .keep {
    color: var(--keep);
  }
  .keep .dot {
    background: var(--keep);
  }
</style>
