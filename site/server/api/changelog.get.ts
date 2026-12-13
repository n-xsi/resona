// CHANGELOG.md, split into releases and rendered to HTML when the site is built.
import { marked } from 'marked'

export interface Entry {
  version: string
  html: string
}

export default defineEventHandler(async (): Promise<Entry[]> => {
  const md = await repoFile('CHANGELOG.md')
  return md
    .split(/^## /m)
    .slice(1)
    .map((part) => {
      const [head, ...rest] = part.split('\n')
      return { version: head.trim(), html: marked.parse(rest.join('\n')) as string }
    })
})
