// Cross-origin isolation service worker for static hosts such as GitHub Pages,
// which cannot send Cross-Origin-Opener-Policy / Cross-Origin-Embedder-Policy
// response headers required for SharedArrayBuffer and WebAssembly threads.

const RELOAD_KEY = 'soulshale_coi_reloaded';

if (typeof window === 'undefined') {
  self.addEventListener('install', () => self.skipWaiting());
  self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));
  self.addEventListener('fetch', (event) => {
    const request = event.request;
    if (request.cache === 'only-if-cached' && request.mode !== 'same-origin') {
      return;
    }
    event.respondWith(
      fetch(request)
        .then((response) => {
          if (response.status === 0) return response;
          const headers = new Headers(response.headers);
          headers.set('Cross-Origin-Embedder-Policy', 'require-corp');
          headers.set('Cross-Origin-Opener-Policy', 'same-origin');
          return new Response(response.body, {
            status: response.status,
            statusText: response.statusText,
            headers,
          });
        })
        .catch((err) => {
          console.error('COI service worker fetch failed:', err);
          return fetch(request);
        }),
    );
  });
} else if (!window.crossOriginIsolated && 'serviceWorker' in navigator) {
  const alreadyRetried = (() => {
    try {
      return sessionStorage.getItem(RELOAD_KEY) === '1';
    } catch {
      return false;
    }
  })();

  const scriptUrl = document.currentScript?.src || './coi-serviceworker.js';
  navigator.serviceWorker
    .register(scriptUrl)
    .then((registration) => {
      if (registration.active && !navigator.serviceWorker.controller && !alreadyRetried) {
        try {
          sessionStorage.setItem(RELOAD_KEY, '1');
        } catch {}
        window.location.reload();
        return;
      }
      registration.addEventListener('updatefound', () => {
        const worker = registration.installing;
        if (!worker) return;
        worker.addEventListener('statechange', () => {
          if (worker.state === 'activated' && !alreadyRetried) {
            try {
              sessionStorage.setItem(RELOAD_KEY, '1');
            } catch {}
            window.location.reload();
          }
        });
      });
    })
    .catch((err) => {
      console.warn('COI service worker registration skipped:', err);
    });
}
