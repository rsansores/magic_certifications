// A quiz taken with nothing recorded, as the crate takes it (`Quiz::draw`,
// `Quiz::grade`), and a version as its learner reads it (`Coursework`): what
// an editor's preview of a draft is made of, with no enrollment and no
// attempt.

import type {
  Answer,
  AskedQuestion,
  Coursework,
  Invalid,
  InvalidCode,
  Marked,
  Outcome,
  Question,
  Quiz,
  Version,
} from './contract/types.js'

/** A question as an attempt asks it: its choices, and not which are correct. */
function askedOf(question: Question): AskedQuestion {
  return {
    key: question.key,
    text: question.text,
    multiple: question.multiple,
    choices: question.choices.map((choice) => ({ key: choice.key, text: choice.text })),
  }
}

/**
 * The questions an attempt of `quiz` would ask, drawn as the crate draws
 * them: as many as the quiz draws, or as its pool holds when that is fewer,
 * in the order drawn. `random(bound)` answers a whole number from 0 to
 * below `bound`, as the crate's `Random` does; the same numbers draw the
 * same questions on both sides.
 */
export function drawQuestions(quiz: Quiz, random: (bound: number) => number): AskedQuestion[] {
  const pool = [...quiz.questions]
  const draws = Math.min(Math.max(0, Math.floor(quiz.draws)), pool.length)
  for (let i = 0; i < draws; i++) {
    const n = pool.length - i
    const j = i + (Math.abs(Math.floor(random(n))) % n)
    const picked = pool[j] as Question
    pool[j] = pool[i] as Question
    pool[i] = picked
  }
  return pool.slice(0, draws).map(askedOf)
}

function refuse(part: string, code: InvalidCode, reason: string): never {
  throw { part, code, reason } satisfies Invalid
}

/** Refuses an answer to what was not asked, or of what is not offered, as the crate's `Attempt::check`. */
function checkAnswers(asked: readonly Question[], answers: readonly Answer[]): void {
  if (answers.length > asked.length)
    refuse('answers', 'too_many', `holds ${answers.length}, and the attempt asked ${asked.length}`)
  const answered = new Set<string>()
  answers.forEach((answer, i) => {
    const at = `answers[${i}]`
    const question = asked.find((q) => q.key === answer.question)
    if (!question || answered.has(answer.question))
      return refuse(`${at}.question`, 'not_asked', 'was not asked by the attempt, or is answered twice')
    answered.add(answer.question)
    const chosen = new Set<string>()
    answer.choices.forEach((key, k) => {
      if (!question.choices.some((c) => c.key === key) || chosen.has(key))
        refuse(`${at}.choices[${k}]`, 'no_choice', 'is not a choice of the question, or is chosen twice')
      chosen.add(key)
    })
    if (answer.choices.length > 1 && !question.multiple)
      refuse(`${at}.choices`, 'single_choice', 'holds more than one choice of a single-choice question')
  })
}

/**
 * How `answers` to the questions of the keys `drawn`, in their order, go,
 * graded as the crate grades an attempt that drew them: right is exactly
 * the correct choices, and a question left unanswered is wrong. A key the
 * pool does not hold asks nothing.
 *
 * It throws the crate's refusal (`{ part, code, reason }`, which
 * `refusalOf` reads) for the first answer that is not one to those
 * questions: more answers than questions (`answers`, `too_many`); a
 * question not drawn, or answered twice (`answers[i].question`,
 * `not_asked`); a choice not offered, or chosen twice
 * (`answers[i].choices[k]`, `no_choice`); more than one choice of a
 * single-choice question (`answers[i].choices`, `single_choice`).
 */
export function gradeAnswers(quiz: Quiz, drawn: readonly string[], answers: readonly Answer[]): Outcome {
  const pool = new Map(quiz.questions.map((q) => [q.key, q]))
  // A key the pool does not hold asks nothing, nor one given again.
  const asked = [...new Set(drawn)].flatMap((key) => pool.get(key) ?? [])
  checkAnswers(asked, answers)
  const marked = asked.map((question): Marked => {
    const choices = answers.find((a) => a.question === question.key)?.choices ?? []
    const chosen = new Set(choices)
    const correct = question.choices.filter((c) => c.correct).map((c) => c.key)
    const right = chosen.size === new Set(correct).size && correct.every((key) => chosen.has(key))
    return { question: question.key, choices: [...choices], right }
  })
  return { score: { correct: marked.filter((m) => m.right).length, asked: marked.length }, answers: marked }
}

/** `version` as its learner reads it: its quizzes without their questions, as the crate's `Coursework`. */
export function courseworkOf(version: Version): Coursework {
  const { title, summary, settings, syllabus } = version.content
  return {
    course: version.course,
    version: version.number,
    title,
    summary,
    settings: { ...settings },
    syllabus: syllabus.map((item) =>
      item.kind === 'quiz'
        ? {
            kind: 'quiz',
            key: item.key,
            title: item.title,
            description: item.description,
            draws: item.draws,
          }
        : { ...item },
    ),
  }
}
