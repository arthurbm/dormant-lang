<!--
  A link drawn between two elements already on the slide, one link per click:
  a term of a formula and the line of code that computes it, a label and the
  part of a figure it names. Each end is underlined and a line runs from one
  stroke into the other, so the audience sees which two things are the same.

  Motion: which two things on the slide correspond, drawn from one to the other.

  <Connect :step="$clicks" :links="[['.term-hash', '.line:nth-of-type(2)', 'bottom', 'right']]" />

  Each link is `[from, to]`, two CSS selectors for elements of the same slide,
  and optionally the side of each where the line meets it (`top`, `right`,
  `bottom` or `left`; by default the sides that face each other). A line of a
  code block is `.line:nth-of-type(k)`; a term inside a formula is marked in
  the math with `\htmlClass{term-hash}{h'(k)}` and selected as `.term-hash`.
  Link k is drawn from click k on: pass the click count as `step` and set
  `clicks:` in the slide's frontmatter to the number of links. The piece can
  sit anywhere on the slide; it draws over it and takes no room.

  The ends are measured on the slide as it is shown, in the canvas's own
  pixels, so the links hold at any window size, in the presenter and its
  preview, in the overview and in print, and follow the elements when the
  layout changes (a click that moves them, a font that loads late). In print,
  under reduced motion and outside play mode a link is there at once,
  without being drawn; under reduced motion it fades in.

  Optional CSS variables: --connect-color (Slidev's primary colour),
  --connect-width (2px), --connect-duration (700ms).
-->
<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onSlideEnter, useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  links: { type: Array, default: () => [] },
  step: { type: Number, default: 0 },
})

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()

// Motion only where someone watches it happen: in play mode and the
// presenter, never in print or in the overview.
const moving = () => !isPrintMode.value && ['slide', 'presenter', 'previewNext'].includes($renderContext.value)

// The room left between an element and the stroke that marks it.
const PAD = 3

const root = ref(null)
const ready = ref(false)
const drawn = ref([])
const shown = computed(() => Math.max(0, Math.floor(props.step)))

// The slide this instance is drawn on: the presenter draws the slide twice,
// and each copy links its own elements.
const slide = () => root.value?.closest('.slidev-page') ?? root.value?.parentElement

function find(selector) {
  if (!selector) return null
  try {
    return [...slide().querySelectorAll(selector)].find((el) => !root.value.contains(el)) ?? null
  } catch {
    return null
  }
}

// Each end is marked by a stroke along the side the line meets (under the
// element for a line that leaves sideways or downward, over it for one that
// leaves upward), and the line joins that stroke: at its middle for `top` and
// `bottom`, at its end for `left` and `right`, so the two read as one stroke.
// Returns the point the line leaves from, the direction it leaves in, and the
// mark, drawn toward that point for the first element and away from it for
// the second.
function end(b, side, first) {
  const y = side === 'top' ? b.top : b.bottom
  const x = { left: b.left, right: b.right }[side] ?? (b.left + b.right) / 2
  const normal = { top: [0, -1], bottom: [0, 1], left: [-1, 0], right: [1, 0] }[side]
  const [near, far] = side === 'left' ? [b.left, b.right] : [b.right, b.left]
  const mark = side === 'top' || side === 'bottom'
    ? `M${b.left} ${y} H${b.right}`
    : first ? `M${far} ${y} H${near}` : `M${near} ${y} H${far}`
  return { point: [x, y], normal, mark }
}

// The sides of two boxes that face each other.
function facing(a, b) {
  const gapX = Math.max(b.left - a.right, a.left - b.right)
  const gapY = Math.max(b.top - a.bottom, a.top - b.bottom)
  const centre = (box) => [(box.left + box.right) / 2, (box.top + box.bottom) / 2]
  const [[ax, ay], [bx, by]] = [centre(a), centre(b)]
  if (gapY >= gapX) return by >= ay ? ['bottom', 'top'] : ['top', 'bottom']
  return bx >= ax ? ['right', 'left'] : ['left', 'right']
}

const round = (n) => Math.round(n * 10) / 10

// What an element shows: its text from the first character that is not a
// space to the last (a line of code without its indentation), or its whole
// box when it holds no text.
function extent(target) {
  const walker = document.createTreeWalker(target, NodeFilter.SHOW_TEXT)
  let first = null
  let last = null
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent.trim() || node.parentElement?.closest('.katex-mathml')) continue
    first ??= node
    last = node
  }
  if (!first) return target.getBoundingClientRect()
  const range = document.createRange()
  range.setStart(first, first.textContent.search(/\S/))
  range.setEnd(last, last.textContent.trimEnd().length)
  return range.getBoundingClientRect()
}

// Every link's marks and line, in the piece's own pixels: the canvas's,
// whatever the scale the slide is shown at. A slide Slidev keeps ready beside
// the one shown has no layout, and is measured when it has one.
function measure() {
  const el = root.value
  const origin = el?.getBoundingClientRect()
  if (!origin?.width || !el.offsetWidth) return
  const k = origin.width / el.offsetWidth
  const box = (target) => {
    const r = extent(target)
    if (!r.width && !r.height) return null
    return {
      left: round((r.left - origin.left) / k - PAD), top: round((r.top - origin.top) / k - PAD),
      right: round((r.right - origin.left) / k + PAD), bottom: round((r.bottom - origin.top) / k + PAD),
    }
  }
  const next = props.links.map(([from, to, fromSide, toSide]) => {
    const [a, b] = [find(from), find(to)]
    if (!a || !b) return null
    watchSize(a)
    watchSize(b)
    const [boxA, boxB] = [box(a), box(b)]
    if (!boxA || !boxB) return null
    const [sideA, sideB] = facing(boxA, boxB)
    const sides = ['top', 'right', 'bottom', 'left']
    const start = end(boxA, sides.includes(fromSide) ? fromSide : sideA, true)
    const stop = end(boxB, sides.includes(toSide) ? toSide : sideB, false)
    const [[x0, y0], [nx0, ny0]] = [start.point, start.normal]
    const [[x3, y3], [nx3, ny3]] = [stop.point, stop.normal]
    // Each end leaves along its side for as far as the other end lies in
    // that direction, so the curve turns at the corner between them and never
    // runs past the other end into what lies beyond it.
    const reach0 = Math.max(16, (x3 - x0) * nx0 + (y3 - y0) * ny0)
    const reach3 = Math.max(16, (x0 - x3) * nx3 + (y0 - y3) * ny3)
    const d = `M${x0} ${y0} C${round(x0 + nx0 * reach0)} ${round(y0 + ny0 * reach0)} ${round(x3 + nx3 * reach3)} ${round(y3 + ny3 * reach3)} ${x3} ${y3}`
    return { d, from: start.mark, to: stop.mark }
  })
  if (JSON.stringify(next) !== JSON.stringify(drawn.value)) drawn.value = next
}

// Measures on every frame while anything on the slide moves (a transition, a
// click's reveal), and for `ms` after, so a link follows its ends as they go.
let frame = 0
let until = 0
function follow(ms = 300) {
  until = Math.max(until, performance.now() + ms)
  if (frame) return
  const tick = () => {
    frame = 0
    if (!root.value) return
    measure()
    const busy = slide()?.getAnimations({ subtree: true }).some((a) => a.playState === 'running'
      && Number.isFinite(a.effect?.getComputedTiming().endTime) && !root.value.contains(a.effect?.target))
    if (busy || performance.now() < until) frame = requestAnimationFrame(tick)
  }
  frame = requestAnimationFrame(tick)
}

const resized = new ResizeObserver(() => follow())
const sized = new WeakSet()
function watchSize(el) {
  if (sized.has(el)) return
  sized.add(el)
  resized.observe(el)
}
const changed = new MutationObserver((records) => {
  if (records.some((record) => !root.value?.contains(record.target))) follow()
})
const events = ['transitionrun', 'animationstart', 'load', 'error']
const moved = (event) => {
  if (!root.value?.contains(event.target)) follow()
}

let page = null
onMounted(() => {
  page = slide()
  measure()
  resized.observe(root.value)
  if (page) {
    changed.observe(page, { attributes: true, childList: true, subtree: true, characterData: true })
    for (const type of events) page.addEventListener(type, moved, true)
  }
  window.addEventListener('resize', moved)
  document.fonts.ready.then(() => follow())
  follow()
  if (moving()) requestAnimationFrame(() => requestAnimationFrame(() => { ready.value = true }))
})

onSlideEnter(() => follow())
watch(() => [props.step, props.links], () => follow(), { deep: true, flush: 'post' })

onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  resized.disconnect()
  changed.disconnect()
  if (page) for (const type of events) page.removeEventListener(type, moved, true)
  window.removeEventListener('resize', moved)
})
</script>

<template>
  <div ref="root" class="connect" :class="{ 'connect--moving': ready }" aria-hidden="true">
    <svg class="connect__svg" width="1" height="1">
      <g
        v-for="(link, i) in drawn"
        :key="i"
        class="connect__link"
        :class="{ 'connect__link--shown': i < shown }"
      >
        <template v-if="link">
          <path class="connect__end connect__end--from" :d="link.from" pathLength="1" />
          <path class="connect__line" :d="link.d" pathLength="1" />
          <path class="connect__end connect__end--to" :d="link.to" pathLength="1" />
        </template>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.connect {
  position: absolute;
  inset: 0;
  pointer-events: none;
  z-index: 1;
}

.connect__svg {
  position: absolute;
  left: 0;
  top: 0;
  overflow: visible;
}

.connect__line,
.connect__end {
  fill: none;
  stroke: var(--connect-color, var(--slidev-theme-primary));
  stroke-width: var(--connect-width, 2px);
  stroke-linecap: round;
  stroke-dasharray: 1 1;
  stroke-dashoffset: 1;
}

.connect__link {
  opacity: 0;
}

.connect__link--shown {
  opacity: 1;
}

.connect__link--shown .connect__line,
.connect__link--shown .connect__end {
  stroke-dashoffset: 0;
}

/* Drawn from the first element, along the line, to the second; withdrawn the
   other way, and hidden once withdrawn. */
.connect--moving .connect__link {
  transition: opacity 0s linear var(--connect-duration, 700ms);
}

.connect--moving .connect__link--shown {
  transition: opacity 0s;
}

.connect--moving .connect__end--from {
  transition: stroke-dashoffset calc(var(--connect-duration, 700ms) * 0.35) linear calc(var(--connect-duration, 700ms) * 0.65);
}

.connect--moving .connect__line {
  transition: stroke-dashoffset calc(var(--connect-duration, 700ms) * 0.5) cubic-bezier(0.77, 0, 0.175, 1) calc(var(--connect-duration, 700ms) * 0.25);
}

.connect--moving .connect__end--to {
  transition: stroke-dashoffset calc(var(--connect-duration, 700ms) * 0.35) linear;
}

.connect--moving .connect__link--shown .connect__end--from {
  transition-delay: 0s;
}

.connect--moving .connect__link--shown .connect__end--to {
  transition-delay: calc(var(--connect-duration, 700ms) * 0.65);
}

@media (prefers-reduced-motion: reduce) {
  .connect__line,
  .connect__end {
    stroke-dashoffset: 0;
  }

  .connect--moving .connect__link,
  .connect--moving .connect__link--shown {
    transition: opacity 200ms ease-out;
  }

  .connect--moving .connect__line,
  .connect--moving .connect__end {
    transition: none;
  }
}
</style>
