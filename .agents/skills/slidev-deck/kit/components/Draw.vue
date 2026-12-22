<!--
  A figure drawn stroke by stroke, one group of strokes per click, so the
  audience sees it built in the order that explains it: the structure first,
  then what grows from it.

  Motion: the order in which a figure is built.

  <Draw :step="$clicks">
    <svg viewBox="0 0 860 300" width="860" height="300" role="img" aria-label="…">
      <rect x="20" y="20" width="120" height="260" />
      <path data-draw="1" d="M140 110 H260" />
      <text data-draw="1" x="270" y="118">ada</text>
    </svg>
  </Draw>

  Write the figure as an inline SVG inside the piece and mark each element
  with the click it appears at, `data-draw="1"`, `data-draw="2"`…; an element
  with no mark is there from the start. Pass the click count as `step` and
  set `clicks:` in the slide's frontmatter to the highest mark. A line, path,
  polyline, polygon, rect, circle or ellipse is drawn along its stroke; any
  other element (text, a group, an image) fades in. The elements of one click
  are drawn one after another, in the order they are written, so write an
  arrowhead after its line, as a stroke of its own: a `marker-end` shows
  before its line is drawn. Going back, the strokes of that click withdraw
  together.

  The figure's own style draws it (stroke, fill, colour); give each colour a
  fallback when the Presentation may change theme. In print, under reduced
  motion and outside play mode, each element is at its final state at
  once (under reduced motion, a click fades its strokes in).

  Optional CSS variables: --draw-duration (900ms, the time one click takes to
  draw all its strokes), --draw-withdraw (300ms, going back).
-->
<script setup>
import { onMounted, ref, watch } from 'vue'
import { useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  step: { type: Number, default: 0 },
})

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()

// Motion only where someone watches it happen: in play mode and the
// presenter, never in print or in the overview.
const moving = () => !isPrintMode.value && ['slide', 'presenter', 'previewNext'].includes($renderContext.value)

const GEOMETRY = new Set(['line', 'path', 'polyline', 'polygon', 'rect', 'circle', 'ellipse'])

const root = ref(null)
const ready = ref(false)
let marked = []

function apply() {
  for (const { el, at } of marked) el.classList.toggle('draw--drawn', at <= props.step)
}

onMounted(() => {
  const elements = [...root.value.querySelectorAll('[data-draw]')]
  const byClick = new Map()
  marked = elements.map((el) => {
    const at = Number(el.getAttribute('data-draw'))
    const stroke = GEOMETRY.has(el.tagName.toLowerCase()) && typeof el.getTotalLength === 'function'
    el.classList.add(stroke ? 'draw__stroke' : 'draw__fade')
    if (stroke) el.style.setProperty('--draw-length', String(Math.ceil(el.getTotalLength()) + 1))
    const group = byClick.get(at) ?? []
    group.push(el)
    byClick.set(at, group)
    return { el, at }
  })
  // The elements of one click share its time, one after another.
  for (const group of byClick.values()) {
    group.forEach((el, i) => {
      el.style.setProperty('--draw-order', String(i))
      el.style.setProperty('--draw-count', String(group.length))
    })
  }
  apply()
  // Transitions start only once the first state is in place, so nothing is
  // drawn when the slide opens at a later click.
  if (moving()) requestAnimationFrame(() => requestAnimationFrame(() => { ready.value = true }))
})

watch(() => props.step, apply)
</script>

<template>
  <div ref="root" class="draw" :class="{ 'draw--moving': ready }">
    <slot />
  </div>
</template>

<style scoped>
.draw {
  --draw-ease: cubic-bezier(0.23, 1, 0.32, 1);
}

.draw :deep(.draw__stroke) {
  stroke-dasharray: var(--draw-length, none);
  stroke-dashoffset: var(--draw-length, 0);
  opacity: 0;
}

.draw :deep(.draw__fade) {
  opacity: 0;
}

.draw :deep(.draw__stroke.draw--drawn) {
  stroke-dashoffset: 0;
  opacity: 1;
}

.draw :deep(.draw__fade.draw--drawn) {
  opacity: 1;
}

/* Going back: the click's strokes withdraw together. */
.draw--moving :deep(.draw__stroke) {
  transition:
    stroke-dashoffset var(--draw-withdraw, 300ms) var(--draw-ease),
    opacity 0ms linear var(--draw-withdraw, 300ms);
}

.draw--moving :deep(.draw__fade) {
  transition: opacity var(--draw-withdraw, 300ms) var(--draw-ease);
}

/* Going forward: each stroke in turn, in the order the figure is written. */
.draw--moving :deep(.draw__stroke.draw--drawn) {
  transition:
    stroke-dashoffset calc(var(--draw-duration, 900ms) / var(--draw-count, 1)) var(--draw-ease) calc(var(--draw-duration, 900ms) * var(--draw-order, 0) / var(--draw-count, 1)),
    opacity 0ms linear calc(var(--draw-duration, 900ms) * var(--draw-order, 0) / var(--draw-count, 1));
}

.draw--moving :deep(.draw__fade.draw--drawn) {
  transition: opacity calc(var(--draw-duration, 900ms) / var(--draw-count, 1)) var(--draw-ease) calc(var(--draw-duration, 900ms) * var(--draw-order, 0) / var(--draw-count, 1));
}

@media (prefers-reduced-motion: reduce) {
  .draw :deep(.draw__stroke) {
    stroke-dasharray: none;
  }

  .draw--moving :deep(.draw__stroke),
  .draw--moving :deep(.draw__fade),
  .draw--moving :deep(.draw__stroke.draw--drawn),
  .draw--moving :deep(.draw__fade.draw--drawn) {
    transition: opacity 150ms ease-out;
  }
}
</style>
