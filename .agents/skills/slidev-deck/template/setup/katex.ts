// Math options. KaTeX draws `\htmlClass{name}{…}` only when it is trusted, and
// it is the one way to give a term inside a formula a class of its own, so a
// slide can point at it (the Kit's `Connect` links a term to a line of code
// this way). Only that command is trusted: a class changes no content.
// A change to this file needs a restart of the dev server.
import { defineKatexSetup } from '@slidev/types'

export default defineKatexSetup(() => ({
  trust: (context: { command: string }) => context.command === '\\htmlClass',
}))
