// Resona's website: static pages, built with `npm run generate` into .output/public.
export default defineNuxtConfig({
  compatibilityDate: '2026-12-01',
  devtools: { enabled: false },
  css: ['@fontsource-variable/schibsted-grotesk/wght.css', '~/assets/main.css'],
  app: {
    head: {
      htmlAttrs: { lang: 'en' },
      title: 'Resona: a light Spotify client for Windows and Linux',
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        { name: 'color-scheme', content: 'dark' },
        { name: 'theme-color', content: '#131317' },
        {
          name: 'description',
          content:
            'Resona is a small, native Spotify client for Windows and Linux, with synced lyrics, local files, a real queue and listening history. Free and open source.',
        },
        { property: 'og:title', content: 'Resona' },
        { property: 'og:description', content: 'A light, native Spotify client for Windows and Linux.' },
        { property: 'og:image', content: 'https://resona.nxsi.dev/og.png' },
        { property: 'og:url', content: 'https://resona.nxsi.dev/' },
        { name: 'twitter:card', content: 'summary_large_image' },
      ],
      link: [{ rel: 'icon', type: 'image/png', href: '/favicon.png' }],
    },
  },
  nitro: {
    // Plain static files, wherever it's built (Cloudflare's builder would otherwise pick its own preset).
    preset: 'static',
    prerender: { routes: ['/', '/changelog', '/arch'], crawlLinks: true, ignore: ['/arch/x86_64'] },
  },
})
