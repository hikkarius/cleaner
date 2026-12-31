<script lang="ts" module>
  import type { Theme } from "#lib/personal.ts";

  /** The themes shown open; kept while the program runs. */
  let shown: Theme[] = ["study", "tutoring", "work"];
</script>

<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import { formatAgo } from "#lib/opened.ts";
  import {
    addPersonal,
    chooseFolder,
    countsLine,
    foldersCount,
    folderTitle,
    loadPersonal,
    placeLine,
    THEMES,
    type Group,
    type PersonalFolder,
  } from "#lib/personal.ts";
  import { openFolder, type At, type Target } from "#lib/pick.ts";
  import { cloudNote } from "#lib/scan.ts";
  import Icon from "./Icon.svelte";
  import MoreButton from "./MoreButton.svelte";

  let {
    root,
    changed,
    onmenu,
  }: {
    root: string;
    /** Goes up when something left the scan or changed its theme, so the list is read again. */
    changed: number;
    onmenu: (target: Target, at: At) => void;
  } = $props();

  let groups = $state<Group[] | null | undefined>(undefined);
  let open = $state([...shown]);
  let message = $state("");
  const now = Date.now() / 1000;

  $effect(() => {
    void changed;
    void load();
  });

  async function load() {
    groups = await loadPersonal();
  }

  function toggle(theme: Theme) {
    open = open.includes(theme) ? open.filter((t) => t !== theme) : [...open, theme];
    shown = open;
  }

  function menu(folder: PersonalFolder, at: At) {
    const { folders, name, bytes, refusal } = folder;
    onmenu({ folders, name, is_folder: true, bytes, refusal, what: countsLine(folder.counts) }, at);
  }

  async function look(folder: PersonalFolder) {
    message = (await openFolder(folder)) ? "" : "Windows не відкрила папку. Можливо, її вже немає: проскануй знову.";
  }

  async function add() {
    message = "";
    const folders = await chooseFolder();
    if (folders === null) return;
    if ("why" in folders) return void (message = folders.why);
    const answer = await addPersonal(folders);
    if ("why" in answer) return void (message = answer.why);
    if (!open.includes(answer.theme)) toggle(answer.theme);
    message = `Додано: ${THEMES[answer.theme].label}. Іншу тему можна вибрати в меню «⋯».`;
    await load();
  }

  const line = (folder: PersonalFolder) =>
    [
      placeLine(root, folder.folders),
      countsLine(folder.counts),
      cloudNote(folder),
      folder.opened ? `відкривали приблизно ${formatAgo(folder.opened.at, now)}` : "",
    ]
      .filter(Boolean)
      .join(" · ");
</script>

{#if groups === undefined}
  <p class="quiet">Шукаю твої папки…</p>
{:else if groups === null}
  <p role="status">Не вдалося прочитати. Проскануй диск ще раз.</p>
{:else}
  <p class="lead">Твої файли. Програма ніколи не пропонує їх прибрати: спершу відкрий папку й переглянь.</p>
  {#if groups.length === 0}
    <p class="quiet">Особистих папок на цьому диску не знайдено. Можеш додати свою.</p>
  {:else}
    <ul class="card">
      {#each groups as group (group.theme)}
        <li style:--colour="var(--{THEMES[group.theme].colour})">
          <button type="button" class="theme" aria-expanded={open.includes(group.theme)} onclick={() => toggle(group.theme)}>
            <span class="icon"><Icon name={THEMES[group.theme].icon} size={22} /></span>
            <span class="text">
              <span class="title">{THEMES[group.theme].label}</span>
              <span class="quiet">{[foldersCount(group.folders.length), countsLine(group.counts), cloudNote(group)].filter(Boolean).join(" · ")}</span>
            </span>
            <span class="size">{formatBytes(group.bytes)}</span>
            <span class="chevron"><Icon name="chevron" size={18} /></span>
          </button>
          {#if open.includes(group.theme)}
            <ul>
              {#each group.folders as folder ([...folder.folders, folder.name].join("\\"))}
                <li
                  class="folder"
                  oncontextmenu={(event) => {
                    event.preventDefault();
                    menu(folder, { x: event.clientX, y: event.clientY });
                  }}
                >
                  <span class="text">
                    <span class="name" title={folderTitle(folder)}>{folderTitle(folder)}</span>
                    <span class="quiet" title={line(folder)}>{line(folder)}</span>
                  </span>
                  <span class="size">{formatBytes(folder.bytes)}</span>
                  <button type="button" class="btn open" aria-label="Відкрити папку {folder.name}" onclick={() => look(folder)}>
                    <Icon name="folder" size={18} />Відкрити папку
                  </button>
                  <MoreButton name={folder.name} onopen={(at) => menu(folder, at)} />
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  <div class="end">
    <button type="button" class="btn open" onclick={add}><Icon name="plus" size={18} />Додати папку до особистого</button>
    <p role="status" class="quiet">{message}</p>
  </div>
{/if}

<style>
  .lead {
    margin: 0;
    color: var(--muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .card {
    padding: 6px 8px;
  }

  .card > li + li,
  .folder {
    border-top: 1px solid var(--border);
  }

  .theme,
  .folder {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 58px;
  }

  .theme {
    width: 100%;
    padding: 6px 12px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .theme:hover {
    background: var(--hover);
  }

  .folder {
    padding: 4px 4px 4px 66px;
  }

  .icon {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    flex: none;
    background: color-mix(in srgb, var(--colour) var(--icon-share), transparent);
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
  .name,
  .size {
    font-weight: 600;
  }

  .title {
    font-size: 15px;
  }

  .size {
    flex: none;
    text-align: right;
  }

  .chevron {
    display: grid;
    color: var(--muted);
  }

  [aria-expanded="true"] .chevron {
    transform: rotate(90deg);
  }

  .open {
    min-height: 40px;
    padding: 0 14px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .end {
    display: flex;
    align-items: center;
    gap: 14px;
  }
</style>
