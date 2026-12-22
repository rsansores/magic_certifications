// The grade of an enrollment as a whole, and whether its certificate can be
// claimed: once the final grade reaches the grade that certifies, the
// learner confirms the name the certificate prints and claims it, which
// freezes the grade. Failed, the lessons stay open and nothing else can be
// done.
//
// `useGrade` works it out from what it is given, and holds nothing: the
// application keeps the name in its own form and claims through its own
// call. `useGradeClaim` is the same with the name and the claim kept here,
// for an application with neither — what the `GradeClaim` view draws.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Certificate, Invalid, Progress } from '../core/contract/types.js'
import { DEFAULT_SETTINGS, LONGEST_HOLDER } from '../core/contract/limits.js'
import { holderRefusal } from '../core/certificate.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface GradeOptions extends Speech {
  /** The grade that certifies: the version's `settings.passing_grade`; 80 when none. */
  passing?: MaybeRefOrGetter<number | undefined>
  /** The name the certificate would print, as the application's form holds it now. */
  holder?: MaybeRefOrGetter<string | null | undefined>
}

const REASONS: Partial<Record<Invalid['code'], string>> = {
  empty: 'is empty',
  too_long: `is longer than ${LONGEST_HOLDER} characters`,
  character: 'holds the character U+0000',
}

export function useGrade(
  progress: MaybeRefOrGetter<Progress | null | undefined>,
  options: GradeOptions = {},
) {
  const said = useSpeech(options)
  const status = computed(() => toValue(progress)?.status ?? null)
  /** The final grade, with one decimal as the crate gives it; none without a progress. */
  const grade = computed(() => toValue(progress)?.grade ?? null)
  const passing = computed(() => toValue(options.passing) ?? DEFAULT_SETTINGS.passing_grade)
  /** Why the name cannot be printed, as the crate checks it at `holder`, before it is sent; null when it can be. */
  const holderInvalid = computed<Invalid | null>(() => {
    const refusal = holderRefusal(toValue(options.holder) ?? '')
    return refusal && { ...refusal, reason: REASONS[refusal.code] ?? '' }
  })
  /** Whether the certificate can be claimed in the name given: the grade certifies, and the name can be printed. */
  const canClaim = computed(() => status.value === 'claimable' && holderInvalid.value == null)
  return { status, grade, passing, holderInvalid, canClaim, ...said }
}

export type Grade = ReturnType<typeof useGrade>

export interface GradeClaimOptions extends Speech {
  /** The grade that certifies: the version's `settings.passing_grade`; 80 when none. */
  passing?: MaybeRefOrGetter<number | undefined>
  /** The name the certificate would print, as the application knows it, which the learner confirms or corrects. */
  holder?: MaybeRefOrGetter<string | undefined>
  /** Claims the certificate in the name confirmed: the application's handler over the crate's `certificates::claim`. */
  claim: (holder: string) => Promise<Certificate>
}

/** `useGrade`, with the name the learner confirms and the claim kept here. */
export function useGradeClaim(
  progress: MaybeRefOrGetter<Progress | null | undefined>,
  options: GradeClaimOptions,
) {
  const { busy, refusal, failed, run } = useWork()
  const holder = ref(toValue(options.holder) ?? '')
  watch(
    () => toValue(options.holder),
    (name) => {
      if (name != null) holder.value = name
    },
  )
  /** The certificate claimed here, until the application's progress says it is. */
  const certificate = ref<Certificate | null>(null)
  const derived = useGrade(progress, { ...options, holder })

  const status = computed(() => (certificate.value ? 'claimed' : derived.status.value))
  /** The final grade — or the one the certificate was claimed with. */
  const grade = computed(() => certificate.value?.grade ?? derived.grade.value)
  const canClaim = computed(() => status.value === 'claimable' && derived.canClaim.value && !busy.value)

  /** Claims the certificate; refused, without asking the application, while the name cannot be printed. */
  async function claim(): Promise<Certificate | undefined> {
    if (status.value !== 'claimable') return undefined
    if (derived.holderInvalid.value) {
      refusal.value = derived.holderInvalid.value
      return undefined
    }
    const name = holder.value.trim()
    const claimed = await run(() => options.claim(name))
    if (claimed) certificate.value = claimed
    return claimed
  }

  return { ...derived, status, grade, holder, canClaim, certificate, busy, refusal, failed, claim }
}

export type GradeClaim = ReturnType<typeof useGradeClaim>
