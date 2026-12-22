<script setup lang="ts">
// Every view of the package, over an invented course and an application
// played in the browser (host.ts): a learner takes the course and claims
// the certificate, anyone reads the public registry, an editor writes
// the next version one edit at a time, takes it as a learner would with
// nothing recorded, and sees how much of the app its videos cover. The
// look is the demo's own (demo.css).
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
  courseworkOf,
  drawQuestions,
  gradeAnswers,
  quizzesOf,
  type Answer,
  type Attempt,
  type Certificate,
  type CourseDetails,
  type Edit,
  type Lesson,
  type QuizOutline,
  type QuizProgress,
  type Version,
} from '../src/index.js'
import * as host from './host.js'

// What the views are handed as it is.
const { address, claim, saveAnswers, search, verify } = host

type Tab = 'learner' | 'registry' | 'editor' | 'preview' | 'coverage'
const tab = ref<Tab>('learner')
const tabs: [Tab, string][] = [
  ['learner', 'A learner'],
  ['registry', 'The public registry'],
  ['editor', 'The course editor'],
  ['preview', 'The draft, as a learner'],
  ['coverage', 'What the videos cover'],
]

// What the application read, kept as an application keeps it: each write
// below asks the host, then reads again what it shows.
const coursework = host.coursework()
const progress = ref(host.progress())
const reread = () => (progress.value = host.progress())
const lesson = ref<Lesson | null>(null)
const quizKey = ref<string | null>(null)
const quiz = computed(() => progress.value.quizzes.find((q) => q.quiz === quizKey.value) ?? null)
const attempt = ref<Attempt | null>(null)
const certificate = ref<Certificate | null>(null)
const today = host.today()

function watchLesson(picked: Lesson) {
  quizKey.value = null
  lesson.value = picked
  host.see(picked.key)
  reread()
}
function take(picked: QuizOutline) {
  lesson.value = null
  quizKey.value = picked.key
  // An attempt left open is continued where it was left.
  const open = progress.value.quizzes.find((q) => q.quiz === picked.key)?.open
  attempt.value = open == null ? null : host.attempt(open)
}
async function start() {
  attempt.value = await host.start(quizKey.value!)
  reread()
}
async function submit(sent: Attempt, answers: Answer[]) {
  attempt.value = await host.submit(sent, answers)
  reread()
}
function claimed(issued: Certificate) {
  certificate.value = issued
  reread()
}
async function list(shown: Certificate, agree: boolean) {
  certificate.value = await host.list(shown, agree)
}

const version = ref<Version>(host.versionOf(2))
const versions = ref(host.summaries())
function read(answered: Version) {
  version.value = answered
  versions.value = host.summaries()
}
const edit = async (change: Edit, revision: number) => read(await host.edit(change, revision))
const details = async (change: CourseDetails, revision: number) => read(await host.details(change, revision))
const publish = async (revision: number) => read(await host.publish(revision))
const open = (number: number) => (version.value = host.versionOf(number))

// The version in the editor, taken as its learner would take it, with no
// enrollment and nothing recorded: the questions are drawn and graded here,
// as the crate does.
const preview = computed(() => courseworkOf(version.value))
const previewLesson = ref<Lesson | null>(null)
const previewKey = ref<string | null>(null)
const previewAttempt = ref<Attempt | null>(null)
const previewPool = computed(() => quizzesOf(version.value.content).find((q) => q.key === previewKey.value))
const previewQuiz = computed<QuizProgress | undefined>(
  () =>
    previewPool.value && {
      quiz: previewPool.value.key,
      title: previewPool.value.title,
      attempts: 0,
      attempts_left: version.value.content.settings.attempts,
      best: null,
      open: null,
    },
)
function previewWatch(picked: Lesson) {
  previewKey.value = null
  previewLesson.value = picked
}
function previewTake(picked: QuizOutline) {
  previewLesson.value = null
  previewKey.value = picked.key
  previewAttempt.value = null
}
async function previewStart() {
  const moment = new Date().toISOString()
  previewAttempt.value = {
    id: (previewAttempt.value?.id ?? 0) + 1,
    enrollment: 0,
    quiz: previewKey.value!,
    version: version.value.number,
    number: 1,
    honor_code_accepted_at: moment,
    started_at: moment,
    submitted_at: null,
    questions: drawQuestions(previewPool.value!, host.random),
    saved: [],
    outcome: null,
  }
}
async function previewSubmit(sent: Attempt, answers: Answer[]) {
  const drawn = sent.questions.map((q) => q.key)
  const outcome = gradeAnswers(previewPool.value!, drawn, answers)
  previewAttempt.value = { ...sent, submitted_at: new Date().toISOString(), outcome }
}

const coverage = ref(host.coverage())
const confirm = async (key: string) => {
  coverage.value = await host.confirm(key)
}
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
        :attempt="attempt"
        :start="start"
        :save="saveAnswers"
        :submit="submit"
        @resume="(id) => (attempt = host.attempt(id))"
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

  <main v-else-if="tab === 'preview'" class="demo-learner">
    <CourseSyllabus :coursework="preview" :progress="null" @watch="previewWatch" @take="previewTake" />
    <div class="demo-stage">
      <LessonPlayer v-if="previewLesson" :lesson="previewLesson" :address="address" />
      <QuizAttempt
        v-else-if="previewQuiz"
        :quiz="previewQuiz"
        :attempt="previewAttempt"
        :start="previewStart"
        :submit="previewSubmit"
      />
      <p v-else class="demo-hint">
        Version {{ version.number }} as it is in the editor, with no enrollment: nothing is recorded.
      </p>
    </div>
  </main>

  <main v-else>
    <CourseEditor
      :version="version"
      :versions="versions"
      :edit="edit"
      :details="details"
      :publish="publish"
      @open="open"
    />
  </main>
</template>
