<script lang="ts">
  import {
    cancelCleanup,
    leftByReason,
    onCleanupProgress,
    openRecycleBin,
    type CleanupProgress,
    type Outcome,
  } from "#lib/cleanup.ts";
  import { invoke } from "@tauri-apps/api/core";
  import { chosenCopies, isLast, markCopies, markedCopies, spareCopies, type Twin, type Twins } from "#lib/duplicates.ts";
  import type { DuplicateSearch } from "#lib/duplicates.svelte.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { openedLine } from "#lib/opened.ts";
  import { whyNotMarked } from "#lib/marks.svelte.ts";
  import { placeLine } from "#lib/personal.ts";
  import type { At, Target } from "#lib/pick.ts";
  import type { ScanSummary } from "#lib/scan.ts";
  import FoldRow from "./FoldRow.svelte";
  import MoreButton from "./MoreButton.svelte";
  import PutBackButton from "./PutBackButton.svelte";

  let {
    search,
    onmenu,
    onmoved,
    working = $bindable(),
  }: {
    search: DuplicateSearch;
    onmenu: (target: Target, at: At) => void;
    /** Copies went to the Recycle Bin; `remaining` is what the disk holds now. */
    onmoved: (bytes: number, remaining: Partial<ScanSummary>) => void;
    /** Files are moving to the Recycle Bin now, so the rest of the window must wait. */
    working: boolean;
  } = $props();

  /** How many names the confirmation and the result list. */
  const NAMES = 8;
  const now = Date.now() / 1000;
  const copies = (n: number) => count(n, "копія", "копії", "копій");

  let dialog = $state<HTMLDialogElement | null>(null);
  let progress = $state<CleanupProgress | null>(null);
  let outcome = $state<Outcome | null>(null);
  let failed = $state(false);

  let groups = $derived(search.found?.groups ?? []);
  let spare = $derived(spareCopies(groups));
  let chosen = $derived(chosenCopies(groups, search.chosen));

  function set(path: string, on: boolean) {
    const next = new Set(search.chosen);
    if (on) next.add(path);
    else next.delete(path);
    search.chosen = next;
  }

  const OWN = whyNotMarked({ refusal: null, personal: true });

  /** Every other copy is marked, so this one can't be. */
  const stays = (group: Twins, file: Twin) => isLast(group, file, search.chosen);

  const kept = (group: Twins) => group.files.find((f) => f.keep) ?? group.files[0];
  const place = (file: Twin) => placeLine(file.path, file.folders);

  function menu(group: Twins, file: Twin, at: At) {
    const { folders, name } = file;
    const what = "Є ще такий самий файл в іншому місці.";
    onmenu({ folders, name, is_folder: false, bytes: group.bytes, refusal: null, what }, at);
  }

  async function move() {
    dialog?.close();
    const paths = chosen.files.map((f) => f.path);
    working = true;
    failed = false;
    outcome = null;
    progress = null;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onCleanupProgress((p) => (progress = p));
      const answer = await invoke<{ outcome: Outcome; remaining: Partial<ScanSummary> }>("recycle_duplicates", { paths });
      outcome = answer.outcome;
      const stayed = new Set(outcome.left.map((l) => l.path));
      // After a stop it is not known which ones were not reached, so the list is searched anew.
      if (outcome.not_reached > 0) search.reset();
      else search.drop(paths.filter((path) => !stayed.has(path)));
      onmoved(outcome.recycled_bytes, answer.remaining);
    } catch {
      failed = true;
    } finally {
      unlisten?.();
      working = false;
    }
  }
</script>

{#if working}
  <p class="big" role="status">Переношу в Кошик…</p>
  <progress aria-label="Скільки перенесено" max={progress?.total ?? 1} value={progress?.done ?? 0}></progress>
  <button type="button" class="btn start" onclick={cancelCleanup}>Зупинити</button>
{:else}
  {#if failed}
    <p role="status">Не вдалося. Проскануй диск ще раз і спробуй знову.</p>
  {:else if outcome}
    <section class="result card">
      <div role="status">
        <p class="big">У Кошику: {copies(outcome.recycled)}, {formatBytes(outcome.recycled_bytes)}</p>
        {#if outcome.not_reached > 0}<p class="quiet">Зупинено. Решту не чіпав.</p>{/if}
        {#each leftByReason(outcome.left) as { reason, items } (reason)}
          <p class="quiet" title={items.slice(0, NAMES).map((i) => i.path).join("\n")}>Лишилось {items.length.toLocaleString("uk-UA")}: {reason}.</p>
        {/each}
      </div>
      <div class="buttons">
        {#if outcome.at !== null}<PutBackButton at={outcome.at} />{/if}
        <button type="button" class="btn" onclick={openRecycleBin}>Відкрити Кошик</button>
      </div>
    </section>
  {/if}

  {#if search.running}
    <p class="big" role="status">Порівнюю файли…</p>
    <progress aria-label="Скільки порівняно" max={search.progress?.total || 1} value={search.progress?.done ?? 0}></progress>
    {#if search.progress && search.progress.total > 0}
      <p class="quiet">{formatBytes(search.progress.done)} з {formatBytes(search.progress.total)}. Можна поки дивитись інші розділи.</p>
    {/if}
    <button type="button" class="btn start" onclick={() => search.stop()}>Зупинити</button>
  {:else if !search.found}
    <section class="intro card">
      <p>
        Знайду відео, фото, документи, музику й архіви, які лежать у кількох місцях. Порівнюю вміст, а не назви.
      </p>
      {#if search.failed}<p role="status">Пошук не вдався. Спробуй ще раз.</p>{/if}
      <button type="button" class="btn primary start" onclick={() => search.start()}>Шукати однакові файли</button>
    </section>
  {:else if groups.length === 0}
    <p class="quiet">Однакових файлів, більших за 1 МБ, немає.</p>
  {:else}
    <div class="top">
      <p class="quiet">
        Зайві копії займають {formatBytes(search.found.spare_bytes)}. Одна копія кожного файлу завжди лишається.
      </p>
      {#if search.chosen.size > 0}
        <button type="button" class="btn" onclick={() => (search.chosen = new Set())}>Зняти позначки</button>
      {:else}
        <button
          type="button"
          class="btn"
          disabled={spare.size === 0}
          title="У кожній групі лишає старішу копію, а ту, що в Завантаженнях чи на робочому столі, позначає. Особистого позначити не можна"
          onclick={() => (search.chosen = spare)}
        >
          Позначити зайві
        </button>
      {/if}
    </div>
    <ul class="groups card">
      {#each groups as group (group.files[0].path)}
        <li>
          <FoldRow
            title={kept(group).name}
            note="{copies(group.files.length)} по {formatBytes(group.bytes)}, лишиться та, що тут: {place(kept(group))}"
            bytes={group.bytes * (group.files.length - 1)}
            check={{
              state: markedCopies(group, search.chosen),
              disabled: spareCopies([group]).size === 0 ? OWN : "",
              onchange: (on) => (search.chosen = markCopies(group, search.chosen, on)),
            }}
          >
            <ul>
              {#each group.files as file (file.path)}
                <li
                  class="file"
                  oncontextmenu={(event) => {
                    event.preventDefault();
                    menu(group, file, { x: event.clientX, y: event.clientY });
                  }}
                >
                  <label title={file.personal ? OWN : stays(group, file) ? "Остання копія лишається" : file.path}>
                    <input
                      type="checkbox"
                      disabled={file.personal || stays(group, file)}
                      checked={search.chosen.has(file.path)}
                      onchange={(e) => set(file.path, e.currentTarget.checked)}
                    />
                    <span class="path">{file.path}</span>
                  </label>
                  <span class="quiet">{file.personal ? "особисте · " : ""}{openedLine(file.opened, file.modified, now)}</span>
                  <MoreButton name={file.path} onopen={(at) => menu(group, file, at)} />
                </li>
              {/each}
            </ul>
          </FoldRow>
        </li>
      {/each}
    </ul>
    {#if search.found.hidden_groups > 0}
      <p class="quiet">Показано найбільші. Ще {count(search.found.hidden_groups, "група", "групи", "груп")} дрібніших файлів.</p>
    {/if}
    <div class="bar">
      <p>Вибрано: {copies(chosen.files.length)}, <strong>{formatBytes(chosen.bytes)}</strong></p>
      <button type="button" class="btn primary" disabled={chosen.files.length === 0} onclick={() => dialog?.showModal()}>
        Прибрати…
      </button>
    </div>
  {/if}
{/if}

<dialog bind:this={dialog} aria-labelledby="twins-title">
  <h2 id="twins-title">Перемістити в Кошик?</h2>
  <p>{copies(chosen.files.length)}, разом <strong>{formatBytes(chosen.bytes)}</strong>. По одній копії кожного файлу лишиться.</p>
  <ul class="names">
    {#each chosen.files.slice(0, NAMES) as file (file.path)}<li title={file.path}>{file.path}</li>{/each}
    {#if chosen.files.length > NAMES}<li>і ще {(chosen.files.length - NAMES).toLocaleString("uk-UA")}</li>{/if}
  </ul>
  <p class="quiet">
    Якщо якийсь проєкт (CapCut, Premiere Pro) бере файл саме з цього місця, він його не знайде. З Кошика все можна повернути, а місце
    звільниться, коли очистиш Кошик.
  </p>
  <div class="actions">
    <button type="button" class="btn" onclick={() => dialog?.close()}>Скасувати</button>
    <button type="button" class="btn primary" onclick={move}>Перемістити в Кошик</button>
  </div>
</dialog>

<style>
  p {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .big {
    font-size: 18px;
    font-weight: 600;
  }

  .start {
    align-self: flex-start;
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }

  .intro {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .top,
  .result,
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }

  .result {
    padding: 14px 16px;
  }

  .groups > li + li {
    border-top: 1px solid var(--border);
  }

  .path,
  .names li {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file .quiet {
    flex: none;
  }

  .file {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  label {
    flex: 1;
    min-width: 0;
    min-height: 40px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    cursor: pointer;
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
  }

  .bar {
    position: sticky;
    bottom: 0;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--hero);
    border: 1px solid var(--hero-border);
  }

  .names {
    margin-top: 8px;
    margin-bottom: 12px;
    color: var(--muted);
    font-size: 13px;
  }
</style>
