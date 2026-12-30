<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import { formatDate } from "#lib/scan.ts";
  import {
    cancelCleanup,
    chosenItems,
    chosenTotal,
    closeProgramsHelps,
    groupState,
    initialSelection,
    leftByReason,
    onCleanupProgress,
    openRecycleBin,
    recycleItems,
    setGroup,
    setItem,
    type CleanupProgress,
    type CleanupOffer,
    type NoOffer,
    type Outcome,
  } from "#lib/cleanup.ts";
  import PutBackButton from "./PutBackButton.svelte";

  let {
    offer,
    onrescan,
    oncleaned,
    working = $bindable(),
  }: {
    /** What can be cleaned, or why not; undefined while it is being looked for. */
    offer: CleanupOffer | NoOffer | null | undefined;
    onrescan: () => void;
    /** Files have moved, so the offer is no longer true. */
    oncleaned: () => void;
    /** Files are moving to the Recycle Bin now, so the rest of the window must wait. */
    working: boolean;
  } = $props();

  let ready = $derived(offer && typeof offer === "object" ? offer : null);
  let groups = $derived(ready?.groups ?? null);
  let failed = $state(false);
  /** What is ticked; each new offer starts from its own ticks. */
  let selected = $derived(initialSelection(groups ?? []));
  let open = $state(new Set<string>());
  let progress = $state<CleanupProgress | null>(null);
  let stopping = $state(false);
  let binFailed = $state(false);
  let outcome = $state<Outcome | null>(null);
  let dialog = $state<HTMLDialogElement | null>(null);

  /** How many names of each group the confirmation lists before "і ще". */
  const CONFIRM_NAMES = 5;

  let total = $derived(chosenTotal(selected, groups ?? []));
  /** What is chosen in each group, for the confirmation. */
  let perGroup = $derived(
    (groups ?? [])
      .map((group) => ({
        group,
        chosen: chosenTotal(selected, [group]),
        // Installers are each the person's own choice, so every chosen one is named.
        names: chosenItems(selected, group, group.group === "installers" ? Infinity : CONFIRM_NAMES),
      }))
      .filter((g) => g.chosen.count > 0),
  );

  function toggleOpen(name: string) {
    const next = new Set(open);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    open = next;
  }

  /** How many things of each reason the result lists. */
  const LEFT_NAMES = 5;

  async function confirm() {
    dialog?.close();
    if (!ready) return;
    working = true;
    stopping = false;
    progress = null;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onCleanupProgress((p) => (progress = p));
      outcome = await recycleItems(ready.generation, [...selected]);
    } finally {
      unlisten?.();
      failed = outcome === null;
      working = false;
      oncleaned();
    }
  }

  async function stop() {
    stopping = true;
    await cancelCleanup();
  }

  async function openBin() {
    binFailed = !(await openRecycleBin());
  }
</script>

{#if working}
  <div class="done">
    <p class="big" role="status">{stopping ? "Зупиняю після цього файлу…" : "Переношу в Кошик…"}</p>
    <progress aria-label="Скільки перенесено" max={progress?.total ?? total.count} value={progress?.done ?? 0}></progress>
    <p>{(progress?.done ?? 0).toLocaleString("uk-UA")} з {(progress?.total ?? total.count).toLocaleString("uk-UA")}</p>
    <button type="button" class="btn" disabled={stopping} onclick={stop}>Зупинити</button>
  </div>
{:else if outcome}
  <div class="done">
    <p class="big" role="status">У Кошику: {outcome.recycled.toLocaleString("uk-UA")} на {formatBytes(outcome.recycled_bytes)}</p>
    {#if outcome.not_reached > 0}
      <p>Зупинено. Ще не чіпав: {outcome.not_reached.toLocaleString("uk-UA")}.</p>
    {/if}
    {#if outcome.recycled > 0}
      <p>
        Місце на диску звільниться, коли очистиш Кошик у Windows. Доти все можна повернути. Сама програма Кошик не очищає.
      </p>
    {/if}
    <div class="actions start">
      <button type="button" class="btn primary" onclick={openBin}>Відкрити Кошик</button>
      {#if outcome.at !== null}<PutBackButton at={outcome.at} />{/if}
      <button type="button" class="btn" onclick={onrescan}>Сканувати ще раз</button>
    </div>
    {#if binFailed}
      <p role="status">Windows не відкрила Кошик. Відкрий його значком на робочому столі.</p>
    {/if}
    {#if outcome.left.length > 0}
      <h3>Лишилось на місці: {outcome.left.length.toLocaleString("uk-UA")}</h3>
      {#if closeProgramsHelps(outcome.left)}
        <p>Щоб прибрати кеш, закрий програму, якій він належить, проскануй диск ще раз і повтори.</p>
      {/if}
      <ul class="summary">
        {#each leftByReason(outcome.left) as { reason, bytes, items } (reason)}
          <li>
            <div class="row"><span>{reason}: {items.length.toLocaleString("uk-UA")}</span><span>{formatBytes(bytes)}</span></div>
            <ul class="names">
              {#each items.slice(0, LEFT_NAMES) as item (item.path)}
                <li title={item.path}>{item.path}</li>
              {/each}
              {#if items.length > LEFT_NAMES}
                <li class="more">і ще {(items.length - LEFT_NAMES).toLocaleString("uk-UA")}</li>
              {/if}
            </ul>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{:else if offer === "rescan"}
  <p class="quiet" role="status">Диск уже прибирали після цього сканування. Проскануй його ще раз, щоб побачити нові розміри.</p>
  <button type="button" class="btn primary" onclick={onrescan}>Сканувати ще раз</button>
{:else if offer === "other_user"}
  <p class="quiet" role="status">
    Програма зараз працює від імені іншого облікового запису, ніж той, у який увійшли в Windows (так буває, коли права
    адміністратора дав інший запис). Щоб не чіпати чужі файли й чужий Кошик, прибирання тут вимкнене. Відкрий програму
    без швидкого режиму або з запису, який має права адміністратора.
  </p>
{:else if failed || offer === null}
  <p class="quiet" role="status">Не вдалося. Проскануй диск ще раз і спробуй знову.</p>
{:else if groups === null}
  <p class="quiet">Шукаю, що можна прибрати…</p>
{:else if groups.length === 0}
  <p class="quiet">Тут нема чого прибирати: тимчасових файлів, кешів і старих інсталяторів не знайдено.</p>
{:else}
  <p class="quiet">Програма прибирає лише те, що створюється знову або що ти сам позначиш. Усе йде в Кошик.</p>
  <ul class="groups">
    {#each groups as group (group.group)}
      <li class="group card">
        <div class="head">
          <label class="check">
            <input
              type="checkbox"
              checked={groupState(selected, group) === "all"}
              indeterminate={groupState(selected, group) === "some"}
              onchange={(e) => (selected = setGroup(selected, group, e.currentTarget.checked))}
            />
            <span class="title">{group.title}</span>
          </label>
          <span class="size">{formatBytes(group.bytes)}</span>
        </div>
        <p class="what">{group.what}</p>
        <button
          type="button"
          class="link"
          aria-expanded={open.has(group.group)}
          onclick={() => toggleOpen(group.group)}
        >
          {open.has(group.group) ? "Сховати список" : `Показати список (${group.ids.length.toLocaleString("uk-UA")})`}
        </button>
        {#if open.has(group.group)}
          <ul class="items">
            {#each group.items as item (item.id)}
              <li>
                <label class="check">
                  <input
                    type="checkbox"
                    checked={selected.has(item.id)}
                    onchange={(e) => (selected = setItem(selected, item.id, e.currentTarget.checked))}
                  />
                  <span class="path" title={item.path}>{item.is_folder ? "Папка · " : ""}{item.path}</span>
                </label>
                <span class="meta">{item.newest !== null ? `змінено ${formatDate(item.newest)}` : ""}</span>
                <span class="size">{formatBytes(item.bytes)}</span>
              </li>
            {/each}
          </ul>
          {#if group.ids.length > group.items.length}
            <p class="quiet">
              І ще {(group.ids.length - group.items.length).toLocaleString("uk-UA")} дрібніших: вони йдуть разом із усією
              групою.
            </p>
          {/if}
        {/if}
      </li>
    {/each}
  </ul>
  <div class="bar">
    <p>Вибрано: {total.count.toLocaleString("uk-UA")} на <strong>{formatBytes(total.bytes)}</strong></p>
    <button type="button" class="btn primary" disabled={total.count === 0} onclick={() => dialog?.showModal()}>
      Прибрати…
    </button>
  </div>
{/if}

{#if ready && ready.elsewhere.length > 0 && !working && !outcome && !failed}
  <section class="card elsewhere" aria-labelledby="elsewhere-title">
    <h2 id="elsewhere-title">Це краще прибрати в самих програмах</h2>
    <ul>
      {#each ready.elsewhere as cache (cache.title)}
        <li>
          <div><strong>{cache.title}</strong><p class="quiet">{cache.how}</p></div>
          <span class="size">{formatBytes(cache.bytes)}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<dialog bind:this={dialog} aria-labelledby="confirm-title">
  <h2 id="confirm-title">Перемістити в Кошик?</h2>
  <ul class="summary">
    {#each perGroup as { group, chosen, names } (group.group)}
      <li>
        <div class="row">
          <span>{group.title}: {chosen.count.toLocaleString("uk-UA")}</span><span>{formatBytes(chosen.bytes)}</span>
        </div>
        <ul class="names">
          {#each names.shown as item (item.id)}
            <li title={item.path}>{item.path}</li>
          {/each}
          {#if names.more > 0}
            <li class="more">і ще {names.more.toLocaleString("uk-UA")}</li>
          {/if}
        </ul>
      </li>
    {/each}
  </ul>
  <p class="sum">Разом: <strong>{formatBytes(total.bytes)}</strong></p>
  <p>
    Усе піде в Кошик Windows, і будь-що звідти можна повернути. Місце звільниться, коли очистиш Кошик. Перед перенесенням програма ще раз перевірить кожен шлях,
    а що не вміститься в Кошик, лишиться на місці.
  </p>
  <p class="note">
    Якщо Кошик уже майже повний, Windows сама звільнить місце, прибравши з нього найстаріше. Якщо там є щось потрібне,
    спершу віднови це.
  </p>
  <div class="actions">
    <button type="button" class="btn" onclick={() => dialog?.close()}>Скасувати</button>
    <button type="button" class="btn primary" onclick={confirm}>Перемістити в Кошик</button>
  </div>
</dialog>

<style>
  .elsewhere {
    padding: 12px 14px;
  }

  .elsewhere h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .elsewhere ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .elsewhere li {
    display: flex;
    gap: 20px;
    justify-content: space-between;
    padding: 10px 0;
  }

  .elsewhere li + li {
    border-top: 1px solid var(--border);
  }

  .elsewhere p {
    margin: 2px 0 0;
  }

  .what,
  .meta {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .groups,
  .items,
  .summary {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .group {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .head,
  .items li,
  .bar,
  .summary .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .names {
    list-style: none;
    margin: 4px 0 0;
    padding: 0 0 0 12px;
    font-size: 0.85em;
    color: var(--muted);
  }

  .names li {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    color: var(--muted);
    font-size: 0.9em;
  }

  .names .more {
    font-style: italic;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    min-width: 0;
    cursor: pointer;
  }

  .check input {
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
    flex: none;
  }

  .title {
    font-weight: 600;
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }

  .items li .check {
    flex: 1;
  }

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
    flex: none;
  }

  .link {
    align-self: flex-start;
    min-height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }

  .bar {
    position: sticky;
    bottom: 0;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--hero);
    border: 1px solid var(--hero-border);
  }

  .bar p,
  .done p {
    margin: 0;
  }

  .done {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }

  .done .summary {
    align-self: stretch;
  }

  .done h3 {
    margin: 8px 0 0;
    font-size: 15px;
    font-weight: 600;
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }

  .actions.start {
    margin: 4px 0;
    display: flex;
    gap: 10px;
  }

  .big {
    font-size: 18px;
    font-weight: 600;
  }

  .sum {
    margin: 12px 0 !important;
  }

</style>
