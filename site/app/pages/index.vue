<script setup lang="ts">
const { data: rel } = await useRelease()

// The tour: the app's own pages, switched like the app's tabs.
const tour = [
  {
    id: 'artist',
    label: 'Artists',
    title: 'Artist pages',
    text: 'Popular songs beside the latest release, then every album, single and appearance. The All songs tab gathers every song across their releases, with a filter and sorting.',
  },
  {
    id: 'album',
    label: 'Albums',
    title: 'Albums',
    text: 'The release type, year, length and label, the tracklist, and more from the same artist underneath.',
  },
  {
    id: 'queue',
    label: 'Queue',
    title: 'The queue',
    text: 'Everything that plays next, in order. Drag songs to reorder them, move songs from the playlist into your queue, skip or remove anything.',
  },
  {
    id: 'history',
    label: 'Recently played',
    title: 'Listening history',
    text: 'Every song you have played, grouped by day, with the time and where you played it from. Searchable, and kept on your PC.',
  },
  {
    id: 'library',
    label: 'Library',
    title: 'Your library',
    text: 'Playlists, albums and artists in one grid, or in a sidebar you can filter, sort, pin to and fold into a slim rail.',
  },
  {
    id: 'local',
    label: 'Local files',
    title: 'Local files',
    text: 'Point it at your music folders. MP3, FLAC, ALAC, AAC, OGG and WAV play in the same queue as Spotify songs, with their tags and cover art. (The songs in this screenshot are made up.)',
  },
]
// Measured on one PC (Ryzen 7 7700X, 32 GB, Windows 11): Resona 0.4.2 against the Spotify app
// 1.3.13, playing the same song, then paused and minimized, a minute each. Memory is Task
// Manager's figure (private working set) summed over each app's processes, Soloist included.
const usage = [
  { label: 'Memory while playing', resona: 160, spotify: 759 },
  { label: 'Memory while minimized', resona: 38, spotify: 728 },
  { label: 'Space on disk', resona: 56, spotify: 447 },
]
const share = (n: number, of: number) => `${Math.max((n / of) * 100, 1.5)}%`

const active = ref(0)
const current = computed(() => tour[active.value]!)

const details = [
  ['Synced lyrics', 'Lyrics that follow the song, from LRCLIB, with a full-screen view coloured by the album art. Arabic, Hebrew and other right-to-left lyrics read the right way.'],
  ['Lossless audio', 'Playback goes through Spotify Soloist, Spotify’s own player, which streams lossless (up to 24-bit/44.1 kHz) for Premium accounts. The Spotify app doesn’t need to be running.'],
  ['Radio after a single song', 'Play one song on its own and Resona keeps going with similar ones, from the same artist, their genres and your favourites.'],
  ['Updates when you say so', 'Resona tells you when a new version is out. One click downloads it, checks it against its published SHA-256 and installs it. Or let updates install on their own.'],
  ['Small and quick', 'One executable, drawn on the GPU. Covers and library data are cached on disk, so it opens straight to your music.'],
  ['Shortcuts you choose', 'Every action has a shortcut, and every shortcut can be changed in Settings.'],
]

const shortcuts: [string[][], string][] = [
  [[['Space']], 'Play or pause'],
  [[['Ctrl', '→'], ['Ctrl', '←']], 'Next or previous song'],
  [[['Shift', '→'], ['Shift', '←']], 'Forward or back 10 seconds'],
  [[['Ctrl', '↑'], ['Ctrl', '↓']], 'Volume up or down'],
  [[['M']], 'Mute'],
  [[['Ctrl', 'S'], ['Ctrl', 'R']], 'Shuffle, repeat'],
  [[['Ctrl', 'L']], 'Like the current song'],
  [[['Ctrl', 'K']], 'Search'],
  [[['Ctrl', 'J']], 'Show or hide Up next'],
  [[['Ctrl', 'Shift', 'J']], 'Open the queue'],
  [[['Ctrl', 'H']], 'Recently played'],
  [[['Ctrl', 'Y']], 'Lyrics'],
  [[['Ctrl', 'F']], 'Full-screen player'],
  [[['Ctrl', 'B']], 'Fold the sidebar'],
]

const faq = [
  ['Is this made by Spotify?', 'No. Resona is an independent, open-source project. It uses Spotify’s public Web API and Spotify’s official Soloist player.'],
  ['Do I need Spotify Premium?', 'Yes. Spotify only lets Premium accounts play through Soloist. Browsing works without it; playback doesn’t.'],
  ['Why do I need my own developer app?', 'Spotify heavily limits the shared app IDs that open-source clients use. With an app of your own, the limits are yours alone. It’s free and takes about a minute.'],
  ['Windows warned me. Is it safe?', 'The installer isn’t code-signed (certificates cost money), so SmartScreen may ask you to confirm: click More info, then Run anyway. The source is public, every release is built on GitHub from it, and each download has a published SHA-256.'],
  ['Which systems does it run on?', 'Windows 10 and 11 (64-bit), and 64-bit Linux from about 2022 on (Ubuntu 22.04, Debian 12, Fedora 36 or newer), on X11 or Wayland. A Mac version isn’t planned yet.'],
  ['Where is my data kept?', 'On Windows, settings and sign-in are in %APPDATA%\\Resona, caches and logs in %LOCALAPPDATA%\\Resona. On Linux, they’re in ~/.config/Resona and ~/.cache/Resona. Nothing is sent anywhere except to Spotify and, for lyrics, LRCLIB.'],
]

const copied = ref(false)
async function copyUri() {
  await navigator.clipboard.writeText('http://127.0.0.1:8898/login')
  copied.value = true
  setTimeout(() => (copied.value = false), 1600)
}

// Arrow keys move between the tour's tabs.
function tabKey(e: KeyboardEvent) {
  const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
  if (!step) return
  e.preventDefault()
  active.value = (active.value + step + tour.length) % tour.length
  ;(document.getElementById(`tab-${tour[active.value]!.id}`) as HTMLElement | null)?.focus()
}

// The download offered first: Windows, unless the visitor is on Linux.
const onLinux = ref(false)
onMounted(() => {
  onLinux.value = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)
})
const primary = computed(() =>
  onLinux.value
    ? { label: 'Download for Linux', url: rel.value?.linuxUrl, size: rel.value?.linuxSize }
    : { label: 'Download for Windows', url: rel.value?.setupUrl, size: rel.value?.setupSize },
)
const other = computed(() =>
  onLinux.value ? { label: 'Windows', url: rel.value?.setupUrl } : { label: 'Linux', url: rel.value?.linuxUrl },
)

const meta = computed(() =>
  [
    rel.value?.version && `Version ${rel.value.version}`,
    megabytes(primary.value.size ?? 0),
    onLinux.value ? '64-bit Linux' : 'Windows 10 and 11',
    'Spotify Premium',
  ].filter(Boolean),
)
</script>

<template>
  <div>
    <section class="wrap hero">
      <h1>Spotify, light and native.</h1>
      <div class="hero-foot">
        <p class="hero-text">
          Resona is a small desktop app for listening to Spotify. Synced lyrics, your own music files, and a queue you can
          actually manage. Free and open source.
        </p>
        <div class="hero-cta">
          <div class="actions">
            <a class="pill pill-accent" :href="primary.url"><DownloadIcon />{{ primary.label }}</a>
            <a class="pill pill-ghost" href="https://github.com/n-xsi/resona">Source code</a>
          </div>
          <p class="meta">
            <span v-for="m in meta" :key="m">{{ m }}</span>
            <span>Also for <a :href="other.url">{{ other.label }}</a></span>
          </p>
        </div>
      </div>
    </section>

    <section class="stage-wrap">
      <figure class="stage">
        <img
          src="/shots/home.webp"
          width="1440"
          height="900"
          fetchpriority="high"
          alt="Resona's home page: a sidebar with the library, a grid of recent playlists and albums, and the player on the right"
        />
      </figure>
    </section>

    <section id="usage" class="wrap section">
      <div class="head-row">
        <h2>Light on your PC.</h2>
        <p class="lede">
          The official app is a web browser underneath. Resona draws itself natively, and while it’s minimized only
          the player keeps running.
        </p>
      </div>
      <div class="usage">
        <div v-for="u in usage" :key="u.label" class="measure">
          <h3>{{ u.label }}</h3>
          <div class="bars">
            <div class="bar-row">
              <span class="who">Resona</span>
              <span class="track"><span class="fill fill-resona" :style="{ width: share(u.resona, u.spotify) }" /></span>
              <span class="mb num">{{ u.resona }} MB</span>
            </div>
            <div class="bar-row">
              <span class="who">Spotify app</span>
              <span class="track"><span class="fill fill-spotify" :style="{ width: '100%' }" /></span>
              <span class="mb num">{{ u.spotify }} MB</span>
            </div>
          </div>
        </div>
      </div>
      <p class="method">
        Measured on one PC (Ryzen 7 7700X, 32 GB, Windows 11) with Resona 0.4.2 and Spotify 1.3.13, each playing the
        same song, then paused and minimized, for a minute each. Memory is Task Manager’s figure, summed over each app’s
        processes, with Resona’s player included. Both used under 0.3% of the CPU. Your numbers will vary.
      </p>
    </section>

    <section id="tour" class="wrap section">
      <div class="head-row">
        <h2>A look around.</h2>
        <p class="lede">Your library, artists, albums, the queue and your history, each with room to breathe.</p>
      </div>

      <div class="tabs" role="tablist" aria-label="Pages of the app" @keydown="tabKey">
        <button
          v-for="(t, i) in tour"
          :id="`tab-${t.id}`"
          :key="t.id"
          role="tab"
          class="tab"
          :aria-selected="active === i"
          :aria-controls="`panel-${t.id}`"
          :tabindex="active === i ? 0 : -1"
          @click="active = i"
        >
          {{ t.label }}
        </button>
      </div>

      <div :id="`panel-${current.id}`" class="gallery" role="tabpanel" :aria-labelledby="`tab-${current.id}`">
        <div class="frames">
          <img
            v-for="(t, i) in tour"
            :key="t.id"
            :src="`/shots/${t.id}.webp`"
            width="1440"
            height="900"
            :alt="`${t.title} in Resona`"
            :class="{ on: active === i }"
            :aria-hidden="active !== i"
            :loading="i === 0 ? 'eager' : 'lazy'"
          />
        </div>
        <div class="caption">
          <h3>{{ current.title }}</h3>
          <p>{{ current.text }}</p>
        </div>
      </div>
    </section>

    <section class="wrap section split">
      <div class="split-head">
        <h2>The details.</h2>
        <p class="lede">The parts you notice after a week.</p>
      </div>
      <dl class="details">
        <div v-for="[title, text] in details" :key="title">
          <dt>{{ title }}</dt>
          <dd>{{ text }}</dd>
        </div>
      </dl>
    </section>

    <section id="setup" class="wrap section">
      <div class="head-row">
        <h2>Set up once, in about five minutes.</h2>
        <p class="lede">
          Resona signs in with a free Spotify developer app of your own, and plays through Spotify’s own player.
        </p>
      </div>
      <ol class="steps">
        <li>
          <span class="step-n num">1</span>
          <h3>Install</h3>
          <p>
            On Windows, run the <a :href="rel?.setupUrl">setup file</a>. If SmartScreen asks, choose
            <strong>More info</strong>, then <strong>Run anyway</strong>. On Linux, unzip the
            <a :href="rel?.linuxUrl">Linux download</a> and run <code>./resona</code>; on Arch, install it from
            <a href="https://github.com/n-xsi/resona#1-install">Resona’s pacman repository</a>. No admin rights needed on Windows.
          </p>
        </li>
        <li>
          <span class="step-n num">2</span>
          <h3>Create a developer app</h3>
          <p>
            In the <a href="https://developer.spotify.com/dashboard">Spotify developer dashboard</a>, click
            <strong>Create app</strong>, tick <strong>Web API</strong> and add this redirect URI. Then paste the app’s
            <strong>Client ID</strong> into Resona.
          </p>
          <button class="copy" type="button" :aria-label="copied ? 'Copied' : 'Copy the redirect URI'" @click="copyUri">
            <code>http://127.0.0.1:8898/login</code>
            <span>{{ copied ? 'Copied' : 'Copy' }}</span>
          </button>
        </li>
        <li>
          <span class="step-n num">3</span>
          <h3>Set up the player</h3>
          <p>
            In Settings, click <strong>Get key</strong> next to Soloist key, create a key and paste it in. Then pick
            <strong>Resona</strong> once from the devices list in Spotify on your phone.
          </p>
        </li>
      </ol>
    </section>

    <section id="shortcuts" class="wrap section split">
      <div class="split-head">
        <h2>Keys for everything.</h2>
        <p class="lede">These are the defaults. Change any of them in Settings.</p>
      </div>
      <ul class="keys">
        <li v-for="[combos, action] in shortcuts" :key="action">
          <span class="action">{{ action }}</span>
          <span class="combos">
            <span v-for="(combo, i) in combos" :key="i" class="combo">
              <kbd v-for="k in combo" :key="k">{{ k }}</kbd>
            </span>
          </span>
        </li>
      </ul>
    </section>

    <section class="wrap section">
      <h2>Questions.</h2>
      <dl class="faq">
        <div v-for="[q, a] in faq" :key="q">
          <dt>{{ q }}</dt>
          <dd>{{ a }}</dd>
        </div>
      </dl>
    </section>

    <section class="wrap section closing">
      <img src="/icon.png" alt="" width="88" height="88" />
      <h2>Give Resona a listen.</h2>
      <div class="actions">
        <a class="pill pill-accent" :href="primary.url"><DownloadIcon />{{ primary.label }}</a>
        <NuxtLink class="pill pill-ghost" to="/changelog">What’s new</NuxtLink>
      </div>
      <p class="meta">
        <span v-if="rel?.date">Version {{ rel.version }}, released {{ shortDate(rel.date) }}</span>
        <span>Also for <a :href="other.url">{{ other.label }}</a></span>
        <span v-if="!onLinux">Prefer no installer? <a :href="rel?.zipUrl">Get the zip</a></span>
      </p>
    </section>
  </div>
</template>

<style scoped>
/* Hero: the headline carries the page; the app is the image. */
.hero {
  padding-top: clamp(72px, 10vw, 136px);
}

.hero h1 {
  font-size: clamp(52px, 8.8vw, 112px);
  line-height: 0.98;
  letter-spacing: -0.04em;
}

.hero-foot {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: 48px;
  margin-top: 44px;
}

.hero-text {
  max-width: 40ch;
  color: var(--dim);
  font-size: 20px;
  line-height: 1.5;
}

.hero-cta {
  display: grid;
  gap: 16px;
  justify-items: end;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 22px;
  color: var(--dimmer);
  font-size: 14px;
}

.meta a {
  color: var(--dim);
}

/* The app as an object on the page: wider than the text, with real depth. */
.stage-wrap {
  padding: 0 32px;
  margin-top: clamp(64px, 8vw, 104px);
}

.stage {
  max-width: 1360px;
  margin: 0 auto;
}

.stage img,
.frames {
  width: 100%;
  border-radius: var(--r-panel);
  box-shadow:
    0 0 0 1px rgba(255, 255, 255, 0.07),
    0 24px 48px -12px rgba(0, 0, 0, 0.6),
    0 60px 120px -24px rgba(0, 0, 0, 0.7);
}

.head-row {
  display: grid;
  grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
  align-items: end;
  gap: 48px;
  margin-bottom: 48px;
}

.head-row .lede {
  margin: 0;
  justify-self: end;
}

/* Usage: each measure as a pair of bars, scaled to the larger of the two. */
.usage {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 20px;
}

.measure {
  padding: 28px 28px 30px;
  border-radius: var(--r-panel);
  background: var(--panel);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

.measure h3 {
  font-size: 17px;
  font-weight: 600;
  color: var(--dim);
  margin-bottom: 28px;
}

.bars {
  display: grid;
  gap: 18px;
}

.bar-row {
  display: grid;
  grid-template-columns: 1fr auto;
  grid-template-areas:
    'who mb'
    'track track';
  gap: 8px 12px;
  align-items: baseline;
}

.who {
  grid-area: who;
  font-size: 15px;
  color: var(--dim);
}

.mb {
  grid-area: mb;
  font-size: 15px;
  font-weight: 600;
}

.bar-row:first-child .who {
  color: var(--text);
  font-weight: 600;
}

.bar-row:first-child .mb {
  font-size: 22px;
  letter-spacing: -0.02em;
  color: var(--text);
}

.track {
  grid-area: track;
  height: 10px;
  border-radius: 999px;
  background: var(--raised);
  overflow: hidden;
}

.fill {
  display: block;
  height: 100%;
  border-radius: 999px;
}

.fill-resona {
  background: var(--accent);
}

.fill-spotify {
  background: var(--line-strong);
}

.method {
  margin: 28px 0 0;
  max-width: 88ch;
  color: var(--dimmer);
  font-size: 14px;
}

/* Tabs, like the app's chips, on one track. */
.tabs {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 5px;
  border-radius: 999px;
  background: var(--panel);
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.04);
}

.tab {
  height: 40px;
  padding: 0 18px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--dim);
  font: 600 15px var(--font);
  cursor: pointer;
  transition:
    background-color 0.25s var(--ease-out),
    color 0.25s var(--ease-out);
}

.tab:hover {
  color: var(--text);
}

.tab[aria-selected='true'] {
  background: var(--accent);
  color: #fff;
}

.gallery {
  margin-top: 28px;
}

.frames {
  position: relative;
  aspect-ratio: 1440 / 900;
  overflow: hidden;
  background: var(--panel);
}

/* The page's one moment of motion: screens settle into focus. */
.frames img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  filter: blur(10px);
  transform: scale(1.012);
  transition:
    opacity 0.55s var(--ease-out),
    filter 0.7s var(--ease-out),
    transform 0.9s var(--ease-out);
}

.frames img.on {
  opacity: 1;
  filter: blur(0);
  transform: scale(1);
}

.caption {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr);
  gap: 48px;
  margin-top: 32px;
}

.caption h3 {
  font-size: 22px;
}

.caption p {
  color: var(--dim);
  max-width: 60ch;
}

/* Two columns: a sticky heading, the content beside it. */
.split {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.35fr);
  gap: 64px;
  align-items: start;
}

.split-head {
  position: sticky;
  top: 120px;
}

.details {
  margin: 0;
  display: grid;
  gap: 40px;
}

.details dt,
.faq dt {
  font-size: 19px;
  font-weight: 650;
  letter-spacing: -0.012em;
}

.details dd,
.faq dd {
  margin: 8px 0 0;
  color: var(--dim);
  max-width: 58ch;
}

.steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 20px;
}

.steps li {
  padding: 32px 30px 34px;
  border-radius: var(--r-panel);
  background: var(--panel);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

.step-n {
  display: block;
  font-size: 15px;
  font-weight: 600;
  color: var(--accent-hot);
  margin-bottom: 40px;
}

.steps h3 {
  font-size: 22px;
  margin-bottom: 10px;
}

.steps p {
  color: var(--dim);
  font-size: 16px;
}

.steps strong {
  color: var(--text);
  font-weight: 600;
}

.steps a {
  color: var(--text);
}

.copy {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  margin-top: 20px;
  padding: 10px 10px 10px 14px;
  border: 0;
  border-radius: 9px;
  background: var(--bg);
  box-shadow: inset 0 0 0 1px var(--line);
  color: var(--text);
  cursor: pointer;
  text-align: left;
  transition: box-shadow 0.2s var(--ease-out);
}

.copy:hover {
  box-shadow: inset 0 0 0 1px var(--line-strong);
}

.copy code {
  font-size: 13.5px;
  white-space: nowrap;
}

.copy span {
  flex: none;
  padding: 4px 10px;
  border-radius: 6px;
  background: var(--raised);
  font: 600 13px var(--font);
  color: var(--dim);
}

.keys {
  list-style: none;
  margin: 0;
  padding: 0;
}

.keys li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 24px;
  padding: 14px 0;
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
}

.keys li:first-child {
  padding-top: 0;
}

.action {
  color: var(--dim);
}

.combos {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 14px;
}

.combo {
  display: inline-flex;
  gap: 5px;
}

.faq {
  margin: 48px 0 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 48px 64px;
}

.closing {
  display: grid;
  justify-items: center;
  text-align: center;
  gap: 28px;
}

.closing h2 {
  font-size: clamp(40px, 6vw, 76px);
  letter-spacing: -0.04em;
}

.closing img {
  border-radius: 50%;
  box-shadow: 0 20px 48px -16px rgba(0, 0, 0, 0.8);
}

.closing .meta {
  justify-content: center;
}

@media (max-width: 980px) {
  .hero-foot,
  .head-row,
  .caption,
  .split {
    grid-template-columns: 1fr;
    gap: 24px;
  }
  .hero-cta {
    justify-items: start;
  }
  .head-row .lede {
    justify-self: start;
  }
  .split-head {
    position: static;
  }
  .steps,
  .usage {
    grid-template-columns: 1fr;
  }
  .step-n {
    margin-bottom: 20px;
  }
}

@media (max-width: 640px) {
  .stage-wrap {
    padding: 0 12px;
  }
  .hero-text {
    font-size: 18px;
  }
  /* One row that scrolls sideways, to the screen's edges. */
  .tabs {
    display: flex;
    flex-wrap: nowrap;
    overflow-x: auto;
    scrollbar-width: none;
    max-width: 100%;
  }
  .tabs::-webkit-scrollbar {
    display: none;
  }
  .tab {
    flex: none;
  }
  .copy code {
    font-size: 12.5px;
  }
  .faq {
    grid-template-columns: 1fr;
    gap: 36px;
  }
  .keys li {
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .combos {
    justify-content: flex-start;
  }
}
</style>
