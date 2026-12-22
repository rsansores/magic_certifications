// @vitest-environment happy-dom
import { createApp, createSSRApp, h, nextTick, ref, type Component } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { describe, expect, it } from 'vitest'
import { readdirSync, readFileSync } from 'node:fs'
import address from '../core/contract/fixtures/address.js'
import certificate from '../core/contract/fixtures/certificate.js'
import coursework from '../core/contract/fixtures/coursework.js'
import coverage from '../core/contract/fixtures/coverage.js'
import draft from '../core/contract/fixtures/draft.js'
import listed from '../core/contract/fixtures/listed.js'
import progress from '../core/contract/fixtures/progress.js'
import version from '../core/contract/fixtures/version.js'
import versions from '../core/contract/fixtures/versions.js'
import type { Certificate, Coverage, Listed, Progress, Version } from '../core/contract/types.js'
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
  ['a quiz', QuizAttempt, { quiz: fresh, start: never, resume: never, submit: never }],
  ['the grade', GradeClaim, { progress: { ...progress, status: 'claimable', grade: 83.3 }, claim: never }],
  ['a certificate', CertificateCard, { certificate, today: '2026-12-15', list: never }],
  ['the registry', CertificateRegistry, { search: async () => listed, verify: never }],
  ['the editor', CourseEditor, { version: draft, versions, save: never, publish: never }],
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
    const html = await render(CourseEditor, { version: draft, versions, save: never, publish: never })
    expect(html).toMatch(/data-kind="section"/)
    expect(text(html)).toContain('Add a section')
    expect(html).toContain('max="86400" value="372"')
    const section = html.slice(html.indexOf('data-kind="section"'), html.indexOf('data-kind="lesson"'))
    expect(text(section)).not.toMatch(/Description|Video|Seconds/)
  })

  it('a quiz: the honor code first, with the attempts left, and the start held until it is accepted', async () => {
    const html = await render(QuizAttempt, { quiz: fresh, start: never, resume: never, submit: never })
    expect(html).toContain('data-phase="honor_code"')
    expect(html).toContain('data-left="3"')
    expect(text(html)).toContain('3 attempts left')
    expect(text(html)).toContain('I accept the honor code')
    expect(html).toMatch(/<button type="submit" class="mc-start" disabled/)
  })

  it('a quiz: the honor code the application words', async () => {
    const html = await render(
      QuizAttempt,
      { quiz: fresh, start: never, resume: never, submit: never },
      { honorCode: () => 'On my honor.' },
    )
    expect(text(html)).toContain('On my honor.')
  })

  it('a quiz: one left open is continued; one spent offers nothing', async () => {
    const open = await render(QuizAttempt, { quiz, start: never, resume: never, submit: never })
    expect(open).toContain('data-phase="resumable"')
    const spent = await render(QuizAttempt, {
      quiz: { ...quiz, attempts_left: 0, open: null },
      start: never,
      resume: never,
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

  it('the editor: a draft’s versions and its refusals; a published version read only', async () => {
    const broken: Version = { ...(draft as Version), content: { ...draft.content, title: ' ' } }
    const html = await render(CourseEditor, { version: broken, versions, save: never, publish: never })
    expect(html).toContain('data-current="true"')
    expect(html).toMatch(/data-part="title" data-code="empty"/)
    expect(html).toMatch(/<button type="submit" class="mc-save" disabled/)
    const published = await render(CourseEditor, { version, save: never, publish: never })
    expect(published).toContain('data-read-only="true"')
    expect(published).not.toContain('mc-save')
    expect(text(published)).toContain('This version is published: it never changes.')
  })

  it('the editor: the video field the application draws', async () => {
    const html = await render(
      CourseEditor,
      { version: draft, save: never, publish: never },
      {
        video: ((props: { video: string }) =>
          h('output', `uploaded ${props.video}`)) as unknown as () => unknown,
      },
    )
    expect(text(html)).toContain('uploaded videos/welcome.mp4')
  })

  it('the registry: a search the application refuses, worded beside it, with no page beneath', async () => {
    const root = mount(CertificateRegistry, {
      delay: 0,
      verify: never,
      search: async (search: { text: string }) => {
        if (search.text === 'refused') throw { part: 'search', code: 'character', reason: 'holds U+0000' }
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
    expect(root.innerHTML).toMatch(/data-part="search" data-code="character"/)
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

  it('the coverage: a lesson confirmed is no longer stale, and says so', async () => {
    const confirmed: string[] = []
    const root = mount(FeatureCoverage, {
      coverage,
      confirm: async (lesson: string) => {
        confirmed.push(lesson)
        return { ...coverage, stale: [] } as Coverage
      },
    })
    root.querySelector<HTMLButtonElement>('.mc-confirm')!.click()
    await settle()
    expect(confirmed).toEqual(['orders'])
    expect(root.querySelector('.mc-stale-lesson')).toBeNull()
    expect(root.querySelector('.mc-coverage')?.hasAttribute('data-stale')).toBe(false)
  })

  it('the coverage: a confirmation the application gives once mounted, or takes back', async () => {
    const given = ref<((lesson: string) => Promise<Coverage>) | undefined>(undefined)
    const root = mount(FeatureCoverage, () => ({ coverage, confirm: given.value }))
    expect(root.querySelector('.mc-confirm')).toBeNull()
    const confirmed: string[] = []
    given.value = async (lesson: string) => {
      confirmed.push(lesson)
      return { ...coverage, stale: [] } as Coverage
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
      save: never,
      publish: () => Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
    })
    root.querySelector<HTMLButtonElement>('.mc-publish')!.click()
    await settle()
    expect(root.innerHTML).toMatch(/data-part="version" data-code="published"/)
  })
})
