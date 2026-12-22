<!--
  A marker that travels along a path, one stretch per click: a lookup walking
  a table, a packet crossing a network, a value moving through a pipeline.
  The audience follows the route, not only where it ends.

  Motion: the route something takes, stop by stop.

  <Travel :step="$clicks">
    <svg viewBox="0 0 860 200" width="860" height="200" role="img" aria-label="…">
      <path data-travel-path d="M100 60 C 140 10, 180 10, 220 60 C 260 10, 300 10, 340 60" />
      <circle data-travel-marker r="12" />
    </svg>
  </Travel>

  Write the figure as an inline SVG inside the piece, with one path marked
  `data-travel-path` and one element marked `data-travel-marker`, drawn
  around the point (0, 0) and in the same coordinates as the path (not inside
  a transformed group of its own). Each command of the path after its first
  `M` is one stretch: the marker starts at the start of the path, and at click
  k it stands at the end of the k-th command. Pass the click count as `step`
  and set `clicks:` in the slide's frontmatter to the number of stretches.

  The path's own style decides whether the route shows; the marker moves at
  the ease-in-out of something crossing the slide and stops still at each
  stop. The marker is placed by a CSS transform worked out from the click
  count, so it lands on the same point whether the click is reached forward,
  backward or directly; a click taken mid-move sets off from where the
  marker is. In
  print, under reduced motion and outside play mode it stands at its stop
  at once.

  Optional CSS variables: --travel-duration (1000ms, the time one stretch
  takes; several stretches crossed at once take no longer).
-->
<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  step: { type: Number, default: 0 },
})

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()

// Motion only where someone watches it happen: in play mode and the
// presenter, never in print, in the overview, or under reduced motion.
function still() {
  return isPrintMode.value
    || !['slide', 'presenter', 'previewNext'].includes($renderContext.value)
    || window.matchMedia('(prefers-reduced-motion: reduce)').matches
}

const root = ref(null)
let path = null
let marker = null
let stops = [0]
let at = 0
let flight = null

// The length along the path at the end of each command: stop k is the end of
// the k-th command after the first move.
function measureStops() {
  const d = path.getAttribute('d') ?? ''
  const commands = d.match(/[a-df-z][^a-df-z]*/gi) ?? []
  const probe = path.cloneNode(false)
  probe.removeAttribute('data-travel-path')
  probe.setAttribute('visibility', 'hidden')
  path.parentNode.appendChild(probe)
  const lengths = [0]
  for (let k = 2; k <= commands.length; k++) {
    probe.setAttribute('d', commands.slice(0, k).join(' '))
    lengths.push(probe.getTotalLength())
  }
  probe.remove()
  return lengths
}

function stopFor(step) {
  return stops[Math.max(0, Math.min(Math.floor(step), stops.length - 1))]
}

function point(length) {
  const { x, y } = path.getPointAtLength(length)
  return `translate(${x}px, ${y}px)`
}

// cubic-bezier(0.77, 0, 0.175, 1), ease-in-out for what crosses the slide.
function easeInOut(t) {
  const [x1, y1, x2, y2] = [0.77, 0, 0.175, 1]
  const coordinate = (a, b, s) => 3 * a * s * (1 - s) ** 2 + 3 * b * s ** 2 * (1 - s) + s ** 3
  let lo = 0
  let hi = 1
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2
    if (coordinate(x1, x2, mid) < t) lo = mid
    else hi = mid
  }
  return coordinate(y1, y2, (lo + hi) / 2)
}

function travel(to) {
  let from = at
  if (flight) {
    // Clicked again before arriving: leave from where the marker is now.
    const t = Math.min(1, (flight.animation.currentTime ?? 0) / flight.duration)
    from = flight.from + (flight.to - flight.from) * easeInOut(t)
    flight.animation.cancel()
    flight = null
  }
  at = to
  marker.style.transform = point(to)
  if (still() || from === to) return
  const time = getComputedStyle(root.value).getPropertyValue('--travel-duration').trim()
  const duration = /^(?:\d*\.)?\d+m?s$/i.test(time)
    ? parseFloat(time) * (/ms$/i.test(time) ? 1 : 1000)
    : 1000
  if (!duration) return
  const frames = Array.from({ length: 41 }, (_, i) => ({ transform: point(from + (to - from) * easeInOut(i / 40)) }))
  const animation = marker.animate(frames, { duration })
  const current = { animation, from, to, duration }
  flight = current
  animation.finished.then(() => { if (flight === current) flight = null }, () => {})
}

onMounted(() => {
  path = root.value.querySelector('[data-travel-path]')
  marker = root.value.querySelector('[data-travel-marker]')
  if (!path || !marker) return
  stops = measureStops()
  at = stopFor(props.step)
  marker.style.transform = point(at)
})

watch(() => props.step, (step) => {
  if (path && marker) travel(stopFor(step))
})

onBeforeUnmount(() => flight?.animation.cancel())
</script>

<template>
  <div ref="root" class="travel">
    <slot />
  </div>
</template>

<style scoped>
.travel :deep([data-travel-marker]) {
  transform-box: view-box;
  transform-origin: 0 0;
}
</style>
