import { extraLocales, zhCNExtra } from './locales/extra'
import { zhCN } from './locales/zh-CN'
import { zhMain } from './locales/zh-main'
import { zhControls } from './locales/zh-controls'
import { zhBackend, zhBackendTemplates } from './locales/zh-backend'
import type { Language } from './types'

export const LAUNCHER_LANGUAGES: readonly [Language, string][] = [
  ['en', 'English'],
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
const ZH_CN_MERGED: Record<string, string> = { ...zhCN, ...zhCNExtra, ...zhControls, ...zhBackend, ...zhMain }

// Rust diagnostics arrive as rendered English strings. Only explicitly marked
// message parameters may be translated; filenames, paths and identifiers stay intact.
const backendRules = zhBackendTemplates.map(({ source, target, translateParameters }) => {
  const parameters: number[] = []
  let cursor = 0
  let pattern = ''
  const escape = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  for (const match of source.matchAll(/\{(\d+)\}/g)) {
    pattern += escape(source.slice(cursor, match.index)) + '([\\s\\S]*?)'
    parameters.push(Number(match[1]))
    cursor = match.index! + match[0].length
  }
  pattern += escape(source.slice(cursor))
  return { regex: new RegExp(`^${pattern}$`), target, parameters, translateParameters, specificity: source.replace(/\{\d+\}/g, '').length }
}).filter(rule => rule.specificity > 0).sort((a, b) => b.specificity - a.specificity)

function chinese(source: string, depth = 0): string {
  if (Object.hasOwn(ZH_CN_MERGED, source)) return ZH_CN_MERGED[source]
  if (depth >= 4) return source
  for (const rule of backendRules) {
    const match = rule.regex.exec(source)
    if (!match) continue
    const parameters = new Map<number, string>()
    rule.parameters.forEach((index, position) => {
      const value = match[position + 1]
      parameters.set(index, rule.translateParameters?.includes(index) ? chinese(value, depth + 1) : value)
    })
    return rule.target.replace(/\{(\d+)\}/g, (token, index) => parameters.get(Number(index)) ?? token)
  }
  return source
}

let language: Language = 'en'

export function setLanguage(value: unknown): Language {
  language = typeof value === 'string' && SUPPORTED.has(value) ? (value as Language) : 'en'
  document.documentElement.lang = language
  return language
}

export function getLanguage(): Language {
  return language
}

function lookup(source: string): string {
  if (language === 'en') return source
  if (language === 'zh-CN') {
    return chinese(source)
  }
  const table = extraLocales[language]
  return table && Object.hasOwn(table, source) ? table[source] : source
}

/** Translates `source` into the active launcher language, falling back to English. */
export function t(source: string, ...args: (string | number)[]): string {
  const text = lookup(source)
  return args.length ? text.replace(/\{(\d+)\}/g, (key, index) => String(args[Number(index)] ?? key)) : text
}
