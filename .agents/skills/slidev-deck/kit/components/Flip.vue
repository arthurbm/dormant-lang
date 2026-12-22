<!--
  Elements that change place and size between clicks, moving there instead of
  vanishing and reappearing: a general formula stepping aside for one
  instance of it, a term leaving a sentence to head a table, an item of a
  list growing into the slide's subject.

  Motion: where an element went, so the audience sees it is the same one.

  <Flip :step="$clicks" class="bound">
    <div data-flip class="bound__general"> … </div>
    <div data-flip class="bound__instance"> … </div>
  </Flip>

  The slide lays out each step itself, in its own style: the piece carries
  the step on its root as `data-step`, so `.bound[data-step="1"]
  .bound__general { grid-column: 1; font-size: 32px }` places an element at
  step 1. At each click every element marked `data-flip` moves from where it
  was to where the new step puts it, growing or shrinking on the way; one that
  was not shown fades in once the others have moved. Pass the click count as
  `step`. The layout holds at step 1 by default. For more positions set
  `:last="2"` to the final layout step and give the slide at least that many
  clicks. Mark HTML boxes, wrapping an SVG in one to give it a layout width.

  Each element ends exactly in its place for the step, with no transform
  left (the editable PowerPoint export keeps it as an element, not a
  picture). Give a moved element a box that hugs its content (`width:
  fit-content`) so its shape stays the same and only its size changes; a box
  that changes shape is stretched on the way. Keep the piece's own box the
  same size at every step: what sits below it is laid out by the slide and
  would jump. In print, under reduced motion and outside play mode each
  element is in its place at once.

  Optional CSS variables: --flip-duration (800ms).
-->
<script setup>
import { computed, onBeforeUpdate, onMounted, onUpdated, ref } from 'vue'
import { useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  step: { type: Number, default: 0 },
  last: { type: Number, default: 1 },
})

const at = computed(() => Math.max(0, Math.min(props.last, Math.floor(props.step))))

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()

const root = ref(null)
let ready = false

// Motion only where someone watches it happen: in play mode and the
// presenter, never in print, in the overview, or under reduced motion.
function still() {
  return !ready
    || isPrintMode.value
    || !['slide', 'presenter', 'previewNext'].includes($renderContext.value)
    || window.matchMedia('(prefers-reduced-motion: reduce)').matches
}

const items = () => [...(root.value?.querySelectorAll('[data-flip]') ?? [])]
const flights = new WeakMap()
let before = null

// Where each element is seen just before the step changes, mid-move included.
// A slide Slidev keeps ready beside the one shown has no layout: it takes
// its new step with nothing to move from.
onBeforeUpdate(() => {
  const laidOut = root.value?.getBoundingClientRect().width > 0
  before = still() || !laidOut ? null : new Map(items().map((el) => [el, el.getBoundingClientRect()]))
})

// Where each element is laid out now, and the move from where it was seen:
// set before the browser paints, so no frame shows it in its new place first.
onUpdated(() => {
  if (!before) return
  const seen = before
  before = null
  const time = getComputedStyle(root.value).getPropertyValue('--flip-duration').trim()
  const duration = /^(?:\d*\.)?\d+m?s$/i.test(time)
    ? parseFloat(time) * (/ms$/i.test(time) ? 1 : 1000)
    : 800
  for (const el of items()) {
    flights.get(el)?.cancel()
    flights.delete(el)
    if (!duration) continue
    const was = seen.get(el)
    const now = el.getBoundingClientRect()
    if (!now.width || !now.height || !el.offsetWidth) continue
    if (!was?.width || !was?.height) {
      flights.set(el, el.animate([{ opacity: 0 }, { opacity: 1 }], {
        duration: duration / 2, delay: duration / 2, easing: 'ease-out', fill: 'backwards',
      }))
      continue
    }
    // From the screen's pixels to the element's own, whatever the scale the
    // slide is shown at.
    const k = now.width / el.offsetWidth
    const dx = (was.left - now.left) / k
    const dy = (was.top - now.top) / k
    const sx = was.width / now.width
    const sy = was.height / now.height
    if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5 && Math.abs(sx - 1) < 0.002 && Math.abs(sy - 1) < 0.002) continue
    flights.set(el, el.animate([
      { transformOrigin: '0 0', transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})` },
      { transformOrigin: '0 0', transform: 'none' },
    ], { duration, easing: 'cubic-bezier(0.77, 0, 0.175, 1)' }))
  }
})

onMounted(() => {
  // Nothing moves until the slide has been drawn at the step it opened on.
  requestAnimationFrame(() => requestAnimationFrame(() => { ready = true }))
})
</script>

<template>
  <div ref="root" class="flip" :data-step="at">
    <slot />
  </div>
</template>

<style scoped>
.flip {
  position: relative;
}
</style>
