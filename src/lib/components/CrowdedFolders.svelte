<script lang="ts">
  import { loadCrowded, type Crowded } from "#lib/crowded.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { placeLine } from "#lib/personal.ts";
  import { openFolder, type At, type Target } from "#lib/pick.ts";
  import Icon from "./Icon.svelte";
  import MoreButton from "./MoreButton.svelte";

  let {
    root,
    removed,
    onmenu,
  }: {
    root: string;
    /** Goes up when something left the scan, so the list is read again. */
    removed: number;
    onmenu: (target: Target, at: At) => void;
  } = $props();

  let found = $state<Crowded[] | null | undefined>(undefined);
  let message = $state("");

  $effect(() => {
    void removed;
    void loadCrowded().then((result) => (found = result));
  });

  function menu(folder: Crowded, at: At) {
    const { folders, name, bytes, refusal, what } = folder;
    onmenu({ folders, name, is_folder: true, bytes, refusal, what }, at);
  }

  async function look(folder: Crowded) {
    message = (await openFolder(folder)) ? "" : "Windows не відкрила Провідник. Можливо, цього вже немає: проскануй знову.";
  }

  const line = (f: Crowded) =>
    `${placeLine(root, f.folders)} · ${count(f.small_files, "дрібний файл", "дрібні файли", "дрібних файлів")}, разом ${formatBytes(f.small_bytes)}`;
</script>

{#if found === undefined}
  <p class="quiet">Рахую файли…</p>
{:else if found === null}
  <p role="status">Не вдалося прочитати. Проскануй диск ще раз.</p>
{:else if found.length === 0}
  <p>Папок із понад 3000 дрібних файлів, які варто переглянути, немає.</p>
{:else}
  <p class="quiet">Тут понад 3000 файлів, менших за 1 МБ. Через них довше копіюються папки й працює антивірус. Відкрий і глянь, чи папка ще потрібна.</p>
  <p role="status" class="quiet message">{message}</p>
  <ul class="card">
    {#each found as folder ([...folder.folders, folder.name].join("\\"))}
      <li
        oncontextmenu={(event) => {
          event.preventDefault();
          menu(folder, { x: event.clientX, y: event.clientY });
        }}
      >
        <span class="icon"><Icon name="folder" /></span>
        <span class="text">
          <span class="name" title={folder.name}>{folder.name}</span>
          <span class="quiet" title={line(folder)}>{line(folder)}</span>
          <span class="quiet" title={folder.what}>{folder.what}</span>
        </span>
        <span class="size">{formatBytes(folder.bytes)}</span>
        <button type="button" class="btn" aria-label="Відкрити: {folder.name}" onclick={() => look(folder)}>Відкрити</button>
        <MoreButton name={folder.name} onopen={(at) => menu(folder, at)} />
      </li>
    {/each}
  </ul>
{/if}

<style>
  p {
    margin: 0;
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

  .btn {
    min-height: 40px;
    min-width: 108px;
    padding: 0 14px;
  }
</style>
