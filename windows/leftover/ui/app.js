// Shared by the panel and the settings window.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const escapeHtml = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);

/** `table` holds the Turkish; the English text is the key. `{0}` takes the first argument. */
function translate(table, lang, key, args = []) {
  const text = (lang === 'tr' && table[key]) || key;
  return text.replace(/\{(\d)\}/g, (_, i) => args[i]);
}

function applyLook({ lang, theme }) {
  const dark = theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document.documentElement.lang = lang;
}

const percent = (value, lang) => lang === 'tr' ? `%${value}` : `${value}%`;

/** Both ends of a used fraction, as text. Tenths only where a whole number would claim that nothing
 *  is used or nothing is left; the left half comes from the rounded used half, so they add up. */
function pair(fraction) {
  const v = Math.max(fraction, 0) * 100;
  const small = x => x <= 0 ? '0' : x < 0.05 ? '<0.1' : x > 99.95 ? '>99.9' : x.toFixed(1);
  if ((v > 0 && v < 1) || (v > 99 && v < 100)) return [small(v), small(100 - v)];
  const used = Math.round(v);
  return [String(used), String(Math.max(0, 100 - used))];
}

const bandColor = (used, look) => blend(used, 'ample', 'watch', 'critical', 1, look);
/** A limit card's own colours; `rest` is the one it keeps while there is plenty left. */
const tintColor = (used, rest, look) => blend(used, `tint-${rest}`, 'tint-watch', 'tint-critical', look.critical_limit, look);

function blend(used, ample, watch, critical, end, { watch_limit, critical_limit, color_ramp }) {
  const v = Math.min(Math.max(used, 0), 1);
  if (color_ramp) {
    const mix = (a, b, share) => `color-mix(in srgb, var(--${b}) ${Math.round(share * 100)}%, var(--${a}))`;
    return v < watch_limit ? mix(ample, watch, v / watch_limit) : mix(watch, critical, Math.min(1, (v - watch_limit) / Math.max(end - watch_limit, .01)));
  }
  return `var(--${v >= critical_limit ? critical : v >= watch_limit ? watch : ample})`;
}

const clock = (at, { lang, clock_24h }) =>
  new Date(at).toLocaleTimeString(lang, { hour: 'numeric', minute: '2-digit', hour12: !clock_24h });

function resetText(at, now, look) {
  const tr = look.lang === 'tr';
  const minutes = Math.round((at - now) / 60000);
  if (at <= now) return tr ? 'Sıfırlanıyor…' : 'Resetting…';
  if (minutes < 60) return tr ? `${Math.max(1, minutes)} dk içinde sıfırlanır` : `Resets in ${Math.max(1, minutes)} min`;
  const time = clock(at, look);
  if (minutes < 24 * 60) {
    const [h, m] = [Math.floor(minutes / 60), minutes % 60];
    return tr ? `${h} sa ${m} dk içinde sıfırlanır` : `Resets in ${h}h ${m}m`;
  }
  const day = new Date(at).toLocaleDateString(look.lang, minutes < 7 * 24 * 60 ? { weekday: 'short' } : { day: 'numeric', month: 'short' });
  return tr ? `Sıfırlanma: ${day} ${time}` : `Resets ${day} ${time}`;
}

function elapsed(since, now, lang) {
  const minutes = Math.floor(Math.max(0, now - since) / 60000);
  const tr = lang === 'tr';
  if (minutes < 1) return tr ? 'az önce' : 'just now';
  if (minutes < 60) return tr ? `${minutes} dk` : `${minutes} min`;
  return tr ? `${Math.floor(minutes / 60)} sa ${minutes % 60} dk` : `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}
