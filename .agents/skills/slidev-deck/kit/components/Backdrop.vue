<!--
  A quiet generative background for a cover or a section opener: faint lines
  laid out from a seed, drifting slowly behind the title while the slide is
  up. It is decoration, the one piece whose motion carries no meaning, so it
  stays off every slide that makes a point.

  Motion: nothing to read; a quiet life on the opening slides.

  <Backdrop />            (on the cover, or on a section opener)
  <Backdrop :seed="7" />

  Put it anywhere on the slide; it sits behind everything, over the whole
  slide. `seed` picks the layout of the lines, the same every time it renders
  (a different seed per section opener keeps them apart); `lines` sets how
  many (18 by default).

  It moves only while its slide is shown in play mode or the presenter:
  on a neighbouring slide, in the overview and in the presenter's preview it
  is paused, and in print and under reduced motion every line rests in its
  place. The lines take Slidev's primary colour at low
  opacity, so the text in front keeps its contrast; check it by eye on the
  slide, since the measurement takes the slide's background colour, not the
  lines, as what the text sits on.

  Optional CSS variables: --backdrop-color (Slidev's primary colour),
  --backdrop-opacity (0.22), --backdrop-duration (36s, one drift).
-->
<script setup>
import { computed } from 'vue'
import { useIsSlideActive, useNav, useSlideContext } from '@slidev/client'

const props = defineProps({
  seed: { type: Number, default: 1 },
  lines: { type: Number, default: 18 },
})

const { $renderContext } = useSlideContext()
const { isPrintMode } = useNav()
const active = useIsSlideActive()

const playing = computed(() => active.value && ['slide', 'presenter'].includes($renderContext.value))

// mulberry32: the same seed always gives the same lines.
function random(seed) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6D2B79F5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const W = 980
const H = 552

// Each line is a sum of three slow waves across the slide, a little wider
// than it so the drift never shows an end.
const paths = computed(() => {
  const next = random(props.seed * 9973 + 1)
  return Array.from({ length: props.lines }, (_, i) => {
    const base = H * (i + 0.5) / props.lines + (next() - 0.5) * 20
    const waves = Array.from({ length: 3 }, (_, j) => ({
      amplitude: (6 + next() * 18) / (j + 1),
      frequency: (0.6 + next() * 1.4) * (j + 1) * Math.PI * 2 / W,
      phase: next() * Math.PI * 2,
    }))
    const points = []
    for (let x = -80; x <= W + 80; x += 20) {
      const y = base + waves.reduce((sum, w) => sum + w.amplitude * Math.sin(x * w.frequency + w.phase), 0)
      points.push(`${x},${y.toFixed(1)}`)
    }
    return {
      d: `M${points.join(' L')}`,
      delay: `${(-next() * 36).toFixed(1)}s`,
      drift: `${((next() > 0.5 ? 1 : -1) * (24 + next() * 40)).toFixed(0)}px`,
      width: (0.8 + next() * 1.2).toFixed(2),
    }
  })
})
</script>

<template>
  <div
    class="backdrop"
    :class="{ 'backdrop--paused': !playing, 'backdrop--still': isPrintMode }"
    aria-hidden="true"
  >
    <svg class="backdrop__field" :viewBox="`0 0 ${W} ${H}`" preserveAspectRatio="xMidYMid slice">
      <path
        v-for="(line, i) in paths"
        :key="i"
        class="backdrop__line"
        :d="line.d"
        :stroke-width="line.width"
        :style="{ '--backdrop-delay': line.delay, '--backdrop-drift': line.drift }"
      />
    </svg>
  </div>
</template>

<style scoped>
.backdrop {
  position: absolute;
  inset: 0;
  z-index: -1;
  overflow: hidden;
  pointer-events: none;
  margin: 0;
}

.backdrop__field {
  display: block;
  width: 100%;
  height: 100%;
}

.backdrop__line {
  fill: none;
  stroke: var(--backdrop-color, var(--slidev-theme-primary));
  stroke-linecap: round;
  opacity: var(--backdrop-opacity, 0.22);
  animation: backdrop-drift var(--backdrop-duration, 36s) ease-in-out var(--backdrop-delay, 0s) infinite alternate;
}

.backdrop--paused .backdrop__line {
  animation-play-state: paused;
}

.backdrop--still .backdrop__line {
  animation: none;
}

@keyframes backdrop-drift {
  from {
    transform: translateX(0);
  }

  to {
    transform: translateX(var(--backdrop-drift, 0px));
  }
}

@media (prefers-reduced-motion: reduce) {
  .backdrop__line {
    animation: none;
  }
}
</style>
