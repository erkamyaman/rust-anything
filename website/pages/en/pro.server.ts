import { defineHead } from 'void'

const DESCRIPTION =
  'Your agent asks which Rust crate replaces each import, and what behaves differently, before it writes the port. Hosted MCP server plus private skills. 7 days free, then $19 a month.'

export const head = defineHead(() => ({
  title: 'Pro',
  meta: [
    { property: 'og:title', content: 'Rust Anything Pro' },
    { name: 'twitter:title', content: 'Rust Anything Pro' },
    { property: 'og:description', content: DESCRIPTION },
    { name: 'twitter:description', content: DESCRIPTION },
    {
      name: 'description',
      content: DESCRIPTION,
    },
  ],
}))
