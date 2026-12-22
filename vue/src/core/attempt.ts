// A quiz attempt as its learner answers it: the choices chosen for each
// question it asks, kept as the crate reads them (`Answer`), until it is
// submitted.

import type { Answer, AskedQuestion, Attempt, Marked } from './contract/types.js'

/** An answer for each question `attempt` asks, none chosen. */
export function blankAnswers(attempt: Attempt): Answer[] {
  return attempt.questions.map((q) => ({ question: q.key, choices: [] }))
}

/**
 * The answers `attempt` is continued from, one for each question it asks, in
 * its order: what was saved on it while it is open (`Attempt.saved`), what
 * was chosen once it is submitted (its outcome), and none chosen otherwise.
 * A choice the question does not offer is left out.
 */
export function savedAnswers(attempt: Attempt): Answer[] {
  const kept: readonly Answer[] = attempt.outcome?.answers ?? attempt.saved
  return attempt.questions.map((q) => {
    const chosen = kept.find((a) => a.question === q.key)?.choices ?? []
    return { question: q.key, choices: q.choices.map((c) => c.key).filter((key) => chosen.includes(key)) }
  })
}

/** `answers` with `choice` chosen for `question`: the only one of a single-choice
 * question; added or taken off for a multiple-choice one. */
export function choose(answers: readonly Answer[], question: AskedQuestion, choice: string): Answer[] {
  if (!question.choices.some((c) => c.key === choice)) return [...answers]
  const toggled = (chosen: string[]) =>
    question.multiple
      ? chosen.includes(choice)
        ? chosen.filter((c) => c !== choice)
        : question.choices.map((c) => c.key).filter((c) => c === choice || chosen.includes(c))
      : [choice]
  const found = answers.some((a) => a.question === question.key)
  return found
    ? answers.map((a) => (a.question === question.key ? { ...a, choices: toggled(a.choices) } : a))
    : [...answers, { question: question.key, choices: toggled([]) }]
}

/** Whether `choice` is chosen for `question` in `answers`. */
export function isChosen(answers: readonly Answer[], question: string, choice: string): boolean {
  return answers.some((a) => a.question === question && a.choices.includes(choice))
}

/** How many questions `attempt` asks that `answers` leave without a choice: each counts as wrong. */
export function unansweredOf(attempt: Attempt, answers: readonly Answer[]): number {
  return attempt.questions.filter((q) => !answers.some((a) => a.question === q.key && a.choices.length > 0))
    .length
}

/** How a submitted attempt marked `question`; null while it is open. */
export function markOf(attempt: Attempt, question: string): Marked | null {
  return attempt.outcome?.answers.find((m) => m.question === question) ?? null
}
