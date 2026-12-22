<!--
  A question the audience answers in their heads before the slide does: the
  question is on screen when the slide arrives, and the answer waits for a
  click. Committing to a guess first makes the answer land, and a wrong guess
  is remembered with its correction.

  <Predict
    question="Which slot does key 17 start in with eight slots and modulo hashing?"
    answer="Slot 1. Dividing 17 by 8 leaves 1."
  />

  The answer takes one click, counted in the slide's order like a `v-click`;
  `at` places it elsewhere, as `v-click` does (`at="3"`, `at="+2"`). Until its
  click the answer is hidden from sight and from screen readers, and its space
  is kept, so nothing moves when it appears. Keep the answer out of the
  slide's title and out of anything shown before the click.

  Optional CSS variables: --predict-size (the question and the answer,
  1.15em of the text around them by default), --predict-mark (the bar beside the answer, Slidev's primary colour
  by default), --predict-duration (the answer's entrance, 250ms by default).
-->
<script setup>
import { useSlideContext } from '@slidev/client'
import { computed, onMounted, onUnmounted, shallowRef } from 'vue'

const props = defineProps({
  ariaName: { type: String, default: 'Prediction' },
  question: { type: String, required: true },
  answer: { type: String, required: true },
  at: { type: [String, Number], default: '+1' },
})

// The answer's click, registered with the slide like Slidev's own `v-click`,
// so the slide counts it and the state follows the click count: the same
// forward, back, or opened at that click. Until the slide has mounted the
// answer stays hidden; with no click to wait for (no click context, or
// `at="false"`), it shows.
const { $clicksContext: clicks } = useSlideContext()
const id = Symbol('predict')
const info = shallowRef()
onMounted(() => {
  info.value = clicks?.calculateSince(props.at, 1) ?? null
  if (info.value) clicks.register(id, info.value)
})
onUnmounted(() => clicks?.unregister(id))
const revealed = computed(() => info.value === null || Boolean(info.value?.isActive.value))
</script>

<template>
  <div class="predict" role="group" :aria-label="ariaName">
    <p class="predict__question">{{ question }}</p>
    <p class="predict__answer" :class="{ 'predict--revealed': revealed }" :aria-hidden="revealed ? undefined : 'true'">{{ answer }}</p>
  </div>
</template>

<style scoped>
.predict {
  --predict-ease-out: cubic-bezier(0.23, 1, 0.32, 1);
  margin: 1.25em 0 0;
  font-size: var(--predict-size, 1.15em);
}

.predict__question {
  margin: 0;
  text-wrap: pretty;
  line-height: 1.3;
}

.predict__answer {
  margin: 1.25em 0 0;
  text-wrap: pretty;
  padding-left: 0.75em;
  border-left: 4px solid var(--predict-mark, var(--slidev-theme-primary));
  line-height: 1.35;
  visibility: hidden;
  opacity: 0;
  transform: translateY(8px);
  transition:
    opacity var(--predict-duration, 250ms) var(--predict-ease-out),
    transform var(--predict-duration, 250ms) var(--predict-ease-out),
    visibility 0s linear var(--predict-duration, 250ms);
}

.predict__answer.predict--revealed {
  visibility: visible;
  opacity: 1;
  transform: none;
  transition:
    opacity var(--predict-duration, 250ms) var(--predict-ease-out),
    transform var(--predict-duration, 250ms) var(--predict-ease-out),
    visibility 0s;
}

@media (prefers-reduced-motion: reduce) {
  .predict__answer,
  .predict__answer.predict--revealed {
    transform: none;
  }
}
</style>
