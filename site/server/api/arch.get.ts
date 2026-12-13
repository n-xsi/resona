// The files in Resona's pacman repository (the "arch" release), looked up when the site is built.

export interface RepoFile {
  name: string
  size: number
  updated: string
}

export default defineEventHandler(async (): Promise<RepoFile[]> => {
  try {
    const r: any = await $fetch(`https://api.github.com/repos/${REPO}/releases/tags/arch`, {
      headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'resona-site' },
    })
    return (r.assets ?? [])
      .map((a: any) => ({ name: a.name, size: a.size, updated: a.updated_at }))
      .sort((a: RepoFile, b: RepoFile) => a.name.localeCompare(b.name))
  } catch {
    return []
  }
})
