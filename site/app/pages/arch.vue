<script setup lang="ts">
import type { RepoFile } from '~~/server/api/arch.get'

const { data: files } = await useFetch<RepoFile[]>('/api/arch', { key: 'arch' })
useHead({ title: 'Arch Linux · Resona' })

const FINGERPRINT = '7B1F46E6E346B78F6077202010F1A67E9ECF2D3C'
const steps = [
  {
    title: 'Trust the signing key',
    text: 'Every package and the repository index are signed with Resona’s packaging key. Add it to pacman’s keyring once:',
    code: `curl -fsSL https://resona.nxsi.dev/arch.asc | sudo pacman-key --add -\nsudo pacman-key --lsign-key ${FINGERPRINT}`,
  },
  {
    title: 'Add the repository',
    text: 'This adds it to the end of /etc/pacman.conf:',
    code: "printf '\\n[resona]\\nServer = https://resona.nxsi.dev/arch/$arch\\n' | sudo tee -a /etc/pacman.conf",
  },
  {
    title: 'Install',
    text: 'Then install Resona like any other package:',
    code: 'sudo pacman -Syu resona-bin',
  },
]

const copied = ref(-1)
async function copy(i: number) {
  await navigator.clipboard.writeText(steps[i]!.code)
  copied.value = i
  setTimeout(() => (copied.value = -1), 1600)
}

const fingerprint = FINGERPRINT.replace(/(.{4})/g, '$1 ').trim()
</script>

<template>
  <div class="wrap page">
    <h1>Arch Linux</h1>
    <p class="dim intro">
      Resona has its own signed pacman repository. Add it once, and pacman installs Resona and keeps it up to date
      with the rest of your system.
    </p>

    <ol class="steps">
      <li v-for="(s, i) in steps" :key="s.title">
        <span class="n num">{{ i + 1 }}</span>
        <div>
          <h2>{{ s.title }}</h2>
          <p class="dim">{{ s.text }}</p>
          <div class="code">
            <pre><code>{{ s.code }}</code></pre>
            <button type="button" :aria-label="copied === i ? 'Copied' : `Copy step ${i + 1}`" @click="copy(i)">
              {{ copied === i ? 'Copied' : 'Copy' }}
            </button>
          </div>
        </div>
      </li>
    </ol>

    <section class="notes">
      <div>
        <h2>Updates</h2>
        <p class="dim">
          <code>sudo pacman -Syu</code> brings new versions as they’re released. Installed this way, Resona leaves
          updating to pacman.
        </p>
      </div>
      <div>
        <h2>Signing key</h2>
        <p class="dim">
          <a href="/arch.asc">arch.asc</a>, fingerprint <code class="fp">{{ fingerprint }}</code>. It only signs
          Resona’s packages.
        </p>
      </div>
      <div>
        <h2>From source</h2>
        <p class="dim">
          Rather build it yourself? <code>packaging/arch/PKGBUILD</code> in the
          <a href="https://github.com/n-xsi/resona/tree/main/packaging/arch">repository</a> builds your checkout and
          installs it with <code>makepkg -si</code>.
        </p>
      </div>
    </section>

    <section v-if="files?.length" class="files">
      <h2>Files <span class="dimmer">x86_64</span></h2>
      <table>
        <thead>
          <tr><th>Name</th><th class="r">Size</th><th class="r">Updated</th></tr>
        </thead>
        <tbody>
          <tr v-for="f in files" :key="f.name">
            <td><a :href="`/arch/x86_64/${f.name}`">{{ f.name }}</a></td>
            <td class="r num">{{ f.size >= 1048576 ? megabytes(f.size) : `${Math.max(1, Math.round(f.size / 1024))} KB` }}</td>
            <td class="r">{{ shortDate(f.updated) }}</td>
          </tr>
        </tbody>
      </table>
    </section>
  </div>
</template>

<style scoped>
.page {
  padding-top: clamp(72px, 9vw, 120px);
  padding-bottom: 40px;
  max-width: 900px;
}

h1 {
  font-size: clamp(48px, 7vw, 80px);
  line-height: 1;
  letter-spacing: -0.04em;
  margin: 0 0 20px;
}

.intro {
  max-width: 54ch;
  font-size: 19px;
  margin-bottom: 56px;
}

a {
  color: var(--accent-hot);
}

.steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 16px;
}

.steps li {
  display: grid;
  grid-template-columns: 40px minmax(0, 1fr);
  gap: 16px;
  padding: 28px 30px 30px;
  border-radius: var(--r-panel);
  background: var(--panel);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

/* Let long commands scroll inside their box instead of widening the card. */
.steps li > div {
  min-width: 0;
}

.n {
  font-size: 15px;
  font-weight: 600;
  color: var(--accent-hot);
  padding-top: 3px;
}

.steps h2,
.notes h2,
.files h2 {
  font-size: 20px;
  margin: 0 0 6px;
}

.steps p {
  margin: 0 0 16px;
}

.code {
  position: relative;
  border-radius: 9px;
  background: var(--bg);
  box-shadow: inset 0 0 0 1px var(--line);
}

.code pre {
  margin: 0;
  padding: 14px 84px 14px 16px;
  overflow-x: auto;
  font: 14px/1.65 var(--mono);
  color: var(--text);
}

.code pre code {
  font: inherit;
  background: none;
  padding: 0;
}

.code button {
  position: absolute;
  top: 9px;
  right: 9px;
  padding: 4px 10px;
  border: 0;
  border-radius: 6px;
  background: var(--raised);
  color: var(--dim);
  font: 600 13px var(--font);
  cursor: pointer;
}

.code button:hover {
  color: var(--text);
}

.notes {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 40px;
  margin-top: 64px;
}

.notes p {
  margin: 0;
  font-size: 16px;
}

.fp {
  word-spacing: -0.2em;
}

.files {
  margin-top: 64px;
}

.dimmer {
  color: var(--dimmer);
  font-weight: 500;
  font-size: 15px;
  margin-left: 6px;
}

table {
  width: 100%;
  margin-top: 16px;
  border-collapse: collapse;
  font-size: 15px;
}

th {
  text-align: left;
  font-weight: 600;
  color: var(--dimmer);
  padding: 0 0 10px;
  border-bottom: 1px solid var(--line);
}

td {
  padding: 11px 0;
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  color: var(--dim);
}

td a {
  color: var(--text);
  text-decoration: none;
  font-family: var(--mono);
  font-size: 14px;
  word-break: break-all;
}

td a:hover {
  color: var(--accent-hot);
}

.r {
  text-align: right;
  padding-left: 20px;
  white-space: nowrap;
}

@media (max-width: 760px) {
  .notes {
    grid-template-columns: 1fr;
    gap: 28px;
  }
  .steps li {
    grid-template-columns: 1fr;
    gap: 6px;
    padding: 24px 20px;
  }
  th.r:last-child,
  td.r:last-child {
    display: none;
  }
}
</style>
