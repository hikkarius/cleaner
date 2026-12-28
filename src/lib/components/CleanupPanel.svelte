<script lang="ts">
  import { formatBytes } from "$lib/format";
  import { formatDate } from "$lib/scan";
  import {
    chosenItems,
    chosenTotal,
    groupState,
    initialSelection,
    loadCleanup,
    recycleItems,
    setGroup,
    setItem,
    type CleanupGroup,
    type NoOffer,
    type Outcome,
  } from "$lib/cleanup";

  let { onrescan }: { onrescan: () => void } = $props();

  let groups = $state<CleanupGroup[] | null>(null);
  let generation = $state(0);
  let noOffer = $state<NoOffer | null>(null);
  let failed = $state(false);
  let selected = $state(new Set<number>());
  let open = $state(new Set<string>());
  let working = $state(false);
  let outcome = $state<Outcome | null>(null);
  let dialog = $state<HTMLDialogElement | null>(null);

  $effect(() => {
    loadCleanup().then((result) => {
      const offer = typeof result === "object" ? result : null;
      groups = offer?.groups ?? null;
      generation = offer?.generation ?? 0;
      noOffer = typeof result === "string" ? result : null;
      failed = result === null;
      selected = initialSelection(groups ?? []);
    });
  });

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

  async function confirm() {
    dialog?.close();
    working = true;
    outcome = await recycleItems(generation, [...selected]);
    failed = outcome === null;
    working = false;
  }
</script>

{#if outcome}
  <div class="done" role="status">
    <p class="big">У Кошику: {outcome.recycled.toLocaleString("uk-UA")} на {formatBytes(outcome.recycled_bytes)}.</p>
    {#if outcome.skipped > 0}
      <p>
        Залишились на місці: {outcome.skipped.toLocaleString("uk-UA")}. Вони зараз відкриті, змінились після сканування,
        не вміщаються в Кошик або вже не підходять під правила. Назавжди програма нічого не видаляє.
      </p>
    {/if}
    <p>Усе можна повернути з Кошика. Щоб побачити нові розміри, проскануй диск ще раз.</p>
    <button type="button" class="primary" onclick={onrescan}>Сканувати ще раз</button>
  </div>
{:else if noOffer === "rescan"}
  <p class="quiet" role="status">Диск уже прибирали після цього сканування. Проскануй його ще раз, щоб побачити нові розміри.</p>
  <button type="button" class="primary" onclick={onrescan}>Сканувати ще раз</button>
{:else if noOffer === "other_user"}
  <p class="quiet" role="status">
    Програма зараз працює від імені іншого облікового запису, ніж той, у який увійшли в Windows (так буває, коли права
    адміністратора дав інший запис). Щоб не чіпати чужі файли й чужий Кошик, прибирання тут вимкнене. Відкрий програму
    без швидкого режиму або з запису, який має права адміністратора.
  </p>
{:else if failed}
  <p class="quiet" role="status">Не вдалося. Проскануй диск ще раз і спробуй знову.</p>
{:else if groups === null}
  <p class="quiet">Шукаю, що можна прибрати…</p>
{:else if groups.length === 0}
  <p class="quiet">Тут нема чого прибирати: тимчасових файлів, кешів і старих інсталяторів не знайдено.</p>
{:else}
  <p class="quiet">Програма прибирає лише те, що створюється знову або що ти сам позначиш. Усе йде в Кошик.</p>
  <ul class="groups">
    {#each groups as group (group.group)}
      <li class="group">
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
    <button type="button" class="primary" disabled={total.count === 0 || working} onclick={() => dialog?.showModal()}>
      {working ? "Переношу в Кошик…" : "Прибрати…"}
    </button>
  </div>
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
    Усе піде в Кошик Windows, і будь-що звідти можна повернути. Перед перенесенням програма ще раз перевірить кожен шлях,
    а що не вміститься в Кошик, лишиться на місці.
  </p>
  <p class="note">
    Якщо Кошик уже майже повний, Windows сама звільнить місце, прибравши з нього найстаріше. Якщо там є щось потрібне,
    спершу віднови це.
  </p>
  <div class="actions">
    <button type="button" onclick={() => dialog?.close()}>Скасувати</button>
    <button type="button" class="primary" onclick={confirm}>Перемістити в Кошик</button>
  </div>
</dialog>

<style>
  .quiet,
  .what,
  .meta {
    margin: 0;
    color: #9aa3b2;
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
    border-radius: 12px;
    background: #1b1f27;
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
    color: #9aa3b2;
  }

  .names li {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    color: #9aa3b2;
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
    accent-color: #2dd4bf;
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
    color: #2dd4bf;
    font: inherit;
    cursor: pointer;
  }

  .bar {
    position: sticky;
    bottom: 0;
    padding: 12px 14px;
    border-radius: 12px;
    background: #14201f;
    border: 1px solid #1f3b38;
  }

  .bar p,
  .done p,
  dialog p {
    margin: 0;
  }

  button {
    min-height: 44px;
    padding: 0 18px;
    border-radius: 10px;
    border: 1px solid #2e3441;
    background: #1e232d;
    color: #e8eaf0;
    font: inherit;
    cursor: pointer;
  }

  button.primary {
    border: none;
    background: #2dd4bf;
    color: #0e1014;
    font-weight: 600;
  }

  button:disabled {
    background: #262b36;
    color: #9aa3b2;
    cursor: default;
  }

  .done {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }

  .big {
    font-size: 18px;
    font-weight: 600;
  }

  dialog {
    max-width: 520px;
    padding: 22px;
    border: 1px solid #232833;
    border-radius: 16px;
    background: #171a21;
    color: #e8eaf0;
  }

  dialog::backdrop {
    background: rgba(0, 0, 0, 0.6);
  }

  dialog h2 {
    margin: 0 0 12px;
    font-size: 18px;
  }

  .sum {
    margin: 12px 0 !important;
  }

  .actions {
    margin-top: 16px;
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
