<!--
  The closing slide: what the audience should keep, left on screen while the
  questions run. Write a `# ` title and a short list, two to four points, each
  a sentence that stands on its own; they are set larger than body text, so
  they read from the back of the room for as long as the slide stays up.

  Anything after `::link::` goes beside the points, for where to find the
  slides or more: a QrLink, an address, a contact.

  ---
  layout: takeaways
  ---

  # A title that states the whole Presentation's point

  1. The first thing to keep.
  2. The second.

  ::link::

  <QrLink url="https://example.com/slides" />

  Every point is on screen when the slide arrives: no click reveals, since
  the slide is left up and anyone may look at it at any time.

  Optional CSS variables: --takeaways-size (the points, 1.2 times the text by
  default), --takeaways-gap (between points), --takeaways-number-color.
-->
<template>
  <div class="slidev-layout takeaways">
    <div class="takeaways__main"><slot /></div>
    <aside v-if="$slots.link" class="takeaways__link"><slot name="link" /></aside>
  </div>
</template>

<style scoped>
/* The title takes the full width; the points and the link share the row
   under it. The slot's own wrapper steps aside so its children sit on the
   grid. */
.slidev-layout.takeaways {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  grid-template-rows: auto 1fr;
  column-gap: 48px;
  align-content: start;
  box-sizing: border-box;
  height: 100%;
}

.takeaways__main {
  display: contents;
}

.takeaways__main :slotted(h1) {
  grid-column: 1 / -1;
  margin-top: 0;
}

.takeaways__main :slotted(:not(h1)) {
  grid-column: 1;
}

.takeaways__main :slotted(:is(ol, ul)) {
  display: block;
  margin: 0.5em 0 0;
  padding-left: 1.4em;
  font-size: var(--takeaways-size, 1.2em);
  line-height: 1.3;
}

/* Numbers and bullets are set here: some themes' resets remove them. */
.takeaways__main :slotted(ol) {
  list-style: decimal;
}

.takeaways__main :slotted(ul) {
  list-style: disc;
}

.takeaways__main :slotted(li) {
  display: list-item;
  margin: 0;
  padding-left: 0.3em;
  font-size: inherit;
  line-height: inherit;
}

.takeaways__main :slotted(li + li) {
  margin-top: var(--takeaways-gap, 16px);
}

.takeaways__main :slotted(li)::marker {
  color: var(--takeaways-number-color, currentColor);
  font-variant-numeric: tabular-nums;
}

.takeaways__link {
  grid-column: 2;
  grid-row: 2;
  align-self: start;
  margin-top: 0.5em;
}
</style>
