// An invented course, as an application would have saved it: two lessons
// and two quizzes, on using a made-up notes app.
import type { Content } from '../src/core/index.js'

const VIDEO = 'https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4'

const yesNo = (key: string, text: string, yes: boolean) => ({
  key,
  text,
  multiple: false,
  choices: [
    { key: 'yes', text: 'Yes', correct: yes },
    { key: 'no', text: 'No', correct: !yes },
  ],
})

export const content: Content = {
  title: 'Using Notes',
  summary: 'What everyone who writes in Notes knows: writing, finding and sharing a note.',
  settings: { passing_grade: 80, attempts: 3, valid_for_months: 36 },
  syllabus: [
    { kind: 'section', key: 'writing-notes', title: 'Writing' },
    {
      kind: 'lesson',
      key: 'writing',
      title: 'Writing a note',
      description: 'A note, its title and its tags.',
      video: VIDEO,
      duration: 596,
    },
    {
      kind: 'quiz',
      key: 'writing-quiz',
      title: 'Writing',
      description: 'Three questions of five, drawn at random.',
      draws: 3,
      questions: [
        yesNo('autosave', 'Is a note saved as it is written?', true),
        yesNo('title', 'Does a note need a title to be saved?', false),
        yesNo('tags', 'Can a note have more than one tag?', true),
        {
          key: 'formats',
          text: 'Which can a note hold?',
          multiple: true,
          choices: [
            { key: 'text', text: 'Text', correct: true },
            { key: 'lists', text: 'Checklists', correct: true },
            { key: 'video', text: 'A video call', correct: false },
          ],
        },
        {
          key: 'delete',
          text: 'Where does a deleted note go?',
          multiple: false,
          choices: [
            { key: 'trash', text: 'To the trash, for 30 days', correct: true },
            { key: 'gone', text: 'Nowhere: it is gone', correct: false },
            { key: 'archive', text: 'To the archive', correct: false },
          ],
        },
      ],
    },
    { kind: 'section', key: 'sharing-notes', title: 'Sharing' },
    {
      kind: 'lesson',
      key: 'sharing',
      title: 'Finding and sharing',
      description: 'The search, and a note shared with others.',
      video: VIDEO,
      duration: 596,
    },
    {
      kind: 'quiz',
      key: 'sharing-quiz',
      title: 'Finding and sharing',
      description: '',
      draws: 2,
      questions: [
        yesNo('search-body', 'Does the search read what a note says, not only its title?', true),
        yesNo('share-edit', 'Can someone a note is shared with always edit it?', false),
        yesNo('share-stop', 'Can a note stop being shared?', true),
      ],
    },
  ],
}
