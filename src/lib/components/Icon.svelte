<script lang="ts" module>
  const PATHS: Record<string, string> = {
    home: "M3 11l9-8 9 8v10h-6v-6H9v6H3z",
    map: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM12 3v18M12 11h9",
    bars: "M5 20V11M12 20V4M19 20v-6",
    clean: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    bin: "M5 8h14l-1.5 12h-11zM8 8l2-4h4l2 4",
    twins: "M9 8h11v12H9zM15 8V4H4v12h5",
    history: "M4 5v5h5M4.6 10A8 8 0 1 1 4 13M12 8v5l3 2",
    bolt: "M13 3L5 14h6l-1 7 8-11h-6z",
    update: "M12 4v11M7 10l5 5 5-5M5 20h14",
    gear: "M10.300 3h3.400l.5 2.600 1.900 1.100 2.500-.9 1.700 2.900-2 1.700v2.200l2 1.700-1.700 2.900-2.500-.9-1.900 1.100-.5 2.600h-3.400l-.5-2.600-1.900-1.100-2.500.9-1.700-2.900 2-1.700v-2.200l-2-1.700 1.700-2.900 2.500.9 1.900-1.100zM12 9a2.700 2.700 0 1 0 0 5.400 2.700 2.700 0 0 0 0-5.400z",
    back: "M15 6l-6 6 6 6",
    chevron: "M9 6l6 6-6 6",
    game: "M7 7h10a5 5 0 0 1 0 11H7A5 5 0 0 1 7 7zM7 11v3M5.500 12.500h3M16 12h.01M18 14h.01",
    video: "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM10 9l5 3-5 3z",
    app: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    windows: "M4 5l7-1v7H4zM13 4l7-1v8h-7zM4 13h7v7l-7-1zM13 13h7v8l-7-1z",
    file: "M6 3h8l4 4v14H6zM14 3v4h4",
    archive: "M3 4h18v5H3zM5 9v11h14V9M10 13h4",
    person: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c0-4 4-6 8-6s8 2 8 6",
    study: "M2 9l10-5 10 5-10 5zM6 11v5c3 3 9 3 12 0v-5",
    people: "M9 4a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7zM2 20c0-4 3-6 7-6s7 2 7 6M16 4a3.500 3.500 0 0 1 0 7M18 14c3 .6 4 3 4 6",
    work: "M4 8h16v11H4zM9 8V5h6v3M4 13h16",
    photo: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4",
    folder: "M3 6h6l2 2h10v11H3z",
    changes: "M3 17l6-6 4 4 8-8M15 7h6v6",
    plus: "M12 5v14M5 12h14",
    clock: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3.500 2",
    spark: "M12 3l2 7 7 2-7 2-2 7-2-7-7-2 7-2z",
    other: "M5 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M17 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
  };
</script>

<script lang="ts">
  let { name, size = 20 }: { name: string; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
