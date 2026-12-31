<script lang="ts" module>
  /** The age chosen last; kept while the program runs. */
  let chosen = 365;
</script>

<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { count, formatBytes } from "#lib/format.ts";
  import { placeLine } from "#lib/personal.ts";
  import { openFolder, showInExplorer, type At, type Target } from "#lib/pick.ts";
  import { AGES, basisLine, loadOld, touchedLine, type Old, type OldThings } from "#lib/stale.ts";
  import FoldRow from "./FoldRow.svelte";
  import Icon from "./Icon.svelte";
  import type { Marks } from "#lib/marks.svelte.ts";
  import MarkBox from "./MarkBox.svelte";
  import MarkSwitch from "./MarkSwitch.svelte";
  import MarkedBar from "./MarkedBar.svelte";
  import MoreButton from "./MoreButton.svelte";

  let {
    root,
    changed,
    onmenu,
    marks,
    onmoved,
    working = $bindable(),
  }: {
    root: string;
    /** Goes up when something left the scan, so the list is read again. */
    changed: number;
    onmenu: (target: Target, at: At) => void;
    marks: Marks;
    /** Marked things went to the Recycle Bin, as `MarkedBar` tells it. */
    onmoved: ComponentProps<typeof MarkedBar>["onmoved"];
    /** Things are moving to the Recycle Bin now, so the list must wait. */
    working: boolean;
  } = $props();

  let days = $state(chosen);
  let found = $state<OldThings | null | undefined>(undefined);
  let message = $state("");
  const now = Date.now() / 1000;
  /** Smaller things free next to nothing, so they wait for a press. */
  const WORTH = 10 * 1024 * 1024;
  let small = $state(false);
  let big = $derived((found?.things ?? []).filter((thing) => thing.bytes >= WORTH));
  let shown = $derived(small || big.length === 0 ? (found?.things ?? []) : big);
  let less = $derived((found?.things.length ?? 0) - shown.length);
  let own = $derived(shown.filter((thing) => thing.personal));
  let groups = $derived(
    [
      { title: "Папки", list: shown.filter((thing) => !thing.personal && thing.is_folder), words: ["папка", "папки", "папок"] },
      { title: "Файли", list: shown.filter((thing) => !thing.personal && !thing.is_folder), words: ["файл", "файли", "файлів"] },
    ].filter((group) => group.list.length > 0),
  );
  /** In the order of the screen, for marking with Shift. */
  let list = $derived([...groups.flatMap((group) => group.list), ...own]);
  const total = (things: Old[]) => things.reduce((sum, thing) => sum + thing.bytes, 0);

  $effect(() => {
    const wanted = days;
    void changed;
    void loadOld(wanted).then((result) => {
      if (wanted === days) found = result; // else the person has already chosen another age
    });
  });

  function choose(wanted: number) {
    if (wanted !== days) found = undefined;
    chosen = days = wanted;
  }

  function menu(old: Old, at: At) {
    const { folders, name, is_folder, bytes, refusal, what } = old;
    onmenu({ folders, name, is_folder, bytes, refusal, what }, at);
  }

  async function look(old: Old) {
    const shown = await (old.is_folder ? openFolder(old) : showInExplorer({ ...old }));
    message = shown ? "" : "Windows не відкрила Провідник. Можливо, цього вже немає: проскануй знову.";
  }

  const line = (old: Old) => [placeLine(root, old.folders), touchedLine(old, days, now)].filter(Boolean).join(" · ");
</script>

{#snippet rows(things: Old[])}
  <ul class="card" inert={working}>
    {#each things as old ([...old.folders, old.name].join("\\"))}
        <li
          oncontextmenu={(event) => {
            event.preventDefault();
            menu(old, { x: event.clientX, y: event.clientY });
          }}
        >
          {#if marks.on}<MarkBox {marks} thing={old} {list} />{/if}
          <span class="icon"><Icon name={old.is_folder ? "folder" : "file"} /></span>
          <span class="text">
            <span class="name" title={old.name}>{old.name}</span>
            <span class="quiet" title={line(old)}>{line(old)}</span>
          </span>
          <span class="size">{formatBytes(old.bytes)}</span>
          <button type="button" class="btn" aria-label="{old.is_folder ? "Відкрити" : "Показати"}: {old.name}" onclick={() => look(old)}>
            {old.is_folder ? "Відкрити" : "Показати"}
          </button>
          <MoreButton name={old.name} onopen={(at) => menu(old, at)} />
        </li>
    {/each}
  </ul>
{/snippet}

<div class="tools">
  <div class="switch" inert={working} role="group" aria-label="Скільки не відкривав">
    {#each AGES as age (age.days)}
      <button type="button" aria-pressed={days === age.days} onclick={() => choose(age.days)}>{age.label}</button>
    {/each}
  </div>
  <MarkSwitch {marks} disabled={working} />
</div>

{#if found === undefined}
  <p class="quiet">Шукаю…</p>
{:else if found === null}
  <p role="status">Не вдалося прочитати. Проскануй диск ще раз.</p>
{:else}
  <p class="quiet">{basisLine(found.known_since, days, now)}</p>
  <p role="status" class="quiet message">{message}</p>
  {#if found.things.length === 0}
    <p>Такого, що так довго не чіпали, більшого за 1 МБ, немає.</p>
  {:else}
    {#each groups as group (group.title)}
      <section aria-labelledby="old-{group.title}">
        <h2 id="old-{group.title}">
          {group.title}
          <span class="quiet">{count(group.list.length, group.words[0], group.words[1], group.words[2])}, {formatBytes(total(group.list))}</span>
        </h2>
        {@render rows(group.list)}
      </section>
    {/each}
    {#if own.length > 0}
      <div class="card">
        <FoldRow title="Особисте" note="{count(own.length, "річ", "речі", "речей")}. Переглядай і прибирай по одній." bytes={total(own)}>
          {@render rows(own)}
        </FoldRow>
      </div>
    {/if}
    {#if less > 0}
      <div class="less" inert={working}>
        <p class="quiet">Сховано {count(less + found.hidden_count, "річ", "речі", "речей")}, менших за 10 МБ.</p>
        <button type="button" class="btn" onclick={() => (small = true)}>Показати дрібне</button>
      </div>
    {:else if found.hidden_count > 0}
      <p class="quiet">Показано найбільше. Ще {count(found.hidden_count, "річ", "речі", "речей")} меншого розміру.</p>
    {/if}
  {/if}
{/if}
<MarkedBar {root} {marks} {list} {onmoved} bind:working />

<style>
  p {
    margin: 0;
  }

  .less {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .message:empty {
    display: none;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 6px 8px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 58px;
    padding: 4px 4px 4px 12px;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  .icon {
    display: grid;
    color: var(--muted);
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

  .name,
  .size {
    font-weight: 600;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  h2 {
    margin: 6px 0 0;
    font-size: 17px;
    font-weight: 600;
  }

  h2 .quiet {
    margin-left: 6px;
    font-weight: 400;
  }

  .btn {
    min-height: 40px;
    min-width: 108px;
    padding: 0 14px;
  }
</style>
