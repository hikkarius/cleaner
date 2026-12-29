<script lang="ts">
  import { tick } from "svelte";
  import { openRecycleBin } from "#lib/cleanup.ts";
  import { formatBytes } from "#lib/format.ts";
  import { menuPlace, recycleEntry, REFUSALS, showInExplorer, type At, type Target } from "#lib/pick.ts";
  import { joinPath, type ScanSummary } from "#lib/scan.ts";

  let {
    root,
    onremoved,
  }: {
    root: string;
    /** The thing is in the Recycle Bin; `remaining` is what the disk holds now. */
    onremoved: (target: Target, remaining: Partial<ScanSummary>) => void;
  } = $props();

  let menu = $state<HTMLDivElement | null>(null);
  let dialog = $state<HTMLDialogElement | null>(null);
  let target = $state<Target | null>(null);
  let place = $state<At>({ x: 0, y: 0 });
  let moving = $state(false);
  let failure = $state("");
  /** A line at the bottom of the window about what has just been done. */
  let note = $state<{ text: string; bin: boolean } | null>(null);

  let path = $derived(target ? joinPath(root, [...target.folders, target.name]) : "");

  /** Whether a mouse button, a pen or a finger is down now. */
  let pressed = false;

  /** Opens the menu for `of`, near `at`. */
  export async function open(of: Target, at: At) {
    target = of;
    await tick();
    // The end of a press closes any menu opened during it, so the menu waits for that end.
    if (pressed) await new Promise<void>((done) => addEventListener("pointerup", () => setTimeout(done), { once: true }));
    if (!menu) return;
    menu.showPopover();
    place = menuPlace(at, { w: menu.offsetWidth, h: menu.offsetHeight }, { w: innerWidth, h: innerHeight });
    menu.querySelector<HTMLElement>("button")?.focus();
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
  function say(text: string, bin = false) {
    note = { text, bin };
    clearTimeout(timer);
    timer = setTimeout(() => (note = null), 8000);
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

  function ask() {
    menu?.hidePopover();
    failure = "";
    dialog?.showModal();
  }

  async function move() {
    if (!target) return;
    const going = target;
    moving = true;
    const answer = await recycleEntry(going);
    moving = false;
    if (typeof answer === "string") {
      failure = answer;
      return;
    }
    dialog?.close();
    say(`У Кошику: ${going.name}, ${formatBytes(going.bytes)}.`, true);
    onremoved(going, answer);
  }
</script>

<svelte:window
  onpointerdowncapture={() => (pressed = true)}
  onpointerupcapture={() => (pressed = false)}
  onpointercancelcapture={() => (pressed = false)}
/>

<div bind:this={menu} popover="auto" role="menu" tabindex="-1" {onkeydown} style:left="{place.x}px" style:top="{place.y}px">
  <button type="button" role="menuitem" onclick={reveal}>Показати в Провіднику</button>
  <button type="button" role="menuitem" onclick={copy}>Скопіювати шлях</button>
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
    <p role="status" class="failure">{failure}</p>
    <div class="actions">
      <button type="button" class="btn" disabled={moving} onclick={() => dialog?.close()}>{failure ? "Закрити" : "Скасувати"}</button>
      {#if !failure}
        <button type="button" class="btn primary" disabled={moving} onclick={move}>
          {moving ? "Переношу…" : "Перемістити в Кошик"}
        </button>
      {/if}
    </div>
  {/if}
</dialog>

<div class="note" role="status">
  {#if note}
    <p class="card">
      {note.text}
      {#if note.bin}<button type="button" onclick={openRecycleBin}>Відкрити Кошик</button>{/if}
    </p>
  {/if}
</div>

<style>
  [popover] {
    position: fixed;
    inset: auto;
    margin: 0;
    width: 264px;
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
    bottom: 20px;
    max-width: 480px;
  }

  .note p {
    margin: 0;
    padding: 12px 16px;
    background: var(--control);
    box-shadow: 0 8px 28px rgb(0 0 0 / 35%);
    overflow-wrap: anywhere;
  }

  .note button {
    margin-left: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
</style>
