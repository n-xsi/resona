import type { Release } from '~~/server/api/release.get'

/** The latest release (fetched when the site is built). */
export function useRelease() {
  return useFetch<Release>('/api/release', { key: 'release' })
}

export function megabytes(bytes: number) {
  return bytes ? `${(bytes / 1_048_576).toFixed(1)} MB` : ''
}

export function shortDate(iso: string) {
  if (!iso) return ''
  return new Date(iso).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' })
}
