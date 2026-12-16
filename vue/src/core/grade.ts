// The grade, worked out as the crate works it out (`magic_certifications::grading`):
// a quiz's is the best of its attempts, the final one the plain average of
// the quizzes — a quiz never taken counting as 0 — compared with the grade
// that certifies unrounded, and shown with one decimal.

import type { Score, Status } from './contract/types.js'

/** How far a grade may sit below the grade that certifies and still reach it, as the crate allows. */
const TOLERANCE = 1e-9

/** Where an enrollment stands on one quiz: the best of its submitted attempts, and how many it may still submit. */
export interface QuizStanding {
  best: Score | null
  attempts_left: number
}

/** A score from 0 to 100: right over asked, unrounded; 0 when none was asked. */
export function percent(score: Score): number {
  return score.asked === 0 ? 0 : (100 * Math.min(score.correct, score.asked)) / score.asked
}

/** The best of `scores`, the grade of a quiz: the first of the highest; null when there is none. */
export function bestOf(scores: readonly Score[]): Score | null {
  return scores.reduce<Score | null>((best, s) => (best && percent(best) >= percent(s) ? best : s), null)
}

function average(percents: number[]): number {
  if (percents.length === 0) return 0
  const value = percents.reduce((sum, p) => sum + p, 0) / percents.length
  return Math.min(100, Math.max(0, value))
}

/** The final grade, unrounded: the plain average of the quizzes' best, a quiz never taken counting as 0. */
export function finalGrade(bests: readonly (Score | null)[]): number {
  return average(bests.map((b) => (b ? percent(b) : 0)))
}

/** The highest final grade still reachable: 100 for a quiz with an attempt left, its best otherwise. */
export function reachableGrade(quizzes: readonly QuizStanding[]): number {
  return average(quizzes.map((q) => (q.attempts_left > 0 ? 100 : q.best ? percent(q.best) : 0)))
}

/** A grade as it is shown: rounded to one decimal, halves up. 79.96 is 80.0. */
export function shownGrade(grade: number): number {
  return Math.round(grade * 10) / 10
}

/** Whether a grade, unrounded, is at or above `passing`: 79.96 does not reach 80. */
export function reaches(grade: number, passing: number): boolean {
  return grade + TOLERANCE >= passing
}

/** Where an enrollment on `quizzes`, certified at `passing`, stands — as the crate's `grading::status`. */
export function statusOf(quizzes: readonly QuizStanding[], passing: number, claimed: boolean): Status {
  if (claimed) return 'claimed'
  if (reaches(finalGrade(quizzes.map((q) => q.best)), passing)) return 'claimable'
  if (!reaches(reachableGrade(quizzes), passing)) return 'failed'
  return 'in_progress'
}

/** Whether an attempt can be started on a quiz: an attempt left, and none open. */
export function canStart(quiz: { attempts_left: number; open: number | null }, status: Status): boolean {
  return (status === 'in_progress' || status === 'claimable') && quiz.attempts_left > 0 && quiz.open == null
}
