<script setup lang="ts">
// Why a part of what is written is refused, beside it: the crate's code,
// in the application's words.
import type { Refusal } from '../core/check.js'
import type { Translate } from '../core/i18n.js'

defineProps<{ refusal: Refusal | null; t: Translate }>()
</script>

<template>
  <p v-if="refusal" class="mc-refusal" role="alert" :data-part="refusal.part" :data-code="refusal.code">
    {{ t(`invalid.${refusal.code}`) }}
  </p>
</template>
