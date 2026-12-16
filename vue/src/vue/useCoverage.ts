// How much of the application's features a version's videos cover: the
// features covered and by which lessons, those none covers, the share, and
// the lessons whose video may no longer show what the application does,
// each confirmed once someone watched it again — on a published version
// too, since a confirmation records a fact about the video, not a change
// to the course.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Coverage, Stale } from '../core/contract/types.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface CoverageOptions extends Speech {
  /** Confirms that a lesson's video still shows what the application does: the application's handler over the crate's `coverage::confirm`, answering the version's coverage anew. */
  confirm?: (lesson: string) => Promise<Coverage>
  /** Whether a lesson can be confirmed now, read each time: by default, whether `confirm` is given. */
  canConfirm?: MaybeRefOrGetter<boolean>
}

export function useCoverage(
  coverage: MaybeRefOrGetter<Coverage | null | undefined>,
  options: CoverageOptions = {},
) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  /** The coverage as the application last answered it. */
  const current = ref<Coverage | null>(toValue(coverage) ?? null)
  watch(
    () => toValue(coverage),
    (given) => {
      current.value = given ?? null
    },
  )
  const covered = computed(() => current.value?.covered ?? [])
  const uncovered = computed(() => current.value?.uncovered ?? [])
  const stale = computed(() => current.value?.stale ?? [])
  /** The features covered over those listed, from 0 to 100; null when the application lists none. */
  const share = computed(() => current.value?.share ?? null)
  /** How many features the application lists. */
  const listed = computed(() => covered.value.length + uncovered.value.length)
  /** The lesson being confirmed, while it is. */
  const confirming = ref<string | null>(null)
  /** Whether a lesson can be confirmed: never with no `confirm`. */
  const canConfirm = computed(
    () => options.confirm != null && (options.canConfirm === undefined || toValue(options.canConfirm)),
  )

  /** Why the lesson `key` is stale; undefined when it is not. */
  const staleOf = (key: string): Stale | undefined => stale.value.find((s) => s.lesson === key)

  /** Confirms the lesson `key`: its video still shows what the application does. */
  async function confirm(key: string): Promise<void> {
    if (!options.confirm || !canConfirm.value || !staleOf(key)) return
    const call = options.confirm
    confirming.value = key
    const answered = await run(() => call(key))
    confirming.value = null
    if (answered) current.value = answered
  }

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
    confirm,
    showShare,
    ...said,
  }
}

export type CoverageState = ReturnType<typeof useCoverage>
