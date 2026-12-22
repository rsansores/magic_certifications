// magic_certifications_vue: certification courses for Vue 3.
//
// Views without a look of their own — semantic markup, `mc-*` classes, a
// `data-*` attribute wherever a state shows, and a slot wherever an
// application draws its own — and the composables under them, for an
// application that draws everything itself with its design system. The
// package knows no address: the application hands each one what the crate
// answered, or the functions that ask its own server. Every word is a
// message an application rewords (`messages`).

export { default as CourseSyllabus } from './vue/CourseSyllabus.vue'
export { default as LessonPlayer } from './vue/LessonPlayer.vue'
export { default as QuizAttempt } from './vue/QuizAttempt.vue'
export { default as GradeClaim } from './vue/GradeClaim.vue'
export { default as CertificateCard } from './vue/CertificateCard.vue'
export { default as CertificateRegistry } from './vue/CertificateRegistry.vue'
export { default as CourseEditor } from './vue/CourseEditor.vue'
export { default as FeatureCoverage } from './vue/FeatureCoverage.vue'

export { useSyllabus } from './vue/useSyllabus.js'
export type { Syllabus, SyllabusRow, SyllabusStep, SyllabusGroup, QuizState } from './vue/useSyllabus.js'
export { usePlayer } from './vue/usePlayer.js'
export type { Player, PlayerOptions, PlayerState } from './vue/usePlayer.js'
export { useQuizAttempt } from './vue/useQuizAttempt.js'
export type {
  QuizAttempt as QuizAttemptState,
  QuizAttemptOptions,
  AttemptPhase,
} from './vue/useQuizAttempt.js'
export { useGrade, useGradeClaim } from './vue/useGrade.js'
export type { Grade, GradeOptions, GradeClaim as GradeClaimState, GradeClaimOptions } from './vue/useGrade.js'
export { useCertificate } from './vue/useCertificate.js'
export type { CertificateState, CertificateOptions } from './vue/useCertificate.js'
export { useRegistry, useRegistrySearch } from './vue/useRegistry.js'
export type {
  Registry,
  RegistryOptions,
  RegistrySearch,
  RegistrySearchOptions,
  VerifyState,
} from './vue/useRegistry.js'
export { useCourseEditor } from './vue/useCourseEditor.js'
export type {
  CourseEditor as CourseEditorState,
  CourseEditorOptions,
  CourseDetails,
  NewLesson,
  NewQuiz,
  NewSection,
  NewQuestion,
} from './vue/useCourseEditor.js'
export { useCoverage } from './vue/useCoverage.js'
export type { CoverageState, CoverageOptions } from './vue/useCoverage.js'
export { useSpeech } from './vue/i18n.js'
export type { Speech, Said } from './vue/i18n.js'

// Everything framework-free, also as `magic_certifications_vue/core`.
export * from './core/index.js'
