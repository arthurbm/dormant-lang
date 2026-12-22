<!--
  An image on a slide, found while the slides run rather than when they build,
  so a missing file never breaks the build: the slide shows that the image is
  missing, and names the file, until it is added.

  `src` is a path inside the Presentation's public/ folder (`images/cache.png`
  for public/images/cache.png), or a full URL. `fit` is `contain` (the whole
  image, the default) or `cover` (the frame filled, edges cropped). `caption`
  is shown under the image.

  Optional CSS variables: --figure-caption-size, --figure-caption-color,
  --figure-caption-opacity, --figure-missing-size.
-->
<script setup>
import { computed, ref, watch } from 'vue'

const props = defineProps({
  src: { type: String, required: true },
  alt: { type: String, default: '' },
  caption: { type: String, default: '' },
  fit: { type: String, default: 'contain' },
})

const url = computed(() => /^([a-z]+:|\/\/)/i.test(props.src)
  ? props.src
  : `${import.meta.env.BASE_URL}${props.src.replace(/^\.?\//, '')}`)
const missing = ref(false)
watch(url, () => { missing.value = false })
</script>

<template>
  <figure class="slide-figure">
    <div class="slide-figure__frame">
      <div v-if="missing" class="slide-figure__missing" data-measure="label" role="img" :aria-label="alt || src">
        Image missing: {{ src }}
      </div>
      <img v-else class="slide-figure__image" :src="url" :alt="alt" :style="{ objectFit: fit }" @error="missing = true">
    </div>
    <figcaption v-if="caption" class="slide-figure__caption">{{ caption }}</figcaption>
  </figure>
</template>

<style scoped>
.slide-figure {
  display: flex;
  flex-direction: column;
  gap: 8px;
  height: 100%;
  min-height: 0;
  margin: 0;
}

.slide-figure__frame {
  position: relative;
  flex: 1;
  min-height: 0;
}

.slide-figure__image {
  display: block;
  width: 100%;
  height: 100%;
  max-width: none;
}

.slide-figure__missing {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  min-height: 160px;
  padding: 24px;
  border: 2px dashed color-mix(in srgb, currentColor 50%, transparent);
  font-size: var(--figure-missing-size, 18px);
  text-align: center;
  overflow-wrap: anywhere;
}

.slide-figure__caption {
  font-size: var(--figure-caption-size, 18px);
  line-height: 1.35;
  color: var(--figure-caption-color, currentColor);
  opacity: var(--figure-caption-opacity, 0.75);
}
</style>
