#!/usr/bin/env node
// Measures every slide of this Presentation at every click, in a real browser,
// and reports overflow, footer collisions, cut code, low contrast and text
// below the font floor. Run it from the Presentation's folder:
//
//   node scripts/measure.mjs [--driver agent-browser|playwright] [--url <dev server>]
//                            [--shots <folder>] [--reduced-motion] [--json]
//
// With no --url it starts Slidev's dev server itself and stops it at the end.
// --driver defaults to agent-browser when it is installed, Playwright otherwise.
// --shots saves one screenshot of each slide's final state; without it, none is taken.
// --reduced-motion opens the slides as a viewer who asks for reduced motion sees
// them; the report's `reducedMotion` says whether the page saw the request.
// Floors and thresholds come from `measure:` in the headmatter of slides.md.
// Exit code: 0 when clean, 1 when something is found, 2 when it could not measure.

import { execFile, spawn } from 'node:child_process'
import { mkdir } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { createServer } from 'node:net'
import { join, resolve } from 'node:path'
import { promisify } from 'node:util'

import { describe, inspect, isolate, settle } from './measure-page.mjs'

const DEFAULTS = {
  floor: 24, // main text, px on the canvas
  labelFloor: 18, // code and labels
  contrast: 4.5, // all text by default
  footer: '.slide-footer', // the footer element; false when the Presentation has none
}
const STATE_TIMEOUT = 20_000
const FIRST_LOAD_TIMEOUT = 120_000

const root = process.cwd()
const options = parseArgs(process.argv.slice(2))

const cleanup = []
async function stopAll() {
  while (cleanup.length) await cleanup.pop()().catch(() => {})
}
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => stopAll().then(() => process.exit(130)))

try {
  const report = await measureAll(options)
  await stopAll()
  print(report, options)
  process.exitCode = report.findings.length ? 1 : 0
} catch (error) {
  await stopAll()
  console.error(`measure: ${error.message}`)
  process.exitCode = 2
}

async function measureAll({ driver: driverName, url, shots, reducedMotion }) {
  const base = (url ?? await startDevServer()).replace(/\/$/, '')
  const driver = await openDriver(driverName ?? await defaultDriver(), { reducedMotion })
  cleanup.push(() => driver.close())

  await driver.open(`${base}/`)
  await driver.evaluate(waitForSlidev, { timeout: FIRST_LOAD_TIMEOUT })
  await driver.evaluate(isolate)
  const presentation = await driver.evaluate(describe)
  const config = { ...DEFAULTS, ...presentation.measure }
  // Slidev rounds the canvas height up; a viewport of the same size shows it at scale 1.
  await driver.viewport(presentation.canvasWidth, Math.ceil(presentation.canvasWidth / presentation.aspectRatio))
  const at = (slide, click) => presentation.routerMode === 'hash' ? `${base}/#/${slide}?clicks=${click}` : `${base}/${slide}?clicks=${click}`

  if (shots) await mkdir(resolve(shots), { recursive: true })
  const states = []
  const findings = []
  const screenshots = []
  for (let slide = 1; slide <= presentation.total; slide++) {
    const start = presentation.starts[slide - 1]
    let clicksTotal = start
    for (let click = start; click <= clicksTotal; click++) {
      const result = await measureState(driver, at(slide, click), { slide, click, config })
      clicksTotal = result.clicksTotal
      states.push({ slide, click })
      for (const finding of result.findings) findings.push({ slide, click, ...finding })
    }
    if (shots) {
      const path = join(resolve(shots), `${String(slide).padStart(2, '0')}.png`)
      await driver.screenshot(path)
      screenshots.push(path)
    }
  }
  return { driver: driver.name, url: base, reducedMotion: presentation.reducedMotion, config, slides: presentation.total, states, findings, screenshots }
}

// One slide at one click, opened fresh so no state leaks from the previous one.
// A dev server may reload the page while it optimises dependencies, so a
// state that fails to settle is opened again.
async function measureState(driver, url, { slide, click, config }) {
  let reason
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      await driver.open(url)
      const settled = await driver.evaluate(settle, { slide, click, timeout: STATE_TIMEOUT })
      if (!settled.ok) {
        reason = settled.reason
        continue
      }
      const result = await driver.evaluate(inspect, config)
      if (result.click === click) return result
      reason = `opened at click ${result.click}`
    } catch (error) {
      reason = error.message
    }
  }
  throw new Error(`could not measure slide ${slide} at click ${click}: ${reason}`)
}

function waitForSlidev({ timeout }) {
  const deadline = Date.now() + timeout
  return new Promise((done, fail) => {
    const poll = () => {
      if (window.__slidev__?.nav?.total > 0) done(true)
      else if (Date.now() > deadline) fail(new Error('Slidev did not start; the page has no window.__slidev__ (is this a dev server?)'))
      else setTimeout(poll, 100)
    }
    poll()
  })
}

// The source sent to the page: calls `fn` with `arg` and returns its result as JSON.
function pageScript(fn, arg) {
  return `(async () => JSON.stringify((await (${fn.toString()})(${JSON.stringify(arg ?? null)})) ?? null))()`
}

// --- Drivers ----------------------------------------------------------------
// Each opens pages at the canvas size with device pixel ratio 2, light colour
// scheme and scrollbars hidden, so both measure the same page; with
// `reducedMotion`, both also ask for reduced motion.

async function defaultDriver() {
  return await hasAgentBrowser() ? 'agent-browser' : 'playwright'
}

async function hasAgentBrowser() {
  return promisify(execFile)('agent-browser', ['--version']).then(() => true, () => false)
}

async function openDriver(name, options) {
  if (name === 'agent-browser') return agentBrowser(options)
  if (name === 'playwright') return playwright(options)
  throw new Error(`unknown driver "${name}"; use agent-browser or playwright`)
}

async function agentBrowser({ reducedMotion }) {
  if (!await hasAgentBrowser()) throw new Error('agent-browser is not installed; use --driver playwright')
  const session = `slidev-measure-${process.pid}`
  // Playwright launches Chromium without its sandbox by default; agent-browser
  // gets the same flag so both behave alike on machines where the sandbox
  // cannot start. AGENT_BROWSER_ARGS, when set, replaces it.
  const env = { ...process.env, AGENT_BROWSER_ARGS: process.env.AGENT_BROWSER_ARGS ?? '--no-sandbox' }
  const run = (args, input) => new Promise((done, fail) => {
    const child = execFile('agent-browser', ['--session', session, ...args], { env, maxBuffer: 64 * 1024 * 1024 }, (error, stdout, stderr) => {
      if (error) fail(new Error(`agent-browser ${args[0]}: ${stderr || stdout || error.message}`))
      else done(stdout)
    })
    if (input !== undefined) child.stdin.end(input)
  })
  let size = { width: 980, height: 552 }
  let launched = false
  return {
    name: 'agent-browser',
    async open(url) {
      if (!launched) {
        await run(['--color-scheme', 'light', 'open', url])
        await run(['set', 'viewport', String(size.width), String(size.height), '2'])
        // `set media` sets the colour scheme and reduced motion together.
        await run(['set', 'media', 'light', ...(reducedMotion ? ['reduced-motion'] : [])])
        launched = true
      } else {
        await run(['open', url])
      }
    },
    async viewport(width, height) {
      size = { width, height }
      if (launched) await run(['set', 'viewport', String(width), String(height), '2'])
    },
    async evaluate(fn, arg) {
      const out = JSON.parse(await run(['eval', '--stdin', '--json'], pageScript(fn, arg)))
      if (!out.success) throw new Error(out.error ?? 'eval failed')
      return JSON.parse(out.data.result)
    },
    async screenshot(path) {
      await run(['screenshot', path])
    },
    async close() {
      await run(['close'])
    },
  }
}

async function playwright({ reducedMotion }) {
  let chromium
  try {
    ({ chromium } = createRequire(join(root, 'package.json'))('playwright-chromium'))
  } catch {
    throw new Error('playwright-chromium is not installed in this Presentation; install it as a dev dependency (Slidev needs it to export too)')
  }
  const browser = await chromium.launch()
  const context = await browser.newContext({
    viewport: { width: 980, height: 552 }, deviceScaleFactor: 2, colorScheme: 'light',
    reducedMotion: reducedMotion ? 'reduce' : 'no-preference',
  })
  const page = await context.newPage()
  return {
    name: 'playwright',
    async open(url) {
      await page.goto(url, { waitUntil: 'load' })
    },
    async viewport(width, height) {
      await page.setViewportSize({ width, height })
    },
    async evaluate(fn, arg) {
      return JSON.parse(await page.evaluate(pageScript(fn, arg)))
    },
    async screenshot(path) {
      await page.screenshot({ path })
    },
    async close() {
      await browser.close()
    },
  }
}

// --- Dev server -------------------------------------------------------------
// `window.__slidev__`, which the measurement reads, exists only in dev.

async function startDevServer() {
  const port = await freePort()
  const bin = join(root, 'node_modules/.bin/slidev')
  const server = spawn(bin, ['--port', String(port), '--open', 'false'], { cwd: root, detached: true, stdio: ['ignore', 'pipe', 'pipe'] })
  let log = ''
  server.stdout.on('data', (chunk) => { log += chunk })
  server.stderr.on('data', (chunk) => { log += chunk })
  const exited = new Promise((done) => server.on('exit', done))
  cleanup.push(async () => {
    try { process.kill(-server.pid, 'SIGTERM') } catch {}
    await Promise.race([exited, new Promise((done) => setTimeout(done, 5000))])
  })
  const url = `http://localhost:${port}`
  const deadline = Date.now() + FIRST_LOAD_TIMEOUT
  for (;;) {
    if (server.exitCode !== null) throw new Error(`the dev server stopped:\n${log}`)
    if (await fetch(url).then((response) => response.ok, () => false)) return url
    if (Date.now() > deadline) throw new Error(`the dev server did not answer at ${url}:\n${log}`)
    await new Promise((done) => setTimeout(done, 250))
  }
}

function freePort() {
  return new Promise((done, fail) => {
    const probe = createServer()
    probe.unref()
    probe.on('error', fail)
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address()
      probe.close(() => done(port))
    })
  })
}

// --- Arguments and output ---------------------------------------------------

function parseArgs(args) {
  const parsed = { json: false }
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]
    if (arg === '--json') parsed.json = true
    else if (arg === '--driver') parsed.driver = args[++i]
    else if (arg === '--url') parsed.url = args[++i]
    else if (arg === '--shots') parsed.shots = args[++i]
    else if (arg === '--reduced-motion') parsed.reducedMotion = true
    else {
      console.error(`measure: unknown option ${arg}`)
      process.exit(2)
    }
  }
  return parsed
}

function print(report, { json }) {
  if (json) {
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`)
    return
  }
  console.log(`Measured ${report.slides} slides, ${report.states.length} states, with ${report.driver}${report.reducedMotion ? ', reduced motion requested' : ''}.`)
  for (const { slide, click, check, items } of report.findings) {
    console.log(`slide ${slide}, click ${click}: ${check}`)
    for (const { text, detail } of items) console.log(`  "${text}": ${detail}`)
  }
  for (const path of report.screenshots) console.log(`screenshot: ${path}`)
  console.log(report.findings.length ? `${report.findings.length} findings.` : 'Clean: nothing found.')
}
