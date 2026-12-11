import { fa } from './locales/fa'
import { extraLocales, zhCNExtra } from './locales/extra'
import { zhCN } from './locales/zh-CN'
import type { Language } from './types'

export const LAUNCHER_LANGUAGES: readonly [Language, string][] = [
  ['en', 'English'],
  ['fa', 'فارسی'],
  ['zh-CN', '简体中文'],
  ['zh-TW', '繁體中文'],
  ['es', 'Español'],
  ['pt-BR', 'Português (Brasil)'],
  ['fr', 'Français'],
  ['de', 'Deutsch'],
  ['ru', 'Русский'],
  ['it', 'Italiano'],
  ['pl', 'Polski'],
  ['tr', 'Türkçe'],
  ['ko', '한국어'],
]

const SUPPORTED = new Set<string>(LAUNCHER_LANGUAGES.map(([code]) => code))
const ZH_CN_MERGED: Record<string, string> = { ...zhCN, ...zhCNExtra }

let language: Language = 'en'

export function setLanguage(value: unknown): Language {
  language = typeof value === 'string' && SUPPORTED.has(value) ? (value as Language) : 'en'
  document.documentElement.lang = language
  document.documentElement.dir = language === 'fa' ? 'rtl' : 'ltr'
  return language
}

export function getLanguage(): Language {
  return language
}

function lookup(source: string): string {
  if (language === 'en') return source
  if (language === 'fa') return Object.hasOwn(fa, source) ? fa[source] : source
  if (language === 'zh-CN') {
    return Object.hasOwn(ZH_CN_MERGED, source) ? ZH_CN_MERGED[source] : source
  }
  const table = extraLocales[language]
  return table && Object.hasOwn(table, source) ? table[source] : source
}

/** Translates `source` into the active launcher language, falling back to English. */
export function t(source: string, ...args: (string | number)[]): string {
  const text = lookup(source)
  if (!args.length) return text
  return text.replace(/\{(\d+)\}/g, (key, index) => {
    const value = args[Number(index)]
    if (value == null) return key
    // Keep a path, version or hotkey in its own directional run.
    return language === 'fa' && value !== '' ? '\u2068' + value + '\u2069' : String(value)
  })
}

// These user-facing messages come from Tauri as strings. Match their known
// formats while keeping native diagnostics and the backend payloads intact.
const backendFormats = [
  'System managed, but only {0} GB free on {1} — Windows needs ~20 GB free to grow the pagefile or the game can crash with os error 1455.',
  'Custom and small (up to {0} GB; commit limit ~{1} GB). The game and shader compiler can crash with os error 1455 / 0xC0000409 when commit runs out.',
  'Custom, up to {0} GB.',
  '{0}. VODKA is tuned and tested on NVIDIA only; AMD cards often crash in the shader compiler. LarpCity has a separate AMD build.',
  '{0}. VODKA is tuned and tested on NVIDIA only.',
  'Version {0}. Older than {1}: update for DLSS 4 / Frame Generation and fewer driver resets.',
  'Version {0}.',
  'Matches the recommendation for {0} GB: {1}.',
  'Recommended for {0} GB: {1}.',
  'Missing: {0}. Re-copy your game dump.',
  'Found {0} foreign file(s) in shader-replace (Victory / ReVictory shader pack detected via .shader-pack-version). Foreign shader packs use a different layout and cause missing pipelines / a black 3D world.',
  'Found {0} unrecognized file(s) in shader-replace ({1} foreign .dxil). Mixing shader packs from other forks (Victory, LarpCity, etc.) causes missing pipelines and a black 3D world.',
  "Found {0} unrecognized extra file(s) in shader-replace. Clean them so only VODKA's shipped shaders remain.",
  'Clean ({0} VODKA shader files, no foreign shader packs).',
  '{0} running: it can swap triggers and bumpers or send each button twice. Close it while playing (VODKA reads Xbox, PlayStation and most pads directly).',
  '{0} running: its overlay can crash Frame Generation or cost frames. Close it if you have problems.',
  '{0} GB RAM: 16 GB or more is needed; keep the pagefile System Managed and close other apps.',
  '{0} GB RAM.',
  'Only {0} GB free on the shader cache drive: keep at least 20 GB free.',
  '{0} GB free on the shader cache drive.',
  'Fetching checksums for v{0}…',
  'Downloading VODKA v{0}…',
  'Installing VODKA v{0}…',
  'Updated to v{0} — restarting VODKA…',
  'Verifying {0}',
  'Select an existing .{0} file',
  'Imported {0} save files. Your previous VODKA saves were kept in {1}.',
  'Imported {0} save files.',
  'Removed {0} foreign file(s) from shader-replace. Run Prepare Shaders once if needed.',
  'Apply missing fixes ({0})',
].map(key => {
  const pattern = key.split(/\{\d+\}/g)
    .map(part => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
    .join('(.+?)')
  return { key, pattern: new RegExp('^' + pattern + '$') }
})

export function backendText(source: string): string {
  if (language === 'en') return source
  const exact = lookup(source)
  if (exact !== source || source.length > 2000) return exact
  // Memory and disk checks can report both measurements in one line.
  const memory = /^(\d+ GB RAM[.:].*?) ((?:Only )?\d+ GB free on the shader cache drive.*)$/.exec(source)
  if (memory) return backendText(memory[1]) + ' ' + backendText(memory[2])
  for (const { key, pattern } of backendFormats) {
    if (lookup(key) === key) continue
    const match = pattern.exec(source)
    if (match) return t(key, ...match.slice(1).map(lookup))
  }
  return source
}
