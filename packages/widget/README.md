# Iris-Bot Widget 🤖

> The official AI Assistant & User Feedback Collector for **Iris-Bot**.  
> Drop-in widget with 0 dependencies, native React/Next.js support, 60fps animations, and zero-config setup.

[![npm version](https://img.shields.io/npm/v/@iris-bot/widget.svg)](https://www.npmjs.com/package/@iris-bot/widget)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT)

---

## ⚡ Installation

```bash
npm install @iris-bot/widget
# or
yarn add @iris-bot/widget
# or
pnpm add @iris-bot/widget
```

---

## 🚀 Quickstart

### Standalone Engine (any website, no account required)

1. From a trusted server, provision an Engine project and allow your website's
   origin (for example, `https://shop.example.com`). Follow the project setup
   instructions in the [Engine README](../../README.md#engine-migration-status).
   Keep the Engine admin token on that server.
2. Copy the project's `widget_key` into the public website configuration below.
   This key is designed to be visible in the browser and can only submit signals
   for that Engine project. Never put the `service_key` or admin token in a
   browser, HTML page, frontend bundle, or widget configuration.

For a plain HTML site, Shopify, WordPress, Webflow, or Framer, add this before
`</body>` and replace the host and widget key:

```html
<script
  src="https://engine.example.com/widget.js"
  data-api-mode="engine"
  data-api-url="https://engine.example.com"
  data-api-key="qbe_live_your_public_widget_key"
  async
></script>
```

For React/Next.js, install the package and render the component in a client
component:

```tsx
'use client';

import { IrisBotWidget } from '@iris-bot/widget';

export function FeedbackWidget() {
  return (
    <IrisBotWidget
      apiMode="engine"
      apiUrl="https://engine.example.com"
      apiKey="qbe_live_your_public_widget_key"
    />
  );
}
```

The Engine checks the page's browser `Origin` against the origins configured
when the project was provisioned. The widget sends feedback directly to the
Engine; it does not need a private control-plane token or a backend proxy.

### 1. Next.js / React (App Router & Pages Router)

Just drop the component into your root layout (`app/layout.tsx` or `pages/_app.tsx`). It handles server-side rendering (SSR), mounting, and unmounting automatically:

```tsx
import { IrisBotWidget } from '@iris-bot/widget';

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>
        {children}
        <IrisBotWidget apiKey="qbe_live_your_key_here" />
      </body>
    </html>
  );
}
```

Or using the React hook:

```tsx
import { useIrisBot } from '@iris-bot/widget';

export function FeedbackButton() {
  const { show, track } = useIrisBot();

  const handleHelpClick = () => {
    track('button', 'click', 'open_help');
    show();
  };

  return <button onClick={handleHelpClick}>Need help?</button>;
}
```

---

### 2. Vue 3 / Nuxt 3

```vue
<template>
  <div id="app">
    <router-view />
  </div>
</template>

<script setup>
import { onMounted, onUnmounted } from 'vue';
import { init, destroy } from '@iris-bot/widget';

onMounted(() => {
  init({ apiKey: 'qbe_live_your_key_here' });
});

onUnmounted(() => {
  destroy();
});
</script>
```

---

### 3. Svelte / SvelteKit

```svelte
<script>
  import { onMount, onDestroy } from 'svelte';
  import { init, destroy } from '@iris-bot/widget';

  onMount(() => {
    init({ apiKey: 'qbe_live_your_key_here' });
  });

  onDestroy(() => {
    destroy();
  });
</script>

<slot />
```

---

### 4. HTML / Shopify / WordPress / Webflow / Framer (Script Tag)

Paste this single line before the closing `</body>` tag:

```html
<script 
  src="https://unpkg.com/@iris-bot/widget/dist/widget.js" 
  data-api-key="qbe_live_your_key_here" 
  async
></script>
```

*Self-hosted backend? Just point the `src` to your own API:*
```html
<script 
  src="https://api.yourdomain.com/widget.js" 
  data-api-key="qbe_live_your_key_here" 
  async
></script>
```

---

## 🛠️ Programmatic API

You can control the widget anywhere in your frontend code:

```typescript
import { IrisBot } from '@iris-bot/widget';

// Initialize against the Iris-Bot hosted API
await IrisBot.init({
  apiKey: 'qbe_live_your_key_here',
  position: 'right', // 'left' | 'right'
  theme: 'dark',     // 'dark' | 'light'
});

// Show / Open Iris
IrisBot.show();

// Hide / Minimize
IrisBot.hide();

// Track custom user actions or funnels
IrisBot.track('checkout', 'submit_payment', 'success', { amount: 49.00 });

// Clean up
IrisBot.destroy();
```

---

## ⚙️ Configuration Options

| Option | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `apiKey` | `string` | **Required** | Your project API key (project-scoped). |
| `apiMode` | `'hosted' \| 'engine'` | `'hosted'` | Use `hosted` with the Iris-Bot Gateway (self-hosted or QuickBit Cloud). Use `engine` to connect directly to the standalone Engine API. `quickbit` remains accepted as a legacy alias for `hosted`. |
| `apiUrl` | `string` | Auto-detected | API base URL. For hosted mode this is the Gateway origin (for example `http://localhost:8088`); for engine mode it is the Engine origin. |
| `position` | `'left' \| 'right'` | `'right'` | Screen corner placement. |
| `theme` | `'dark' \| 'light'` | `'dark'` | Visual theme mode. |
| `primaryColor` | `string` | Auto-detected | Brand accent color hex (e.g., `'#8a6cff'`). |
| `anonymousId` | `string` | Auto-generated | Custom user session ID for tracking. |

Self-hosted Gateway example: `IrisBot.init({ apiMode: 'hosted', apiUrl: 'http://localhost:8088', apiKey: 'qbe_live_...' })`. The Gateway owns conversations, SSE chat, origin policy, tool execution, and signal submission. The widget key can only submit signals and start chats; provider keys and service keys never reach the browser.

Standalone Engine example: `IrisBot.init({ apiMode: 'engine', apiUrl: 'https://engine.example.com', apiKey: 'qbe_live_...' })`. The origin-restricted widget key can only submit signals. In this mode, event and feedback submissions become Engine signals. Assistant chat and proactive decisions require the Iris-Bot Gateway.

---

## 🔒 Performance & Privacy

- **0 Dependencies**: Pure, ultra-lightweight JavaScript bundle (~57KB).
- **SSR-Safe**: Never throws `window is not defined` in Next.js, Nuxt, or Remix.
- **Async & Deferred**: Zero impact on First Contentful Paint (FCP) and Lighthouse scores.
- **Privacy-First**: No cookies, no third-party tracker scripts.

---

## 📄 License

MIT © [Iris-Bot](https://github.com/NobugLabs-APIs/iris-bot)
