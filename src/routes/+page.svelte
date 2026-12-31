<script lang="ts">
  import { onMount } from "svelte";
  import { loadAppInfo, type AppInfo } from "#lib/app-info.ts";
  import type { Category } from "#lib/categories.ts";
  import { loadCleanup, type CleanupOffer, type NoOffer } from "#lib/cleanup.ts";
  import { driveLetter, driveName, loadDrives, type Drive } from "#lib/drives.ts";
  import { DuplicateSearch } from "#lib/duplicates.svelte.ts";
  import { askedToScan, keepFast, loadFastMode, restartAsAdmin, wantsFast } from "#lib/fast-mode.ts";
  import { formatBytes } from "#lib/format.ts";
  import { formatWhen } from "#lib/history.ts";
  import { openKeptScan, savedScan, saveScan, type LastScan } from "#lib/last-scan.ts";
  import { keepFull, savedFull } from "#lib/look.ts";
  import { Leftovers } from "#lib/leftovers.svelte.ts";
  import { findUpdate, installUpdate, rememberTry, triedBefore } from "#lib/update.ts";
  import { Marks, pathOf } from "#lib/marks.svelte.ts";
  import { firstDrive } from "#lib/overview.ts";
  import {
    cancelScan,
    failureMessage,
    formatDuration,
    joinPath,
    onScanProgress,
    startScan,
    type ScanProgress,
    type ScanSummary,
  } from "#lib/scan.ts";
  import { isOfDrive, NAMES, sectionOf, type View } from "#lib/views.ts";
  import BiggestFiles from "#lib/components/BiggestFiles.svelte";
  import CleanCard from "#lib/components/CleanCard.svelte";
  import CleanupPanel from "#lib/components/CleanupPanel.svelte";
  import CrowdedFolders from "#lib/components/CrowdedFolders.svelte";
  import DiskMap from "#lib/components/DiskMap.svelte";
  import DriveBar from "#lib/components/DriveBar.svelte";
  import DriveRing from "#lib/components/DriveRing.svelte";
  import DuplicatesPanel from "#lib/components/DuplicatesPanel.svelte";
  import FolderView from "#lib/components/FolderView.svelte";
  import HistoryPanel from "#lib/components/HistoryPanel.svelte";
  import Icon from "#lib/components/Icon.svelte";
  import ItemMenu from "#lib/components/ItemMenu.svelte";
  import Overview from "#lib/components/Overview.svelte";
  import LeftoversCard from "#lib/components/LeftoversCard.svelte";
  import OldPanel from "#lib/components/OldPanel.svelte";
  import PersonalPanel from "#lib/components/PersonalPanel.svelte";
  import ProgramsPanel from "#lib/components/ProgramsPanel.svelte";
  import ScanStatus from "#lib/components/ScanStatus.svelte";
  import SimpleHome from "#lib/components/SimpleHome.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import Sidebar from "#lib/components/Sidebar.svelte";
  import Tabs from "#lib/components/Tabs.svelte";

  let info = $state<AppInfo | null>(null);
  let drives = $state<Drive[]>([]);
  let loading = $state(true);
  let fast = $state<boolean | null>(null);

  /** A newer version that did not install by itself; the menu offers it. */
  let newer = $state<string | null>(null);
  /** The version being installed now; the program closes and opens again. */
  let updating = $state<string | null>(null);

  /** The full version has a menu with every screen; the simple one a single screen that leads to the rest. */
  let full = $state(savedFull());
  let view = $state<View>("home");
  let root = $state("");
  /** A recent scan is being taken from its file, or Windows is asked for the rights of the fast mode. */
  let waiting = $state("");
  let scanning = $state(false);
  let stopping = $state(false);
  let cleaning = $state(false);
  let progress = $state<ScanProgress | null>(null);
  let summary = $state<ScanSummary | null>(null);
  /** The scan before this one, shown until this one ends. */
  let last = $state.raw<LastScan | null>(null);
  let since = $state(0);
  /** When the scan on screen ended, seconds since 1970. */
  let scannedAt = $state(0);
  let message = $state("");
  /** Why this scan is not the fast one, though the person wants it. */
  let slow = $state("");
  /** What can be cleaned; kept here so every screen speaks of the same offer. */
  let offer = $state<CleanupOffer | NoOffer | null | undefined>(undefined);

  /** The folder open on the map and in the list. */
  let path = $state<string[]>([]);
  let asList = $state(false);
  let category = $state<Category | null>(null);
  /** The list of files shows also what is small or not to be touched. */
  let everything = $state(false);
  let menu = $state<ItemMenu | null>(null);
  /** How many things, and how much, went to the Recycle Bin by hand since the scan. */
  let removed = $state(0);
  let moved = $state(0);
  /** Goes up when the person changes what is personal. */
  let sorted = $state(0);
  /** Kept here, so the search goes on while the person looks at another screen. */
  const twins = new DuplicateSearch();
  /** What is marked in the lists of the biggest and of the old things. */
  const marks = { files: new Marks(), old: new Marks() };
  const leftovers = new Leftovers();
  /** This copy was started just to scan with administrator rights, or the person said no to them. */
  let asked = false;
  /** The drive to scan as soon as the running scan stops. */
  let next: string | null = null;

  /** What the disk holds: by this scan, or by the one before while this one runs. */
  let shown = $derived(summary ?? (scanning ? (last?.summary ?? null) : null));
  /** The person must stay on this screen. */
  let busy = $derived(cleaning || updating !== null || waiting !== "" || leftovers.cleaning);
  let drive = $derived(drives.find((d) => d.root === root));
  let title = $derived.by(() => {
    const name = full ? sectionOf(view).title : NAMES[view];
    if (view === "home") return drive ? `Диск ${driveLetter(drive)}` : name;
    // With one drive there is nothing to tell apart.
    return drive && isOfDrive(view) && drives.length > 1 ? `${name}, диск ${driveLetter(drive)}` : name;
  });
  let others = $derived(drives.filter((d) => d.root !== root));

  async function loadOffer() {
    const of = summary;
    offer = undefined;
    const found = await loadCleanup();
    if (of === summary) offer = found; // else another scan has started since
  }

  /** Shows the drive: by its last scan if that is recent, else by a new one. */
  async function open(wanted: string) {
    if (scanning) return scan(wanted);
    clear(wanted);
    waiting = "Відкриваю минуле сканування…";
    const kept = await openKeptScan(wanted);
    waiting = "";
    // With administrator rights a new scan is quick and sees more.
    if (!kept || (fast && kept.summary.method === "walk")) return scan(wanted);
    summary = kept.summary;
    scannedAt = kept.at;
    await loadOffer();
  }

  /** Whether the program closes now, to open again with the rights the fast mode needs. */
  async function restarts(wanted: string): Promise<boolean> {
    if (fast !== false || asked || !wantsFast()) return false;
    asked = true;
    waiting = "Швидкий режим: чекаю на дозвіл Windows…";
    slow = (await restartAsAdmin(wanted)) ?? "";
    if (!slow) return true;
    waiting = "";
    return false;
  }

  function clear(wanted: string) {
    root = wanted;
    summary = null;
    offer = undefined;
    message = "";
    path = [];
    category = null;
    removed = 0;
    moved = 0;
    twins.reset();
    marks.files.turn(false);
    marks.old.turn(false);
  }

  async function scan(wanted: string) {
    if (scanning) {
      next = wanted;
      await stop();
      return;
    }
    clear(wanted);
    if (await restarts(wanted)) return;
    scanning = true;
    last = savedScan(wanted);
    since = Date.now();
    progress = null;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onScanProgress((p) => (progress = p));
      const outcome = await startScan(wanted);
      // Free space may have changed since the last look, for example after emptying the Recycle Bin.
      const fresh = await loadDrives();
      if (fresh.length > 0) drives = fresh;
      if (outcome.ok) {
        summary = outcome.summary;
        scannedAt = Math.round(Date.now() / 1000);
        saveScan(summary, scannedAt);
      } else message = failureMessage(outcome.failure);
    } catch {
      message = failureMessage("failed");
    } finally {
      unlisten?.();
      scanning = false;
      stopping = false;
    }
    if (next !== null) {
      const then = next;
      next = null;
      await scan(then);
    } else if (summary) {
      await loadOffer();
    }
  }

  async function stop() {
    stopping = true;
    await cancelScan();
  }

  function show(wanted: View) {
    if (wanted !== view) {
      marks.files.turn(false);
      marks.old.turn(false);
    }
    category = null;
    everything = false;
    view = wanted;
  }

  function choose(wanted: boolean) {
    full = wanted;
    keepFull(wanted);
  }

  function openCategory(chosen: Category) {
    view = "files";
    category = chosen;
    // The sum of the kind counts them all.
    everything = true;
  }

  function openOnMap(folders: string[]) {
    path = folders;
    asList = true;
    view = "map";
  }

  /** The things at `gone`, paths below the root, went to the Recycle Bin from a list. */
  function afterPicked(bytes: number, remaining: Partial<ScanSummary>, gone: string[]) {
    marks.files.drop(gone);
    marks.old.drop(gone);
    twins.drop(gone.map((path) => joinPath(root, [path])));
    afterMove(bytes, remaining);
  }

  /** Things went to the Recycle Bin, and `remaining` is what the disk holds now. */
  function afterMove(bytes: number, remaining: Partial<ScanSummary>) {
    if (summary) summary = { ...summary, ...remaining };
    removed += 1;
    moved += bytes;
    // A drive already cleaned keeps its note to scan again.
    if (offer !== "rescan") void loadOffer();
  }

  async function update(version: string) {
    updating = version;
    rememberTry(version);
    await installUpdate();
    // Still here, so it failed: go on with this version.
    updating = null;
    newer = version;
  }

  onMount(async () => {
    const looking = findUpdate();
    const wanted = await askedToScan();
    const elevated = await loadFastMode();
    if (wanted !== null) asked = true;
    if (wanted !== null && elevated) keepFast(true); // before the menu reads it
    fast = elevated;
    [info, drives] = await Promise.all([loadAppInfo(), loadDrives()]);
    loading = false;
    const version = await looking;
    // One try by itself for each version, so a broken installer cannot restart the program for ever.
    if (version && triedBefore(version)) newer = version;
    else if (version) await update(version);
    const first = drives.find((d) => d.root === wanted) ?? firstDrive(drives);
    if (first) await (wanted === null ? open : scan)(first.root);
  });
</script>

{#snippet windowsLeftovers()}
  <LeftoversCard state={leftovers} fast={fast === true} {root} />
{/snippet}

{#snippet scanned()}
  {#if scanning}
    <button type="button" class="btn" disabled={stopping} onclick={stop}>Зупинити</button>
  {:else}
    {#if summary}<span class="quiet">Проскановано {formatWhen(scannedAt, new Date())}</span>{/if}
    <button type="button" class="ghost" disabled={cleaning || waiting !== ""} onclick={() => scan(root)}>Сканувати знову</button>
  {/if}
{/snippet}

<div class={["app", { simple: !full }]}>
  {#if full}<Sidebar {view} {busy} {newer} onview={show} onupdate={update} />{/if}
  <main>
    {#if updating}
      <h1>Оновлюю до {updating}</h1>
      <p role="status">Програма закриється й сама відкриється новою. Це до хвилини.</p>
    {:else if loading}
      <p class="quiet">Дивлюся, які диски є…</p>
    {:else if !drive}
      <h1>Чистильник</h1>
      <p class="quiet">Дисків не видно. Їх показує лише вікно програми у Windows.</p>
    {:else}
      <header>
        {#if !full && view !== "home"}
          <button type="button" class="ghost" disabled={busy} onclick={() => show("home")}><Icon name="back" />Назад</button>
        {/if}
        <h1 title={driveName(drive)}>{title}</h1>
        {#if isOfDrive(view)}
          {#each others as other (other.root)}
            <button type="button" class="btn" disabled={cleaning || stopping || waiting !== ""} title={driveName(other)} onclick={() => open(other.root)}>
              {driveLetter(other)} · вільно {formatBytes(other.free_bytes)}
            </button>
          {/each}
          {#if full || view !== "home"}{@render scanned()}{/if}
        {/if}
        {#if !full && view === "home"}
          {#if newer}<button type="button" class="btn" disabled={busy} onclick={() => newer && update(newer)}>Оновити до {newer}</button>{/if}
          <button type="button" class="ghost" disabled={busy} onclick={() => show("history")}><Icon name="history" />Історія</button>
          <button type="button" class="ghost" disabled={busy} onclick={() => show("settings")}><Icon name="gear" />Налаштування</button>
        {/if}
      </header>
      {#if full && sectionOf(view).views.length > 1}
        <Tabs views={sectionOf(view).views} {view} {busy} onview={show} />
      {/if}

      {#if view === "home" && full}
        <DriveBar {drive} categories={shown?.categories ?? null} />
      {/if}

      {#if view === "history"}
        <HistoryPanel />
      {:else if view === "settings"}
        <SettingsPanel {full} {fast} {busy} {root} {info} {newer} onfull={choose} onupdate={update} />
      {:else if view === "home" && !full}
        <div class="stage">
          <DriveRing {drive} categories={shown?.categories ?? null} />
          <div class="beside">
            {#if waiting}
              <p role="status">{waiting}</p>
            {:else if scanning}
              {#if slow}<p role="status" class="quiet">{slow}</p>{/if}
              <ScanStatus {root} {progress} fast={fast === true} {stopping} {last} {since} />
            {:else if !summary}
              <p role="status">{message}</p>
            {:else}
              <CleanCard {offer} plain onclean={() => show("clean")} />
            {/if}
          </div>
        </div>
        {#if summary}<SimpleHome scan={`${root} ${scannedAt}`} spare={twins.found?.spare_bytes ?? null} changed={removed + sorted} onview={show} />{/if}
        <footer>{@render scanned()}</footer>
      {:else if waiting}
        <p role="status">{waiting}</p>
      {:else if scanning}
        {#if slow}<p role="status" class="quiet">{slow}</p>{/if}
        <ScanStatus {root} {progress} fast={fast === true} {stopping} {last} {since} />
        {#if view === "home" && last}
          <p class="quiet">Поки що показую минулий результат: {formatWhen(last.at, new Date())}. Новий з'явиться сам.</p>
          <Overview
            {drive}
            summary={last.summary}
            offer={undefined}
            moved={0}
            removed={0}
            onopen={openOnMap}
            onclean={() => show("clean")}
            oncategory={openCategory}
            earlier
          />
        {/if}
      {:else if !summary}
        <p role="status">{message}</p>
      {:else if view === "home"}
        <Overview
          {drive}
          {summary}
          {offer}
          {moved}
          {removed}
          onopen={openOnMap}
          onclean={() => show("clean")}
          oncategory={openCategory}
        />
        <p class="quiet foot">
          Прочитано {summary.file_count.toLocaleString("uk-UA")} файлів за {formatDuration(summary.elapsed_ms)}{info
            ? ` · ${info.name} ${info.version}`
            : ""}
        </p>
      {:else if view === "map"}
        <div class="switch" role="group" aria-label="Як показати">
          <button type="button" aria-pressed={!asList} onclick={() => (asList = false)}>Плитки</button>
          <button type="button" aria-pressed={asList} onclick={() => (asList = true)}>Список</button>
        </div>
        {#if asList}
          <FolderView {root} bind:path {removed} onmenu={(target, at) => menu?.open(target, at)} />
        {:else}
          <DiskMap {root} bind:path {removed} onmenu={(target, at) => menu?.open(target, at)} />
        {/if}
      {:else if view === "files"}
        <BiggestFiles
          {root}
          categories={summary.categories.map((c) => c.category)}
          bind:category
          bind:all={everything}
          {removed}
          onmenu={(target, at) => menu?.open(target, at)}
          onopen={openOnMap}
          marks={marks.files}
          onmoved={afterPicked}
          bind:working={cleaning}
        />
      {:else if view === "crowded"}
        <CrowdedFolders {root} {removed} onmenu={(target, at) => menu?.open(target, at)} />
      {:else if view === "old"}
        <OldPanel
          {root}
          changed={removed + sorted}
          onmenu={(target, at) => menu?.open(target, at)}
          marks={marks.old}
          onmoved={afterPicked}
          bind:working={cleaning}
        />
      {:else if view === "programs"}
        <ProgramsPanel {root} onmenu={(target, at) => menu?.open(target, at)} />
      {:else if view === "personal"}
        <PersonalPanel {root} changed={removed + sorted} onmenu={(target, at) => menu?.open(target, at)} />
      {:else if view === "twins"}
        <DuplicatesPanel
          search={twins}
          onmenu={(target, at) => menu?.open(target, at)}
          onmoved={afterMove}
          bind:working={cleaning}
        />
      {:else}
        <CleanupPanel
          {offer}
          onrescan={() => scan(root)}
          oncleaned={loadOffer}
          leftovers={driveLetter(drive) === "C:" ? windowsLeftovers : undefined}
          busyElsewhere={leftovers.cleaning || leftovers.looking}
          bind:working={cleaning}
        />
      {/if}
    {/if}
    <ItemMenu
      bind:this={menu}
      {root}
      onsorted={() => {
        sorted += 1;
        // Marks set before may cover what is personal now.
        twins.reset();
        if (offer !== "rescan") void loadOffer();
      }}
      onremoved={(target, remaining) => {
        afterPicked(target.bytes, remaining, [pathOf(target)]);
      }}
    />
  </main>
</div>

<style>
  .app {
    display: flex;
    min-height: 100vh;
  }

  main {
    flex: 1;
    min-width: 0;
    box-sizing: border-box;
    padding: 18px 32px 12px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .simple main {
    max-width: 960px;
    margin: 0 auto;
    padding: 24px 32px 16px;
    gap: 16px;
  }

  footer {
    margin-top: auto;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .stage {
    display: flex;
    align-items: center;
    gap: 56px;
    padding: 4px 20px;
  }

  .beside {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .ghost {
    min-height: 44px;
    padding: 0 14px;
    display: flex;
    align-items: center;
    gap: 9px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    font: inherit;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }

  .ghost:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text);
  }

  .ghost:disabled {
    opacity: 0.55;
    cursor: default;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 12px;
  }

  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 600;
  }

  header h1 {
    flex: 1;
  }

  .foot {
    margin-top: auto;
  }
</style>
