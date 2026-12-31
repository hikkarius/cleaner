<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { byCategory, CATEGORIES, type Category } from "#lib/categories.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { joinPath, loadBiggestFiles, type Biggest, type FileHit } from "#lib/scan.ts";
  import { openedLine } from "#lib/opened.ts";
  import { placeLine } from "#lib/personal.ts";
  import type { At, Target } from "#lib/pick.ts";
  import { whyNotMarked, type Marks } from "#lib/marks.svelte.ts";
  import Icon from "./Icon.svelte";
  import MarkBox from "./MarkBox.svelte";
  import MarkSwitch from "./MarkSwitch.svelte";
  import MarkedBar from "./MarkedBar.svelte";
  import MoreButton from "./MoreButton.svelte";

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
    /** Shown is also what is smaller than 1 GB. */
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
  /** The person looks at what is not to be touched. */
  let keep = $state(false);
  /** An empty list gives way to the other one, so what was looked for is never missed. */
  let keeping = $derived(found !== null && (keep ? found.untouchable.length > 0 : found.files.length === 0 && found.untouchable.length > 0));
  let files = $derived(keeping ? (found?.untouchable ?? []) : (found?.files ?? []));
  let groups = $derived(byCategory(files));
  const now = Date.now() / 1000;

  function menu(file: FileHit, at: At) {
    const { folders, name, bytes, refusal } = file;
    onmenu({ folders, name, is_folder: false, bytes, refusal, what: file.class.what }, at);
  }

  let list = $derived(groups.flatMap((group) => group.files).map((file) => ({ ...file, is_folder: false })));

  /** While things are marked, the whole row marks; otherwise it opens the folder. */
  function press(file: FileHit, range: boolean) {
    if (!marks.on) onopen(file.folders);
    else marks.press({ ...file, is_folder: false }, list, range);
  }

  /** The core lists at most a hundred of each. */
  const many = (files: FileHit[]) => (files.length < 100 ? files.length : "100+");

  const line = (file: FileHit) =>
    [placeLine(root, file.folders), openedLine(file.opened, file.modified, now)].filter(Boolean).join(" · ");

  let named = $state("");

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

<div class="tools">
  <div class="find" inert={working}>
    <input type="search" disabled={working} bind:value={named} placeholder="Пошук за назвою" aria-label="Пошук за назвою файлу" />
    <select aria-label="Що показати" bind:value={category}>
      <option value={null}>Усі типи</option>
      {#each categories as item (item)}<option value={item}>{CATEGORIES[item].label}</option>{/each}
    </select>
  </div>
  {#if !keeping}<MarkSwitch {marks} disabled={working} />{/if}
</div>

{#if found === null}
  <p class="quiet">Шукаю найбільші файли…</p>
{:else}
  <div class="switch" inert={working || marks.on} role="group" aria-label="Які файли">
    <button type="button" aria-pressed={!keeping} disabled={found.files.length === 0} onclick={() => (keep = false)}>
      Можна переглянути ({many(found.files)})
    </button>
    <button type="button" aria-pressed={keeping} disabled={found.untouchable.length === 0} onclick={() => (keep = true)}>
      Не чіпати ({many(found.untouchable)})
    </button>
  </div>
  {#if keeping}
    <p class="quiet">Це потрібно Windows, програмам та іграм. Ігри й програми видаляй у розділі «Ігри й програми».</p>
  {/if}
  {#each groups as group (group.category)}
    <section aria-labelledby="files-{group.category}" style:--colour="var(--{group.category})">
      <h2 id="files-{group.category}">
        <span class="icon"><Icon name={CATEGORIES[group.category].icon} /></span>
        {CATEGORIES[group.category].label}
        <span class="quiet">{count(group.files.length, "файл", "файли", "файлів")}, {formatBytes(group.bytes)}</span>
      </h2>
      <ol class="rows card" inert={working}>
        {#each group.files as file ([...file.folders, file.name].join("\\"))}
          <li
            oncontextmenu={(event) => {
              event.preventDefault();
              menu(file, { x: event.clientX, y: event.clientY });
            }}
          >
            {#if marks.on}<MarkBox {marks} thing={{ ...file, is_folder: false }} {list} />{/if}
            <button
              type="button"
              class="row"
              onclick={(event) => press(file, event.shiftKey)}
              title={marks.on ? whyNotMarked(file) || "Позначити" : `${file.class.what} Натисни, щоб відкрити папку.`}
            >
              <span class="text">
                <span class="name">{file.name}{#if file.personal}<span class="own">особисте</span>{/if}</span>
                <span class="where" title={joinPath(root, file.folders)}>{line(file)}</span>
              </span>
              <span class="size">{formatBytes(file.bytes)}</span>
            </button>
            <MoreButton name={file.name} onopen={(at) => menu(file, at)} />
          </li>
        {/each}
      </ol>
    </section>
  {:else}
    <p class="quiet">{named.trim() ? "Файлів із такою назвою немає." : all ? "Файлів не знайдено." : "Файлів від 1 ГБ тут немає."}</p>
  {/each}
  {#if !named.trim()}
    <button type="button" class="btn less" disabled={working} onclick={() => (all = !all)}>
      {all ? "Лише від 1 ГБ" : "Показати й менші за 1 ГБ"}
    </button>
  {/if}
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

  section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  h2 {
    margin: 6px 0 0;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 17px;
    font-weight: 600;
  }

  h2 .quiet {
    font-weight: 400;
  }

  .icon {
    width: 32px;
    height: 32px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--colour) var(--icon-share), transparent);
  }

  .switch button:disabled {
    cursor: default;
    opacity: 0.5;
  }

  .own {
    margin-left: 10px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 400;
  }

  .less {
    align-self: flex-start;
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

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
  }
</style>
