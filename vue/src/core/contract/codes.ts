// Generated from magic_certifications by its test `every_code_is_listed`: UPDATE_CONTRACT=1 rewrites it.
import type { InvalidCode } from './types.js'

/** Every code a refusal has. */
export const INVALID_CODES = ["empty","too_long","character","too_many","too_few","out_of_range","key","duplicate_key","no_correct_choice","single_choice","draws","no_quiz","no_video","published","draft_open","not_published","honor_code","attempts_spent","attempt_open","submitted","claimed","failed","below_passing","not_asked","no_choice","number","revoked","stale"] as const satisfies readonly InvalidCode[]
