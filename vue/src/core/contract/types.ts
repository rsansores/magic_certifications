// Generated from magic_certifications by its test `the_packages_types_are_generated_from_these`: UPDATE_CONTRACT=1 rewrites it.

/**
 * A course, as the application names it.
 *
 * ```
 * use magic_certifications::CourseId;
 *
 * assert_eq!(serde_json::to_string(&CourseId(7)).unwrap(), "7");
 * ```
 */
export type CourseId = number;

/**
 * A course as a list shows it: its title, the newest of its versions
 * published, and its draft.
 */
export type Course = { 
/**
 * The course.
 */
id: CourseId, 
/**
 * The title of its newest version, published or not; empty when its
 * only draft was discarded and it has none.
 */
title: string, 
/**
 * The number of its newest version published, which a person who
 * starts the course now starts; none before the first is.
 */
published: number | null, 
/**
 * The number of the version being drafted, if one is.
 */
draft: number | null, 
/**
 * When the course was created.
 */
created_at: string, };

/**
 * A version of a course: a draft until it is published, and never changed
 * once it is, so that a person who started it keeps what they started.
 */
export type Version = { 
/**
 * The course it is a version of.
 */
course: CourseId, 
/**
 * Its number, from 1, in the order the versions were opened.
 */
number: number, 
/**
 * When it was opened.
 */
created_at: string, 
/**
 * When it was published; none while it is a draft.
 */
published_at: string | null, 
/**
 * Which write of its course's drafts left it as it is: one more each
 * time it is saved, and never one a draft of its course had before,
 * a discarded one included. An editor sends back the revision it
 * read, and a draft saved since is neither written over nor
 * published. A published version keeps the revision it was published
 * at.
 */
revision: number, 
/**
 * What it teaches.
 */
content: Content, };

/**
 * A version as a list of a course's versions shows it.
 */
export type VersionSummary = { 
/**
 * Its number.
 */
number: number, 
/**
 * Its title.
 */
title: string, 
/**
 * When it was opened.
 */
created_at: string, 
/**
 * When it was published; none while it is a draft.
 */
published_at: string | null, };

/**
 * What a version teaches, as an editor saves it: its title and summary,
 * the settings it is graded by, and its syllabus.
 *
 * ```
 * use magic_certifications::{Choice, Content, Item, Lesson, Question, Quiz};
 *
 * let content = Content::new("Using the app")
 *     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")))
 *     .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(Question::new(
 *         "first",
 *         "What does the app keep?",
 *         [Choice::new("a", "Your records", true), Choice::new("b", "Nothing", false)],
 *     ))));
 * assert_eq!(content.check(), Ok(()));
 * assert_eq!(content.settings.passing_grade, 80);
 * ```
 */
export type Content = { 
/**
 * The title of the course, as this version gives it.
 */
title: string, 
/**
 * What the course is about, for whoever is about to take it; may be
 * empty.
 */
summary: string, 
/**
 * The settings it is graded by.
 */
settings: Settings, 
/**
 * Its lessons and quizzes, in the order they are taken, and the
 * sections that head them.
 */
syllabus: Array<Item>, };

/**
 * What a version is graded by.
 *
 * ```
 * use magic_certifications::Settings;
 *
 * let settings = Settings::default();
 * assert_eq!((settings.passing_grade, settings.attempts, settings.valid_for_months), (80, 3, 36));
 *
 * let settings = Settings::default().passing_grade(90).attempts(1);
 * assert_eq!((settings.passing_grade, settings.attempts, settings.valid_for_months), (90, 1, 36));
 * ```
 */
export type Settings = { 
/**
 * The final grade, from 1 to 100, at or above which a person is
 * certified. 80 by default.
 */
passing_grade: number, 
/**
 * How many attempts a quiz allows, from 1 to 10; the best counts. 3 by
 * default.
 */
attempts: number, 
/**
 * How many months a certificate is valid, from 1 to 120. 36 by
 * default: three years.
 */
valid_for_months: number, };

/**
 * A step of a syllabus: a lesson to watch, or a quiz to take. JSON tells
 * them apart by `kind`.
 *
 * ```
 * use magic_certifications::{Item, Lesson};
 *
 * let item = Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4"));
 * assert_eq!(
 *     serde_json::to_value(&item).unwrap(),
 *     serde_json::json!({
 *         "kind": "lesson",
 *         "key": "welcome",
 *         "title": "Welcome",
 *         "description": "",
 *         "video": "videos/welcome.mp4",
 *         "duration": 0,
 *     }),
 * );
 * ```
 */
export type Item = { "kind": "lesson" } & Lesson | { "kind": "quiz" } & Quiz | { "kind": "section" } & Section;

/**
 * A lesson: a video, and what it is about.
 */
export type Lesson = { 
/**
 * Its key, unique in its syllabus: lowercase letters, digits, `-` and
 * `_`, starting with a letter or a digit.
 */
key: string, 
/**
 * Its title.
 */
title: string, 
/**
 * What it teaches; may be empty.
 */
description: string, 
/**
 * Its video, as the application's storage names it: what the
 * application's storage reads to give a player an address. Empty
 * while a draft's lesson has none yet: a version is published only
 * once every lesson has one.
 */
video: string, 
/**
 * How many seconds its video lasts, as its editor says: what a
 * syllabus shows beside it. 0 when it is not said.
 */
duration: number, };

/**
 * A quiz: a pool of questions, of which each attempt draws some at random.
 */
export type Quiz = { 
/**
 * Its key, unique in its syllabus: lowercase letters, digits, `-` and
 * `_`, starting with a letter or a digit.
 */
key: string, 
/**
 * Its title.
 */
title: string, 
/**
 * What it asks about; may be empty.
 */
description: string, 
/**
 * How many questions of its pool an attempt draws: at least 1, and,
 * once its version is published, no more than the pool holds.
 */
draws: number, 
/**
 * Its pool of questions; a draft's may hold fewer than it draws, or
 * none yet.
 */
questions: Array<Question>, };

/**
 * A section: the heading of the lessons and quizzes after it in the
 * syllabus, up to the next section. It teaches and grades nothing; a
 * syllabus with none is one list.
 *
 * ```
 * use magic_certifications::{Content, Item, Lesson, Section};
 *
 * let content = Content::new("Using the app")
 *     .item(Item::Section(Section::new("basics", "The basics")))
 *     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")));
 * assert_eq!(content.check(), Ok(()));
 * ```
 */
export type Section = { 
/**
 * Its key, unique in its syllabus: lowercase letters, digits, `-` and
 * `_`, starting with a letter or a digit.
 */
key: string, 
/**
 * Its title.
 */
title: string, };

/**
 * A question of a quiz's pool, and its choices: answered right by choosing
 * exactly those that are correct. A single-choice question has one correct
 * choice and takes one; a multiple-choice one has one or more and takes
 * any number.
 */
export type Question = { 
/**
 * Its key, unique in its quiz: lowercase letters, digits, `-` and
 * `_`, starting with a letter or a digit.
 */
key: string, 
/**
 * What it asks.
 */
text: string, 
/**
 * Whether it takes any number of choices (multiple choice), not only
 * one (single choice). Single choice when left out.
 */
multiple: boolean, 
/**
 * Its choices, in the order they are shown: one correct, or, for a
 * multiple-choice question, at least one.
 */
choices: Array<Choice>, };

/**
 * A choice of a question, and whether it is correct.
 */
export type Choice = { 
/**
 * Its key, unique in its question: lowercase letters, digits, `-` and
 * `_`, starting with a letter or a digit.
 */
key: string, 
/**
 * What it says.
 */
text: string, 
/**
 * Whether choosing it is right. False when left out.
 */
correct: boolean, };

/**
 * Where a player reads a video, and until when.
 */
export type Address = { 
/**
 * The address.
 */
url: string, 
/**
 * When it stops being valid.
 */
expires_at: string, };

/**
 * Why a write is refused: the part of what was sent it is about, a code
 * that stays the same whatever the reason says, and the reason, in
 * English. Serialized as `{"part": …, "code": …, "reason": …}`; a front
 * end shows its own words for the code beside the part.
 *
 * A part is a path into a version's `Content` — `title`,
 * `settings.attempts`, `syllabus[2].questions[0].choices[1].text` — or
 * `version` or `course` when what is refused is the write itself. What a
 * learner does is refused at `learner`, `honor_code`, `quiz`, `attempt`,
 * `enrollment`, or an answer: `answers[1].choices`.
 *
 * ```
 * use magic_certifications::{Content, InvalidCode};
 *
 * let refused = Content::new(" ").check().unwrap_err();
 * assert_eq!((refused.part(), refused.code()), ("title", InvalidCode::Empty));
 * assert_eq!(
 *     serde_json::to_value(&refused).unwrap(),
 *     serde_json::json!({"part": "title", "code": "empty", "reason": "is empty"}),
 * );
 * ```
 */
export type Invalid = { 
/**
 * The part of what was sent: a path into a version's content, such as
 * `syllabus[2].questions[0].text`, or `version` or `course` when what
 * is refused is the write itself; for what a learner does, `learner`,
 * `honor_code`, `quiz`, `attempt`, `enrollment` or an answer, such as
 * `answers[1].choices`.
 */
part: string, 
/**
 * What is wrong there, as a code.
 */
code: InvalidCode, 
/**
 * What is wrong there, in English.
 */
reason: string, };

/**
 * What is wrong with a part of a write, as a code a front end words in
 * its language.
 */
export type InvalidCode = "empty" | "too_long" | "character" | "too_many" | "too_few" | "out_of_range" | "key" | "duplicate_key" | "no_correct_choice" | "single_choice" | "draws" | "no_quiz" | "no_video" | "published" | "draft_open" | "not_published" | "honor_code" | "attempts_spent" | "attempt_open" | "submitted" | "claimed" | "failed" | "below_passing" | "not_asked" | "no_choice" | "number" | "revoked" | "stale";

/**
 * An enrollment, as the application names it.
 */
export type EnrollmentId = number;

/**
 * An attempt of a quiz, as the application names it.
 */
export type AttemptId = number;

/**
 * A learner enrolled in a course, in the version that was its newest
 * published when they were: they keep it until the application moves the
 * course's enrollments to a newer one
 * (`enrollments::advance`).
 */
export type Enrollment = { 
/**
 * The enrollment.
 */
id: EnrollmentId, 
/**
 * The course.
 */
course: CourseId, 
/**
 * The number of the version it takes.
 */
version: number, 
/**
 * Who takes it, as the application names them.
 */
learner: string, 
/**
 * When they were enrolled.
 */
enrolled_at: string, 
/**
 * When the certificate was claimed; none before.
 */
claimed_at: string | null, 
/**
 * The final grade the certificate was claimed with, which no longer
 * moves, with one decimal; none before.
 */
grade: number | null, };

/**
 * Where an enrollment stands: on each quiz of its version, and as a whole.
 */
export type Progress = { 
/**
 * The enrollment.
 */
enrollment: Enrollment, 
/**
 * Each quiz of its version, in the order of the syllabus.
 */
quizzes: Array<QuizProgress>, 
/**
 * The keys of the lessons of its version its learner has seen, as the
 * application said, in the order of the syllabus. It grades nothing: a
 * quiz is taken whatever was seen.
 */
seen: Array<string>, 
/**
 * How many of its steps are done: the lessons seen and the quizzes
 * with an attempt submitted. It says how far along the course is, and
 * grades nothing.
 */
done: number, 
/**
 * How many steps its version has: its lessons and its quizzes. A
 * section is no step.
 */
steps: number, 
/**
 * The final grade, with one decimal: the plain average of the quizzes'
 * grades, a quiz never taken counting as 0; once claimed, the grade it
 * was claimed with. The status says whether it certifies, compared
 * unrounded: 79.96 is shown as 80.0 and does not certify at 80.
 */
grade: number, 
/**
 * Where it stands.
 */
status: Status, };

/**
 * Where an enrollment stands on one quiz.
 */
export type QuizProgress = { 
/**
 * The quiz's key.
 */
quiz: string, 
/**
 * The quiz's title.
 */
title: string, 
/**
 * The attempts submitted.
 */
attempts: number, 
/**
 * The attempts that may still be submitted, the one open among them.
 */
attempts_left: number, 
/**
 * The best of the attempts submitted, the quiz's grade; none before
 * the first.
 */
best: Score | null, 
/**
 * The attempt started and not submitted, if one is.
 */
open: AttemptId | null, };

/**
 * Where an enrollment stands.
 */
export type Status = "in_progress" | "claimable" | "claimed" | "failed";

/**
 * What an attempt scored: the questions answered right, of those asked.
 *
 * ```
 * use magic_certifications::Score;
 *
 * assert_eq!(Score::new(4, 5).percent(), 80.0);
 * assert_eq!(Score::new(0, 0).percent(), 0.0);
 * ```
 */
export type Score = { 
/**
 * The questions answered right.
 */
correct: number, 
/**
 * The questions asked.
 */
asked: number, };

/**
 * An attempt of a quiz: the questions it drew, in the order it asks them,
 * and, once submitted, how it went.
 */
export type Attempt = { 
/**
 * The attempt.
 */
id: AttemptId, 
/**
 * The enrollment it is of.
 */
enrollment: EnrollmentId, 
/**
 * The quiz's key.
 */
quiz: string, 
/**
 * The number of the version it was started in, whose quiz it asks and
 * is graded by: the enrollment's own, unless it was moved to a newer
 * one since.
 */
version: number, 
/**
 * Which of the quiz's attempts it is, from 1.
 */
number: number, 
/**
 * When the learner accepted the honor code, as it was started.
 */
honor_code_accepted_at: string, 
/**
 * When it was started.
 */
started_at: string, 
/**
 * When it was submitted; none while it is open.
 */
submitted_at: string | null, 
/**
 * The questions it drew, in the order it asks them.
 */
questions: Array<AskedQuestion>, 
/**
 * The answers saved on it while it is open, for its learner to
 * continue it where it was left; none once it is submitted, when the
 * outcome says what was chosen.
 */
saved: Array<Answer>, 
/**
 * How it went; none while it is open.
 */
outcome: Outcome | null, };

/**
 * A question as an attempt asks it: its choices, and not which are
 * correct.
 */
export type AskedQuestion = { 
/**
 * Its key.
 */
key: string, 
/**
 * What it asks.
 */
text: string, 
/**
 * Whether it takes any number of choices, not only one.
 */
multiple: boolean, 
/**
 * Its choices, in the order they are shown.
 */
choices: Array<AskedChoice>, };

/**
 * A choice as an attempt shows it: what it says, and not whether it is
 * correct.
 */
export type AskedChoice = { 
/**
 * Its key.
 */
key: string, 
/**
 * What it says.
 */
text: string, };

/**
 * A learner's answer to a question of an attempt: the choices they chose.
 * A question left unanswered is answered wrong.
 *
 * ```
 * use magic_certifications::Answer;
 *
 * let answer: Answer =
 *     serde_json::from_value(serde_json::json!({"question": "q1", "choices": ["yes"]})).unwrap();
 * assert_eq!(answer, Answer::new("q1", ["yes"]));
 * ```
 */
export type Answer = { 
/**
 * The question's key.
 */
question: string, 
/**
 * The keys of the choices chosen: one at most for a single-choice
 * question.
 */
choices: Array<ChoiceKey>, };

/**
 * The key of a choice, in a list of them.
 */
export type ChoiceKey = string;

/**
 * How a submitted attempt went: its score, and each question it asked,
 * what was chosen and whether that was right — never which choices are
 * correct.
 */
export type Outcome = { 
/**
 * The questions answered right, of those asked.
 */
score: Score, 
/**
 * Each question asked, in the order it was.
 */
answers: Array<Marked>, };

/**
 * A question of a submitted attempt: what was chosen, and whether it was
 * right.
 */
export type Marked = { 
/**
 * The question's key.
 */
question: string, 
/**
 * The keys of the choices chosen; none when it was left unanswered.
 */
choices: Array<ChoiceKey>, 
/**
 * Whether exactly the correct choices were chosen.
 */
right: boolean, };

/**
 * Where an enrollment stands on one quiz of its version: the best of the
 * attempts it submitted, and how many it may still submit — one that is
 * open counts among those.
 */
export type QuizStanding = { 
/**
 * The best of its submitted attempts; none before the first.
 */
best: Score | null, 
/**
 * How many attempts it may still submit.
 */
attempts_left: number, };

/**
 * A version as its learner takes it: what it teaches, its lessons, and
 * its quizzes without their questions, which only an attempt asks — and
 * never with which choices are correct.
 */
export type Coursework = { 
/**
 * The course.
 */
course: CourseId, 
/**
 * The number of the version.
 */
version: number, 
/**
 * The title of the course, as this version gives it.
 */
title: string, 
/**
 * What the course is about; may be empty.
 */
summary: string, 
/**
 * The settings it is graded by.
 */
settings: Settings, 
/**
 * Its lessons and quizzes, in the order they are taken, and the
 * sections that head them.
 */
syllabus: Array<Step>, };

/**
 * A step of a syllabus as its learner takes it: a lesson to watch, a quiz
 * to take, whose questions only an attempt asks, or a section, the heading
 * of the steps after it.
 */
export type Step = { "kind": "lesson" } & Lesson | { "kind": "quiz" } & QuizOutline | { "kind": "section" } & Section;

/**
 * A quiz as its learner sees it before an attempt: what it is about and
 * how many questions an attempt asks, and none of its questions.
 */
export type QuizOutline = { 
/**
 * Its key, unique in its syllabus.
 */
key: string, 
/**
 * Its title.
 */
title: string, 
/**
 * What it asks about; may be empty.
 */
description: string, 
/**
 * How many questions an attempt asks.
 */
draws: number, };

/**
 * A certificate, as the application names it.
 */
export type CertificateId = number;

/**
 * The number of a certificate, unique and never issued again: nine
 * characters of `0`–`9` and `A`–`Z` but `I`, `L`, `O` and `U`, written in
 * three groups of three, `7KQ-2M9-XA0`. The eight first are drawn at
 * random; the last checks them (Luhn mod 32), so that a character typed
 * wrong, or two next to each other swapped, is told apart from a number
 * that is not issued. An application may write it after a prefix of its
 * own, which it takes off before it parses one.
 *
 * ```
 * use magic_certifications::CertificateNumber;
 *
 * let number = CertificateNumber::parse("7kq 2m9 xa").unwrap_err();
 * assert_eq!(number.part(), "number");
 * let mut first = |_bound: usize| 0;
 * let drawn = CertificateNumber::draw(&mut first);
 * assert_eq!(drawn.as_str(), "000-000-000");
 * // Read as it is typed: lowercase, spaces, and O for 0.
 * assert_eq!(CertificateNumber::parse(" ooo 000-ooo ").unwrap(), drawn);
 * ```
 */
export type CertificateNumber = string;

/**
 * A certificate: issued to the holder of an enrollment that certified,
 * theirs whatever happens to who paid for it, valid for the course's
 * months, and in the public registry only while its holder agrees.
 */
export type Certificate = { 
/**
 * The certificate.
 */
id: CertificateId, 
/**
 * Its number, unique and never issued again.
 */
number: CertificateNumber, 
/**
 * The enrollment that certified.
 */
enrollment: EnrollmentId, 
/**
 * Who holds it, as the application names them: the enrollment's
 * learner.
 */
learner: string, 
/**
 * The holder's name, as it is printed.
 */
holder: string, 
/**
 * The course.
 */
course: CourseId, 
/**
 * The number of the version the enrollment took.
 */
version: number, 
/**
 * The title of the course, as that version has it.
 */
title: string, 
/**
 * The final grade it certified with, with one decimal.
 */
grade: number, 
/**
 * The day it was issued.
 */
issued_on: string, 
/**
 * The last day it is valid.
 */
expires_on: string, 
/**
 * When its holder agreed to be listed in the public registry; none
 * while they do not.
 */
listed_at: string | null, 
/**
 * When it was revoked; none while it is not.
 */
revoked_at: string | null, 
/**
 * Why it was revoked; none while it is not.
 */
revocation: string | null, };

/**
 * Whether a certificate is valid, on a day.
 */
export type Validity = "valid" | "expired" | "revoked";

/**
 * A certificate as the public registry lists it: valid, and its holder
 * agreed.
 */
export type Listing = { 
/**
 * Its number.
 */
number: CertificateNumber, 
/**
 * The holder's name.
 */
holder: string, 
/**
 * The title of the course.
 */
title: string, 
/**
 * The day it was issued.
 */
issued_on: string, 
/**
 * The last day it is valid.
 */
expires_on: string, };

/**
 * A page of the public registry, and how many it lists in all.
 */
export type Listed = { 
/**
 * The certificates of the page.
 */
listings: Array<Listing>, 
/**
 * How many match the search, on every page.
 */
total: number, };

/**
 * A page of certificates, as the application's staff search them, and how
 * many there are in all.
 */
export type CertificatePage = { 
/**
 * The certificates of the page.
 */
certificates: Array<Certificate>, 
/**
 * How many match the search, on every page.
 */
total: number, };

/**
 * What the public registry answers for a number: whether it is valid, and
 * its holder's name only when they agreed to be listed.
 */
export type Verification = { 
/**
 * Its number.
 */
number: CertificateNumber, 
/**
 * Whether it is valid on the day it is read.
 */
validity: Validity, 
/**
 * The title of the course.
 */
title: string, 
/**
 * The day it was issued.
 */
issued_on: string, 
/**
 * The last day it is valid.
 */
expires_on: string, 
/**
 * The holder's name, when they agreed to be listed and it is not
 * revoked; none otherwise.
 */
holder: string | null, };

/**
 * A feature of the application, as the application lists it: a key that
 * names it for good, a title, and a fingerprint that changes whenever
 * what the feature does changes. What a feature is, the crate does not
 * know: a file of the application's specification, a screen, a page of
 * its manual.
 *
 * ```
 * use magic_certifications::Feature;
 *
 * let feature = Feature::new("orders/create", "Create an order", "3f2a91");
 * assert_eq!(feature.check("features[0]"), Ok(()));
 * assert!(Feature::new("orders/create", "Create an order", " ").check("features[0]").is_err());
 * ```
 */
export type Feature = { 
/**
 * Its key, unique in the application's list, which never changes.
 */
key: string, 
/**
 * Its title.
 */
title: string, 
/**
 * What it does, as a fingerprint: another whenever that changes.
 */
fingerprint: string, };

/**
 * A feature a lesson covers, with its fingerprint as it was when the
 * lesson was linked to it, or when its video was last confirmed.
 */
export type Link = { 
/**
 * The feature's key.
 */
feature: string, 
/**
 * Its fingerprint, as it was when the lesson was linked to it or its
 * video was last confirmed.
 */
fingerprint: string, 
/**
 * Its title, as it was then: what it is still called once the
 * application no longer lists it. Empty for a link made before titles
 * were kept, until the lesson is linked or confirmed again.
 */
title: string, };

/**
 * Whether a feature a lesson covers is still what its video shows, by
 * the application's list of now.
 */
export type Situation = "unchanged" | "changed" | "gone";

/**
 * A feature a lesson covers, as it is now: its title, and whether it is
 * still what the lesson's video shows.
 */
export type LinkedFeature = { 
/**
 * The feature's key.
 */
feature: string, 
/**
 * Its title: as the application lists it now, or, once it no longer
 * does, as the link kept it — empty when the link kept none.
 */
title: string, 
/**
 * Whether it is still what the lesson's video shows.
 */
situation: Situation, };

/**
 * A lesson of a version, and the features it covers.
 */
export type LessonFeatures = { 
/**
 * The lesson's key.
 */
lesson: string, 
/**
 * The lesson's title.
 */
title: string, 
/**
 * The features it covers, ordered by key.
 */
features: Array<Link>, };

/**
 * A version of a course and its lessons, each with the features it covers.
 */
export type VersionLessons = { 
/**
 * The version's number.
 */
number: number, 
/**
 * Its lessons, in the order of its syllabus.
 */
lessons: Array<LessonFeatures>, };

/**
 * A feature of the application's list that a lesson covers, at least.
 */
export type Covered = { 
/**
 * The feature's key.
 */
key: string, 
/**
 * The feature's title, as the application lists it.
 */
title: string, 
/**
 * The keys of the lessons that cover it, in the order of the
 * syllabus.
 */
lessons: Array<string>, };

/**
 * A lesson whose video may no longer show what the application does: a
 * feature it covers changed since, or left the application's list.
 */
export type Stale = { 
/**
 * The lesson's key.
 */
lesson: string, 
/**
 * The lesson's title.
 */
title: string, 
/**
 * The features it covers whose fingerprint changed, as the
 * application lists them now, in the order of the lesson's.
 */
changed: Array<Feature>, 
/**
 * The keys of the features it covers that the application no longer
 * lists, in the order of the lesson's.
 */
gone: Array<string>, };

/**
 * How much of the application's features a version's videos cover, and
 * which of its lessons are stale.
 *
 * ```
 * use magic_certifications::{Coverage, Feature, LessonFeatures};
 *
 * let features = [
 *     Feature::new("orders/create", "Create an order", "a1"),
 *     Feature::new("orders/cancel", "Cancel an order", "b1"),
 * ];
 * let coverage = Coverage::of(&[], &features);
 * assert_eq!((coverage.covered.len(), coverage.uncovered.len()), (0, 2));
 * assert_eq!(coverage.share, Some(0.0));
 * assert_eq!(Coverage::of(&[], &[]).share, None);
 * ```
 */
export type Coverage = { 
/**
 * The features of the application's list that a lesson covers, in the
 * list's order.
 */
covered: Array<Covered>, 
/**
 * The features of the application's list that no lesson covers, in
 * the list's order.
 */
uncovered: Array<Feature>, 
/**
 * The features covered over the features listed, from 0 to 100 with
 * one decimal, halves away from zero; none when the list has none.
 */
share: number | null, 
/**
 * The lessons whose video may no longer show what the application
 * does, in the order of the syllabus.
 */
stale: Array<Stale>, };
