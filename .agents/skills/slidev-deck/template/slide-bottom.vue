<!--
  The footer of every slide: its section, its source when the frontmatter gives
  one, and its number. Hidden on the cover, on section openers (their trail
  already says where the slide is) and on any slide with `footer: false`.
  `section:` is set on the import in slides.md and reaches every slide of that file.
-->
<template>
  <footer v-if="!['cover', 'section'].includes($frontmatter.layout) && $frontmatter.footer !== false" class="slide-footer">
    <span class="slide-footer__section">{{ $frontmatter.section }}</span>
    <span class="slide-footer__source">{{ $frontmatter.source }}</span>
    <span class="slide-footer__number">{{ $page }}</span>
  </footer>
</template>

<style scoped>
.slide-footer {
  position: absolute;
  inset: auto 0 0 0;
  display: grid;
  grid-template-columns: 1fr auto auto;
  gap: 24px;
  align-items: baseline;
  padding: 0 56px 16px;
  font-size: var(--slide-footer-size, 18px);
  color: var(--slide-footer-color, currentColor);
  opacity: var(--slide-footer-opacity, 0.7);
}
</style>
