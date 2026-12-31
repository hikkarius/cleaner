<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { CATEGORIES, type Category } from "#lib/categories.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { joinPath, loadBiggestFiles, type Biggest, type FileHit } from "#lib/scan.ts";
  import { openedLine } from "#lib/opened.ts";
  import type { At, Target } from "#lib/pick.ts";
  import { whyNotMarked, type Marks } from "#lib/marks.svelte.ts";
  import MarkBox from "./MarkBox.svelte";
  import MarkSwitch from "./MarkSwitch.svelte";
  import MarkedBar from "./MarkedBar.svelte";
  import MoreButton from "./MoreButton.svelte";
  import SafetyMark from "./SafetyMark.svelte";

  let {
    root,
    categories,
    category = $bindable(),
    all = $bindable(),
    onopen,
    removed,
    onmenu,
    marks,
    onmoved,
    working = $bindable(),
  }: {
    root: string;
    /** The groups that have files, biggest first. */
    categories: Category[];
    /** The group shown now; null shows them all. */
    category: Category | null;
    /** Shown is also what is not theirs to clean, and what is small. */
    all: boolean;
    onopen: (folders: string[]) => void;
    /** Goes up when something left the scan, so the list is read again. */
    removed: number;
    onmenu: (target: Target, at: At) => void;
    marks: Marks;
    /** Marked things went to the Recycle Bin, as `MarkedBar` tells it. */
    onmoved: ComponentProps<typeof MarkedBar>["onmoved"];
    /** Things are moving to the Recycle Bin now, so the list must wait. */
    working: boolean;
  } = $props();

  let found = $state.raw<Biggest | null>(null);
  let files = $derived(found?.files ?? null);
  const now = Date.now() / 1000;

  function menu(file: FileHit, at: At) {
    const { folders, name, bytes, refusal } = file;
    onmenu({ folders, name, is_folder: false, bytes, refusal, what: file.class.what }, at);
  }

  let list = $derived((files ?? []).map((file) => ({ ...file, is_folder: false })));

  /** While things are marked, the whole row marks; otherwise it opens the folder. */
  function press(file: FileHit, range: boolean) {
    if (!marks.on) onopen(file.folders);
    else marks.press({ ...file, is_folder: false }, list, range);
  }

  let named = $state("");

  /** What the short list leaves out. */
  const hidden = ({ untouchable_count, untouchable_bytes }: Biggest) =>
    untouchable_count > 0
      ? `Сховано те, що не варто чіпати (Windows, програми та їхні дані, ігри): ${count(untouchable_count, "файл", "файли", "файлів")} на ${formatBytes(untouchable_bytes)}, і все менше за 1 ГБ.`
      : "Сховано все менше за 1 ГБ.";

  let shown: Category | null | undefined;
  $effect(() => {
    const wanted = category;
    const words = named;
    const everything = all;
    void removed;
    // The same group read again keeps the old list till the new one comes, so nothing blinks.
    if (shown !== wanted) found = null;
    shown = wanted;
    void loadBiggestFiles(wanted, words, everything).then((result) => {
      // Otherwise the person has already chosen another group.
      if (wanted === category && words === named && everything === all) found = result;
    });
  });
</script>

<p class="quiet">Найбільші файли на диску. Відкрий і глянь, перш ніж прибирати.</p>
<div class="tools">
  <div class="find" inert={working}>
    <input type="search" disabled={working} bind:value={named} placeholder="Пошук за назвою" aria-label="Пошук за назвою файлу" />
    <select aria-label="Що показати" bind:value={category}>
      <option value={null}>Усе</option>
      {#each categories as item (item)}<option value={item}>{CATEGORIES[item].label}</option>{/each}
    </select>
  </div>
  <MarkSwitch {marks} disabled={working} />
</div>

{#if files === null}
  <p class="quiet">Шукаю найбільші файли…</p>
{:else if files.length === 0}
  <p class="quiet">
    {named.trim() ? "Файлів із такою назвою немає." : all ? "Файлів не знайдено." : "Великих файлів, які варто переглянути, тут немає."}
  </p>
{:else}
  <ol class="rows card" inert={working}>
    {#each files as file, i (i)}
      <li
        oncontextmenu={(event) => {
          event.preventDefault();
          menu(file, { x: event.clientX, y: event.clientY });
        }}
      >
        {#if marks.on}<MarkBox {marks} thing={{ ...file, is_folder: false }} {list} />{/if}
        <button type="button" class="row" onclick={(event) => press(file, event.shiftKey)} title={marks.on ? whyNotMarked(file) || "Позначити" : "Відкрити папку цього файлу"}>
          <span class="text">
            <span class="name">{file.name}</span>
            <span class="where">{joinPath(root, file.folders)}{openedLine(file.opened, file.modified, now) ? ` · ${openedLine(file.opened, file.modified, now)}` : ""}</span>
            <span class="where">{file.personal ? "Особисте · " : ""}{file.class.what}</span>
          </span>
          <span class="end">
            <SafetyMark of={file.class} />
            <span class="size">{formatBytes(file.bytes)}</span>
          </span>
        </button>
        <MoreButton name={file.name} onopen={(at) => menu(file, at)} />
      </li>
    {/each}
  </ol>
{/if}
{#if found && !named.trim()}
  <div class="rest" inert={working}>
    <p class="quiet">{all ? "Показано все, разом із тим, що краще не чіпати." : hidden(found)}</p>
    <button type="button" class="btn" onclick={() => (all = !all)}>{all ? "Сховати зайве" : "Показати все"}</button>
  </div>
{/if}
<MarkedBar {root} {marks} {list} {onmoved} bind:working />

<style>
  .find {
    flex: 1;
    display: flex;
    gap: 8px;
  }

  input,
  select {
    box-sizing: border-box;
    min-height: 44px;
    padding: 0 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--control);
    color: var(--text);
    font: inherit;
  }

  input {
    flex: 1;
    min-width: 0;
    max-width: 400px;
  }

  input::placeholder {
    color: var(--muted);
  }

  .rest {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .rest p {
    margin: 0;
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  li {
    display: flex;
    align-items: center;
  }

  .row {
    flex: 1;
    min-width: 0;
    min-height: 52px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 6px 12px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--hover);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name,
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .where {
    color: var(--muted);
    font-size: 12px;
  }

  .end {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
  }
</style>
