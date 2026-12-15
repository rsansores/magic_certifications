<script setup lang="ts">
// A course as the core reads it: the version the crate serialized, its
// syllabus in order, and what the core says of a title edited here, before
// anything is sent.
import { computed, ref } from 'vue'
import version from '../src/core/contract/fixtures/version.js'
import { checkContent, checkPublishable, isPublished, lessonsOf, quizzesOf } from '../src/core/index.js'

const title = ref(version.content.title)
const content = computed(() => ({ ...version.content, title: title.value }))
const refusal = computed(() => checkContent(content.value) ?? checkPublishable(content.value))
</script>

<template>
  <main>
    <h1>magic_certifications</h1>
    <p>
      A course's version as the crate serializes it, read by <code>magic_certifications_vue/core</code>.
      Version {{ version.number }} is {{ isPublished(version) ? 'published' : 'a draft' }}:
      {{ lessonsOf(content).length }} lesson(s), {{ quizzesOf(content).length }} quiz(zes), certified at
      {{ content.settings.passing_grade }}.
    </p>
    <label>
      Title
      <input v-model="title" />
    </label>
    <p data-state="refusal">
      {{ refusal ? `Refused at ${refusal.part}: ${refusal.code}` : 'It would be saved and published.' }}
    </p>
    <ol>
      <li v-for="item in content.syllabus" :key="item.key" :data-kind="item.kind">
        <strong>{{ item.title }}</strong>
        <span v-if="item.kind === 'lesson'"> — video {{ item.video }}</span>
        <span v-else> — draws {{ item.draws }} of {{ item.questions.length }} questions</span>
      </li>
    </ol>
  </main>
</template>
