<script lang="ts">
  import { count, formatBytes } from "#lib/format.ts";
  import { openFolder, type At, type Target } from "#lib/pick.ts";
  import { loadPrograms, openRemover, startedLine, type Program, type Programs } from "#lib/programs.ts";
  import Icon from "./Icon.svelte";

  let { root, onmenu }: { root: string; onmenu: (target: Target, at: At) => void } = $props();

  let found = $state<Programs | null | undefined>(undefined);
  let message = $state("");
  /** Smaller programs free next to nothing, so they wait for a press. */
  const WORTH = 100 * 1024 * 1024;
  let small = $state(false);
  const now = Date.now() / 1000;

  let shown = $derived((found?.list ?? []).filter((program) => small || program.bytes >= WORTH));
  let less = $derived((found?.list.length ?? 0) - shown.length);
  let groups = $derived(
    [
      { title: "Ігри", icon: "game", list: shown.filter((program) => program.is_game) },
      { title: "Програми", icon: "app", list: shown.filter((program) => !program.is_game) },
    ].filter(({ list }) => list.length > 0),
  );

  const load = () => void loadPrograms().then((result) => (found = result));
  $effect(() => {
    void root;
    load();
  });

  function menu(program: Program, at: At) {
    const { folders, name, bytes, is_game } = program;
    const what = is_game ? "Гра." : "Програма.";
    onmenu({ folders, name, is_folder: true, bytes, refusal: is_game ? "game" : "program", what }, at);
  }

  async function remove(steam: number | null) {
    message = (await openRemover(steam)) ? "" : `Не вдалося відкрити ${steam === null ? "Параметри" : "Steam"}.`;
  }

  async function look(program: Program) {
    message = (await openFolder(program)) ? "" : "Windows не відкрила Провідник. Можливо, цього вже немає: проскануй знову.";
  }

  const place = ({ steam }: Program) => (steam === null ? "Відкрити в Параметрах" : "Відкрити в Steam");
  const total = (list: Program[]) => formatBytes(list.reduce((bytes, program) => bytes + program.bytes, 0));
</script>

<!-- Back from Steam or Settings, what was removed there leaves the list. -->
<svelte:window onfocus={load} />

{#if found === undefined}
  <p class="quiet">Дивлюся, що встановлено…</p>
{:else if found === null}
  <p role="status">Не вдалося прочитати. Проскануй диск ще раз.</p>
{:else}
  <p class="quiet">Скільки займає кожна гра й програма і коли ти її запускав. Давнє можна видалити в Steam або в Параметрах Windows.</p>
  <p role="status" class="quiet message">{message}</p>
  {#each groups as group (group.title)}
    <section aria-label={group.title}>
      <h2>{group.title} <span class="quiet">{total(group.list)}</span></h2>
      <ul>
        {#each group.list as program ([...program.folders, program.name].join("\\"))}
          <li
            oncontextmenu={(event) => {
              event.preventDefault();
              menu(program, { x: event.clientX, y: event.clientY });
            }}
          >
            <span class="icon"><Icon name={group.icon} /></span>
            <span class="text">
              <button type="button" class="name" title="Відкрити папку" onclick={() => look(program)}>{program.title}</button>
              <span class="quiet">{startedLine(program, now)}</span>
            </span>
            <button type="button" class="btn" aria-label="{place(program)}: {program.title}" onclick={() => remove(program.steam)}>
              {place(program)}
            </button>
            <span class="size">{formatBytes(program.bytes)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p>Великих ігор і програм на цьому диску не знайшов.</p>
  {/each}
  {#if less > 0}
    <div class="less">
      <p class="quiet">Сховано {count(less, "програму", "програми", "програм")}, менших за 100 МБ.</p>
      <button type="button" class="btn" onclick={() => (small = true)}>Показати дрібні</button>
    </div>
  {/if}
  <p class="quiet">
    {found.unplaced > 0 ? `Ще ${count(found.unplaced, "велика програма не каже", "великі програми не кажуть", "великих програм не кажуть")}, де вони лежать. ` : ""}Програм
    із Microsoft Store тут немає, а розміри без даних програм, тож в «Огляді» суми більші. Видаляє все це Steam або Windows, Клінер лише відкриє потрібне місце.
  </p>
{/if}

<style>
  p {
    margin: 0;
  }

  .message:empty {
    display: none;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  h2 {
    margin: 4px 0 0;
    font-size: 17px;
    font-weight: 600;
  }

  h2 .quiet {
    margin-left: 6px;
    font-weight: 400;
  }

  .less {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 64px;
    padding: 4px 12px;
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
    align-items: flex-start;
  }

  .text > * {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    padding: 0;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .name:hover {
    text-decoration: underline;
  }

  .name,
  .size {
    font-weight: 600;
  }

  .size {
    min-width: 72px;
    text-align: right;
  }

  li:hover {
    background: var(--hover);
  }

  li .btn {
    min-height: 40px;
    padding: 0 14px;
  }

  /* Only on the row in use, so the list stays calm; always where there is no pointer to rest on it. */
  @media (hover: hover) {
    li:not(:hover, :focus-within) .btn {
      opacity: 0;
    }
  }
</style>
