<script setup lang="ts">
// Every view of the package, over an invented course and an application
// played in the browser (ts): a learner takes the course and claims
// the certificate, anyone reads the public registry, an editor writes
// the next version, and sees how much of the app its videos cover. The look is the demo's own (demo.css).
import { computed, ref } from 'vue'
import {
  CertificateCard,
  CertificateRegistry,
  CourseEditor,
  CourseSyllabus,
  FeatureCoverage,
  GradeClaim,
  LessonPlayer,
  QuizAttempt,
  type Certificate,
  type Lesson,
  type QuizOutline,
  type Version,
} from '../src/index.js'
import {
  address,
  claim,
  confirm,
  coursework as courseworkOf,
  coverage as coverageNow,
  list,
  progress as progressOf,
  see,
  publish,
  resume,
  save,
  search,
  start,
  submit,
  summaries,
  today as todayOf,
  verify,
  versionOf,
} from './host.js'

type Tab = 'learner' | 'registry' | 'editor' | 'coverage'
const tab = ref<Tab>('learner')
const tabs: [Tab, string][] = [
  ['learner', 'A learner'],
  ['registry', 'The public registry'],
  ['editor', 'The course editor'],
  ['coverage', 'What the videos cover'],
]

const coursework = courseworkOf()
const progress = ref(progressOf())
const reread = () => (progress.value = progressOf())
const lesson = ref<Lesson | null>(null)
const quizKey = ref<string | null>(null)
const quiz = computed(() => progress.value.quizzes.find((q) => q.quiz === quizKey.value) ?? null)
const certificate = ref<Certificate | null>(null)
const today = todayOf()

function watchLesson(picked: Lesson) {
  quizKey.value = null
  lesson.value = picked
  see(picked)
  reread()
}
function take(picked: QuizOutline) {
  lesson.value = null
  quizKey.value = picked.key
}
function claimed(issued: Certificate) {
  certificate.value = issued
  reread()
}

const version = ref<Version>(versionOf(2))
const versions = ref(summaries())
const edited = (saved: Version) => {
  version.value = saved
  versions.value = summaries()
}
const open = (number: number) => (version.value = versionOf(number))

const coverage = coverageNow()
</script>

<template>
  <header class="demo-header">
    <h1>magic_certifications</h1>
    <p>
      The views of <code>magic_certifications_vue</code>, over an invented course, with an application played
      in your browser. They ship without a look: this page’s is its own.
    </p>
    <nav class="demo-tabs">
      <button
        v-for="[key, label] in tabs"
        :key="key"
        type="button"
        :data-current="tab === key"
        @click="tab = key"
      >
        {{ label }}
      </button>
    </nav>
  </header>

  <main v-if="tab === 'learner'" class="demo-learner">
    <CourseSyllabus :coursework="coursework" :progress="progress" @watch="watchLesson" @take="take" />
    <div class="demo-stage">
      <LessonPlayer v-if="lesson" :lesson="lesson" :address="address" />
      <QuizAttempt
        v-else-if="quiz"
        :quiz="quiz"
        :start="() => start(quiz!.quiz)"
        :resume="resume"
        :submit="submit"
        @submitted="reread"
      />
      <p v-else class="demo-hint">Pick a lesson to watch, or a quiz to take. 80 certifies.</p>
      <GradeClaim
        :progress="progress"
        :passing="coursework.settings.passing_grade"
        holder="Alex Doe"
        :claim="claim"
        @claimed="claimed"
      />
      <CertificateCard v-if="certificate" :certificate="certificate" :today="today" :list="list">
        <template #actions="{ certificate: shown }">
          <button type="button" @click="tab = 'registry'">Verify {{ shown.number }} in the registry</button>
        </template>
      </CertificateCard>
    </div>
  </main>

  <main v-else-if="tab === 'registry'">
    <CertificateRegistry :search="search" :verify="verify" :size="3" />
  </main>

  <main v-else-if="tab === 'coverage'">
    <FeatureCoverage :coverage="coverage" :confirm="confirm" />
  </main>

  <main v-else>
    <CourseEditor
      :version="version"
      :versions="versions"
      :save="save"
      :publish="publish"
      @saved="edited"
      @published="edited"
      @open="open"
    />
  </main>
</template>
