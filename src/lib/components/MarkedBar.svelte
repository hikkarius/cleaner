<script lang="ts">
  import { cancelCleanup, leftByReason, onCleanupProgress, openRecycleBin, type CleanupProgress, type Outcome } from "#lib/cleanup.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { pathOf, recycleMarked, type Markable, type Marked, type Marks } from "#lib/marks.svelte.ts";
  import { joinPath, type ScanSummary } from "#lib/scan.ts";
  import PutBackButton from "./PutBackButton.svelte";

  let {
    root,
    marks,
    list,
    onmoved,
    working = $bindable(),
  }: {
    root: string;
    marks: Marks;
    /** What the list shows now. */
    list: Markable[];
    /** Things went to the Recycle Bin: their size, what the disk holds now, and their paths below the root. */
    onmoved: (bytes: number, remaining: Partial<ScanSummary>, gone: string[]) => void;
    /** Things are moving to the Recycle Bin now, so the rest of the window must wait. */
    working: boolean;
  } = $props();

  /** How many names the result lists. */
  const NAMES = 8;

  let dialog = $state<HTMLDialogElement | null>(null);
  let progress = $state<CleanupProgress | null>(null);
  let outcome = $state<Outcome | null>(null);
  let failed = $state(false);

  let folders = $derived(marks.things.filter((thing) => thing.is_folder).length);

  const howMany = (things: Marked[]) =>
    things.some((thing) => thing.is_folder)
      ? count(things.length, "річ", "речі", "речей")
      : count(things.length, "файл", "файли", "файлів");

  function ask() {
    outcome = null;
    failed = false;
    dialog?.showModal();
  }

  /** Ctrl+A, Delete and Esc, as in Windows Explorer; what has its own use of a key keeps it. */
  function onkeydown(event: KeyboardEvent) {
    const on = event.target instanceof HTMLElement ? event.target : null;
    const elsewhere = document.querySelector("dialog[open], [popover]:popover-open") || on?.closest("[type=search]");
    if (!marks.on || working || elsewhere) return;
    if (event.code === "KeyA" && event.ctrlKey) marks.all(list);
    else if (event.key === "Delete" && marks.things.length > 0) ask();
    else if (event.key === "Escape") marks.turn(false);
    else return;
    event.preventDefault();
  }

  async function move() {
    dialog?.close();
    working = true;
    progress = null;
    const unlisten = await onCleanupProgress((p) => (progress = p)).catch(() => undefined);
    const moved = await recycleMarked(root, marks.things);
    unlisten?.();
    working = false;
    failed = moved === null;
    if (!moved) return;
    outcome = moved.outcome;
    // What stayed is named by its reason, so its marks go too; what was not reached stays marked.
    marks.drop(marks.things.slice(0, marks.things.length - moved.outcome.not_reached).map(pathOf));
    if (marks.things.length === 0) marks.turn(false);
    onmoved(moved.outcome.recycled_bytes, moved.remaining, moved.gone);
  }
</script>

<svelte:window {onkeydown} />

{#if working}
  <div class="bar">
    <div class="moving">
      <p role="status">Переношу в Кошик…</p>
      <progress aria-label="Скільки перенесено" max={progress?.total ?? 1} value={progress?.done ?? 0}></progress>
    </div>
    <button type="button" class="btn" onclick={cancelCleanup}>Зупинити</button>
  </div>
{:else if marks.on || outcome || failed}
  <div class="bar">
    <div role="status">
      {#if failed}
        <p>Не вдалося. Проскануй диск ще раз і спробуй знову.</p>
      {:else if outcome}
        <p><strong>У Кошику: {count(outcome.recycled, "річ", "речі", "речей")}, {formatBytes(outcome.recycled_bytes)}</strong></p>
        {#each leftByReason(outcome.left) as { reason, items } (reason)}
          <p class="quiet" title={items.slice(0, NAMES).map((i) => i.path).join("\n")}>Лишилось {items.length.toLocaleString("uk-UA")}: {reason}.</p>
        {/each}
        {#if outcome.not_reached > 0}<p class="quiet">Зупинено. Решту не чіпав.</p>{/if}
      {/if}
      {#if marks.things.length > 0}
        <p>Вибрано: {howMany(marks.things)}, <strong>{formatBytes(marks.bytes)}</strong></p>
      {:else if marks.on}
        <p>Познач, що прибрати. Shift позначає кілька підряд, Ctrl+A усе в списку, Esc закінчує вибір.</p>
      {/if}
    </div>
    <div class="buttons">
      {#if outcome && outcome.recycled > 0}
        {#if outcome.at !== null}<PutBackButton at={outcome.at} />{/if}
        <button type="button" class="btn" onclick={openRecycleBin}>Відкрити Кошик</button>
      {/if}
      {#if marks.things.length > 0}
        <button type="button" class="btn" onclick={() => marks.clear()}>Зняти позначки</button>
        <button type="button" class="btn primary" onclick={ask}>Прибрати…</button>
      {:else if outcome || failed}
        <button
          type="button"
          class="btn"
          onclick={() => {
            outcome = null;
            failed = false;
          }}
        >
          Гаразд
        </button>
      {/if}
    </div>
  </div>
{/if}

<dialog bind:this={dialog} aria-labelledby="marked-title">
  <h2 id="marked-title">Перемістити в Кошик?</h2>
  <p>{howMany(marks.things)}, разом <strong>{formatBytes(marks.bytes)}</strong>.{folders > 0 ? " Папки підуть з усім, що в них." : ""}</p>
  <ul>
    {#each marks.things as thing (pathOf(thing))}
      <li>
        <span>{thing.is_folder ? "Папка " : ""}{joinPath(root, [...thing.folders, thing.name])}</span>
        <span class="size">{formatBytes(thing.bytes)}</span>
      </li>
    {/each}
  </ul>
  <p class="quiet">З Кошика все можна повернути, а місце звільниться, коли очистиш Кошик.</p>
  <div class="actions">
    <button type="button" class="btn" onclick={() => dialog?.close()}>Скасувати</button>
    <button type="button" class="btn primary" onclick={move}>Перемістити в Кошик</button>
  </div>
</dialog>

<style>
  .bar {
    position: sticky;
    bottom: 12px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 16px;
    padding: 12px 14px;
    border: 1px solid var(--hero-border);
    border-radius: 12px;
    background: var(--hero);
  }

  .bar p {
    margin: 0;
  }

  .moving {
    flex: 1;
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }

  ul {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    max-height: 40vh;
    overflow-y: auto;
    font-size: 13px;
  }

  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 4px 8px 4px 0;
    color: var(--muted);
  }

  li span:first-child {
    overflow-wrap: anywhere;
  }

  .size {
    flex: none;
  }
</style>
