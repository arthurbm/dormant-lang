<!--
  The agenda: every section of the Presentation, numbered and in order, as
  main text, with the section its slide is in marked. The sections are read
  from the slides themselves (each slide's `section:`), so adding, renaming
  or reordering a section in slides.md changes the Outline with no edit here.

  `<Outline />` marks the section of the slide it sits on; `:mark="false"`
  marks none. `label` names it for screen readers ("Outline").

  Optional CSS variables: --outline-size (the text, inherited by default),
  --outline-gap (between sections), --outline-number-color,
  --outline-number-opacity, --outline-mark (the bar beside the current
  section, Slidev's primary colour by default).
-->
<script setup>
import { computed } from 'vue'
import { useSlideContext } from '@slidev/client'

const props = defineProps({
  label: { type: String, default: 'Outline' },
  mark: { type: Boolean, default: true },
})

// The same few lines as the template's SectionTrail, repeated so this piece
// needs nothing from the template.
const { $nav, $frontmatter } = useSlideContext()
const sections = computed(() => [...new Set(
  $nav.value.slides.map((route) => route.meta?.slide?.frontmatter?.section).filter(Boolean),
)])
const current = computed(() => (props.mark ? $frontmatter.section : undefined))
</script>

<template>
  <nav class="agenda" :aria-label="label">
    <ol class="agenda__list">
      <li
        v-for="(section, i) in sections"
        :key="section"
        class="agenda__item"
        :class="{ 'agenda--current': section === current }"
        :aria-current="section === current ? 'step' : undefined"
      >
        <span class="agenda__number">{{ String(i + 1).padStart(2, '0') }}</span>
        <span class="agenda__name">{{ section }}</span>
      </li>
    </ol>
  </nav>
</template>

<style scoped>
.agenda__list {
  display: flex;
  flex-direction: column;
  gap: var(--outline-gap, 12px);
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--outline-size, inherit);
  line-height: 1.3;
}

.agenda__item {
  display: flex;
  gap: 1em;
  align-items: baseline;
  margin: 0;
  padding: 4px 0 4px 20px;
  border-left: 4px solid transparent;
  color: currentColor;
  font-weight: 400;
}

.agenda__item::marker {
  content: none;
}

.agenda__item.agenda--current {
  border-left-color: var(--outline-mark, var(--slidev-theme-primary));
  font-weight: 650;
}

.agenda__number {
  font-variant-numeric: tabular-nums;
  color: var(--outline-number-color, currentColor);
  opacity: var(--outline-number-opacity, 0.75);
}
</style>
