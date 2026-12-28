<script lang="ts">
  import { SAFETY_LABELS, type Class } from "$lib/classes";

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
    background: #1e232d;
    color: #c8cdd6;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #6b7280;
  }

  .safe {
    color: #86efac;
  }
  .safe .dot {
    background: #22c55e;
  }

  .review {
    color: #fcd34d;
  }
  .review .dot {
    background: #f59e0b;
  }

  .keep {
    color: #fca5a5;
  }
  .keep .dot {
    background: #ef4444;
  }
</style>
