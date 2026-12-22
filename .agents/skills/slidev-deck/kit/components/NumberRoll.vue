<!--
  A number that rolls to its value at a click: it counts from the value it
  showed to the new one, so the audience sees how far it moved and in which
  direction, then holds still on the new value.

  Motion: the size and direction of a change in a value.

  <NumberRoll :step="$clicks" :values="[2, 4, 10]" />

  `values` holds the number shown at each step, from step 0; past the last
  one, the last holds. Pass the click count as `step` and set `clicks:` in the
  slide's frontmatter. `decimals` is the number of decimal places shown (by
  default, the most any value has, so 0.5 and 0.75 show as 0.50 and 0.75), and
  `locale` sets the separators (`en` by default: 1,000,000).

  The value is plain text in the slide's font, with figures of equal width, in
  a box as wide as the widest value, so nothing beside it moves as it counts.
  It counts on a Web Animations clock, so the measurement waits for it, and
  in print, under reduced motion and outside play mode it shows the value
  at once.

  Optional CSS variables: --number-roll-duration (800ms).
-->
<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  values: { type: Array, required: true },
  step: { type: Number, default: 0 },
  decimals: { type: Number, default: undefined },
  locale: { type: String, default: 'en' },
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

const target = computed(() => Number(props.values[Math.max(0, Math.min(Math.floor(props.step), props.values.length - 1))]))
function decimalPlaces(value) {
  const [mantissa, exponent = 0] = String(value).split('e')
  return (mantissa.split('.')[1]?.length ?? 0) - Number(exponent)
}
const places = computed(() => props.decimals ?? Math.max(0, ...props.values.map(decimalPlaces)))
const formatter = computed(() => new Intl.NumberFormat(props.locale, { minimumFractionDigits: places.value, maximumFractionDigits: places.value }))
const widest = computed(() => props.values.map((value) => formatter.value.format(value)).reduce((a, b) => (b.length > a.length ? b : a), ''))

const root = ref(null)
const shown = ref(target.value)
let roll = null

// cubic-bezier(0.23, 1, 0.32, 1), the strong ease-out for what arrives.
function easeOut(t) {
  const [x1, y1, x2, y2] = [0.23, 1, 0.32, 1]
  const at = (a, b, s) => 3 * a * s * (1 - s) ** 2 + 3 * b * s ** 2 * (1 - s) + s ** 3
  let lo = 0
  let hi = 1
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2
    if (at(x1, x2, mid) < t) lo = mid
    else hi = mid
  }
  return at(y1, y2, (lo + hi) / 2)
}

function stop() {
  if (!roll) return
  cancelAnimationFrame(roll.frame)
  roll.clock.cancel()
  roll = null
}

watch(target, (to) => {
  const from = shown.value
  stop()
  if (still() || !root.value || from === to) {
    shown.value = to
    return
  }
  const time = getComputedStyle(root.value).getPropertyValue('--number-roll-duration').trim()
  const duration = /^(?:\d*\.)?\d+m?s$/i.test(time)
    ? parseFloat(time) * (/ms$/i.test(time) ? 1 : 1000)
    : 800
  if (!duration) {
    shown.value = to
    return
  }
  // An animation with no keyframes is a clock the page knows about: the
  // value follows its time, and it ends when the count does.
  const clock = root.value.animate([], { duration })
  const current = { clock, frame: 0 }
  const tick = () => {
    const t = Math.min(1, (clock.currentTime ?? 0) / duration)
    shown.value = from + (to - from) * easeOut(t)
    if (t < 1 && roll === current) current.frame = requestAnimationFrame(tick)
  }
  clock.finished.then(() => {
    if (roll !== current) return
    cancelAnimationFrame(current.frame)
    shown.value = to
    roll = null
  }, () => {})
  roll = current
  tick()
})

onBeforeUnmount(stop)
</script>

<template>
  <span ref="root" class="number-roll">
    <span class="number-roll__sizer" aria-hidden="true">{{ widest }}</span>
    <span class="number-roll__value">{{ formatter.format(shown) }}</span>
  </span>
</template>

<style scoped>
.number-roll {
  display: inline-grid;
  justify-items: end;
  font-variant-numeric: tabular-nums;
}

.number-roll__sizer,
.number-roll__value {
  grid-area: 1 / 1;
}

.number-roll__sizer {
  visibility: hidden;
}
</style>
