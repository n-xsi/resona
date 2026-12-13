import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'

export const REPO = 'n-xsi/resona'

/** A file from the Resona repository, which this site lives in (site/ is one level down). */
export function repoFile(name: string) {
  return readFile(resolve(process.cwd(), '..', name), 'utf8')
}
