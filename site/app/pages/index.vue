<script setup lang="ts">
const { data: rel } = await useRelease()

// The tour: the app's own pages, switched with chips like the app's tabs.
const tour = [
  {
    id: 'artist',
    label: 'Artists',
    title: 'Artist pages',
    text: 'Popular songs next to the latest release, then every album, single and appearance. The All songs tab gathers every song across their releases, with a filter and sorting.',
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
    text: 'Point it at your music folders. MP3, FLAC, ALAC, AAC, OGG and WAV play in the same queue as Spotify songs, with their tags and cover art.',
  },
]
const current = ref(tour[0]!)

const details = [
  ['Synced lyrics', 'Lyrics that follow the song, from LRCLIB, with a full-screen view coloured by the album art. Arabic, Hebrew and other right-to-left lyrics read the right way.'],
  ['Lossless audio', 'Playback goes through Spotify Soloist, Spotify’s own player, which streams lossless (up to 24-bit/44.1 kHz) for Premium accounts. The Spotify app doesn’t need to be running.'],
  ['Radio after a single song', 'Play one song on its own and Resona keeps going with similar ones, from the same artist, their genres and your favourites.'],
  ['Updates itself', 'New versions download in the background, are checked against their published SHA-256, and install when you restart. Or turn that off.'],
  ['Small and quick', 'One executable, drawn on the GPU. Covers and library data are cached on disk, so it opens straight to your music.'],
  ['Shortcuts you choose', 'Every action has a shortcut, and every shortcut can be changed in Settings.'],
]

const shortcuts: [string[][], string][] = [
  [[['Space']], 'Play / pause'],
  [[['Ctrl', '→'], ['Ctrl', '←']], 'Next / previous song'],
  [[['Shift', '→'], ['Shift', '←']], 'Forward / back 10 seconds'],
  [[['Ctrl', '↑'], ['Ctrl', '↓']], 'Volume up / down'],
  [[['M']], 'Mute'],
  [[['Ctrl', 'S'], ['Ctrl', 'R']], 'Shuffle / repeat'],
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
  ['Do I need Spotify Premium?', 'Yes. Spotify only lets Premium accounts play through Soloist. Browsing works without it, playback doesn’t.'],
  ['Why do I need my own developer app?', 'Spotify heavily limits the shared app IDs that open-source clients use. With an app of your own, the limits are yours alone. It’s free and takes about a minute.'],
  ['Is it safe? Windows warned me.', 'The installer isn’t code-signed (certificates cost money), so SmartScreen may ask you to confirm: click More info, then Run anyway. The source code is public, every release is built on GitHub from that source, and each download has a published SHA-256.'],
  ['Mac or Linux?', 'Not yet. Resona is written for Windows 10 and 11 (64-bit).'],
  ['Where is my data kept?', 'Settings and sign-in in %APPDATA%\\Resona, caches and logs in %LOCALAPPDATA%\\Resona. Nothing is sent anywhere except to Spotify and, for lyrics, LRCLIB.'],
]

const copied = ref(false)
async function copyUri() {
  await navigator.clipboard.writeText('http://127.0.0.1:8898/login')
  copied.value = true
  setTimeout(() => (copied.value = false), 1600)
}
</script>

<template>
  <div>
    <!-- The header works like the app's artist header: picture, title, numbers. -->
    <section class="wrap hero-wrap">
      <div class="hero panel">
        <img class="hero-icon" src="/icon.png" alt="Resona icon" width="176" height="176" />
        <div class="hero-main">
          <p class="overline">Spotify client for Windows</p>
          <h1>Resona</h1>
          <p class="hero-text">
            A light, native app for listening to Spotify on Windows. Synced lyrics, your own music files, a queue you
            can actually manage.
          </p>
          <div class="hero-actions">
            <a class="pill pill-accent" :href="rel?.setupUrl">Download for Windows</a>
            <a class="pill pill-ghost" href="https://github.com/n-xsi/resona">Source code</a>
          </div>
        </div>
        <dl class="hero-facts">
          <div>
            <dt>{{ rel?.version || '—' }}</dt>
            <dd>Latest version</dd>
          </div>
          <div>
            <dt>{{ megabytes(rel?.setupSize ?? 0) || 'Free' }}</dt>
            <dd>{{ rel?.setupSize ? 'Download' : 'Open source' }}</dd>
          </div>
          <div>
            <dt>MIT</dt>
            <dd>Free and open source</dd>
          </div>
        </dl>
      </div>
      <p class="hero-note">
        Needs Windows 10 or 11 (64-bit) and Spotify Premium.
        <template v-if="rel?.date">Version {{ rel.version }} came out on {{ shortDate(rel.date) }}.</template>
        Prefer no installer? Get the <a :href="rel?.zipUrl">zip</a> and run it from any folder.
      </p>
    </section>

    <section class="wrap">
      <figure class="shot">
        <img
          src="/shots/home.webp"
          fetchpriority="high"
          width="1440"
          height="900"
          alt="Resona's home page: a sidebar with the library, a grid of recent playlists and albums, and the player on the right"
        />
      </figure>
    </section>

    <section id="tour" class="wrap section">
      <div class="section-head">
        <h2>A look around</h2>
      </div>
      <div class="chips" role="group" aria-label="Pages of the app">
        <button
          v-for="t in tour"
          :key="t.id"
          class="chip"
          :aria-pressed="current.id === t.id"
          @click="current = t"
        >
          {{ t.label }}
        </button>
      </div>
      <div class="tour">
        <figure class="shot">
          <img :key="current.id" :src="`/shots/${current.id}.webp`" width="1440" height="900" :alt="`${current.title} in Resona`" />
        </figure>
        <div class="tour-text">
          <h3>{{ current.title }}</h3>
          <p>{{ current.text }}</p>
          <p v-if="current.id === 'local'" class="tour-note">The songs in this screenshot are made up.</p>
        </div>
      </div>
      <!-- Every screenshot is loaded ahead, so switching is instant. -->
      <div hidden>
        <img v-for="t in tour.slice(1)" :key="t.id" :src="`/shots/${t.id}.webp`" alt="" loading="lazy" />
      </div>
    </section>

    <section class="wrap section">
      <div class="section-head">
        <h2>And also</h2>
      </div>
      <div class="details">
        <div v-for="[title, text] in details" :key="title" class="detail">
          <h3>{{ title }}</h3>
          <p>{{ text }}</p>
        </div>
      </div>
    </section>

    <section id="setup" class="wrap section">
      <div class="section-head">
        <h2>Getting started</h2>
      </div>
      <p class="lede">
        Setting up takes about five minutes, once. Resona signs in with a free Spotify developer app of your own and plays
        through Spotify’s own player.
      </p>
      <ol class="steps">
        <li class="step">
          <span class="num">01</span>
          <div>
            <h3>Install</h3>
            <p>
              Run the <a :href="rel?.setupUrl">setup file</a>. It installs Resona for your account only, so no admin
              rights are needed, and adds it to the Start menu. If SmartScreen asks, choose
              <strong>More info</strong>, then <strong>Run anyway</strong>.
            </p>
          </div>
        </li>
        <li class="step">
          <span class="num">02</span>
          <div>
            <h3>Create a Spotify developer app</h3>
            <p>
              Open the <a href="https://developer.spotify.com/dashboard">Spotify developer dashboard</a> and click
              <strong>Create app</strong>. Give it any name, tick <strong>Web API</strong>, and add this redirect URI:
            </p>
            <div class="copy">
              <code>http://127.0.0.1:8898/login</code>
              <button class="pill pill-ghost pill-small" type="button" @click="copyUri">
                {{ copied ? 'Copied' : 'Copy' }}
              </button>
            </div>
            <p>Then copy the app’s <strong>Client ID</strong> into Resona and sign in with Spotify.</p>
          </div>
        </li>
        <li class="step">
          <span class="num">03</span>
          <div>
            <h3>Set up the player</h3>
            <p>
              In Resona’s Settings, click <strong>Get key</strong> next to Soloist key, create a key on the page that
              opens and paste it in. Resona downloads Spotify’s player and starts it. Pair it once by picking
              <strong>Resona</strong> from the devices list in Spotify on your phone.
            </p>
          </div>
        </li>
      </ol>
    </section>

    <section id="shortcuts" class="wrap section">
      <div class="section-head">
        <h2>Keyboard shortcuts</h2>
      </div>
      <p class="lede">The defaults. Change any of them in Settings → Shortcuts.</p>
      <div class="keys panel">
        <div v-for="[combos, action] in shortcuts" :key="action" class="key-row">
          <span class="combos">
            <span v-for="(combo, i) in combos" :key="i" class="combo">
              <template v-for="(k, j) in combo" :key="k">
                <span v-if="j > 0" class="plus">+</span><kbd>{{ k }}</kbd>
              </template>
              <span v-if="i < combos.length - 1" class="slash">/</span>
            </span>
          </span>
          <span class="action">{{ action }}</span>
        </div>
      </div>
    </section>

    <section class="wrap section">
      <div class="section-head">
        <h2>Questions</h2>
      </div>
      <dl class="faq">
        <div v-for="[q, a] in faq" :key="q">
          <dt>{{ q }}</dt>
          <dd>{{ a }}</dd>
        </div>
      </dl>
    </section>

    <section class="wrap section">
      <div class="closing panel">
        <div>
          <h2>Get Resona</h2>
          <p class="dim">
            Version {{ rel?.version }}<template v-if="rel?.date">, released {{ shortDate(rel.date) }}</template>.
            For Windows 10 and 11.
          </p>
        </div>
        <div class="hero-actions">
          <a class="pill pill-accent" :href="rel?.setupUrl">Download for Windows</a>
          <NuxtLink class="pill pill-ghost" to="/changelog">What’s new</NuxtLink>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.hero-wrap {
  padding-top: 40px;
}

.hero {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: 40px;
  padding: 40px;
}

.hero-icon {
  width: 176px;
  height: 176px;
  border-radius: 50%;
}

.hero-main h1 {
  font-size: clamp(48px, 7vw, 76px);
  margin: 10px 0 12px;
}

.hero-text {
  max-width: 46ch;
  color: var(--dim);
  font-size: 17px;
  margin-bottom: 26px;
}

.hero-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.hero-facts {
  margin: 0;
  padding-left: 32px;
  border-left: 1px solid var(--line-strong);
  display: grid;
  gap: 18px;
}

.hero-facts dt {
  font: 700 26px/1.1 var(--font-display);
}

.hero-facts dd {
  margin: 2px 0 0;
  color: var(--dim);
  font-size: 13.5px;
}

.hero-note {
  margin: 14px 4px 0;
  color: var(--dimmer);
  font-size: 14px;
}

.hero-note a {
  color: var(--dim);
}

.shot {
  margin: 40px 0 0;
}

.shot img {
  width: 100%;
  border-radius: var(--r-panel);
  box-shadow: 0 0 0 1px var(--line);
  background: var(--panel);
}

.tour {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 280px;
  gap: 32px;
  align-items: start;
}

.tour .shot {
  margin-top: 20px;
}

.tour-text {
  padding-top: 28px;
}

.tour-text h3 {
  font-size: 20px;
  margin-bottom: 8px;
}

.tour-text p {
  color: var(--dim);
}

.tour-note {
  margin-top: 12px;
  font-size: 13.5px;
  color: var(--dimmer) !important;
}

.details {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 48px;
}

.detail {
  padding: 20px 0;
  border-top: 1px solid var(--line);
}

.detail h3 {
  font-size: 17px;
  margin-bottom: 6px;
}

.detail p {
  color: var(--dim);
  font-size: 15px;
}

.steps {
  list-style: none;
  margin: 0;
  padding: 0;
}

.step {
  display: grid;
  grid-template-columns: 56px minmax(0, 1fr);
  padding: 22px 0;
  border-top: 1px solid var(--line);
}

/* Numbered like the app's tracklists. */
.num {
  font-size: 14px;
  color: var(--dim);
  padding-top: 3px;
}

.step h3 {
  font-size: 18px;
  margin-bottom: 6px;
}

.step p {
  color: var(--dim);
  max-width: 70ch;
}

.step p + p,
.copy + p {
  margin-top: 10px;
}

.step strong {
  color: var(--text);
  font-weight: 600;
}

.step a {
  color: var(--accent-hot);
}

.copy {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
}

.copy code {
  padding: 8px 12px;
  font-size: 14px;
}

.keys {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 40px;
  padding: 10px 24px;
}

.key-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  padding: 11px 0;
  border-bottom: 1px solid var(--line);
}

.key-row:nth-last-child(-n + 2) {
  border-bottom: 0;
}

.combos {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.plus,
.slash {
  margin: 0 4px;
  color: var(--dimmer);
  font-size: 13px;
}

.action {
  color: var(--dim);
  font-size: 14.5px;
  text-align: right;
}

.faq {
  margin: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 48px;
}

.faq div {
  padding: 20px 0;
  border-top: 1px solid var(--line);
}

.faq dt {
  font-weight: 600;
  margin-bottom: 6px;
}

.faq dd {
  margin: 0;
  color: var(--dim);
  font-size: 15px;
}

.closing {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 24px;
  padding: 32px 40px;
}

.closing h2 {
  font-size: 26px;
  margin-bottom: 4px;
}

@media (max-width: 980px) {
  .hero {
    grid-template-columns: auto 1fr;
  }
  .hero-facts {
    grid-column: 1 / -1;
    grid-template-columns: repeat(3, auto);
    justify-content: start;
    gap: 40px;
    padding: 24px 0 0;
    border-left: 0;
    border-top: 1px solid var(--line-strong);
  }
  .tour {
    grid-template-columns: 1fr;
    gap: 0;
  }
  .tour-text {
    padding-top: 20px;
  }
}

@media (max-width: 720px) {
  .hero {
    grid-template-columns: 1fr;
    padding: 28px 24px;
    gap: 24px;
  }
  .hero-icon {
    width: 96px;
    height: 96px;
  }
  .hero-facts {
    gap: 24px;
  }
  .details,
  .faq,
  .keys {
    grid-template-columns: 1fr;
  }
  .key-row:nth-last-child(2) {
    border-bottom: 1px solid var(--line);
  }
  .closing {
    padding: 28px 24px;
  }
}
</style>
