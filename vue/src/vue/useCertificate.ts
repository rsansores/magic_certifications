// A certificate, as its holder sees it: whether it is valid on the day,
// and whether it is listed in the public registry, which only the holder
// turns on, and off again whenever they want. A revoked certificate is
// never listed.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Certificate } from '../core/contract/types.js'
import { validityOf } from '../core/certificate.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface CertificateOptions extends Speech {
  /** The day validity is read on, `YYYY-MM-DD`: the application's, as the crate takes it. */
  today: MaybeRefOrGetter<string>
  /** Lists it, or takes it off: the application's handler over the crate's `certificates::list`, answering the certificate. */
  list?: (certificate: Certificate, listed: boolean) => Promise<Certificate>
}

export function useCertificate(
  certificate: MaybeRefOrGetter<Certificate | null | undefined>,
  options: CertificateOptions,
) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  /** The certificate as the application last answered it. */
  const current = ref<Certificate | null>(toValue(certificate) ?? null)
  watch(
    () => toValue(certificate),
    (given) => {
      current.value = given ?? null
    },
  )
  const validity = computed(() => (current.value ? validityOf(current.value, toValue(options.today)) : null))
  const listed = computed(() => current.value?.listed_at != null)
  /** Whether its holder can list it, or take it off: not when it was revoked, nor with no `list`. */
  const canList = computed(
    () => current.value != null && options.list != null && current.value.revoked_at == null,
  )

  /** Lists the certificate in the public registry, or takes it off. */
  async function setListed(value: boolean): Promise<void> {
    const shown = current.value
    if (!shown || !canList.value || !options.list || value === listed.value) return
    const list = options.list
    const answered = await run(() => list(shown, value))
    if (answered) current.value = answered
  }

  return { certificate: current, validity, listed, canList, busy, refusal, failed, setListed, ...said }
}

export type CertificateState = ReturnType<typeof useCertificate>
