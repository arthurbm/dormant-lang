<!--
  The section opener: the first slide of each section file. It shows the
  section's number and name, taken from the `section:` given on the import in
  slides.md, and the trail of every section with this one marked. Text written
  on the slide appears under the name, as one line that frames the section.

  Optional CSS variables: --slide-section-title-size, --slide-section-number-size,
  --slide-section-number-color, --slide-section-number-opacity, and the
  trail's own (see SectionTrail.vue).
-->
<script setup>
import SectionTrail, { useSections } from '../components/SectionTrail.vue'

const { current, number } = useSections()
</script>

<template>
  <div class="slidev-layout section">
    <div class="section__body">
      <p v-if="number > 0" class="section__number">{{ String(number).padStart(2, '0') }}</p>
      <h1 class="section__title">{{ current }}</h1>
      <div class="section__lead"><slot /></div>
    </div>
    <SectionTrail class="section__trail" />
  </div>
</template>

<style scoped>
.slidev-layout.section {
  isolation: isolate;
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  height: 100%;
}

.section__body {
  flex: 1;
  display: flex;
  flex-direction: column;
  justify-content: center;
}

.section__number {
  margin: 0 0 0.25em;
  font-size: var(--slide-section-number-size, 36px);
  line-height: 1;
  font-variant-numeric: tabular-nums;
  color: var(--slide-section-number-color, currentColor);
  opacity: var(--slide-section-number-opacity, 0.6);
}

.section__title {
  margin: 0;
  font-size: var(--slide-section-title-size, 56px);
  line-height: 1.1;
  text-wrap: balance;
}

.section__lead :slotted(p) {
  margin: 0.75em 0 0;
}

.section__lead:empty {
  display: none;
}
</style>
