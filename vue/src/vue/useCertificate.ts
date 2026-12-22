// A certificate, as its holder sees it: whether it is valid on the day,
// and whether it is listed in the public registry, which only the holder
// turns on, and off again whenever they want. A revoked certificate is
// never listed. The certificate is the one given: `list` calls the
// application, which reads it again.

import { computed, ref, toValue, type MaybeRefOrGetter } from 'vue'
import type { Certificate } from '../core/contract/types.js'
import { validityOf } from '../core/certificate.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface CertificateOptions extends Speech {
  /** The day validity is read on, `YYYY-MM-DD`: the application's, as the crate takes it. */
  today: MaybeRefOrGetter<string>
  /** Lists it, or takes it off: the application's handler over the crate's `certificates::list`. It resolves once the certificate given is the one it answered: until then `listed` says what the holder asked for, and what the certificate given says after. */
  list?: (certificate: Certificate, listed: boolean) => Promise<unknown>
}

export function useCertificate(
  certificate: MaybeRefOrGetter<Certificate | null | undefined>,
  options: CertificateOptions,
) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  const current = computed(() => toValue(certificate) ?? null)
  /** What the holder asked for, while the application is asked. */
  const asking = ref<boolean | null>(null)
  const validity = computed(() => (current.value ? validityOf(current.value, toValue(options.today)) : null))
  /** Whether it is listed: as the certificate given says, or as the holder just asked while that is under way. */
  const listed = computed(() => asking.value ?? current.value?.listed_at != null)
  /** Whether its holder can list it, or take it off: not when it was revoked, nor with no `list`. */
  const canList = computed(
    () => current.value != null && options.list != null && current.value.revoked_at == null,
  )

  /** Lists the certificate in the public registry, or takes it off. Whether the application did. */
  async function setListed(value: boolean): Promise<boolean> {
    const shown = current.value
    const list = options.list
    if (!shown || !canList.value || !list || busy.value || value === listed.value) return false
    asking.value = value
    const done = await run(async () => (await list(shown, value), true))
    asking.value = null
    return done ?? false
  }

  return { certificate: current, validity, listed, canList, busy, refusal, failed, setListed, ...said }
}

export type CertificateState = ReturnType<typeof useCertificate>
