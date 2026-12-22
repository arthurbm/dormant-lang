<!--
  The full figure: one image or figure that fills the slide from edge to edge,
  above a band that holds its caption and leaves room for the footer.

  With `image:` in the frontmatter (a path in public/, as for Figure.vue), the
  image fills the slide and what is written on the slide becomes its caption.
  Without it, what is written on the slide is the figure (an SVG, a stepped
  figure), and `caption:` gives the caption.

  Frontmatter: image, alt, fit (`cover`, the default, or `contain`), caption.
  Optional CSS variables: --slide-figure-caption-size, --slide-figure-footer-space
  (the room left under the caption for the footer).
-->
<script setup>
import Figure from '../components/Figure.vue'

defineProps({
  image: { type: String, default: '' },
  alt: { type: String, default: '' },
  fit: { type: String, default: 'cover' },
  caption: { type: String, default: '' },
})
</script>

<template>
  <div class="slidev-layout figure">
    <div class="figure__frame">
      <Figure v-if="image" :src="image" :alt="alt" :fit="fit" />
      <slot v-else />
    </div>
    <div class="figure__caption" data-measure="label">
      <p v-if="caption" class="figure__caption-text">{{ caption }}</p>
      <div v-if="image" class="figure__caption-text"><slot /></div>
    </div>
  </div>
</template>

<style scoped>
.slidev-layout.figure {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  height: 100%;
  padding: 0;
}

.figure__frame {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.figure__frame > .slide-figure {
  width: 100%;
  height: 100%;
}

.figure__caption {
  padding: 16px 56px var(--slide-figure-footer-space, 56px);
  font-size: var(--slide-figure-caption-size, 18px);
  line-height: 1.35;
}

.figure__caption-text,
.figure__caption-text :slotted(p) {
  margin: 0;
}
</style>
