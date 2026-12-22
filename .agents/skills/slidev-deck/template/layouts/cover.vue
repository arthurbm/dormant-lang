<!--
  The cover: the Presentation's title, large and alone in the middle of the
  slide, and under it a line or two (the presenter, the occasion, the date) in
  a quieter voice. The footer does not show on it.

  Optional CSS variables: --slide-cover-title-size, --slide-cover-detail-color,
  --slide-cover-detail-opacity.
-->
<template>
  <div class="slidev-layout cover">
    <div class="cover__body"><slot /></div>
  </div>
</template>

<style scoped>
.slidev-layout.cover {
  isolation: isolate;
  display: flex;
  flex-direction: column;
  justify-content: center;
  box-sizing: border-box;
  height: 100%;
}

.cover__body :slotted(h1) {
  margin: 0 0 0.45em;
  font-size: var(--slide-cover-title-size, 56px);
  line-height: 1.08;
  text-wrap: balance;
}

.cover__body :slotted(p) {
  margin: 0;
  color: var(--slide-cover-detail-color, currentColor);
  opacity: var(--slide-cover-detail-opacity, 0.75);
}
</style>
