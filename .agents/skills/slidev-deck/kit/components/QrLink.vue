<!--
  A link the audience can take with them: a QR code for a phone, and the
  address written under it, as a link, for anyone who cannot scan (on a call,
  reading the PDF, at the back of the room).

  <QrLink url="https://example.com/slides" />

  The code is computed while the slides render, by `uqr`, and drawn as one SVG
  path, so it needs no network on the day and stays sharp at any size.
  `label` replaces the address written under the code; leave it out so the
  address is readable. `size` is the code's width on the canvas, 200 px by
  default: a phone reads a code from about ten times its width on the screen,
  so a larger room needs a larger code.

  Its colours are the one exception to taking colour from the theme: a QR
  code is read as dark modules on a light ground with a quiet margin around
  them, and many readers fail on an inverted code, so the code draws its own
  light tile under dark modules on any slide, dark ones included.

  Needs: uqr@^0.1.3

  Optional CSS variables: --qr-link-color (the modules, black by default),
  --qr-link-background (the tile, white by default), --qr-link-caption-size
  (the address, 18 px by default).
-->
<script setup>
import { computed } from 'vue'
import { encode } from 'uqr'

const props = defineProps({
  ariaName: { type: String, default: '' },
  url: { type: String, required: true },
  label: { type: String, default: '' },
  size: { type: Number, default: 200 },
})

// The quiet margin the QR standard asks for, in modules.
const QUIET = 4

const code = computed(() => encode(props.url, { ecc: 'M', border: 0 }))
const units = computed(() => code.value.size + 2 * QUIET)
const modules = computed(() => code.value.data
  .flatMap((row, y) => row.map((dark, x) => (dark ? `M${x + QUIET} ${y + QUIET}h1v1h-1z` : '')))
  .join(''))

// The address as written under the code: without its scheme, and free to
// break after a slash or a dot rather than inside a word.
const parts = computed(() => (props.label || props.url.replace(/^https?:\/\//, '')).split(/(?<=[/.])/))
</script>

<template>
  <figure class="qr-link" :style="{ width: `${size}px` }">
    <svg
      class="qr-link__code"
      :viewBox="`0 0 ${units} ${units}`"
      :width="size"
      :height="size"
      role="img"
      :aria-label="ariaName || `QR code for ${url}`"
      shape-rendering="crispEdges"
    >
      <rect class="qr-link__tile" :width="units" :height="units" />
      <path class="qr-link__modules" :d="modules" />
    </svg>
    <figcaption class="qr-link__caption">
      <a :href="url"><template v-for="(part, i) in parts" :key="i">{{ part }}<wbr></template></a>
    </figcaption>
  </figure>
</template>

<style scoped>
.qr-link {
  margin: 0;
}

.qr-link__code {
  display: block;
}

.qr-link__tile {
  fill: var(--qr-link-background, #fff);
}

.qr-link__modules {
  fill: var(--qr-link-color, #000);
}

.qr-link__caption {
  margin: 12px 0 0;
  font-size: var(--qr-link-caption-size, 18px);
  line-height: 1.3;
}
</style>
