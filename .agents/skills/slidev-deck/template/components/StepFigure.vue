<!--
  An example of a stepped figure: a sequence of stages, revealed one per click,
  with the latest one marked. Rewrite it for the subject, or delete it when no
  slide uses it; the pattern is what to keep.

  The pattern: the step is a function of the click count, passed in from the
  slide (`<StepFigure :step="$clicks" />`, with `clicks:` in the slide's
  frontmatter), and each state is a class on an element that a CSS transition
  moves between. Going back removes the class and the transition runs in
  reverse, so every click reaches the same state forward, backward or opened
  directly. No timer, no animation started on mount.

  Optional CSS variables: --step-figure-size, --step-figure-mark (the bar under
  the latest stage, Slidev's primary colour by default), --step-figure-duration.
-->
<script setup>
const props = defineProps({
  stages: { type: Array, required: true },
  step: { type: Number, default: 0 },
})
const latest = () => Math.min(props.step, props.stages.length - 1)
</script>

<template>
  <ol class="step-figure">
    <li
      v-for="(stage, i) in stages"
      :key="i"
      class="step-figure__stage"
      :class="{ 'step-figure--shown': i <= step, 'step-figure--latest': i === latest() }"
      :aria-hidden="i > step ? 'true' : undefined"
    >
      <svg v-if="i > 0" class="step-figure__arrow" viewBox="0 0 32 16" aria-hidden="true">
        <path d="M1 8 H29 M23 2 L30 8 L23 14" />
      </svg>
      <span class="step-figure__text">{{ stage }}</span>
    </li>
  </ol>
</template>

<style scoped>
.step-figure {
  --step-figure-ease-out: cubic-bezier(0.23, 1, 0.32, 1);
  display: flex;
  align-items: stretch;
  gap: 12px;
  margin: 1.5em 0;
  padding: 0;
  list-style: none;
  font-size: var(--step-figure-size, 1em);
  line-height: 1.3;
}

.step-figure__stage {
  flex: 1 1 0;
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  margin: 0;
  padding: 0;
  line-height: 1.3;
  opacity: 0;
  transform: translateY(8px);
  transition:
    opacity var(--step-figure-duration, 250ms) var(--step-figure-ease-out),
    transform var(--step-figure-duration, 250ms) var(--step-figure-ease-out);
}

.step-figure__stage::marker {
  content: none;
}

.step-figure__stage.step-figure--shown {
  opacity: 1;
  transform: none;
}

.step-figure__arrow {
  flex: none;
  align-self: flex-end;
  width: 32px;
  height: 16px;
  margin-bottom: calc(13px + 0.65em - 8px);
  fill: none;
  stroke: currentColor;
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.step-figure__text {
  flex: 1;
  align-self: stretch;
  display: flex;
  align-items: flex-end;
  padding-bottom: 10px;
  border-bottom: 3px solid color-mix(in srgb, currentColor 25%, transparent);
  transition: border-color var(--step-figure-duration, 250ms) var(--step-figure-ease-out);
}

.step-figure--latest .step-figure__text {
  border-bottom-color: var(--step-figure-mark, var(--slidev-theme-primary));
}

@media (prefers-reduced-motion: reduce) {
  .step-figure__stage {
    transform: none;
    transition: opacity 150ms ease-out;
  }
}
</style>
