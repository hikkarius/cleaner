<script lang="ts">
  import { tick } from "svelte";
  import { openRecycleBin } from "#lib/cleanup.ts";
  import { formatBytes } from "#lib/format.ts";
  import { addPersonal, setPersonal, themeOf, THEMES, type Theme } from "#lib/personal.ts";
  import { canOpen, menuPlace, openFile, openFolder, recycleEntry, REFUSALS, showInExplorer, type At, type Target } from "#lib/pick.ts";
  import { joinPath, type ScanSummary } from "#lib/scan.ts";
  import PutBackButton from "./PutBackButton.svelte";

  let {
    root,
    onremoved,
    onsorted,
  }: {
    root: string;
    /** The thing is in the Recycle Bin; `remaining` is what the disk holds now. */
    onremoved: (target: Target, remaining: Partial<ScanSummary>) => void;
    /** A folder has become personal, moved to another theme or is personal no more. */
    onsorted: () => void;
  } = $props();

  let menu = $state<HTMLDivElement | null>(null);
  let dialog = $state<HTMLDialogElement | null>(null);
  let target = $state<Target | null>(null);
  let place = $state<At>({ x: 0, y: 0 });
  let moving = $state(false);
  let failure = $state("");
  /** The theme of a personal thing; null for any other. */
  let theme = $state<Theme | null>(null);
  /** Whether the menu shows the themes to choose from. */
  let choosing = $state(false);
  /** Windows showed the personal thing to the person, so they may say that they looked through it. */
  let seen = $state(false);
  /** The person says that they looked through a personal thing. */
  let reviewed = $state(false);
  /** A line at the bottom of the window about what has just been done. */
  let note = $state<{ text: string; at: number | null } | null>(null);
  /** Whether it is a file to look at, so the program opens it. */
  let opens = $state(false);

  let path = $derived(target ? joinPath(root, [...target.folders, target.name]) : "");

  /** Whether a mouse button, a pen or a finger is down now. */
  let pressed = false;

  /** Opens the menu for `of`, near `at`. */
  export async function open(of: Target, at: At) {
    choosing = false;
    [theme, opens] = await Promise.all([themeOf(of), !of.is_folder && canOpen(of.name)]);
    target = of;
    await tick();
    // The end of a press closes any menu opened during it, so the menu waits for that end.
    if (pressed) await new Promise<void>((done) => addEventListener("pointerup", () => setTimeout(done), { once: true }));
    if (!menu) return;
    menu.showPopover();
    fit(at);
    menu.querySelector<HTMLElement>("button")?.focus();
  }

  function fit(at: At) {
    if (menu) place = menuPlace(at, { w: menu.offsetWidth, h: menu.offsetHeight }, { w: innerWidth, h: innerHeight });
  }

  async function choose() {
    choosing = !choosing;
    await tick();
    fit(place); // the longer menu may not fit where the short one did
  }

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || !menu) return;
    event.preventDefault();
    const items = [...menu.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const now = items.indexOf(document.activeElement as HTMLElement);
    items[(now + step + items.length) % items.length]?.focus();
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  /** `at` is the time of a clean-up that can be put back. */
  function say(text: string, at: number | null = null) {
    note = { text, at };
    linger();
  }

  function linger() {
    clearTimeout(timer);
    timer = setTimeout(() => (note = null), 12_000);
  }

  async function show() {
    menu?.hidePopover();
    if (target && !(await openFile(target))) say("Windows не відкрила файл. Можливо, його вже немає.");
  }

  async function reveal() {
    menu?.hidePopover();
    if (target && !(await showInExplorer(target))) say("Windows не відкрила Провідник.");
  }

  async function copy() {
    menu?.hidePopover();
    try {
      await navigator.clipboard.writeText(path);
      say("Шлях скопійовано.");
    } catch {
      say("Windows не дала скопіювати шлях.");
    }
  }

  /** Only the person's own folders can be sorted; those in OneDrive too, though they can't go from here. */
  let sortable = $derived(target?.is_folder && (target.refusal === null || target.refusal === "cloud"));

  async function look() {
    if (!target) return;
    seen = await (opens ? openFile(target) : target.is_folder ? openFolder(target) : showInExplorer(target));
    failure = seen ? "" : "Windows це не відкрила. Можливо, його вже немає: проскануй знову.";
  }

  async function add() {
    menu?.hidePopover();
    if (!target) return;
    const answer = await addPersonal([...target.folders, target.name]);
    if ("why" in answer) return say(answer.why);
    say(`Додано до особистого: ${THEMES[answer.theme].label}.`);
    onsorted();
  }

  async function sort(into: Theme | null) {
    menu?.hidePopover();
    if (!target) return;
    if (!(await setPersonal(target, into))) return say("Не вдалося запам'ятати. Спробуй ще раз.");
    say(into ? `Тепер у темі «${THEMES[into].label}».` : "Більше не в особистому.");
    onsorted();
  }

  function ask() {
    menu?.hidePopover();
    failure = "";
    seen = false;
    reviewed = false;
    dialog?.showModal();
  }

  async function move() {
    if (!target) return;
    const going = target;
    moving = true;
    const answer = await recycleEntry(going, reviewed);
    moving = false;
    if (typeof answer === "string") {
      failure = answer;
      return;
    }
    dialog?.close();
    say(`У Кошику: ${going.name}, ${formatBytes(going.bytes)}.`, answer.at);
    onremoved(going, answer.remaining);
  }
</script>

<svelte:window
  onpointerdowncapture={() => (pressed = true)}
  onpointerupcapture={() => (pressed = false)}
  onpointercancelcapture={() => (pressed = false)}
/>

<div bind:this={menu} popover="auto" role="menu" tabindex="-1" {onkeydown} style:left="{place.x}px" style:top="{place.y}px">
  {#if opens}<button type="button" role="menuitem" onclick={show}>Відкрити файл</button>{/if}
  <button type="button" role="menuitem" onclick={reveal}>Показати в Провіднику</button>
  <button type="button" role="menuitem" onclick={copy}>Скопіювати шлях</button>
  {#if sortable && theme === null}
    <button type="button" role="menuitem" onclick={add}>Додати до особистого</button>
  {:else if sortable}
    <button type="button" role="menuitem" aria-expanded={choosing} onclick={choose}>Змінити тему…</button>
    {#if choosing}
      <div class="themes">
        {#each Object.entries(THEMES) as [key, { label }] (key)}
          <button type="button" role="menuitemradio" aria-checked={key === theme} onclick={() => sort(key as Theme)}>{label}</button>
        {/each}
        <button type="button" role="menuitem" onclick={() => sort(null)}>Це не особисте</button>
      </div>
    {/if}
  {/if}
  <button type="button" role="menuitem" disabled={!!target?.refusal} onclick={ask}>Перемістити в Кошик…</button>
  {#if target?.refusal}<p class="quiet">{REFUSALS[target.refusal]}</p>{/if}
</div>

<dialog
  bind:this={dialog}
  aria-labelledby="pick-title"
  oncancel={(event) => {
    if (moving) event.preventDefault();
  }}
>
  {#if target}
    <h2 id="pick-title">Перемістити в Кошик?</h2>
    <p class="path">{target.is_folder ? "Папка " : ""}<strong>{path}</strong></p>
    <p>{formatBytes(target.bytes)}. {target.what}</p>
    <p class="quiet">
      {target.is_folder ? "Піде вся папка з усім, що в ній. " : ""}З Кошика її можна повернути, а місце звільниться, коли очистиш Кошик.
    </p>
    {#if theme}
      <div class="personal">
        <p><strong>Це особисте: {THEMES[theme].label}.</strong> Спершу відкрий і переглянь, тоді можна буде прибрати.</p>
        <button type="button" class="btn" onclick={look}>{target.is_folder ? "Відкрити папку" : opens ? "Відкрити файл" : "Показати в Провіднику"}</button>
        <label class={{ waits: !seen }}><input type="checkbox" disabled={!seen} bind:checked={reviewed} />Я переглянув, воно мені не потрібне</label>
      </div>
    {/if}
    <p role="status" class="failure">{failure}</p>
    <div class="actions">
      <button type="button" class="btn" disabled={moving} onclick={() => dialog?.close()}>{failure ? "Закрити" : "Скасувати"}</button>
      {#if !failure}
        <button type="button" class="btn primary" disabled={moving || (theme !== null && !reviewed)} onclick={move}>
          {moving ? "Переношу…" : "Перемістити в Кошик"}
        </button>
      {/if}
    </div>
  {/if}
</dialog>

<div class="note" role="status">
  {#if note}
    <div class="card">
      <p>{note.text}</p>
      {#if note.at !== null}
        <PutBackButton at={note.at} onback={linger} />
        <button type="button" class="btn" onclick={openRecycleBin}>Відкрити Кошик</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  [popover] {
    position: fixed;
    inset: auto;
    margin: 0;
    width: 264px;
    max-height: calc(100vh - 16px);
    overflow-y: auto;
    box-sizing: border-box;
    padding: 6px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--control);
    color: var(--text);
    box-shadow: 0 8px 28px rgb(0 0 0 / 35%);
  }

  [popover] button {
    display: block;
    width: 100%;
    min-height: 40px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  [popover] button:hover:not(:disabled),
  [popover] button:focus-visible {
    background: var(--hover);
  }

  [popover] button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  [popover] .quiet {
    padding: 0 12px 8px;
  }

  .themes {
    margin: 2px 0 6px 12px;
    border-left: 2px solid var(--border);
  }

  .themes [aria-checked="true"] {
    color: var(--accent);
    font-weight: 600;
  }

  .personal {
    margin: 12px 0;
    padding: 12px 14px;
    border: 1px solid var(--warn);
    border-radius: 10px;
  }

  .personal .waits {
    color: var(--muted);
    cursor: default;
  }

  .personal label {
    margin-top: 8px;
    min-height: 40px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }

  .personal input {
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
  }

  .path {
    overflow-wrap: anywhere;
  }

  .failure {
    color: var(--warn);
  }

  .failure:empty {
    display: none;
  }

  .note {
    position: fixed;
    right: 32px;
    bottom: 100px; /* above the bar of marked things */
    max-width: 480px;
  }

  .note > div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 12px;
    padding: 12px 16px;
    background: var(--control);
    box-shadow: 0 8px 28px rgb(0 0 0 / 35%);
  }

  .note p {
    margin: 0;
    width: 100%;
    overflow-wrap: anywhere;
  }
</style>
