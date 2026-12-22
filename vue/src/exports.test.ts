import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

// The crate's types reach a host under their own names: each one the
// root and `/core` export is the generated declaration, not a name of the
// core's that happens to match and wins over it.

const file = (path: string) => fileURLToPath(new URL(path, import.meta.url))
const contract = file('./core/contract/types.ts')
const entries = { root: file('./index.ts'), core: file('./core/index.ts') }

const program = ts.createProgram([contract, file('./core/contract/limits.ts'), ...Object.values(entries)], {
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  target: ts.ScriptTarget.ES2022,
  noEmit: true,
})
const checker = program.getTypeChecker()

function exportsOf(path: string): Map<string, ts.Symbol> {
  const source = program.getSourceFile(path)
  const module = source && checker.getSymbolAtLocation(source)
  if (!module) throw new Error(`no module at ${path}`)
  return new Map(checker.getExportsOfModule(module).map((s) => [s.name, s]))
}

const resolved = (s: ts.Symbol) => (s.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(s) : s)
const declaredIn = (s: ts.Symbol) => resolved(s).declarations?.map((d) => d.getSourceFile().fileName) ?? []

describe('the crate’s types', () => {
  const generated = exportsOf(contract)

  it('are many', () => {
    expect(generated.size).toBeGreaterThan(20)
  })

  for (const [entry, path] of Object.entries(entries)) {
    it(`reach ${entry} unchanged`, () => {
      const exported = exportsOf(path)
      const wrong = [...generated.keys()].filter((name) => {
        const s = exported.get(name)
        return !s || !declaredIn(s).every((f) => f === contract)
      })
      expect(wrong).toEqual([])
    })
  }
})

// Every bound and every code the crate has reaches a host: a new one
// generated is a new one exported, or this fails.
describe('the crate’s bounds and codes', () => {
  const generated = [...exportsOf(file('./core/contract/limits.ts')).keys(), 'INVALID_CODES']

  it('are many', () => {
    expect(generated.length).toBeGreaterThan(20)
    expect(generated).toContain('LONGEST_ADDRESS')
  })

  for (const [entry, path] of Object.entries(entries)) {
    it(`reach ${entry}`, () => {
      const exported = exportsOf(path)
      expect(generated.filter((name) => !exported.has(name))).toEqual([])
    })
  }
})

describe('what the root adds to the core', () => {
  it('is every name of the core, and the composables and views over them', () => {
    const root = exportsOf(entries.root)
    const core = exportsOf(entries.core)
    expect([...core.keys()].filter((name) => !root.has(name))).toEqual([])
    for (const name of [
      'useSyllabus',
      'usePlayer',
      'useQuizAttempt',
      'useGrade',
      'useGradeClaim',
      'useCertificate',
      'useRegistry',
      'useRegistrySearch',
      'useCourseEditor',
      'useCoverage',
      'useSpeech',
    ])
      expect([name, root.has(name), core.has(name)]).toEqual([name, true, false])
    for (const name of [
      'Edit',
      'Situation',
      'LinkedFeature',
      'CertificatePage',
      'applyEdit',
      'editRefusal',
      'partOf',
      'questionPart',
      'within',
      'publishFaults',
      'drawQuestions',
      'gradeAnswers',
      'courseworkOf',
      'linkedOf',
      'savedAnswers',
    ])
      expect([name, core.has(name)]).toEqual([name, true])
  })
})
