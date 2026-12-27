(() => {
  'use strict';

  const host = (window.location.hostname || '').toLowerCase();
  if (host !== 'uwupad.me' && host !== 'www.uwupad.me') return;
  if (window.__UWUPAD_MUSIC_BRIDGE__) return;
  window.__UWUPAD_MUSIC_BRIDGE__ = true;

  const MUSIC_HOME = 'https://uwupad.me/music';
  const ALLOWED_PREFIXES = [
    '/music',
    '/login',
    '/register',
    '/logout',
    '/auth',
    '/discord',
    '/vip',
    '/static/',
    '/api/',
    '/cdn-cgi/',
    '/favicon',
  ];

  function isAllowedPath(pathname) {
    const p = (pathname || '/').toLowerCase();
    for (const prefix of ALLOWED_PREFIXES) {
      if (prefix.endsWith('/')) {
        if (p.startsWith(prefix)) return true;
      } else if (p === prefix || p.startsWith(prefix + '/')) {
        return true;
      }
    }
    return p === '/manifest.json' || p === '/site.webmanifest' || p === '/robots.txt';
  }

  function guardSpaUrl(rawUrl) {
    if (!rawUrl) return;
    try {
      const resolved = new URL(String(rawUrl), window.location.href);
      const targetHost = resolved.hostname.toLowerCase();
      if ((targetHost === 'uwupad.me' || targetHost === 'www.uwupad.me') && !isAllowedPath(resolved.pathname)) {
        window.location.replace(MUSIC_HOME);
      }
    } catch {
      // Ignore malformed URLs
    }
  }

  for (const method of ['pushState', 'replaceState']) {
    const orig = history[method];
    if (typeof orig === 'function') {
      history[method] = function (state, unused, url) {
        const res = orig.apply(this, arguments);
        if (url != null) guardSpaUrl(url);
        return res;
      };
    }
  }

  function invoke(cmd, args) {
    const fn =
      (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke) ||
      (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
    if (typeof fn !== 'function') return;
    try {
      const p = fn(cmd, args);
      if (p && typeof p.catch === 'function') {
        p.catch((err) => console.warn('[uwupad-bridge]', cmd, err));
      }
    } catch (err) {
      console.warn('[uwupad-bridge]', cmd, err);
    }
  }

  let syncTimer = null;
  let endedTimer = null;
  let boundAudio = null;

  function findPrimaryAudio() {
    const byId = document.getElementById('audio-player');
    if (byId && byId.tagName === 'AUDIO') return byId;
    const audios = document.querySelectorAll('audio');
    for (const el of audios) {
      if (!el.muted) return el;
    }
    return null;
  }

  function pickArtworkUrl(meta) {
    const art = meta && Array.isArray(meta.artwork) ? meta.artwork : [];
    let bestSrc = null;
    let bestArea = -1;
    for (const item of art) {
      if (!item || !item.src) continue;
      let area = 0;
      if (typeof item.sizes === 'string') {
        const m = item.sizes.match(/(\d+)x(\d+)/i);
        if (m) area = Number(m[1]) * Number(m[2]);
      }
      if (area >= bestArea) {
        bestArea = area;
        bestSrc = item.src;
      }
    }
    if (!bestSrc) {
      const coverEl = document.getElementById('player-cover');
      if (coverEl && coverEl.src && !coverEl.src.includes('playlist-cover3.webp')) {
        bestSrc = coverEl.src;
      }
    }
    if (!bestSrc) return null;
    try {
      const abs = new URL(bestSrc, window.location.origin).href;
      return abs.startsWith('https://') ? abs : null;
    } catch {
      return null;
    }
  }

  function isPlaceholderTitle(title) {
    const t = (title || '').trim().toLowerCase();
    return !t || t === 'select a track' || t === 'выберите трек';
  }

  function sendSync() {
    const audio = boundAudio || findPrimaryAudio();
    const meta = 'mediaSession' in navigator ? navigator.mediaSession.metadata : null;
    const titleEl = document.getElementById('player-title');
    const artistEl = document.getElementById('player-artist');

    const title = (meta && meta.title) || (titleEl && titleEl.textContent && titleEl.textContent.trim()) || '';
    if (isPlaceholderTitle(title)) return;

    const currentTime = audio && Number.isFinite(audio.currentTime) ? audio.currentTime : 0;
    const duration = audio && Number.isFinite(audio.duration) ? audio.duration : 0;
    const isPlaying = !!(audio && !audio.paused && !audio.ended);
    if (!isPlaying && duration <= 0) return;

    const artist =
      (meta && meta.artist) ||
      (artistEl && artistEl.textContent && artistEl.textContent.trim()) ||
      'UwUpad Music';

    const artworkUrl = pickArtworkUrl(meta);
    let trackUrl = MUSIC_HOME;
    const audioSrc = (audio && (audio.currentSrc || audio.src)) || '';
    const cdnMatch = audioSrc.match(/cdn\.uwupad\.me\/(\d+)\./i);
    if (cdnMatch && cdnMatch[1]) {
      trackUrl = `https://uwupad.me/music/track/${cdnMatch[1]}`;
    } else if (
      window.location.href.startsWith('https://uwupad.me/music') ||
      window.location.href.startsWith('https://www.uwupad.me/music')
    ) {
      trackUrl = window.location.href;
    }

    const playbackRate =
      audio && Number.isFinite(audio.playbackRate) && audio.playbackRate > 0 ? audio.playbackRate : 1.0;

    if (isPlaying && endedTimer) {
      clearTimeout(endedTimer);
      endedTimer = null;
    }

    invoke('sync_playback_state', {
      state: {
        title,
        artist,
        artwork_url: artworkUrl,
        track_url: trackUrl,
        current_time: currentTime,
        duration,
        playback_rate: playbackRate,
        is_playing: isPlaying,
      },
    });
  }

  function scheduleSync(delayMs = 150) {
    clearTimeout(syncTimer);
    syncTimer = setTimeout(sendSync, delayMs);
  }

  function onEnded() {
    clearTimeout(endedTimer);
    endedTimer = setTimeout(() => {
      endedTimer = null;
      const audio = boundAudio || findPrimaryAudio();
      if (!audio || audio.paused || audio.ended) {
        invoke('clear_presence', {});
      }
    }, 4000);
  }

  function bindAudio(el) {
    if (!el || boundAudio === el) return;
    boundAudio = el;
    for (const evt of [
      'play',
      'playing',
      'pause',
      'seeked',
      'ratechange',
      'loadedmetadata',
      'loadeddata',
      'canplay',
      'durationchange',
    ]) {
      el.addEventListener(evt, () => scheduleSync(100), { passive: true });
    }
    el.addEventListener('ended', onEnded, { passive: true });
    scheduleSync(250);
  }

  // Intercept navigator.mediaSession.metadata updates
  try {
    if ('MediaSession' in window && navigator.mediaSession) {
      const desc = Object.getOwnPropertyDescriptor(MediaSession.prototype, 'metadata');
      if (desc && desc.set && desc.configurable) {
        Object.defineProperty(MediaSession.prototype, 'metadata', {
          configurable: true,
          enumerable: desc.enumerable,
          get() {
            return desc.get ? desc.get.call(this) : undefined;
          },
          set(val) {
            desc.set.call(this, val);
            scheduleSync(120);
          },
        });
      }
    }
  } catch {
    // Fallback to audio events only if descriptor cannot be wrapped
  }

  function observeTextChanges(el) {
    if (!el || el.__uwuTextObserved) return;
    el.__uwuTextObserved = true;
    const mo = new MutationObserver(() => scheduleSync(150));
    mo.observe(el, { childList: true, characterData: true, subtree: true });
  }

  function initObserver() {
    const initial = findPrimaryAudio();
    if (initial) bindAudio(initial);
    observeTextChanges(document.getElementById('player-title'));
    observeTextChanges(document.getElementById('player-artist'));

    const observer = new MutationObserver(() => {
      if (!boundAudio || !document.contains(boundAudio)) {
        const next = findPrimaryAudio();
        if (next) bindAudio(next);
      }
      observeTextChanges(document.getElementById('player-title'));
      observeTextChanges(document.getElementById('player-artist'));
    });
    observer.observe(document.documentElement || document, { childList: true, subtree: true });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initObserver, { once: true });
  } else {
    initObserver();
  }
})();
