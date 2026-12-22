// The code theme. Its colours are the Preset's code tokens in styles/tokens.css,
// read at runtime, so a change of Preset recolours code with no change here.
// The same theme serves light and dark, because the tokens already fit the
// slide's background. Under another theme, where the tokens do not exist, code
// falls back to Slidev's own code colours, in one colour that keeps its contrast.
// A change to this file needs a restart of the dev server.
import { defineShikiSetup } from '@slidev/types'

const slidev = { text: 'foreground', background: 'background' } as Record<string, string>
const token = (name: string) => `var(--color-code-${name}, var(--slidev-code-${slidev[name] ?? 'foreground'}))`

const tokens = {
  name: 'tokens',
  type: 'light' as const,
  colors: {
    'editor.foreground': token('text'),
    'editor.background': token('background'),
  },
  tokenColors: [
    { settings: { foreground: token('text') } },
    { scope: ['comment', 'punctuation.definition.comment', 'string.quoted.docstring'], settings: { foreground: token('comment') } },
    {
      scope: ['keyword', 'storage', 'storage.type', 'storage.modifier', 'keyword.operator.logical', 'keyword.operator.word', 'keyword.control'],
      settings: { foreground: token('keyword') },
    },
    { scope: ['string', 'punctuation.definition.string', 'string.template'], settings: { foreground: token('string') } },
    {
      scope: ['constant.numeric', 'constant.language', 'constant.character', 'support.constant', 'variable.language'],
      settings: { foreground: token('number') },
    },
    {
      scope: ['entity.name.function', 'support.function', 'meta.function-call.generic', 'entity.name.type', 'support.type', 'support.class'],
      settings: { foreground: token('function') },
    },
  ],
}

export default defineShikiSetup(() => ({
  themes: { light: tokens, dark: tokens },
}))
