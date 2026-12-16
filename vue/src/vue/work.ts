// What every composable that calls the application does: one call at a
// time, and what it answered — a refusal of the crate's, shown beside its
// part, or a failure of anything else.

import { ref } from 'vue'
import type { Invalid } from '../core/contract/types.js'
import { refusalOf } from '../core/refusal.js'

export function useWork() {
  const busy = ref(false)
  const refusal = ref<Invalid | null>(null)
  const failed = ref(false)
  /** Runs `call` unless one is running: its answer, or undefined when it was refused or failed. */
  async function run<T>(call: () => Promise<T>): Promise<T | undefined> {
    if (busy.value) return undefined
    busy.value = true
    refusal.value = null
    failed.value = false
    try {
      return await call()
    } catch (error) {
      refusal.value = refusalOf(error)
      failed.value = refusal.value == null
      return undefined
    } finally {
      busy.value = false
    }
  }
  return { busy, refusal, failed, run }
}
