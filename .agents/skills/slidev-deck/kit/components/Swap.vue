<!--
  Several items in one place, one on screen at a time: the first when the
  slide arrives, then the next at each click. The place is as large as the
  largest item from the start, so nothing below it moves when the items
  change.

  <Swap :items="[
    'Chaining keeps every key that hashes to a slot in a list hung from that slot.',
    'Linear probing sends the second key on one slot at a time, until it finds a free one.',
  ]" />

  Give each item as a string in single quotes. The items take one click
  fewer than their number, counted in the slide's order like a `v-click`;
  `at` places the first change elsewhere, as `v-click` does (`at="2"`).
  An item off screen is hidden from screen readers too. In a PDF without
  clicks only the last item shows, so put last the one the slide's point
  rests on.

  Optional CSS variables: --swap-size (the items' text, 1.15em of the text
  around it by default), --swap-mark (the bar beside the place, Slidev's
  primary colour by default), --swap-duration (the change, 250ms by
  default).
-->
<script setup>
import { useSlideContext } from '@slidev/client'
import { computed, onMounted, onUnmounted, shallowRef } from 'vue'

const props = defineProps({
  ariaName: { type: String, default: 'Swap' },
  items: { type: Array, required: true },
  at: { type: [String, Number], default: '+1' },
})

// The changes' clicks, registered with the slide like Slidev's own
// `v-switch`, so the item shown follows the click count: the same forward,
// back, or opened at that click. Until the slide has mounted the first item
// shows; with no click context, the last.
const { $clicksContext: clicks } = useSlideContext()
const id = Symbol('swap')
const info = shallowRef()
onMounted(() => {
  info.value = clicks && props.items.length > 1 ? clicks.calculateSince(props.at, props.items.length - 1) : null
  if (info.value) clicks.register(id, info.value)
})
onUnmounted(() => clicks?.unregister(id))
const shown = computed(() => {
  const last = props.items.length - 1
  if (info.value === undefined) return 0
  if (info.value === null) return last
  return Math.max(0, Math.min(info.value.currentOffset.value + 1, last))
})
</script>

<template>
  <div class="swap" role="group" :aria-label="ariaName" aria-live="polite">
    <p
      v-for="(item, i) in items"
      :key="i"
      class="swap__item"
      :class="{ 'swap--shown': i === shown }"
      :aria-hidden="i === shown ? undefined : 'true'"
    >{{ item }}</p>
  </div>
</template>

<style scoped>
.swap {
  --swap-ease-out: cubic-bezier(0.23, 1, 0.32, 1);
  display: grid;
  margin: 1.25em 0 0;
  padding-left: 0.75em;
  border-left: 4px solid var(--swap-mark, var(--slidev-theme-primary));
  font-size: var(--swap-size, 1.15em);
}

.swap__item {
  grid-area: 1 / 1;
  margin: 0;
  line-height: 1.35;
  text-wrap: pretty;
  visibility: hidden;
  opacity: 0;
  transform: translateY(8px);
  transition:
    opacity var(--swap-duration, 250ms) var(--swap-ease-out),
    transform var(--swap-duration, 250ms) var(--swap-ease-out),
    visibility 0s linear var(--swap-duration, 250ms);
}

.swap__item.swap--shown {
  visibility: visible;
  opacity: 1;
  transform: none;
  transition:
    opacity var(--swap-duration, 250ms) var(--swap-ease-out),
    transform var(--swap-duration, 250ms) var(--swap-ease-out),
    visibility 0s;
}

@media (prefers-reduced-motion: reduce) {
  .swap__item,
  .swap__item.swap--shown {
    transform: none;
  }
}
</style>
