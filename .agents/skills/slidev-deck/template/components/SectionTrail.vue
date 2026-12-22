<!--
  The progress trail of a section opener: every section of the Presentation in
  order, with this slide's own marked. The sections are read from the slides
  themselves (each slide's `section:`), so adding, renaming or reordering a
  section in slides.md changes the trail with no edit here.

  Optional CSS variables: --section-trail-size, --section-trail-color,
  --section-trail-opacity (the other sections), --section-trail-mark (the bar
  under the current one, Slidev's primary colour by default).
-->
<script>
import { computed } from 'vue'
import { useSlideContext } from '@slidev/client'

// The sections of the Presentation in the order they first appear, and the
// one this slide belongs to. Also used by the section opener layout.
export function useSections() {
  const { $nav, $frontmatter } = useSlideContext()
  const sections = computed(() => [...new Set(
    $nav.value.slides.map((route) => route.meta?.slide?.frontmatter?.section).filter(Boolean),
  )])
  const current = computed(() => $frontmatter.section)
  const number = computed(() => sections.value.indexOf(current.value) + 1)
  return { sections, current, number }
}
</script>

<script setup>
defineProps({ label: { type: String, default: 'Sections' } })
const { sections, current } = useSections()
</script>

<template>
  <nav class="section-trail" :aria-label="label">
    <ol class="section-trail__list">
      <li
        v-for="(section, i) in sections"
        :key="section"
        class="section-trail__item"
        :class="{ 'section-trail--current': section === current }"
        :aria-current="section === current ? 'step' : undefined"
        data-measure="label"
      >
        <span class="section-trail__number">{{ i + 1 }}</span>
        <span class="section-trail__name">{{ section }}</span>
      </li>
    </ol>
  </nav>
</template>

<style scoped>
.section-trail__list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 32px;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--section-trail-size, 18px);
  line-height: 1.3;
}

.section-trail__item {
  position: relative;
  display: flex;
  gap: 0.5em;
  margin: 0;
  padding: 0 0 8px;
  line-height: 1.3;
  color: var(--section-trail-color, currentColor);
  opacity: var(--section-trail-opacity, 0.7);
}

.section-trail__item::marker {
  content: none;
}

.section-trail__item.section-trail--current {
  color: currentColor;
  opacity: 1;
  font-weight: 600;
}

.section-trail__item.section-trail--current::after {
  content: '';
  position: absolute;
  inset: auto 0 0 0;
  height: 3px;
  background: var(--section-trail-mark, var(--slidev-theme-primary));
}

.section-trail__number {
  font-variant-numeric: tabular-nums;
}
</style>
