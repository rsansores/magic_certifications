// @vitest-environment happy-dom
import { createApp, createSSRApp, h, nextTick, ref, type Component } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { describe, expect, it, vi } from 'vitest'
import { readdirSync, readFileSync } from 'node:fs'
import address from '../core/contract/fixtures/address.js'
import attemptFixture from '../core/contract/fixtures/attempt.js'
import certificate from '../core/contract/fixtures/certificate.js'
import coursework from '../core/contract/fixtures/coursework.js'
import coverage from '../core/contract/fixtures/coverage.js'
import draft from '../core/contract/fixtures/draft.js'
import edits from '../core/contract/fixtures/edits.js'
import listed from '../core/contract/fixtures/listed.js'
import open from '../core/contract/fixtures/open.js'
import progress from '../core/contract/fixtures/progress.js'
import version from '../core/contract/fixtures/version.js'
import versions from '../core/contract/fixtures/versions.js'
import type { Attempt, Certificate, Coverage, Listed, Progress, Version } from '../core/contract/types.js'
import { applyEdit, type Edit } from '../core/edit.js'
import CertificateCard from './CertificateCard.vue'
import CertificateRegistry from './CertificateRegistry.vue'
import CourseEditor from './CourseEditor.vue'
import CourseSyllabus from './CourseSyllabus.vue'
import FeatureCoverage from './FeatureCoverage.vue'
import GradeClaim from './GradeClaim.vue'
import LessonPlayer from './LessonPlayer.vue'
import QuizAttempt from './QuizAttempt.vue'

// Each view rendered as a server renders it: the markup it draws, with no
// browser.
const render = (view: Component, props: Record<string, unknown>, slots?: Record<string, () => unknown>) =>
  renderToString(createSSRApp({ render: () => h(view, props, slots) }))
const text = (html: string) =>
  html
    .replace(/<!--.*?-->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/\s+/g, ' ')
const never = () => new Promise<never>(() => {})
// Each view mounted as a browser mounts it, for the states that only an
// answer of the application reaches; props given as a getter follow it.
const mount = (view: Component, props: Record<string, unknown> | (() => Record<string, unknown>)) => {
  const root = document.createElement('div')
  createApp({ render: () => h(view, typeof props === 'function' ? props() : props) }).mount(root)
  return root
}
const settle = async () => {
  for (let i = 0; i < 3; i++) {
    await new Promise((resolve) => setTimeout(resolve, 0))
    await nextTick()
  }
}
const quiz = progress.quizzes[0]!
const fresh = { ...quiz, attempts: 0, attempts_left: 3, best: null, open: null }

const views: [string, Component, Record<string, unknown>][] = [
  ['the syllabus', CourseSyllabus, { coursework, progress }],
  ['the player', LessonPlayer, { lesson: coursework.syllabus[0], address: async () => address }],
  ['a quiz', QuizAttempt, { quiz: fresh, start: never, submit: never }],
  ['a quiz answered', QuizAttempt, { quiz, attempt: open, start: never, save: never, submit: never }],
  ['the grade', GradeClaim, { progress: { ...progress, status: 'claimable', grade: 83.3 }, claim: never }],
  ['a certificate', CertificateCard, { certificate, today: '2026-12-15', list: never }],
  ['the registry', CertificateRegistry, { search: async () => listed, verify: never }],
  ['the editor', CourseEditor, { version: draft, versions, edit: never, details: never, publish: never }],
  ['the coverage', FeatureCoverage, { coverage, confirm: never }],
]

describe('every view', () => {
  for (const [name, view, props] of views) {
    it(`${name} has no look of its own: no style, its classes mc-*`, async () => {
      const html = await render(view, props)
      expect(html).not.toMatch(/\sstyle=/)
      const classes = [...html.matchAll(/class="([^"]*)"/g)]
        .flatMap((m) => m[1]!.split(/\s+/))
        .filter(Boolean)
      expect(classes.length).toBeGreaterThan(0)
      expect(classes.filter((c) => !c.startsWith('mc-'))).toEqual([])
    })
  }

  it('carries no <style> block, and no style binding', () => {
    const dir = import.meta.dirname
    const files = readdirSync(dir).filter((f) => f.endsWith('.vue'))
    expect(files.length).toBeGreaterThanOrEqual(8)
    for (const file of files) {
      const source = readFileSync(`${dir}/${file}`, 'utf8')
      expect([file, /<style|:style=|\sstyle=/.test(source)]).toEqual([file, false])
    }
  })
})

describe('the states a view shows', () => {
  it('the syllabus: where the learner stands, and each quiz’s state', async () => {
    const html = await render(CourseSyllabus, { coursework, progress })
    expect(html).toContain('data-status="in_progress"')
    expect(html).toMatch(/data-kind="lesson"/)
    expect(html).toMatch(/data-state="open"/)
    expect(html).toContain('data-resume="true"')
    expect(html.match(/data-done="true"/g)).toHaveLength(2)
    expect(text(html)).toContain('Best: 50.0')
    expect(text(html)).toContain('2 attempts left')
  })

  it('the syllabus: a section’s heading, a lesson’s minutes, and the lessons seen', async () => {
    const sectioned = {
      ...coursework,
      syllabus: [
        { kind: 'section', key: 'start', title: 'Getting started' },
        { ...coursework.syllabus[0], duration: 372 },
        { kind: 'lesson', key: 'reports', title: 'Reports', description: '', video: 'v', duration: 0 },
      ],
    }
    const html = await render(CourseSyllabus, { coursework: sectioned, progress })
    expect(html).toMatch(/data-kind="section"/)
    expect(text(html)).toContain('Getting started')
    expect(text(html)).toContain('6 min')
    expect(html.match(/data-seen="true"/g)).toHaveLength(1)
    expect(html.match(/mc-minutes/g)).toHaveLength(1)
    const drawn = await render(
      CourseSyllabus,
      { coursework: sectioned, progress },
      {
        section: () => 'a heading of the application’s',
      },
    )
    expect(text(drawn)).toContain('a heading of the application’s')
    expect(text(drawn)).not.toContain('Getting started')
  })

  it('the editor: a section takes a title and nothing else; a lesson says how long it lasts', async () => {
    const html = await render(CourseEditor, { version: draft, versions, edit: never, publish: never })
    expect(html).toMatch(/data-kind="section"/)
    expect(text(html)).toContain('Add a section')
    expect(html).toMatch(/value="372"[^>]*max="86400"|max="86400"[^>]*value="372"/)
    const section = html.slice(html.indexOf('data-kind="section"'), html.indexOf('data-kind="lesson"'))
    expect(text(section)).not.toMatch(/Description|Video|Seconds/)
  })

  it('a quiz: the honor code first, with the attempts left, and the start held until it is accepted', async () => {
    const html = await render(QuizAttempt, { quiz: fresh, start: never, submit: never })
    expect(html).toContain('data-phase="honor_code"')
    expect(html).toContain('data-left="3"')
    expect(text(html)).toContain('3 attempts left')
    expect(text(html)).toContain('I accept the honor code')
    expect(html).toMatch(/<button type="submit" class="mc-start" disabled/)
  })

  it('a quiz: the honor code the application words', async () => {
    const html = await render(
      QuizAttempt,
      { quiz: fresh, start: never, submit: never },
      { honorCode: () => 'On my honor.' },
    )
    expect(text(html)).toContain('On my honor.')
  })

  it('a quiz: one left open is continued; one spent offers nothing', async () => {
    const left = await render(QuizAttempt, { quiz, start: never, submit: never })
    expect(left).toContain('data-phase="resumable"')
    const spent = await render(QuizAttempt, {
      quiz: { ...quiz, attempts_left: 0, open: null },
      start: never,
      submit: never,
    })
    expect(spent).toContain('data-phase="spent"')
    expect(text(spent)).toContain('No attempts are left on this quiz.')
  })

  it('the grade: the claim once it certifies, held until a name is given; what is left once failed', async () => {
    const claimable = await render(GradeClaim, {
      progress: { ...progress, status: 'claimable', grade: 83.3 },
      claim: never,
    })
    expect(claimable).toContain('data-status="claimable"')
    expect(claimable).toContain('data-invalid="empty"')
    expect(claimable).toMatch(/data-part="holder" data-code="empty"/)
    expect(text(claimable)).toContain('83.3')
    expect(text(claimable)).toContain('80 certifies')
    const failed = await render(GradeClaim, {
      progress: { ...progress, status: 'failed' } as Progress,
      claim: never,
    })
    expect(failed).toContain('data-status="failed"')
    expect(failed).not.toContain('mc-claim')
  })

  it('a certificate: its validity and its consent; an action of the application’s', async () => {
    const html = await render(
      CertificateCard,
      { certificate, today: '2030-01-01', list: never },
      { actions: () => h('a', { href: '/certificate.pdf' }, 'PDF') },
    )
    expect(html).toContain('data-validity="expired"')
    expect(html).toContain('data-listed="true"')
    expect(html).toContain('href="/certificate.pdf"')
    expect(text(html)).toContain('7KQ-2M9-XA0')
    expect(text(html)).not.toContain('83.3')
    const revoked = await render(CertificateCard, {
      certificate: {
        ...certificate,
        revoked_at: '2027-01-01T00:00:00Z',
        revocation: 'Copied',
      } as Certificate,
      today: '2027-01-02',
      list: never,
    })
    expect(revoked).toContain('data-validity="revoked"')
    expect(revoked).not.toContain('mc-listed')
    expect(text(revoked)).toContain('Revoked: Copied')
  })

  it('the registry: its page, and no grade', async () => {
    const html = await render(CertificateRegistry, { search: async () => listed as Listed, verify: never })
    expect(html).toContain('data-state="idle"')
    expect(html).toContain('data-pages="1"')
    expect(html).not.toContain('83.3')
  })

  it('the editor: a draft’s versions and what keeps it from being published; a published version read only', async () => {
    const html = await render(CourseEditor, { version: draft, versions, edit: never, publish: never })
    expect(html).toContain('data-current="true"')
    expect(html).not.toContain('mc-faults')
    expect(html).not.toMatch(/class="mc-publish" disabled/)
    const unready = await render(CourseEditor, {
      version: { ...draft, content: edits.content },
      edit: never,
      publish: never,
    })
    expect(unready).toMatch(/data-part="syllabus\[0\].video" data-code="no_video"/)
    expect(unready).toContain('data-faults="3"')
    expect(unready).toMatch(/class="mc-publish" disabled/)
    expect(text(unready)).toContain('A course is published once every lesson has its video.')
    const published = await render(CourseEditor, { version, edit: never, publish: never })
    expect(published).toContain('data-read-only="true"')
    expect(published).not.toContain('mc-publish')
    expect(text(published)).toContain('This version is published: it never changes.')
    // Nothing to edit before the draft is read.
    expect(await render(CourseEditor, { version: undefined, edit: never, publish: never })).not.toContain(
      'mc-editor-form',
    )
  })

  it('the editor: the video field the application draws', async () => {
    const html = await render(
      CourseEditor,
      { version: draft, edit: never, publish: never },
      {
        video: ((props: { video: string; lesson: string }) =>
          h('output', `uploaded ${props.video} for ${props.lesson}`)) as unknown as () => unknown,
      },
    )
    expect(text(html)).toContain('uploaded videos/welcome.mp4 for welcome')
  })

  it('the registry: a search the application refuses, worded beside it, with no page beneath', async () => {
    const root = mount(CertificateRegistry, {
      delay: 0,
      verify: never,
      search: async (search: { text: string }) => {
        if (search.text === 'refused') throw { part: 'text', code: 'character', reason: 'holds U+0000' }
        return listed as Listed
      },
    })
    await settle()
    expect(root.querySelectorAll('.mc-listing').length).toBeGreaterThan(0)
    const input = root.querySelector<HTMLInputElement>('.mc-search input')!
    input.value = 'refused'
    input.dispatchEvent(new Event('input'))
    await settle()
    expect(root.querySelector('.mc-search')?.getAttribute('data-invalid')).toBe('character')
    expect(root.innerHTML).toMatch(/data-part="text" data-code="character"/)
    expect(root.querySelectorAll('.mc-listing')).toHaveLength(0)
  })

  it('the coverage: the share, the stale lessons and why, the features covered and those not', async () => {
    const html = await render(FeatureCoverage, { coverage, confirm: never })
    expect(text(html)).toContain('66.7% of the features covered (2 of 3)')
    expect(html).toMatch(/class="mc-coverage" data-stale/)
    expect(html).toMatch(/data-lesson="orders"/)
    expect(text(html)).toContain('A feature it shows changed: Cancel an order')
    expect(text(html)).toContain('A feature it shows no longer exists: orders/edit.feature')
    expect(html.match(/data-covered="true"/g)).toHaveLength(2)
    expect(html.match(/data-covered="false"/g)).toHaveLength(1)
    expect(text(html)).toContain('in 2 lessons orders recap')
    expect(html).toMatch(/class="mc-confirm"/)
    // With no `confirm`, nothing to confirm; with no features, no share.
    expect(await render(FeatureCoverage, { coverage })).not.toMatch(/mc-confirm/)
    const none = await render(FeatureCoverage, {
      coverage: { covered: [], uncovered: [], share: null, stale: [] },
    })
    expect(text(none)).toContain('The application lists no features to cover.')
  })

  it('the coverage: a feature the application draws', async () => {
    const html = await render(FeatureCoverage, { coverage }, {
      feature: ({ feature }: { feature: { key: string } }) =>
        h('a', { class: 'mc-host', href: `#${feature.key}` }),
    } as unknown as Record<string, () => unknown>)
    // The covered, the uncovered, and the changed under a stale lesson.
    expect(html.match(/class="mc-host"/g)).toHaveLength(4)
  })

  it('the coverage: a lesson confirmed is no longer stale, once the application gives the coverage again', async () => {
    const confirmed: string[] = []
    const given = ref<Coverage>(coverage)
    const root = mount(FeatureCoverage, () => ({
      coverage: given.value,
      confirm: async (lesson: string) => {
        confirmed.push(lesson)
        given.value = { ...coverage, stale: [] }
      },
    }))
    root.querySelector<HTMLButtonElement>('.mc-confirm')!.click()
    await settle()
    expect(confirmed).toEqual(['orders'])
    expect(root.querySelector('.mc-stale-lesson')).toBeNull()
    expect(root.querySelector('.mc-coverage')?.hasAttribute('data-stale')).toBe(false)
  })

  it('the coverage: a confirmation the application gives once mounted, or takes back', async () => {
    const given = ref<((lesson: string) => Promise<unknown>) | undefined>(undefined)
    const root = mount(FeatureCoverage, () => ({ coverage, confirm: given.value }))
    expect(root.querySelector('.mc-confirm')).toBeNull()
    const confirmed: string[] = []
    given.value = async (lesson: string) => {
      confirmed.push(lesson)
    }
    await settle()
    root.querySelector<HTMLButtonElement>('.mc-confirm')!.click()
    await settle()
    expect(confirmed).toEqual(['orders'])
    given.value = undefined
    await settle()
    expect(root.querySelector('.mc-confirm')).toBeNull()
  })

  it('the editor: a refusal the application answered at a part it draws no field for', async () => {
    const root = mount(CourseEditor, {
      version: draft,
      edit: never,
      publish: () => Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
    })
    root.querySelector<HTMLButtonElement>('.mc-publish')!.click()
    await settle()
    expect(root.innerHTML).toMatch(/data-part="version" data-code="published"/)
  })

  // An application as it wires the editor: each edit made on its side, the draft given again.
  const editing = (answer?: (edit: Edit) => void) => {
    const given = ref<Version>({ ...(draft as Version), content: edits.content })
    const sent: [Edit | object, number][] = []
    const root = mount(CourseEditor, () => ({
      version: given.value,
      edit: async (edit: Edit, revision: number) => {
        sent.push([edit, revision])
        answer?.(edit)
        const read = given.value
        given.value = { ...read, revision: read.revision + 1, content: applyEdit(read.content, edit)! }
      },
      details: async (details: object, revision: number) => {
        sent.push([details, revision])
        given.value = { ...given.value, revision: given.value.revision + 1 }
      },
      publish: never,
    }))
    return { root, sent, given }
  }
  const type = (field: Element | null, value: string) => {
    const input = field as HTMLInputElement
    input.value = value
    input.dispatchEvent(new Event('input'))
    input.dispatchEvent(new Event('change'))
  }
  const item = (root: Element, key: string) => root.querySelector(`.mc-item[data-key="${key}"]`)!

  it('the editor: a field changed is one edit, sent with the revision read', async () => {
    const { root, sent } = editing()
    type(item(root, 'orders').querySelector('.mc-field input'), 'Orders, again')
    await settle()
    expect(sent).toEqual([
      [{ op: 'set', item: { ...edits.content.syllabus[2], title: 'Orders, again' } }, draft.revision],
    ])
    type(root.querySelector('.mc-content input'), 'Using the app, revised')
    await settle()
    expect(sent[1]).toEqual([
      { title: 'Using the app, revised', summary: '', settings: edits.content.settings },
      draft.revision + 1,
    ])
  })

  it('the editor: what the crate would refuse is said beside its field, and not sent', async () => {
    const { root, sent } = editing()
    type(item(root, 'orders').querySelector('.mc-field input'), ' ')
    await settle()
    expect(sent).toEqual([])
    expect(item(root, 'orders').getAttribute('data-invalid')).toBe('empty')
    expect(item(root, 'orders').innerHTML).toMatch(/data-part="syllabus\[2\].title" data-code="empty"/)
    // A step is added with its title, and not without one.
    const adds = root.querySelectorAll<HTMLButtonElement>('.mc-syllabus-editor > .mc-add')
    adds[0]!.click()
    await settle()
    expect(sent).toEqual([])
    expect(root.innerHTML).toMatch(/data-part="syllabus\[6\].title" data-code="empty"/)
    type(root.querySelector('.mc-syllabus-editor > .mc-new input'), 'Reports')
    adds[2]!.click()
    await settle()
    expect(sent.map(([edit]) => edit)).toEqual([
      { op: 'add', item: { kind: 'section', key: 'section-1', title: 'Reports' } },
    ])
    expect(item(root, 'section-1')).not.toBeNull()
    expect(root.querySelector<HTMLInputElement>('.mc-syllabus-editor > .mc-new input')!.value).toBe('')
  })

  it('the editor: a step moves among the steps, a section among the sections with what it heads', async () => {
    const { root, sent, given } = editing()
    const moves = (key: string) => item(root, key).querySelectorAll<HTMLButtonElement>(':scope > .mc-move')
    moves('orders')[1]!.click()
    await settle()
    moves('further')[0]!.click()
    await settle()
    expect(sent.map(([edit]) => edit)).toEqual([
      { op: 'move_item', key: 'orders', position: 3, section: null },
      { op: 'move_section', key: 'further', position: 0 },
    ])
    expect(given.value.content.syllabus.map((each) => each.key)).toEqual([
      'welcome',
      'further',
      'recap',
      'start',
      'basics',
      'orders',
    ])
    expect([...root.querySelectorAll('.mc-item')].map((each) => each.getAttribute('data-key'))).toEqual(
      given.value.content.syllabus.map((each) => each.key),
    )
  })

  it('the editor: what was typed stays in its field when it is refused, the refusal beside it, until it is changed', async () => {
    const { root, sent } = editing((edit) => {
      if (edit.op === 'set' && edit.item.title === 'Refused by the application')
        throw { part: 'syllabus[2].title', code: 'too_long', reason: 'is too long' }
    })
    const field = () => item(root, 'orders').querySelector<HTMLInputElement>('.mc-field input')!
    // Refused here, before it is sent.
    type(field(), ' ')
    await settle()
    expect(sent).toEqual([])
    expect(field().value).toBe(' ')
    expect(item(root, 'orders').innerHTML).toMatch(/data-part="syllabus\[2\].title" data-code="empty"/)
    // Another field changed meanwhile takes neither what was typed nor why it was refused.
    type(item(root, 'welcome').querySelector('.mc-field input'), 'Welcome, again')
    await settle()
    expect(sent.length).toBe(1)
    expect(field().value).toBe(' ')
    expect(item(root, 'orders').innerHTML).toMatch(/data-code="empty"/)
    // Refused by the application.
    type(field(), 'Refused by the application')
    await settle()
    expect(field().value).toBe('Refused by the application')
    expect(item(root, 'orders').innerHTML).toMatch(/data-code="too_long"/)
    // Written, the field holds the draft's.
    type(field(), 'Orders, again')
    await settle()
    expect(field().value).toBe('Orders, again')
    expect(item(root, 'orders').innerHTML).not.toMatch(/data-part="syllabus\[2\].title"/)
    // A number too: what was typed, not the draft's back over it.
    const draws = () => item(root, 'basics').querySelector<HTMLInputElement>('input[type="number"]')!
    type(draws(), '0')
    await settle()
    expect(draws().value).toBe('0')
    expect(item(root, 'basics').innerHTML).toMatch(/data-code="draws"/)
  })

  it('the editor: its fields stay enabled while a change is under way, and one made then is sent after it, on the draft it left', async () => {
    const answers: Array<() => void> = []
    const given = ref<Version>({ ...(draft as Version), content: edits.content })
    const sent: [Edit, number][] = []
    const root = mount(CourseEditor, () => ({
      version: given.value,
      edit: async (edit: Edit, revision: number) => {
        sent.push([edit, revision])
        await new Promise<void>((resolve) => answers.push(resolve))
        const read = given.value
        given.value = { ...read, revision: read.revision + 1, content: applyEdit(read.content, edit)! }
      },
      publish: never,
    }))
    const fields = () =>
      item(root, 'orders').querySelectorAll<HTMLInputElement>('.mc-field input, .mc-field textarea')
    type(fields()[0]!, 'Orders, again')
    await settle()
    expect(sent.length).toBe(1)
    expect(root.querySelector('.mc-syllabus-editor')?.getAttribute('aria-busy')).toBe('true')
    expect(root.querySelector<HTMLFieldSetElement>('.mc-syllabus-editor')!.disabled).toBe(false)
    expect(fields()[0]!.value).toBe('Orders, again')
    // The next field of the same lesson, typed while the first is on its way.
    type(fields()[1]!, 'How an order is taken.')
    await settle()
    expect(sent.length).toBe(1)
    answers.shift()!()
    await settle()
    expect(sent.length).toBe(2)
    answers.shift()!()
    await settle()
    // The second was built on the draft the first left: it keeps the title, and sends the next revision.
    expect(sent[1]).toEqual([
      {
        op: 'set',
        item: { ...edits.content.syllabus[2], title: 'Orders, again', description: 'How an order is taken.' },
      },
      draft.revision + 1,
    ])
    expect(fields()[0]!.value).toBe('Orders, again')
    expect(fields()[1]!.value).toBe('How an order is taken.')
  })

  it('the editor: the first goes no further up and the last no further down — a step, a section, a question', async () => {
    const { root, sent } = editing()
    const moves = (key: string) => item(root, key).querySelectorAll<HTMLButtonElement>(':scope > .mc-move')
    const off = (key: string) => [...moves(key)].map((button) => button.disabled)
    expect(off('welcome')).toEqual([true, false])
    expect(off('orders')).toEqual([false, false])
    expect(off('recap')).toEqual([false, true])
    // A section, among the sections.
    expect(off('start')).toEqual([true, false])
    expect(off('further')).toEqual([false, true])
    const questions = item(root, 'basics').querySelectorAll('.mc-question-editor')
    const ends = (question: Element) =>
      [...question.querySelectorAll<HTMLButtonElement>(':scope > .mc-move')].map((button) => button.disabled)
    expect(ends(questions[0]!)).toEqual([true, false])
    expect(ends(questions[questions.length - 1]!)).toEqual([false, true])
    // Asked all the same, nothing is sent.
    for (const button of [
      moves('welcome')[0]!,
      moves('recap')[1]!,
      moves('start')[0]!,
      moves('further')[1]!,
    ]) {
      button.disabled = false
      button.click()
      await settle()
    }
    for (const button of [
      questions[0]!.querySelector<HTMLButtonElement>(':scope > .mc-move')!,
      questions[questions.length - 1]!.querySelectorAll<HTMLButtonElement>(':scope > .mc-move')[1]!,
    ]) {
      button.disabled = false
      button.click()
      await settle()
    }
    expect(sent).toEqual([])
    // Every move the view makes is to a whole place from 0.
    moves('orders')[0]!.click()
    await settle()
    questions[1]!.querySelector<HTMLButtonElement>(':scope > .mc-move')!.click()
    await settle()
    expect(sent.map(([edit]) => edit)).toEqual([
      { op: 'move_item', key: 'orders', position: 1, section: null },
      { op: 'move_question', quiz: 'basics', question: 'q2', position: 0 },
    ])
  })

  it('the editor: a question’s choices are edited as the question, one correct unless several may be', async () => {
    const { root, sent } = editing()
    const question = () => item(root, 'basics').querySelector('.mc-question-editor[data-key="q1"]')!
    const second = question().querySelectorAll<HTMLInputElement>('.mc-correct input')[1]!
    second.checked = true
    second.dispatchEvent(new Event('change'))
    await settle()
    const [edit] = sent[0]!
    expect(edit).toMatchObject({ op: 'set_question', quiz: 'basics' })
    expect((edit as Extract<Edit, { op: 'set_question' }>).question.choices.map((c) => c.correct)).toEqual([
      false,
      true,
    ])
    expect(question().querySelectorAll('[data-correct="true"]')).toHaveLength(1)
    question().querySelector<HTMLButtonElement>(':scope > .mc-remove')!.click()
    await settle()
    expect(sent[1]![0]).toEqual({ op: 'remove_question', quiz: 'basics', question: 'q1' })
    expect(item(root, 'basics').querySelectorAll('.mc-question-editor')).toHaveLength(2)
  })

  it('the editor: a draft saved since it was read says so', async () => {
    const { root } = editing(() => {
      throw { part: 'revision', code: 'stale', reason: 'was saved since it was read' }
    })
    type(item(root, 'orders').querySelector('.mc-field input'), 'Orders, again')
    await settle()
    expect(root.querySelector('.mc-editor')?.getAttribute('data-stale')).toBe('true')
    expect(root.innerHTML).toMatch(/data-part="revision" data-code="stale"/)
    expect(root.textContent).toContain('This draft was saved since it was read.')
  })

  it('the syllabus: a learner with no enrollment has not started, and may take every quiz', async () => {
    const html = await render(CourseSyllabus, { coursework, progress: null })
    expect(html).toContain('data-enrolled="false"')
    expect(html).toContain('data-status="not_started"')
    expect(text(html)).toContain('Not started')
    expect(text(html)).toContain('0 of 2 done')
    expect(html).toContain('data-percent="0"')
    expect(html).toContain('data-left="3"')
    expect(html).toContain('class="mc-take"')
    // Before the progress is read, nothing is offered, and nothing said of it.
    const unread = await render(CourseSyllabus, { coursework })
    expect(unread).not.toMatch(/data-enrolled|data-done|mc-take|mc-progress|mc-attempts-left/)
    const taken = await render(CourseSyllabus, { coursework, progress })
    expect(taken).toContain('data-enrolled="true"')
    expect(text(taken)).toContain('2 of 2 done')
  })

  it('the player: a lesson by its key alone, and no other lesson’s video under this one’s', async () => {
    const answers: Record<string, (a: typeof address) => void> = {}
    const shown = ref<string>('welcome')
    const root = mount(LessonPlayer, () => ({
      lesson: shown.value,
      address: (key: string) => new Promise((resolve) => (answers[key] = resolve)),
    }))
    await settle()
    expect(root.querySelector('.mc-loading')).not.toBeNull()
    expect(root.querySelector('.mc-player-title')).toBeNull()
    answers.welcome!({ ...address, url: 'https://videos.example/a.mp4' })
    await settle()
    expect(root.querySelector('video')?.getAttribute('src')).toBe('https://videos.example/a.mp4')
    shown.value = 'orders'
    await settle()
    // The address held is the lesson before's: it is not played as this one.
    expect(root.querySelector('.mc-player')?.getAttribute('data-refreshing')).toBe('true')
    expect(root.querySelector('.mc-player')?.getAttribute('data-state')).toBe('loading')
    expect(root.querySelector('.mc-player')?.hasAttribute('data-playing')).toBe(false)
    expect(root.querySelector('video')).toBeNull()
    expect(root.querySelector('.mc-loading')).not.toBeNull()
    answers.orders!({ ...address, url: 'https://videos.example/b.mp4' })
    await settle()
    expect(root.querySelector('.mc-player')?.hasAttribute('data-refreshing')).toBe(false)
    expect(root.querySelector('.mc-player')?.getAttribute('data-playing')).toBe('orders')
    expect(root.querySelector('video')?.getAttribute('src')).toBe('https://videos.example/b.mp4')
  })

  it('the player: a lesson’s title is never over another lesson’s video, and its own stays while it is renewed', async () => {
    const answers: Array<(a: typeof address) => void> = []
    const blank = { description: '', video: 'v.mp4', duration: 0 }
    const lessons = {
      welcome: { ...blank, key: 'welcome', title: 'Welcome' },
      orders: { ...blank, key: 'orders', title: 'Orders' },
    }
    const shown = ref<keyof typeof lessons>('welcome')
    const past = '2000-01-01T00:00:00Z'
    const root = mount(LessonPlayer, () => ({
      lesson: lessons[shown.value],
      address: () => new Promise((resolve) => answers.push(resolve)),
    }))
    await settle()
    answers.shift()!({ ...address, url: 'https://videos.example/a.mp4', expires_at: past })
    await settle()
    // Its own address expired: asked again, the video stays under its title.
    root.querySelector('video')!.dispatchEvent(new Event('error'))
    await settle()
    expect(answers.length).toBe(1)
    expect(root.querySelector('.mc-player-title')?.textContent).toBe('Welcome')
    expect(root.querySelector('video')?.getAttribute('src')).toBe('https://videos.example/a.mp4')
    answers.shift()!({ ...address, url: 'https://videos.example/a2.mp4' })
    await settle()
    expect(root.querySelector('video')?.getAttribute('src')).toBe('https://videos.example/a2.mp4')
    // Another lesson: its title, and no video until its own.
    shown.value = 'orders'
    await settle()
    expect(root.querySelector('.mc-player-title')?.textContent).toBe('Orders')
    expect(root.querySelector('video')).toBeNull()
    answers.shift()!({ ...address, url: 'https://videos.example/b.mp4' })
    await settle()
    expect(root.querySelector('video')?.getAttribute('src')).toBe('https://videos.example/b.mp4')
  })

  it('a quiz: an attempt left open is asked of the application, and continued from what was saved', async () => {
    const given = ref<Attempt | null>(null)
    const resumed: number[] = []
    const saved: unknown[] = []
    const root = mount(QuizAttempt, () => ({
      quiz,
      attempt: given.value,
      start: never,
      submit: never,
      save: async (_: Attempt, answers: unknown) => void saved.push(answers),
      onResume: (id: number) => {
        resumed.push(id)
        given.value = open as Attempt
      },
    }))
    root.querySelector<HTMLButtonElement>('.mc-resume .mc-start')!.click()
    await settle()
    expect(resumed).toEqual([open.id])
    expect(root.querySelector('.mc-quiz')?.getAttribute('data-phase')).toBe('answering')
    const chosen = [...root.querySelectorAll<HTMLInputElement>('.mc-choice input')].map((i) => i.checked)
    expect(chosen).toEqual([true, false, false, false])
    expect(root.querySelector('.mc-unanswered')?.getAttribute('data-unanswered')).toBe('1')
    // Each choice is saved as it is made.
    const last = root.querySelectorAll<HTMLInputElement>('.mc-choice input')[3]!
    last.checked = true
    last.dispatchEvent(new Event('change'))
    await settle()
    expect(saved).toEqual([
      [
        { question: 'q2', choices: ['yes'] },
        { question: 'q3', choices: ['no'] },
      ],
    ])
    expect(root.querySelector('.mc-attempt')?.hasAttribute('data-dirty')).toBe(false)
  })

  it('a quiz: a submission says it waits for the save under way, and is not held by one that never answers', async () => {
    vi.useFakeTimers()
    // The clock is held: what `settle` waits for is moved by hand.
    const settle = async () => {
      await vi.advanceTimersByTimeAsync(0)
      await nextTick()
    }
    try {
      const submitted: unknown[] = []
      const root = mount(QuizAttempt, () => ({
        quiz,
        attempt: open as Attempt,
        start: never,
        save: never,
        submit: async (_: Attempt, answers: unknown) => void submitted.push(answers),
      }))
      const last = root.querySelectorAll<HTMLInputElement>('.mc-choice input')[3]!
      last.checked = true
      last.dispatchEvent(new Event('change'))
      await settle()
      const submit = root.querySelector<HTMLButtonElement>('.mc-submit')!
      expect(submit.disabled).toBe(false)
      root.querySelector('form.mc-attempt')!.dispatchEvent(new Event('submit'))
      await settle()
      // Waiting for the save: it says so, and takes no second click.
      expect(submitted).toEqual([])
      expect(submit.disabled).toBe(true)
      expect(submit.textContent?.trim()).toBe('Submitting…')
      expect(root.querySelector('.mc-quiz')?.getAttribute('data-busy')).toBe('true')
      root.querySelector('form.mc-attempt')!.dispatchEvent(new Event('submit'))
      // The save never answers: the submission carries the answers itself.
      await vi.advanceTimersByTimeAsync(2000)
      await settle()
      expect(submitted).toEqual([
        [
          { question: 'q2', choices: ['yes'] },
          { question: 'q3', choices: ['no'] },
        ],
      ])
    } finally {
      vi.useRealTimers()
    }
  })

  it('a quiz: the result of the attempt the application gives once submitted', async () => {
    const given = ref<Attempt>({ ...(open as Attempt), id: 1, number: 1, saved: [] })
    const root = mount(QuizAttempt, () => ({
      quiz: { ...fresh, open: 1 },
      attempt: given.value,
      start: never,
      submit: async (sent: Attempt) => {
        given.value = { ...(attemptFixture as Attempt), id: sent.id, number: sent.number }
      },
    }))
    root.querySelector('.mc-attempt')!.dispatchEvent(new Event('submit'))
    await settle()
    expect(root.querySelector('.mc-quiz')?.getAttribute('data-phase')).toBe('result')
    expect(root.querySelector('.mc-score')?.textContent).toContain('1 of 2 right')
    expect(root.querySelector('.mc-attempts-left')?.getAttribute('data-left')).toBe('2')
  })
})
