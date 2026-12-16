// The grade of an enrollment as a whole, and the claim: once the final
// grade reaches the grade that certifies, the learner confirms the name the
// certificate prints and claims it, which freezes the grade. Failed, the
// lessons stay open and nothing else can be done.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Certificate, Invalid, Progress } from '../core/contract/types.js'
import { DEFAULT_SETTINGS, LONGEST_HOLDER } from '../core/contract/limits.js'
import { textRefusal } from '../core/check.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface GradeOptions extends Speech {
  /** The grade that certifies: the version's `settings.passing_grade`; 80 when none. */
  passing?: MaybeRefOrGetter<number | undefined>
  /** The name the certificate would print, as the application knows it, which the learner confirms or corrects. */
  holder?: MaybeRefOrGetter<string | undefined>
  /** Claims the certificate in the name confirmed: the application's handler over the crate's `certificates::claim`. */
  claim: (holder: string) => Promise<Certificate>
}

const REASONS: Partial<Record<Invalid['code'], string>> = {
  empty: 'is empty',
  too_long: `is longer than ${LONGEST_HOLDER} characters`,
  character: 'holds the character U+0000',
}

/** Why a name cannot be printed, as the crate checks it at `holder`; null when it can. */
function holderRefusal(name: string): Invalid | null {
  const refusal = textRefusal('holder', name, LONGEST_HOLDER, true)
  return refusal && { ...refusal, reason: REASONS[refusal.code] ?? '' }
}

export function useGrade(progress: MaybeRefOrGetter<Progress | null | undefined>, options: GradeOptions) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  const holder = ref(toValue(options.holder) ?? '')
  watch(
    () => toValue(options.holder),
    (name) => {
      if (name != null) holder.value = name
    },
  )
  const certificate = ref<Certificate | null>(null)

  const status = computed(() => (certificate.value ? 'claimed' : (toValue(progress)?.status ?? null)))
  /** The final grade, unrounded as the crate gives it — or the one the certificate was claimed with. */
  const grade = computed(() => certificate.value?.grade ?? toValue(progress)?.grade ?? null)
  const passing = computed(() => toValue(options.passing) ?? DEFAULT_SETTINGS.passing_grade)
  /** Why the name cannot be printed, before it is sent. */
  const holderInvalid = computed(() => holderRefusal(holder.value))
  const canClaim = computed(() => status.value === 'claimable' && holderInvalid.value == null && !busy.value)

  /** Claims the certificate; refused, without asking the application, while the name cannot be printed. */
  async function claim(): Promise<Certificate | undefined> {
    if (status.value !== 'claimable') return undefined
    if (holderInvalid.value) {
      refusal.value = holderInvalid.value
      return undefined
    }
    const name = holder.value.trim()
    const claimed = await run(() => options.claim(name))
    if (claimed) certificate.value = claimed
    return claimed
  }

  return {
    status,
    grade,
    passing,
    holder,
    holderInvalid,
    canClaim,
    certificate,
    busy,
    refusal,
    failed,
    claim,
    ...said,
  }
}

export type Grade = ReturnType<typeof useGrade>
