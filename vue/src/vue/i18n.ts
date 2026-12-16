// The package's words in Vue. When the application uses vue-i18n, they
// follow its locale with no wiring: the global `$i18n.locale` is read, so
// vue-i18n is not a dependency. An application can pin a `locale` and
// reword any message through `messages`.

import { computed, getCurrentInstance, toValue, type MaybeRefOrGetter } from 'vue'
import {
  formatDay,
  formatGrade,
  normalizeLocale,
  translator,
  type Messages,
  type Translate,
} from '../core/i18n.js'
import { percent } from '../core/grade.js'
import type { Score } from '../core/contract/types.js'

/** How an application says things: its locale and its words. */
export interface Speech {
  locale?: MaybeRefOrGetter<string | undefined>
  messages?: MaybeRefOrGetter<Messages | undefined>
}

export function useSpeech(speech: Speech = {}) {
  const instance = getCurrentInstance()
  // vue-i18n (any mode) exposes the global composer as `$i18n`, with a
  // `locale` that is a ref or a string.
  const hostI18n = instance?.appContext.config.globalProperties.$i18n as { locale?: unknown } | undefined
  const hostLocale = () => {
    const l = hostI18n?.locale as { value?: unknown } | string | undefined
    return typeof l === 'string' ? l : typeof l?.value === 'string' ? l.value : undefined
  }
  const locale = computed(() => normalizeLocale(toValue(speech.locale) ?? hostLocale()))
  const translate = computed(() => translator(locale.value, toValue(speech.messages)))
  const t: Translate = (key, params) => translate.value(key, params)
  /** A grade with one decimal, the locale's way. */
  const showGrade = (value: number) => formatGrade(value, locale.value)
  /** A score as a grade from 0 to 100. */
  const showScore = (value: Score) => showGrade(percent(value))
  /** A day, the locale's way. */
  const showDay = (value: string) => formatDay(value, locale.value)
  return { t, locale, showGrade, showScore, showDay }
}

export type Said = ReturnType<typeof useSpeech>
