import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import address from '../core/contract/fixtures/address.js'
import certificate from '../core/contract/fixtures/certificate.js'
import claimed from '../core/contract/fixtures/claimed.js'
import coursework from '../core/contract/fixtures/coursework.js'
import progress from '../core/contract/fixtures/progress.js'
import type { Address, Certificate, Coursework, Lesson, Progress } from '../core/contract/types.js'
import { useCertificate } from './useCertificate.js'
import { useGrade, useGradeClaim } from './useGrade.js'
import { usePlayer } from './usePlayer.js'
import { useSyllabus } from './useSyllabus.js'

const run = <T>(make: () => T): T => effectScope().run(make)!
const settle = async () => {
  for (let i = 0; i < 3; i++) {
    await nextTick()
    await Promise.resolve()
  }
}

describe('useSyllabus', () => {
  it('puts each quiz beside where the learner stands on it', () => {
    const state = run(() => useSyllabus(coursework as Coursework, progress as Progress))
    expect(state.rows.value.map((r) => r.kind)).toEqual(['lesson', 'quiz'])
    const quiz = state.rows.value[1]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    expect(quiz.state).toBe('open')
    expect(quiz.canStart).toBe(false)
    expect(quiz.canResume).toBe(true)
    expect(state.status.value).toBe('in_progress')
    expect(state.passing.value).toBe(80)
    expect(state.showScore(quiz.progress!.best!)).toBe('50.0')
  })

  it('offers no attempt once claimed, and nothing before the progress is read', () => {
    const done = run(() => useSyllabus(coursework as Coursework, claimed as Progress))
    const quiz = done.rows.value[1]!
    expect(quiz.kind === 'quiz' && [quiz.state, quiz.canStart, quiz.canResume]).toEqual([
      'taken',
      false,
      false,
    ])
    const unread = run(() => useSyllabus(coursework as Coursework, undefined))
    const outline = unread.rows.value[1]!
    expect(
      outline.kind === 'quiz' && [outline.state, outline.canStart, outline.progress, outline.attemptsLeft],
    ).toEqual(['not_taken', false, null, null])
    expect([unread.grade.value, unread.status.value, unread.enrolled.value]).toEqual([null, null, null])
    expect(unread.next.value).toBeNull()
  })

  it('offers every quiz to a learner with no enrollment, who has not started', () => {
    const given = ref<Progress | null | undefined>(null)
    const state = run(() => useSyllabus(coursework as Coursework, given))
    const quiz = state.rows.value[1]!
    expect(
      quiz.kind === 'quiz' && [quiz.state, quiz.canStart, quiz.canResume, quiz.progress, quiz.attemptsLeft],
    ).toEqual(['not_taken', true, false, null, 3])
    expect([state.enrolled.value, state.status.value, state.grade.value]).toEqual([false, null, 0])
    expect(state.next.value?.key).toBe('welcome')
    expect(state.rows.value.some((r) => r.kind === 'lesson' && r.seen)).toBe(false)
    // Read once there is an enrollment, it is the enrollment's.
    given.value = progress as Progress
    expect([state.enrolled.value, state.status.value, state.grade.value]).toEqual([true, 'in_progress', 50])
    given.value = undefined
    expect(state.enrolled.value).toBeNull()
  })

  it('says how far along the course is: the enrollment’s steps, or none done of the version’s', () => {
    const sectioned: Coursework = {
      ...(coursework as Coursework),
      syllabus: [{ kind: 'section', key: 'start', title: 'Getting started' }, ...coursework.syllabus],
    }
    const at = (given: Progress | null | undefined) => {
      const state = run(() => useSyllabus(sectioned, given))
      return [state.done.value, state.steps.value, state.percent.value]
    }
    expect(at(progress as Progress)).toEqual([2, 2, 100])
    expect(at({ ...(progress as Progress), done: 1, steps: 3 })).toEqual([1, 3, 33])
    expect(at({ ...(progress as Progress), done: 2, steps: 3 })).toEqual([2, 3, 66])
    // A section is no step.
    expect(at(null)).toEqual([0, 2, 0])
    expect(at(undefined)).toEqual([0, 2, 0])
    expect(run(() => useSyllabus(null, null)).percent.value).toBe(0)
  })

  it('offers a quiz spent nothing more', () => {
    const spent: Progress = {
      ...(progress as Progress),
      quizzes: [{ ...progress.quizzes[0]!, attempts: 3, attempts_left: 0, open: null }],
    }
    const quiz = run(() => useSyllabus(coursework as Coursework, spent)).rows.value[1]!
    expect(quiz.kind === 'quiz' && [quiz.state, quiz.canStart]).toEqual(['spent', false])
  })
})

describe('a syllabus in sections', () => {
  const sectioned: Coursework = {
    ...(coursework as Coursework),
    syllabus: [
      { kind: 'lesson', key: 'hello', title: 'Hello', description: '', video: 'v', duration: 20 },
      { kind: 'section', key: 'start', title: 'Getting started' },
      ...(coursework as Coursework).syllabus,
      { kind: 'section', key: 'further', title: 'Going further' },
      { kind: 'lesson', key: 'reports', title: 'Reports', description: '', video: 'v', duration: 372 },
    ],
  }

  it('heads each part with its section, the steps before the first under none', () => {
    const state = run(() => useSyllabus(sectioned, progress as Progress))
    expect(state.rows.value.map((r) => r.kind)).toEqual([
      'lesson',
      'section',
      'lesson',
      'quiz',
      'section',
      'lesson',
    ])
    expect(state.groups.value.map((g) => [g.section?.title ?? null, g.steps.map((s) => s.key)])).toEqual([
      [null, ['hello']],
      ['Getting started', ['welcome', 'basics']],
      ['Going further', ['reports']],
    ])
    const plain = run(() => useSyllabus(coursework as Coursework, progress as Progress))
    expect(plain.groups.value.map((g) => [g.section, g.steps.length])).toEqual([[null, 2]])
    expect(run(() => useSyllabus(null, null)).groups.value).toEqual([])
  })

  it('says which lessons were seen and how long each lasts, in whole minutes', () => {
    const state = run(() => useSyllabus(sectioned, progress as Progress))
    const lessons = state.rows.value.flatMap((r) => (r.kind === 'lesson' ? [[r.key, r.seen, r.minutes]] : []))
    expect(lessons).toEqual([
      ['hello', false, 1],
      ['welcome', true, null],
      ['reports', false, 6],
    ])
    const unread = run(() => useSyllabus(sectioned, undefined))
    expect(unread.rows.value.some((r) => r.kind === 'lesson' && r.seen)).toBe(false)
  })

  it('says which steps are done: a lesson seen, a quiz with an attempt submitted', () => {
    const at = (given: Progress | null | undefined) =>
      run(() => useSyllabus(sectioned, given))
        .groups.value.flatMap((group) => group.steps)
        .flatMap((step) => (step.done ? [step.key] : []))
    // The quiz is done while another attempt of it is open.
    expect(at(progress as Progress)).toEqual(['welcome', 'basics'])
    // An attempt open, and none submitted.
    const begun = { ...progress.quizzes[0]!, attempts: 0, best: null }
    expect(at({ ...(progress as Progress), quizzes: [begun] })).toEqual(['welcome'])
    expect(at(null)).toEqual([])
    expect(at(undefined)).toEqual([])
  })

  it('goes on at the first lesson not seen, or the quiz not submitted or left open', () => {
    const at = (given: Progress | null | undefined) =>
      run(() => useSyllabus(sectioned, given)).next.value?.key ?? null
    expect(at(progress as Progress)).toBe('hello')
    expect(at({ ...(progress as Progress), seen: ['hello', 'welcome'] })).toBe('basics')
    expect(at({ ...(claimed as Progress), seen: ['hello', 'welcome'] })).toBe('reports')
    expect(at({ ...(claimed as Progress), seen: ['hello', 'welcome', 'reports'] })).toBeNull()
    expect(at(undefined)).toBeNull()
    // With no enrollment, at the first step.
    expect(at(null)).toBe('hello')
    const quizzed = (
      quiz: Partial<Progress['quizzes'][number]>,
      status: Progress['status'] = 'in_progress',
    ) =>
      at({
        ...(progress as Progress),
        seen: ['hello', 'welcome'],
        quizzes: [{ ...progress.quizzes[0]!, ...quiz }],
        status,
      })
    // Never submitted, whether or not an attempt is open.
    expect(quizzed({ attempts: 0, attempts_left: 3, best: null, open: null })).toBe('basics')
    expect(quizzed({ attempts: 0, attempts_left: 3, best: null })).toBe('basics')
    // Submitted with attempts left, it is not gone back to, though it can be started.
    expect(quizzed({ open: null })).toBe('reports')
    expect(quizzed({ open: null }, 'claimable')).toBe('reports')
    // An attempt left open is gone back to only while the course takes it.
    expect(quizzed({})).toBe('basics')
    expect(quizzed({}, 'claimable')).toBe('basics')
    expect(quizzed({}, 'claimed')).toBe('reports')
    expect(quizzed({}, 'failed')).toBe('reports')
    // Nor is one no attempt of can be started.
    expect(quizzed({ attempts: 0, attempts_left: 3, best: null, open: null }, 'failed')).toBe('reports')
  })
})

describe('usePlayer', () => {
  const lesson = coursework.syllabus[0] as Lesson

  it('plays at the address the application gives, and asks again once it expired', async () => {
    const asked: string[] = []
    let now = Date.parse('2026-12-01T09:00:00Z')
    const player = run(() =>
      usePlayer(lesson, {
        address: async (key) => {
          asked.push(key)
          return address as Address
        },
        now: () => now,
      }),
    )
    expect(player.state.value).toBe('loading')
    await nextTick()
    await Promise.resolve()
    expect(player.state.value).toBe('ready')
    expect(player.src.value).toBe(address.url)
    now = Date.parse('2026-12-01T09:20:00Z')
    await player.onError()
    expect(asked).toEqual(['welcome', 'welcome'])
    expect(player.state.value).toBe('ready')
    player.onPlayable()
    await player.onError()
    expect(asked).toEqual(['welcome', 'welcome', 'welcome'])
    expect(player.state.value).toBe('ready')
  })

  it('asks an expired address again once, not on every error, while the video never plays', async () => {
    const asked: string[] = []
    const player = run(() =>
      usePlayer(lesson, {
        address: async (key) => {
          asked.push(key)
          return address as Address
        },
        now: () => Date.parse('2027-01-01T00:00:00Z'),
      }),
    )
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('ready')
    await player.onError()
    expect(player.state.value).toBe('failed')
    expect(asked).toHaveLength(3)
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('ready')
  })

  it('fails on an address still valid, and on an application that fails', async () => {
    const player = run(() =>
      usePlayer(lesson, {
        address: async () => address as Address,
        now: () => Date.parse('2026-12-01T09:00:00Z'),
      }),
    )
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('failed')
    expect(player.src.value).toBeNull()
    const broken = run(() => usePlayer(lesson, { address: () => Promise.reject(new Error('down')) }))
    await broken.load()
    expect(broken.state.value).toBe('failed')
  })

  it('drops an address answered for a lesson no longer shown', async () => {
    const shown = ref<Lesson | null>(lesson)
    let answer!: (a: Address) => void
    const player = run(() =>
      usePlayer(shown, { address: () => new Promise((resolve) => (answer = resolve)) }),
    )
    shown.value = null
    await nextTick()
    answer(address as Address)
    await Promise.resolve()
    expect(player.state.value).toBe('idle')
    expect(player.src.value).toBeNull()
  })

  it('takes a lesson’s key alone, and asks for the address by key', async () => {
    const asked: string[] = []
    const shown = ref<string | null>('welcome')
    const player = run(() =>
      usePlayer(shown, {
        address: async (key) => {
          asked.push(key)
          return { ...(address as Address), url: `https://videos.example/${key}` }
        },
      }),
    )
    await settle()
    expect(asked).toEqual(['welcome'])
    expect([player.src.value, player.playing.value]).toEqual(['https://videos.example/welcome', 'welcome'])
    shown.value = null
    await settle()
    expect([player.state.value, player.src.value, player.playing.value]).toEqual(['idle', null, null])
  })

  it('keeps the address it plays while the next lesson’s is asked for, and swaps when it is answered', async () => {
    const answers: Record<string, (a: Address) => void> = {}
    const shown = ref('welcome')
    const player = run(() =>
      usePlayer(shown, { address: (key) => new Promise((resolve) => (answers[key] = resolve)) }),
    )
    expect([player.state.value, player.refreshing.value, player.src.value]).toEqual(['loading', false, null])
    answers.welcome!({ ...(address as Address), url: 'a' })
    await settle()
    expect([player.state.value, player.refreshing.value, player.src.value]).toEqual(['ready', false, 'a'])
    shown.value = 'orders'
    await settle()
    // Still the first lesson's video, and said so.
    expect([player.state.value, player.refreshing.value, player.src.value]).toEqual(['ready', true, 'a'])
    expect(player.playing.value).toBe('welcome')
    // An error of the video on its way out is not this lesson's.
    await player.onError()
    expect(player.state.value).toBe('ready')
    answers.orders!({ ...(address as Address), url: 'b' })
    await settle()
    expect([player.state.value, player.refreshing.value, player.src.value]).toEqual(['ready', false, 'b'])
    expect(player.playing.value).toBe('orders')
  })

  it('keeps an expired address while it is asked again', async () => {
    let answer!: (a: Address) => void
    let calls = 0
    const player = run(() =>
      usePlayer('welcome', {
        address: () =>
          ++calls === 1 ? Promise.resolve(address as Address) : new Promise((resolve) => (answer = resolve)),
        now: () => Date.parse('2027-01-01T00:00:00Z'),
      }),
    )
    await settle()
    const renewing = player.onError()
    expect([player.state.value, player.refreshing.value, player.src.value]).toEqual([
      'ready',
      true,
      address.url,
    ])
    answer({ url: 'renewed', expires_at: '2027-01-01T00:15:00Z' })
    await renewing
    expect([player.refreshing.value, player.src.value]).toEqual([false, 'renewed'])
  })

  it('never plays one lesson’s address as another’s once the other’s could not be had', async () => {
    const shown = ref('welcome')
    const player = run(() =>
      usePlayer(shown, {
        address: (key) =>
          key === 'welcome' ? Promise.resolve(address as Address) : Promise.reject(new Error('down')),
      }),
    )
    await settle()
    expect(player.src.value).toBe(address.url)
    shown.value = 'orders'
    await settle()
    expect([player.state.value, player.refreshing.value, player.src.value, player.playing.value]).toEqual([
      'failed',
      false,
      null,
      null,
    ])
  })
})

describe('useGrade', () => {
  const claimable: Progress = { ...(progress as Progress), grade: 83.3, status: 'claimable' }

  it('reads the grade, the status and the grade that certifies from what it is given', () => {
    const given = ref<Progress | null | undefined>(undefined)
    const passing = ref<number | undefined>(undefined)
    const grade = run(() => useGrade(given, { passing }))
    expect([grade.grade.value, grade.status.value, grade.passing.value]).toEqual([null, null, 80])
    given.value = progress as Progress
    passing.value = 90
    expect([grade.grade.value, grade.status.value, grade.passing.value]).toEqual([50, 'in_progress', 90])
    given.value = claimed as Progress
    expect([grade.grade.value, grade.status.value]).toEqual([83.3, 'claimed'])
    expect(grade.showGrade(grade.grade.value!)).toBe('83.3')
  })

  it('checks the name the application’s form holds as the crate checks it, and holds none', () => {
    const holder = ref<string | null>(null)
    const grade = run(() => useGrade(claimable, { holder }))
    expect(grade.holderInvalid.value).toMatchObject({ part: 'holder', code: 'empty' })
    expect(grade.canClaim.value).toBe(false)
    holder.value = ' Ana Pérez '
    expect(grade.holderInvalid.value).toBeNull()
    expect(grade.canClaim.value).toBe(true)
    holder.value = 'x'.repeat(256)
    expect(grade.holderInvalid.value?.code).toBe('too_long')
    holder.value = 'Ana\0'
    expect(grade.holderInvalid.value?.code).toBe('character')
    expect(grade).not.toHaveProperty('holder')
    expect(grade).not.toHaveProperty('claim')
  })

  it('offers no claim of what does not certify, whatever the name', () => {
    const grade = run(() => useGrade(progress as Progress, { holder: 'Ana' }))
    expect([grade.holderInvalid.value, grade.canClaim.value]).toEqual([null, false])
  })
})

describe('useGradeClaim', () => {
  const claimable: Progress = { ...(progress as Progress), grade: 83.3, status: 'claimable' }

  it('claims the certificate in the name confirmed, trimmed, and freezes the grade', async () => {
    const names: string[] = []
    const grade = run(() =>
      useGradeClaim(claimable, {
        holder: 'Ana',
        claim: async (holder) => {
          names.push(holder)
          return certificate as Certificate
        },
      }),
    )
    expect(grade.canClaim.value).toBe(true)
    expect(grade.showGrade(grade.grade.value!)).toBe('83.3')
    grade.holder.value = '  Ana Pérez '
    const claimed = await grade.claim()
    expect(names).toEqual(['Ana Pérez'])
    expect(claimed?.number).toBe('7KQ-2M9-XA0')
    expect(grade.status.value).toBe('claimed')
    expect(grade.grade.value).toBe(83.3)
  })

  it('refuses a name the certificate cannot print, without asking the application', async () => {
    let asked = 0
    const grade = run(() =>
      useGradeClaim(claimable, {
        claim: async () => {
          asked++
          return certificate as Certificate
        },
      }),
    )
    expect(grade.holderInvalid.value?.code).toBe('empty')
    expect(grade.canClaim.value).toBe(false)
    await grade.claim()
    grade.holder.value = 'x'.repeat(256)
    expect(grade.holderInvalid.value?.code).toBe('too_long')
    await grade.claim()
    expect(asked).toBe(0)
    expect(grade.refusal.value).toMatchObject({ part: 'holder', code: 'too_long' })
  })

  it('claims nothing that does not certify', async () => {
    let asked = 0
    const failed = run(() =>
      useGradeClaim(
        { ...(progress as Progress), status: 'failed' },
        {
          holder: 'Ana',
          passing: 90,
          claim: async () => {
            asked++
            return certificate as Certificate
          },
        },
      ),
    )
    await failed.claim()
    expect(asked).toBe(0)
    expect(failed.passing.value).toBe(90)
    expect(failed.canClaim.value).toBe(false)
  })
})

describe('useCertificate', () => {
  it('reads its validity on the day, and lists it or takes it off through the application', async () => {
    const asked: boolean[] = []
    const given = ref(certificate as Certificate)
    const state = run(() =>
      useCertificate(given, {
        today: '2029-12-05',
        list: async (c, listed) => {
          asked.push(listed)
          given.value = { ...c, listed_at: listed ? '2026-12-06T00:00:00Z' : null }
        },
      }),
    )
    expect(state.validity.value).toBe('valid')
    expect(state.listed.value).toBe(true)
    expect(await state.setListed(true)).toBe(false)
    expect(asked).toEqual([])
    expect(await state.setListed(false)).toBe(true)
    expect(asked).toEqual([false])
    expect(state.listed.value).toBe(false)
    const later = run(() => useCertificate(certificate as Certificate, { today: '2029-12-06' }))
    expect(later.validity.value).toBe('expired')
    expect(later.canList.value).toBe(false)
  })

  it('shows what the holder asked for while the application is asked, then the certificate it is given', async () => {
    let answer!: () => void
    const state = run(() =>
      useCertificate(certificate as Certificate, {
        today: '2026-12-15',
        list: () => new Promise<void>((resolve) => (answer = resolve)),
      }),
    )
    const listing = state.setListed(false)
    expect([state.listed.value, state.busy.value]).toEqual([false, true])
    answer()
    expect(await listing).toBe(true)
    // Not given again: it is still the certificate the application read.
    expect(state.listed.value).toBe(true)
    expect(state.certificate.value).toBe(certificate)
  })

  it('says why the application refused to list it', async () => {
    const state = run(() =>
      useCertificate(certificate as Certificate, {
        today: '2026-12-15',
        list: () => Promise.reject({ part: 'certificate', code: 'revoked', reason: 'was revoked' }),
      }),
    )
    expect(await state.setListed(false)).toBe(false)
    expect(state.refusal.value?.code).toBe('revoked')
    expect(state.listed.value).toBe(true)
  })

  it('never lists a revoked certificate', async () => {
    let asked = 0
    const revoked = {
      ...(certificate as Certificate),
      revoked_at: '2027-01-01T00:00:00Z',
      revocation: 'Copied',
    }
    const state = run(() =>
      useCertificate(revoked, {
        today: '2027-01-02',
        list: async () => {
          asked++
        },
      }),
    )
    expect(state.validity.value).toBe('revoked')
    expect(state.canList.value).toBe(false)
    await state.setListed(false)
    expect(asked).toBe(0)
  })
})
