// How much of an application's features a version's videos cover, worked
// out as the crate works it out (`magic_certifications::Coverage::of`): a
// feature is covered when a lesson covers it, stale or not; a lesson is
// stale when a feature it covers changed fingerprint, or left the list.

import type { Coverage, Covered, Feature, LessonFeatures, LinkedFeature, Stale } from './contract/types.js'

/** The coverage of `features`, the application's list, by `lessons`, those of
 * a version in the order of its syllabus. A key the list holds twice counts
 * once, as it is first; a list with none has no share. */
export function coverageOf(lessons: readonly LessonFeatures[], features: readonly Feature[]): Coverage {
  const listed = new Map<string, Feature>()
  for (const feature of features) if (!listed.has(feature.key)) listed.set(feature.key, feature)
  const covering = new Map<string, string[]>()
  const stale: Stale[] = []
  for (const lesson of lessons) {
    const changed: Feature[] = []
    const gone: string[] = []
    for (const link of lesson.features) {
      const feature = listed.get(link.feature)
      if (!feature) {
        gone.push(link.feature)
        continue
      }
      const covers = covering.get(feature.key) ?? []
      if (covers.at(-1) !== lesson.lesson) covers.push(lesson.lesson)
      covering.set(feature.key, covers)
      if (feature.fingerprint !== link.fingerprint) changed.push(feature)
    }
    if (changed.length > 0 || gone.length > 0)
      stale.push({ lesson: lesson.lesson, title: lesson.title, changed, gone })
  }
  const covered: Covered[] = []
  const uncovered: Feature[] = []
  for (const feature of listed.values()) {
    const by = covering.get(feature.key)
    if (by) covered.push({ key: feature.key, title: feature.title, lessons: by })
    else uncovered.push(feature)
  }
  const share = listed.size === 0 ? null : Math.round((1000 * covered.length) / listed.size) / 10
  return { covered, uncovered, share, stale }
}

/**
 * Each feature `lesson` covers, in the lesson's order, as it is now by
 * `features`, the application's list — as the crate's
 * `LessonFeatures::situations`: `unchanged` while its fingerprint is the one
 * the link kept, `changed` otherwise, both under the title the list gives it;
 * `gone` once the list no longer has it, under the title the link kept, empty
 * when it kept none. A key the list holds twice is read as it is first.
 */
export function linkedOf(lesson: LessonFeatures, features: readonly Feature[]): LinkedFeature[] {
  const listed = new Map<string, Feature>()
  for (const feature of features) if (!listed.has(feature.key)) listed.set(feature.key, feature)
  return lesson.features.map((link): LinkedFeature => {
    const feature = listed.get(link.feature)
    if (!feature) return { feature: link.feature, title: link.title, situation: 'gone' }
    const situation = feature.fingerprint === link.fingerprint ? 'unchanged' : 'changed'
    return { feature: link.feature, title: feature.title, situation }
  })
}
