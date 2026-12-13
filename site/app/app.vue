<script setup lang="ts">
const { data: rel } = await useRelease()
</script>

<template>
  <div class="site">
    <header class="top">
      <div class="wrap top-row">
        <NuxtLink to="/" class="brand" aria-label="Resona home">
          <img src="/icon.png" alt="" width="30" height="30" />
          <span>Resona</span>
        </NuxtLink>
        <nav aria-label="Site">
          <NuxtLink to="/#tour">Tour</NuxtLink>
          <NuxtLink to="/#setup">Setup</NuxtLink>
          <NuxtLink to="/#shortcuts">Shortcuts</NuxtLink>
          <NuxtLink to="/changelog">Changelog</NuxtLink>
          <a href="https://github.com/n-xsi/resona">GitHub</a>
        </nav>
        <a class="pill pill-accent pill-small" :href="rel?.setupUrl">Download</a>
      </div>
    </header>

    <main>
      <NuxtPage />
    </main>

    <footer class="foot">
      <div class="wrap foot-row">
        <div class="foot-brand">
          <NuxtLink to="/" class="brand">
            <img src="/icon.png" alt="" width="26" height="26" />
            <span>Resona</span>
          </NuxtLink>
          <p>
            Free and open source under the MIT license. An independent project, not affiliated with or endorsed by
            Spotify.
          </p>
        </div>
        <ul>
          <li><a href="https://github.com/n-xsi/resona">Source code</a></li>
          <li><a href="https://github.com/n-xsi/resona/releases">All releases</a></li>
          <li><NuxtLink to="/changelog">Changelog</NuxtLink></li>
          <li><a href="https://github.com/n-xsi/resona/issues">Report a problem</a></li>
        </ul>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.top {
  position: sticky;
  top: 0;
  z-index: 10;
  background: rgba(19, 19, 23, 0.94);
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
}

.top-row {
  display: flex;
  align-items: center;
  gap: 40px;
  height: 72px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 11px;
  font-size: 19px;
  font-weight: 700;
  letter-spacing: -0.02em;
  text-decoration: none;
}

nav {
  display: flex;
  gap: 2px;
  margin-right: auto;
}

nav a {
  padding: 7px 13px;
  border-radius: 999px;
  color: var(--dim);
  font-size: 15px;
  font-weight: 500;
  text-decoration: none;
  transition: color 0.2s var(--ease-out);
}

nav a:hover {
  color: var(--text);
}

.foot {
  margin-top: clamp(120px, 14vw, 176px);
  border-top: 1px solid var(--line);
}

.foot-row {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 48px;
  padding-top: 48px;
  padding-bottom: 64px;
}

.foot-brand {
  max-width: 420px;
}

.foot-brand p {
  margin-top: 14px;
  color: var(--dimmer);
  font-size: 15px;
}

.foot ul {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(2, auto);
  gap: 12px 56px;
  font-size: 15px;
}

.foot ul a {
  color: var(--dim);
  text-decoration: none;
}

.foot ul a:hover {
  color: var(--text);
}

@media (max-width: 860px) {
  nav {
    display: none;
  }
  .top-row {
    justify-content: space-between;
  }
  .foot-row {
    flex-direction: column;
  }
}
</style>
