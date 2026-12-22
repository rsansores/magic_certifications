// How much of the application's features a version's videos cover: the
// features covered and by which lessons, those none covers, the share, and
// the lessons whose video may no longer show what the application does,
// each confirmed once someone watched it again — on a published version
// too, since a confirmation records a fact about the video, not a change
// to the course. The coverage is the one given: every function that writes
// calls the application, and resolves once it read the coverage — and the
// lessons, when it gives them — again.

import { computed, ref, toValue, type MaybeRefOrGetter } from 'vue'
import type { Coverage, Feature, LessonFeatures, LinkedFeature, Stale } from '../core/contract/types.js'
import { coverageOf, linkedOf } from '../core/coverage.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface CoverageOptions extends Speech {
  /** The version's lessons with the features each covers, as the crate's `coverage::lessons` answers them: what `linked` reads, and what the coverage is worked out from when none is given. */
  lessons?: MaybeRefOrGetter<readonly LessonFeatures[] | null | undefined>
  /** The application's list of features, as it is now. */
  features?: MaybeRefOrGetter<readonly Feature[] | null | undefined>
  /** Confirms that a lesson's video still shows what the application does: the application's handler over the crate's `coverage::confirm`. It resolves once the coverage was read again, as each function below does. */
  confirm?: (lesson: string) => Promise<unknown>
  /** Whether a lesson can be confirmed now, read each time: by default, whether `confirm` is given. */
  canConfirm?: MaybeRefOrGetter<boolean>
  /** Confirms one feature a lesson covers: the application's handler over the crate's `coverage::confirm_feature`. */
  confirmFeature?: (lesson: string, feature: string) => Promise<unknown>
  /** Links a lesson to a feature of the application's list: the application's handler over the crate's `coverage::link_feature`. */
  link?: (lesson: string, feature: string) => Promise<unknown>
  /** Unlinks a lesson from a feature it covers: the application's handler over the crate's `coverage::unlink_feature`. */
  unlink?: (lesson: string, feature: string) => Promise<unknown>
}

export function useCoverage(
  coverage: MaybeRefOrGetter<Coverage | null | undefined>,
  options: CoverageOptions = {},
) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  const lessons = computed(() => toValue(options.lessons) ?? null)
  const features = computed(() => toValue(options.features) ?? null)
  /** The coverage given; without one, worked out from the lessons and the features given, as the crate works it out. */
  const current = computed<Coverage | null>(
    () =>
      toValue(coverage) ??
      (lessons.value && features.value ? coverageOf(lessons.value, features.value) : null),
  )
  const covered = computed(() => current.value?.covered ?? [])
  const uncovered = computed(() => current.value?.uncovered ?? [])
  const stale = computed(() => current.value?.stale ?? [])
  /** The features covered over those listed, from 0 to 100; null when the application lists none. */
  const share = computed(() => current.value?.share ?? null)
  /** How many features the application lists. */
  const listed = computed(() => covered.value.length + uncovered.value.length)
  /** The lesson being written to, while it is: confirmed, linked or unlinked. */
  const confirming = ref<string | null>(null)
  /** Whether a lesson can be confirmed: never with no `confirm`. */
  const canConfirm = computed(
    () => options.confirm != null && (options.canConfirm === undefined || toValue(options.canConfirm)),
  )

  /** Why the lesson `key` is stale; undefined when it is not. */
  const staleOf = (key: string): Stale | undefined => stale.value.find((s) => s.lesson === key)

  /** Each feature the lesson `key` covers, as it is now — unchanged, changed or gone; none without the `lessons` and the `features`. */
  function linked(key: string): LinkedFeature[] {
    const lesson = lessons.value?.find((l) => l.lesson === key)
    return lesson && features.value ? linkedOf(lesson, features.value) : []
  }

  async function write(lesson: string, call: (() => Promise<unknown>) | undefined): Promise<boolean> {
    if (!call || busy.value) return false
    confirming.value = lesson
    const done = await run(async () => (await call(), true))
    confirming.value = null
    return done ?? false
  }

  /** Confirms the lesson `key`: its video still shows what the application does. Whether the application did. */
  const confirm = (key: string): Promise<boolean> =>
    write(key, canConfirm.value && staleOf(key) ? () => options.confirm!(key) : undefined)
  /** Confirms the feature `feature` of the lesson `key` alone. */
  const confirmFeature = (key: string, feature: string): Promise<boolean> =>
    write(key, options.confirmFeature && (() => options.confirmFeature!(key, feature)))
  /** Links the lesson `key` to the feature `feature`. */
  const link = (key: string, feature: string): Promise<boolean> =>
    write(key, options.link && (() => options.link!(key, feature)))
  /** Unlinks the lesson `key` from the feature `feature`. */
  const unlink = (key: string, feature: string): Promise<boolean> =>
    write(key, options.unlink && (() => options.unlink!(key, feature)))

  /** A share, the locale's way, with one decimal. */
  const showShare = (value: number) => said.showGrade(value)

  return {
    coverage: current,
    covered,
    uncovered,
    stale,
    share,
    listed,
    confirming,
    canConfirm,
    busy,
    refusal,
    failed,
    staleOf,
    linked,
    confirm,
    confirmFeature,
    link,
    unlink,
    showShare,
    ...said,
  }
}

export type CoverageState = ReturnType<typeof useCoverage>
