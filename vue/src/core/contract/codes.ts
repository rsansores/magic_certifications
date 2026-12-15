// Generated from magic_certifications by its test `every_code_is_listed`: UPDATE_CONTRACT=1 rewrites it.
import type { InvalidCode } from './types.js'

/** Every code a refusal has. */
export const INVALID_CODES = ["empty","too_long","character","too_many","too_few","out_of_range","key","duplicate_key","no_correct_choice","single_choice","draws","no_quiz","published","draft_open"] as const satisfies readonly InvalidCode[]
