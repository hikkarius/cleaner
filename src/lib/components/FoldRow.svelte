<script lang="ts">
  import type { Snippet } from "svelte";
  import { formatBytes } from "#lib/format.ts";
  import Icon from "./Icon.svelte";

  let {
    title,
    note = "",
    bytes,
    check,
    open = false,
    children,
  }: {
    title: string;
    note?: string;
    bytes?: number;
    /** The box that marks everything in the fold; without it the row only opens. */
    check?: { state: "all" | "some" | "none"; disabled?: string; onchange: (on: boolean) => void };
    /** Whether it starts open. */
    open?: boolean;
    children: Snippet;
  } = $props();
</script>

<div class="line">
  {#if check}
    <label title={check.disabled || undefined}>
      <input
        type="checkbox"
        aria-label={title}
        disabled={Boolean(check.disabled)}
        checked={check.state === "all"}
        indeterminate={check.state === "some"}
        onchange={(e) => check.onchange(e.currentTarget.checked)}
      />
    </label>
  {/if}
  <button type="button" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="text">
      <span class="title">{title}</span>
      {#if note}<span class="quiet" title={note}>{note}</span>{/if}
    </span>
    {#if bytes !== undefined}<span class="size">{formatBytes(bytes)}</span>{/if}
    <span class={["chevron", { open }]}><Icon name="chevron" size={18} /></span>
  </button>
</div>
{#if open}<div class={["inside", { indented: check }]}>{@render children()}</div>{/if}

<style>
  .line {
    display: flex;
    align-items: center;
  }

  label {
    flex: none;
    width: 44px;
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

  button {
    flex: 1;
    min-width: 0;
    min-height: 60px;
    padding: 6px 12px;
    display: flex;
    align-items: center;
    gap: 14px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button:hover {
    background: var(--hover);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .text > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title,
  .size {
    font-weight: 600;
  }

  .size {
    flex: none;
  }

  .chevron {
    display: grid;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .inside {
    padding: 0 12px 10px;
  }

  .inside.indented {
    padding-left: 44px;
  }

  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
</style>
