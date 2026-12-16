// The public registry's pages, as the crate's `registry::listed` reads a
// `Search`: what a holder's name holds or a number, and the page.

import type { Refusal } from './check.js'
import { DEFAULT_LISTED, LONGEST_SEARCH, MOST_LISTED } from './contract/limits.js'

/** What the public registry is searched for, as the crate's `Search`: `text`, a name or a number,
 * empty for every certificate listed; the page `offset` and `limit`. */
export interface Search {
  text: string
  offset: number
  limit: number
}

/** How many certificates a page lists unless the application says otherwise, as the crate's `Search::new`. */
export const PAGE_SIZE = DEFAULT_LISTED

/** How many a page of `size` lists, as the crate takes it: from 1 to `MOST_LISTED`. */
function limitOf(size: number = PAGE_SIZE): number {
  return Math.min(MOST_LISTED, Math.max(1, Math.floor(size)))
}

/** The search of page `page` (from 1) of `size` for `text`, `size` kept from 1 to `MOST_LISTED`. */
export function searchOf(text: string, page: number, size: number = PAGE_SIZE): Search {
  const limit = limitOf(size)
  return { text: text.trim(), offset: (Math.max(1, Math.floor(page)) - 1) * limit, limit }
}

/** How many pages of `size`, kept as `searchOf` keeps it, list `total` certificates: at least 1. */
export function pagesOf(total: number, size: number = PAGE_SIZE): number {
  return Math.max(1, Math.ceil(total / limitOf(size)))
}

/** Why the crate would refuse to search for `text`, at `search`; null when it would not. */
export function searchRefusal(text: string): Refusal | null {
  const trimmed = text.trim()
  if ([...trimmed].length > LONGEST_SEARCH) return { part: 'search', code: 'too_long' }
  if (trimmed.includes('\0')) return { part: 'search', code: 'character' }
  return null
}
