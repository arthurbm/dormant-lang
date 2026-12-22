// The half of the measurement that runs inside the slide's page. Each export
// is sent to the browser as source text, so it must not reference anything
// outside its own body. Both drivers run the same functions, which is why
// they give the same findings.

// Waits until slide `slide` is shown at click `click` and nothing on it is
// still moving: fonts loaded, images decoded, transitions finished, layout stable.
export async function settle({ slide, click, timeout }) {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
  const deadline = Date.now() + timeout
  const ready = () => {
    const nav = window.__slidev__?.nav
    return nav && nav.currentSlideNo === slide && nav.clicks === Math.min(click, nav.clicksTotal)
      && document.querySelector(`.slidev-page-${slide}.slidev-page-active`)
  }
  while (!ready()) {
    if (Date.now() > deadline) return { ok: false, reason: `slide ${slide} did not open at click ${click}` }
    await sleep(50)
  }
  // Slidev loads each slide's component on demand: for 300 ms nothing is in its
  // place, then a loading placeholder. The slide is loaded once its layout's
  // root (.slidev-layout, which every layout carries by convention) is there,
  // or, for a layout without it, once no placeholder has shown for 600 ms.
  const opened = Date.now()
  const loaded = () => {
    const page = document.querySelector(`.slidev-page-${slide}.slidev-page-active`)
    return page && !page.querySelector('.slidev-slide-loading')
      && (page.querySelector('.slidev-layout') || Date.now() - opened > 600)
  }
  while (!loaded()) {
    if (Date.now() > deadline) return { ok: false, reason: `slide ${slide} did not load at click ${click}` }
    await sleep(50)
  }
  await Promise.all([...document.fonts].map((face) => face.status === 'unloaded' ? face.load().catch(() => {}) : null))
  await document.fonts.ready
  const page = document.querySelector('.slidev-page-active')
  await Promise.all([...page.querySelectorAll('img')].map((img) => img.decode().catch(() => {})))
  const moving = () => document.getAnimations().some((animation) =>
    animation.playState === 'running' && Number.isFinite(animation.effect?.getComputedTiming().endTime))
  await sleep(150)
  while (moving() && Date.now() < deadline) await sleep(50)
  let previous
  for (;;) {
    const layout = [...page.querySelectorAll('*')].slice(0, 600).map((el) => {
      const r = el.getBoundingClientRect()
      return `${Math.round(r.left)},${Math.round(r.top)},${Math.round(r.width)},${Math.round(r.height)}`
    }).join(';')
    if (layout === previous) break
    if (Date.now() > deadline) return { ok: false, reason: `slide ${slide} kept moving at click ${click}` }
    previous = layout
    await sleep(100)
  }
  return { ok: true }
}

// What the Presentation says about itself: slide count, canvas, router mode,
// the `measure:` settings from the headmatter of slides.md, and whether the
// page was asked for reduced motion.
export function describe() {
  const { nav, configs } = window.__slidev__
  return {
    total: nav.total,
    starts: nav.slides.map((route) => route.meta.slide.frontmatter.clicksStart ?? 0),
    canvasWidth: configs.canvasWidth,
    aspectRatio: configs.aspectRatio,
    routerMode: configs.routerMode,
    measure: nav.slides[0]?.meta?.slide?.frontmatter?.measure ?? {},
    reducedMotion: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
  }
}

// Stops this tab from following, or driving, other viewers of the same dev server.
export function isolate() {
  localStorage.setItem('slidev-sync-directions', JSON.stringify({
    viewerSend: false, viewerReceive: false, presenterSend: false, presenterReceive: false,
  }))
}

// Measures the slide on screen and returns one finding per check that fails,
// each listing the elements that fail it.
export function inspect(config) {
  const nav = window.__slidev__.nav
  const page = document.querySelector('.slidev-page-active')
  const canvas = page.closest('.slidev-slide-content')
  const origin = canvas.getBoundingClientRect()
  const S = origin.width / canvas.offsetWidth
  const W = canvas.offsetWidth
  const H = canvas.offsetHeight
  const toCanvas = (r) => ({
    left: (r.left - origin.left) / S, top: (r.top - origin.top) / S,
    right: (r.right - origin.left) / S, bottom: (r.bottom - origin.top) / S,
  })
  const round = (n) => Math.round(n)
  const style = (el) => getComputedStyle(el)

  const ancestors = (el, stop = null) => {
    const chain = []
    for (let a = el; a && a !== stop; a = a.parentElement) chain.push(a)
    return chain
  }

  // A copy kept for screen readers (KaTeX's MathML, for one) is clipped to a
  // single pixel on purpose: its text is not on the slide.
  const screenReaderOnly = (el) => ancestors(el, page).some((a) => {
    const s = style(a)
    return s.clipPath === 'inset(50%)' || (s.clip !== 'auto' && s.position === 'absolute')
  })

  // Not on the slide: not rendered, invisible, or almost fully transparent.
  // An element hidden until a click often waits translated off its place;
  // at this opacity it is out of every check.
  const shown = (el) => {
    if (style(el).visibility === 'hidden') return false
    let opacity = 1
    for (const a of ancestors(el, canvas)) opacity *= parseFloat(style(a).opacity)
    return opacity >= 0.05 && !screenReaderOnly(el)
  }

  const footer = config.footer ? page.querySelector(config.footer) : null
  const inFooter = (el) => footer?.contains(el)
  const label = (el) => {
    const text = (el.closest('li, p, td, th, h1, h2, h3, h4, h5, h6, figcaption, pre') ?? el).textContent
    return text.replace(/\s+/g, ' ').trim().slice(0, 60)
  }

  // Scale applied inside the slide (transforms, the `scale` property, zoom),
  // so a font size can be read in canvas px.
  const innerScale = (el) => {
    let scale = 1
    for (const a of ancestors(el, canvas)) {
      const s = style(a)
      if (s.transform && s.transform !== 'none') {
        const m = new DOMMatrixReadOnly(s.transform)
        scale *= Math.sqrt(Math.abs(m.a * m.d - m.b * m.c))
      }
      if (s.scale && s.scale !== 'none') {
        const [x, y = x] = s.scale.split(' ').map(parseFloat)
        scale *= Math.sqrt(Math.abs(x * y))
      }
      const zoom = parseFloat(s.zoom)
      if (zoom && zoom !== 1) scale *= zoom
    }
    return scale
  }
  const fontSize = (el) => {
    const math = el.closest('.katex')
    const sized = math ?? el
    if (sized instanceof SVGElement && sized.getScreenCTM) {
      const m = sized.getScreenCTM()
      return parseFloat(style(sized).fontSize) * Math.sqrt(Math.abs(m.a * m.d - m.b * m.c)) / S
    }
    return parseFloat(style(sized).fontSize) * innerScale(sized)
  }

  // The visible region left to an element once every ancestor that clips its
  // overflow has cut it. The canvas edge is checked apart, as overflow.
  const clipRegion = (el) => {
    let region = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity }
    for (const a of ancestors(el, page)) {
      const s = style(a)
      if (s.overflowX === 'visible' && s.overflowY === 'visible') continue
      const r = a.getBoundingClientRect()
      const sx = r.width / a.offsetWidth
      const sy = r.height / a.offsetHeight
      const box = toCanvas({
        left: r.left + a.clientLeft * sx, top: r.top + a.clientTop * sy,
        right: r.left + (a.clientLeft + (a.clientWidth || a.offsetWidth)) * sx,
        bottom: r.top + (a.clientTop + (a.clientHeight || a.offsetHeight)) * sy,
      })
      if (a instanceof SVGElement) Object.assign(box, toCanvas(r))
      region = {
        left: Math.max(region.left, box.left), top: Math.max(region.top, box.top),
        right: Math.min(region.right, box.right), bottom: Math.min(region.bottom, box.bottom),
      }
    }
    return region
  }

  // Everything on the slide: runs of text, and boxes that paint something.
  const texts = []
  const walker = document.createTreeWalker(page, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const el = node.parentElement
    if (!node.textContent.trim() || !el || el.closest('style, script, title, desc')) continue
    if (!shown(el)) continue
    const range = document.createRange()
    range.selectNodeContents(node)
    const rects = [...range.getClientRects()].filter((r) => r.width > 0 && r.height > 0).map(toCanvas)
    if (rects.length) texts.push({ el, rects })
  }
  const painted = []
  for (const el of page.querySelectorAll('*')) {
    if (inFooter(el)) continue
    // An SVG viewport can be just an anchor for paths drawn beyond it.
    const svg = el.closest('svg')
    const shape = svg && svg !== el
    if (shape && (!(el instanceof SVGGeometryElement) || el.closest('defs, marker, clipPath, mask')
      || style(svg).overflow !== 'visible')) continue
    const s = style(el)
    const paints = (shape && (s.stroke !== 'none' || s.fill !== 'none'))
      || /^(IMG|VIDEO|CANVAS|svg|IFRAME)$/.test(el.tagName)
      || (s.backgroundColor !== 'rgba(0, 0, 0, 0)' && s.backgroundColor !== 'transparent')
      || s.backgroundImage !== 'none'
      || ['Top', 'Right', 'Bottom', 'Left'].some((side) => parseFloat(s[`border${side}Width`]) > 0 && s[`border${side}Style`] !== 'none')
    if (!paints || !shown(el)) continue
    const box = toCanvas(el.getBoundingClientRect())
    if (!shape && (box.right - box.left < 1 || box.bottom - box.top < 1)) continue
    // Only an exact fit counts as a slide background.
    if (Math.abs(box.left) <= 1 && Math.abs(box.top) <= 1 && Math.abs(box.right - W) <= 1 && Math.abs(box.bottom - H) <= 1) continue
    painted.push({ el, rects: [box] })
  }

  const findings = {}
  const report = (check, el, detail) => {
    const items = (findings[check] ??= [])
    const text = label(el)
    if (!items.some((item) => item.text === text && item.detail === detail)) items.push({ text, detail })
  }
  const past = (r) => {
    const sides = [['the bottom', r.bottom - H], ['the right edge', r.right - W], ['the top', -r.top], ['the left edge', -r.left]]
    return sides.filter(([, by]) => by > 1)
  }

  // Overflow, cut code and font floor, text first.
  for (const { el, rects } of texts) {
    const code = el.closest('pre')
    for (const r of rects) {
      for (const [side, by] of past(r)) {
        if (code && /right|left/.test(side)) report('cut-code', el, `runs ${round(by)} px past ${side} of the slide`)
        else report('overflow', el, `runs ${round(by)} px past ${side} of the slide`)
      }
      const clip = clipRegion(el)
      const cut = Math.max(clip.left - r.left, r.right - clip.right, clip.top - r.top, r.bottom - clip.bottom)
      if (cut > 1) report(code ? 'cut-code' : 'overflow', el, `${round(cut)} px cut off by its container`)
    }
    const size = fontSize(el)
    const role = inFooter(el) || el.closest('pre, code, kbd, samp, figcaption, small, sub, sup, svg, [data-measure="label"]')
      ? 'label'
      : 'text'
    const floor = (role === 'text' ? config.floor : config.labelFloor) * W / 980
    if (size < floor - 0.25) report('font-floor', el, `${Math.round(size * 10) / 10} px, below the ${Math.round(floor * 10) / 10} px floor for ${role === 'text' ? 'main text' : 'code and labels'}`)
  }
  for (const { el, rects } of painted) {
    for (const [side, by] of past(rects[0])) report('overflow', el, `${el.tagName.toLowerCase()} runs ${round(by)} px past ${side} of the slide`)
  }

  // Footer collisions: content inside the slide that reaches into the footer.
  // When something overflows the slide, the overflow is the cause to fix and
  // the collision it drags along is not reported.
  if (footer && shown(footer) && !findings.overflow) {
    const f = toCanvas(footer.getBoundingClientRect())
    for (const { el, rects } of [...texts, ...painted]) {
      if (inFooter(el)) continue
      for (const r of rects) {
        const x = Math.min(r.right, f.right) - Math.max(r.left, f.left)
        const y = Math.min(r.bottom, f.bottom) - Math.max(r.top, f.top)
        if (x > 1 && y > 1) report('footer-collision', el, `${round(y)} px into the footer`)
      }
    }
  }

  // Contrast between each run of text and what is painted behind it.
  const probe = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  const colours = new Map()
  const rgba = (css) => {
    if (!colours.has(css)) {
      probe.clearRect(0, 0, 1, 1)
      probe.fillStyle = '#000'
      probe.fillStyle = css
      probe.fillRect(0, 0, 1, 1)
      const [r, g, b, a] = probe.getImageData(0, 0, 1, 1).data
      colours.set(css, [r / 255, g / 255, b / 255, a / 255])
    }
    return colours.get(css)
  }
  const premultiply = ([r, g, b, a]) => [r * a, g * a, b * a, a]
  const over = (top, under) => top.map((v, i) => v + under[i] * (1 - top[3]))
  // The pixel seen through every layer from the page root down to the text's
  // element, each layer an element's background and opacity; with `ink`, the
  // pixel under a glyph, without it, the pixel beside one.
  const pixel = (layers, ink) => {
    let colour = ink ? premultiply(ink) : [0, 0, 0, 0]
    for (let i = layers.length - 1; i >= 0; i--) {
      colour = over(colour, premultiply(layers[i].background)).map((v) => v * layers[i].opacity)
    }
    return over(colour, [1, 1, 1, 1])
  }
  const luminance = ([r, g, b]) => {
    const channel = (c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
  }
  const hex = (c) => '#' + c.slice(0, 3).map((v) => Math.round(v * 255).toString(16).padStart(2, '0')).join('')
  for (const { el } of texts) {
    // Dimmed on purpose: code lines outside the highlighted range, math terms
    // outside the highlighted one, and steps Slidev shows faded before their click.
    if (el.closest('.slidev-code-dishonored, .dishonored, .slidev-vclick-hidden')) continue
    const chain = ancestors(el).reverse()
    // Text over an image or a gradient has no single background colour to
    // measure; it is left to the look at the final state.
    if (chain.some((a) => style(a).backgroundImage !== 'none')) continue
    const layers = chain.map((a) => ({ background: rgba(style(a).backgroundColor), opacity: parseFloat(style(a).opacity) }))
    const ink = rgba(el instanceof SVGElement ? style(el).fill : style(el).color)
    const fore = pixel(layers, ink)
    const back = pixel(layers, null)
    const [light, dark] = [luminance(fore), luminance(back)].sort((a, b) => b - a)
    const ratio = (light + 0.05) / (dark + 0.05)
    const size = fontSize(el)
    const referenceSize = size * 980 / W
    const large = referenceSize >= 24 || (referenceSize >= 18.66 && parseInt(style(el).fontWeight) >= 700)
    const threshold = large && config.contrastLarge != null ? config.contrastLarge : config.contrast
    if (ratio < threshold) report('contrast', el, `${hex(fore)} on ${hex(back)} is ${Math.floor(ratio * 100) / 100}:1, below ${threshold}:1`)
  }

  return {
    click: nav.clicks,
    clicksTotal: nav.clicksTotal,
    findings: Object.entries(findings).map(([check, items]) => ({ check, items })),
  }
}
