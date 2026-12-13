<script setup lang="ts">
const { data: rel } = await useRelease()
</script>

<template>
  <div class="site">
    <header class="top">
      <div class="wrap top-row">
        <NuxtLink to="/" class="brand">
          <img src="/icon.png" alt="" width="28" height="28" />
          <span>Resona</span>
        </NuxtLink>
        <nav aria-label="Site">
          <NuxtLink to="/#tour">Tour</NuxtLink>
          <NuxtLink to="/#setup">Get started</NuxtLink>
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
          <img src="/icon.png" alt="" width="22" height="22" />
          <p>
            Resona is free and open source, under the MIT license. It is an independent project, not affiliated
            with or endorsed by Spotify.
          </p>
        </div>
        <ul>
          <li><a href="https://github.com/n-xsi/resona">Source code</a></li>
          <li><a href="https://github.com/n-xsi/resona/releases">All releases</a></li>
          <li><a href="https://github.com/n-xsi/resona/issues">Report a problem</a></li>
          <li><NuxtLink to="/changelog">Changelog</NuxtLink></li>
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
  background: var(--bg);
  border-bottom: 1px solid var(--line);
}

.top-row {
  display: flex;
  align-items: center;
  gap: 32px;
  height: 64px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  font: 700 18px var(--font-display);
  text-decoration: none;
}

nav {
  display: flex;
  gap: 4px;
  margin-right: auto;
}

nav a {
  padding: 6px 12px;
  border-radius: var(--r-card);
  color: var(--dim);
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
}

nav a:hover {
  color: var(--text);
  background: var(--hover);
}

.foot {
  margin-top: 96px;
  border-top: 1px solid var(--line);
  background: var(--sidebar);
}

.foot-row {
  display: flex;
  justify-content: space-between;
  gap: 40px;
  padding-top: 32px;
  padding-bottom: 40px;
}

.foot-brand {
  display: flex;
  gap: 14px;
  max-width: 460px;
  color: var(--dim);
  font-size: 14px;
}

.foot-brand img {
  flex: none;
  width: 22px;
  height: 22px;
  margin-top: 1px;
}

.foot ul {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(2, auto);
  gap: 8px 32px;
  font-size: 14px;
  font-weight: 600;
}

.foot a {
  color: var(--dim);
  text-decoration: none;
}

.foot a:hover {
  color: var(--text);
  text-decoration: underline;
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
