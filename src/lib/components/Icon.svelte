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
    sun: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.4 1.4M17.6 17.6L19 19M19 5l-1.4 1.4M6.400 17.600L5 19",
    moon: "M20 14.500A8.500 8.500 0 0 1 9.500 4a8.500 8.500 0 1 0 10.500 10.500z",
    update: "M12 4v11M7 10l5 5 5-5M5 20h14",
    chevron: "M9 6l6 6-6 6",
    game: "M7 7h10a5 5 0 0 1 0 11H7A5 5 0 0 1 7 7zM7 11v3M5.500 12.500h3M16 12h.01M18 14h.01",
    video: "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM10 9l5 3-5 3z",
    app: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    windows: "M4 5l7-1v7H4zM13 4l7-1v8h-7zM4 13h7v7l-7-1zM13 13h7v8l-7-1z",
    file: "M6 3h8l4 4v14H6zM14 3v4h4",
    archive: "M3 4h18v5H3zM5 9v11h14V9M10 13h4",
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
