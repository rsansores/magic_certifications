// What the application's server answered when the crate refused a write:
// the crate's `Invalid`, which the application hands back as it is — a
// rejected promise, or a thrown value — for a view to show beside its part.

import type { Invalid } from './contract/types.js'
import { INVALID_CODES } from './contract/codes.js'

const CODES: ReadonlySet<string> = new Set(INVALID_CODES)

/** `error` as the crate's refusal, when it is one (`{part, code, reason}`, a code the crate has); null otherwise. */
export function refusalOf(error: unknown): Invalid | null {
  if (typeof error !== 'object' || error == null) return null
  const { part, code, reason } = error as Record<string, unknown>
  if (typeof part !== 'string' || typeof code !== 'string' || !CODES.has(code)) return null
  return { part, code: code as Invalid['code'], reason: typeof reason === 'string' ? reason : '' }
}

/** Whether a refusal at `refused` is about `part` or a part inside it: `syllabus[1].draws` is inside `syllabus[1]`. */
export function isAt(refused: string, part: string): boolean {
  return refused === part || refused.startsWith(`${part}.`) || refused.startsWith(`${part}[`)
}
