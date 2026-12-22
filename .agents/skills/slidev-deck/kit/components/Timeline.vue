<!--
  Events in order along one line, left to right: each a date (or any short
  marker of when) over a line of what happened. For a sequence in time, where
  the spacing and the order are the point; for steps with no dates, a
  numbered list or a diagram says it better.

  <Timeline :events="[
    { when: '1953', what: 'The first memo' },
    { when: '1956', what: 'The first paper' },
  ]" />

  Keep it to six events or fewer at the default canvas: each takes an equal
  share of the width, and the text wraps inside its share.

  Optional CSS variables: --timeline-size (the text, inherited by default),
  --timeline-gap (between events), --timeline-line (the line, the text colour
  at 40% by default), --timeline-mark (the dot of each event, Slidev's
  primary colour by default).
-->
<script setup>
defineProps({
  events: { type: Array, required: true },
  label: { type: String, default: 'Timeline' },
})
</script>

<template>
  <ol class="timeline" :aria-label="label" :style="{ gridTemplateColumns: `repeat(${events.length}, minmax(0, 1fr))` }">
    <li v-for="(event, i) in events" :key="i" class="timeline__event">
      <span class="timeline__when">{{ event.when }}</span>
      <span class="timeline__line" aria-hidden="true" />
      <span class="timeline__what">{{ event.what }}</span>
    </li>
  </ol>
</template>

<style scoped>
.timeline {
  --timeline-dot: 14px;
  position: relative;
  display: grid;
  column-gap: var(--timeline-gap, 32px);
  margin: 1em 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--timeline-size, inherit);
  line-height: 1.3;
}

/* All dates share the first row, even when one wraps. */
.timeline__line {
  position: relative;
  height: 2px;
  margin: calc(12px + var(--timeline-dot) / 2 - 1px) 0;
  background: var(--timeline-line, color-mix(in srgb, currentColor 40%, transparent));
}

.timeline__event:not(:last-child) .timeline__line {
  margin-right: calc(-1 * var(--timeline-gap, 32px));
}

.timeline__event {
  position: relative;
  display: grid;
  grid-row: 1 / 4;
  grid-template-rows: subgrid;
  margin: 0;
  padding: 0;
  min-width: 0;
}

.timeline__event::marker {
  content: none;
}

.timeline__when {
  font-weight: 650;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}

/* The dot of each event, on the line, under its date. */
.timeline__line::before {
  content: '';
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  width: var(--timeline-dot);
  height: var(--timeline-dot);
  border-radius: 50%;
  background: var(--timeline-mark, var(--slidev-theme-primary));
}

.timeline__what {
  overflow-wrap: break-word;
}
</style>
