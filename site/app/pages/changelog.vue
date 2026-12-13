<script setup lang="ts">
import type { Entry } from '~~/server/api/changelog.get'

const { data: entries } = await useFetch<Entry[]>('/api/changelog', { key: 'changelog' })
useHead({ title: 'Changelog · Resona' })
</script>

<template>
  <div class="wrap page">
    <h1>Changelog</h1>
    <p class="dim intro">
      What changed in each version. Resona updates itself, so you get these as they come out. Downloads for every
      version are on <a href="https://github.com/n-xsi/resona/releases">GitHub</a>.
    </p>
    <article v-for="e in entries" :id="`v${e.version}`" :key="e.version" class="entry">
      <h2>
        <a :href="`#v${e.version}`">{{ e.version }}</a>
      </h2>
      <div class="notes" v-html="e.html" />
    </article>
  </div>
</template>

<style scoped>
.page {
  padding-top: clamp(72px, 9vw, 120px);
  max-width: 900px;
}

h1 {
  font-size: clamp(48px, 7vw, 80px);
  line-height: 1;
  letter-spacing: -0.04em;
  margin: 0 0 20px;
}

.intro {
  max-width: 52ch;
  font-size: 19px;
  margin-bottom: 56px;
}

.intro a {
  color: var(--accent-hot);
}

.entry {
  display: grid;
  grid-template-columns: 120px minmax(0, 1fr);
  gap: 24px;
  padding: 28px 0;
  border-top: 1px solid var(--line);
}

.entry h2 {
  font-size: 22px;
}

.entry h2 a {
  text-decoration: none;
}

.entry h2 a:hover {
  color: var(--accent-hot);
}

.notes {
  color: var(--dim);
}

.notes :deep(ul) {
  margin: 0;
  padding-left: 18px;
}

.notes :deep(li) {
  margin-bottom: 10px;
}

.notes :deep(li::marker) {
  color: var(--dimmer);
}

.notes :deep(strong) {
  color: var(--text);
  font-weight: 600;
}

@media (max-width: 640px) {
  .entry {
    grid-template-columns: 1fr;
    gap: 8px;
  }
}
</style>
