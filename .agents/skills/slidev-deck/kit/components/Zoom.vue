<!--
  A large figure seen whole, then from closer, one region per click: the
  overview first, then the part that carries the point, then across to the
  part it is compared with. The audience keeps its bearings because the view
  moves rather than cuts.

  Motion: where a detail sits in the whole, and the way to the next one.

  <Zoom :step="$clicks" :width="860" :height="320" :regions="[[40, 100, 300, 112], [480, 100, 300, 112]]">
    <rect x="40" y="120" width="720" height="60" />
    <text x="60" y="160">ada</text>
  </Zoom>

  Write the figure's SVG elements inside the piece, in the coordinates of a
  `width` by `height` canvas; the piece draws the SVG around them at that
  size (`label` gives it its accessible name). At step 0 the whole figure
  shows; at step k the view fills with region k of `regions`, each `[x, y,
  width, height]` in the figure's coordinates and centred when its shape
  differs from the view's. Pass the click count as `step` and set `clicks:`
  in the slide's frontmatter to the number of regions. The last region is the
  frame print shows: end on one that holds the slide's point, or on the
  whole figure, [0, 0, width, height].

  A text the view does not show whole is hidden while the view is there, so
  no label shows cut in half: draw each region so the labels that matter in
  it fall inside. Text grows with the view, so text that reads at the whole
  figure reads closer in. In print, under reduced motion and outside play mode the view is at its region at once.

  Optional CSS variables: --zoom-duration (1000ms).
-->
<script setup>
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { onSlideEnter, useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  width: { type: Number, required: true },
  height: { type: Number, required: true },
  regions: { type: Array, default: () => [] },
  step: { type: Number, default: 0 },
  label: { type: String, default: undefined },
})

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()

// Motion only where someone watches it happen: in play mode and the
// presenter, never in print or in the overview.
const moving = () => !isPrintMode.value && ['slide', 'presenter', 'previewNext'].includes($renderContext.value)

// The region in view: the whole figure at step 0, region k at step k.
const region = computed(() => {
  const k = Math.max(0, Math.min(Math.floor(props.step), props.regions.length))
  return k === 0 ? [0, 0, props.width, props.height] : props.regions[k - 1]
})

const view = computed(() => {
  const [x, y, w, h] = region.value
  const scale = Math.min(props.width / w, props.height / h)
  return {
    x, y, w, h, scale,
    dx: (props.width - w * scale) / 2 - x * scale,
    dy: (props.height - h * scale) / 2 - y * scale,
  }
})

const transform = computed(() => {
  const { dx, dy, scale } = view.value
  return `translate(${dx}px, ${dy}px) scale(${scale})`
})

const root = ref(null)
const ready = ref(false)

// Each text's box in the figure's coordinates. A slide Slidev keeps ready
// beside the one shown has no layout yet, so the boxes are read again at each
// change of view, when the slide is on screen.
function textBoxes() {
  const layer = root.value?.querySelector('.zoom__layer')
  const toScreen = layer?.getScreenCTM()
  if (!toScreen || !layer.getBoundingClientRect().width) return null
  const toLayer = toScreen.inverse()
  return [...layer.querySelectorAll('text')].map((el) => {
    const box = el.getBBox()
    const m = toLayer.multiply(el.getScreenCTM())
    const corners = [[box.x, box.y], [box.x + box.width, box.y], [box.x, box.y + box.height], [box.x + box.width, box.y + box.height]]
      .map(([px, py]) => new DOMPoint(px, py).matrixTransform(m))
    return {
      el,
      left: Math.min(...corners.map((c) => c.x)), right: Math.max(...corners.map((c) => c.x)),
      top: Math.min(...corners.map((c) => c.y)), bottom: Math.max(...corners.map((c) => c.y)),
    }
  })
}

// The view shows a text whole, or hides it.
function hideCut() {
  const texts = textBoxes()
  if (!texts) return
  const { scale, dx, dy } = view.value
  const [x0, y0] = [-dx / scale, -dy / scale]
  const [x1, y1] = [x0 + props.width / scale, y0 + props.height / scale]
  const slack = 1 / scale
  for (const text of texts) {
    const whole = text.left >= x0 - slack && text.right <= x1 + slack && text.top >= y0 - slack && text.bottom <= y1 + slack
    text.el.classList.toggle('zoom__cut', !whole)
  }
}

onMounted(async () => {
  hideCut()
  document.fonts.ready.then(hideCut)
  await nextTick()
  if (moving()) requestAnimationFrame(() => requestAnimationFrame(() => { ready.value = true }))
})

onSlideEnter(hideCut)
watch(view, hideCut)
</script>

<template>
  <svg
    ref="root"
    class="zoom"
    :class="{ 'zoom--moving': ready }"
    :viewBox="`0 0 ${width} ${height}`"
    :width="width"
    :height="height"
    role="img"
    :aria-label="label"
  >
    <g class="zoom__layer" :style="{ transform }">
      <slot />
    </g>
  </svg>
</template>

<style scoped>
.zoom {
  display: block;
  overflow: hidden;
}

.zoom__layer {
  transform-box: view-box;
  transform-origin: 0 0;
}

.zoom__layer :deep(.zoom__cut) {
  visibility: hidden;
}

/* Visibility changes at the far end of the move: a text appears as the view
   starts toward it, and disappears once the view has left it. */
.zoom--moving .zoom__layer {
  transition: transform var(--zoom-duration, 1000ms) cubic-bezier(0.77, 0, 0.175, 1);
}

.zoom--moving .zoom__layer :deep(text) {
  transition: visibility var(--zoom-duration, 1000ms) step-end;
}

.zoom--moving .zoom__layer :deep(text:not(.zoom__cut)) {
  transition: visibility 0ms;
}

@media (prefers-reduced-motion: reduce) {
  .zoom--moving .zoom__layer,
  .zoom--moving .zoom__layer :deep(text),
  .zoom--moving .zoom__layer :deep(text:not(.zoom__cut)) {
    transition: none;
  }
}
</style>
