<!--
  Code walked through a few lines at a time, with the explanation of the
  lines in focus beside it. The highlighting is Slidev's own (the ranges in
  the code block's braces, one per click); the walk adds the explanation and
  changes it with the highlight, forward and back.

  <CodeWalk :steps="[
    'Takes the table and the key to look for.',
    'Starts at the slot the key hashes to.',
  ]">

  ```py {1|2}
  def slot(table, key):
      return key % len(table)
  ```

  </CodeWalk>

  Leave a blank line after the opening tag and before the closing one, so the
  code block is read as Markdown. Give one explanation per range, in the same
  order, as one string each in single quotes. The walk reads the clicks the
  code block takes inside it, so it follows the highlight wherever the block
  falls in the slide's clicks. In a PDF without clicks, the last range and its
  explanation show.

  The code keeps its full width; the explanation takes the room beside it,
  and moves under the code when less than --code-walk-width is left.

  Optional CSS variables: --code-walk-width (the narrowest the explanation
  is set beside the code, 10em by default), --code-walk-mark (the bar beside
  the explanation, Slidev's primary colour by default), --code-walk-duration
  (the change, 200ms by default).
-->
<script setup>
import { useSlideContext } from '@slidev/client'
import { computed, defineComponent, onMounted, shallowRef } from 'vue'

const props = defineProps({
  ariaName: { type: String, default: 'Explanation' },
  steps: { type: Array, required: true },
})

// Slidev registers the last click of each block even when an absolute
// placement contributes nothing to the relative click count. Capture the
// registration between the start of our slot and the end of its mount.
const { $clicksContext: clicks, $clicks } = useSlideContext()
let earlier
const Start = defineComponent({
  setup() {
    onMounted(() => { earlier = new Set(clicks?.maxMap.keys()) })
    return () => null
  },
})
const end = shallowRef()
onMounted(() => {
  end.value = [...(clicks?.maxMap ?? [])].find(([id]) => !earlier.has(id))?.[1] ?? null
})
const step = computed(() => {
  const last = props.steps.length - 1
  if (end.value === undefined) return 0
  if (end.value === null) return last
  return Math.max(0, Math.min(last + $clicks.value - end.value, last))
})
</script>

<template>
  <div class="code-walk">
    <Start />
    <div class="code-walk__code">
      <slot />
    </div>
    <div class="code-walk__notes" role="group" :aria-label="ariaName" aria-live="polite">
      <p
        v-for="(text, i) in steps"
        :key="i"
        class="code-walk__note"
        :class="{ 'code-walk--current': i === step }"
        :aria-hidden="i === step ? undefined : 'true'"
      >{{ text }}</p>
    </div>
  </div>
</template>

<style scoped>
.code-walk {
  --code-walk-ease-out: cubic-bezier(0.23, 1, 0.32, 1);
  display: flex;
  flex-wrap: wrap;
  gap: 24px 32px;
  align-items: flex-start;
  margin: 1em 0 0;
}

.code-walk__code {
  flex: none;
  max-width: 100%;
}

.code-walk__code :slotted(*) {
  margin-top: 0;
  margin-bottom: 0;
}

.code-walk__notes {
  flex: 1 1 var(--code-walk-width, 10em);
  display: grid;
  padding-left: 0.75em;
  border-left: 4px solid var(--code-walk-mark, var(--slidev-theme-primary));
}

.code-walk__note {
  grid-area: 1 / 1;
  margin: 0;
  text-wrap: pretty;
  line-height: 1.35;
  visibility: hidden;
  opacity: 0;
  transform: translateY(6px);
  transition:
    opacity var(--code-walk-duration, 200ms) var(--code-walk-ease-out),
    transform var(--code-walk-duration, 200ms) var(--code-walk-ease-out),
    visibility 0s linear var(--code-walk-duration, 200ms);
}

.code-walk__note.code-walk--current {
  visibility: visible;
  opacity: 1;
  transform: none;
  transition:
    opacity var(--code-walk-duration, 200ms) var(--code-walk-ease-out),
    transform var(--code-walk-duration, 200ms) var(--code-walk-ease-out),
    visibility 0s;
}

@media (prefers-reduced-motion: reduce) {
  .code-walk__note,
  .code-walk__note.code-walk--current {
    transform: none;
  }
}
</style>
