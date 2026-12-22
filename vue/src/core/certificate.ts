// A certificate, read as the crate reads it (`magic_certifications::CertificateNumber`,
// `Certificate::validity`, `expiry`): a number as a person types it, whether a
// certificate is valid on a day, and the day it expires. Days are `YYYY-MM-DD`,
// as the crate writes them, compared as text.

import { textRefusal, type Refusal } from './check.js'
import { LONGEST_HOLDER } from './contract/limits.js'
import type { CertificateNumber, Validity } from './contract/types.js'

/** The 32 characters of a number: the digits and the capital letters but I, L, O and U. */
const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'

/** The character that checks `digits` (Luhn mod 32), as the crate works it out. */
function checkDigit(digits: readonly number[]): number {
  let sum = 0
  for (let i = 0; i < digits.length; i++) {
    const d = digits[digits.length - 1 - i] ?? 0
    const addend = i % 2 === 0 ? d * 2 : d
    sum += Math.floor(addend / 32) + (addend % 32)
  }
  return (32 - (sum % 32)) % 32
}

/**
 * The number `text` is, as a person types it — in any case, with spaces and dashes
 * anywhere, I and L read as 1 and O as 0 — written as the crate writes it,
 * `7KQ-2M9-XA0`; null when it is not nine such characters whose last checks the others.
 * A prefix of the application's is not read: take it off first, as the crate asks.
 */
export function parseNumber(text: string): CertificateNumber | null {
  const digits: number[] = []
  for (const typed of text) {
    if (typed === '-' || /\p{White_Space}/u.test(typed)) continue
    // ASCII letters only, as the crate: no other letter is a digit, whatever its capital.
    const c = /^[a-z]$/u.test(typed) ? typed.toUpperCase() : typed
    const read = c === 'I' || c === 'L' ? '1' : c === 'O' ? '0' : c
    const digit = read.length === 1 ? ALPHABET.indexOf(read) : -1
    if (digit < 0) return null
    digits.push(digit)
    if (digits.length > 9) return null
  }
  if (digits.length !== 9 || checkDigit(digits.slice(0, 8)) !== digits[8]) return null
  const chars = digits.map((d) => ALPHABET[d]).join('')
  return `${chars.slice(0, 3)}-${chars.slice(3, 6)}-${chars.slice(6)}`
}

/** Whether a certificate is valid on `today`: revoked whatever the day, expired from the day after its last. */
export function validityOf(
  certificate: { expires_on: string; revoked_at?: string | null },
  today: string,
): Validity {
  if (certificate.revoked_at) return 'revoked'
  return today > certificate.expires_on ? 'expired' : 'valid'
}

/** The last day a certificate issued on `issuedOn` is valid, `months` later: that month's last day when it is shorter. */
export function expiryOf(issuedOn: string, months: number): string {
  const [year = 0, month = 1, day = 1] = issuedOn.split('-').map(Number)
  const index = year * 12 + (month - 1) + months
  const y = Math.floor(index / 12)
  const m = (index % 12) + 1
  const last = new Date(Date.UTC(y, m, 0)).getUTCDate()
  const pad = (n: number, width: number) => String(n).padStart(width, '0')
  return `${pad(y, 4)}-${pad(m, 2)}-${pad(Math.min(day, last), 2)}`
}

/** Why the crate would refuse to print `name` on a certificate, at `holder`: blank, too long, or holding U+0000; null when it would not. */
export function holderRefusal(name: string): Refusal | null {
  return textRefusal('holder', name, LONGEST_HOLDER, true)
}
