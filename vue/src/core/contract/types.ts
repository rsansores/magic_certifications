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
 * The title of its newest version, published or not.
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
 * Its lessons and quizzes, in the order they are taken.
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
 *     }),
 * );
 * ```
 */
export type Item = { "kind": "lesson" } & Lesson | { "kind": "quiz" } & Quiz;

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
 * application's storage reads to give a player an address.
 */
video: string, };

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
 * How many questions of its pool an attempt draws: at least 1, and no
 * more than the pool holds.
 */
draws: number, 
/**
 * Its pool of questions.
 */
questions: Array<Question>, };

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
 * `version` or `course` when what is refused is the write itself.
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
 * is refused is the write itself.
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
export type InvalidCode = "empty" | "too_long" | "character" | "too_many" | "too_few" | "out_of_range" | "key" | "duplicate_key" | "no_correct_choice" | "single_choice" | "draws" | "no_quiz" | "published" | "draft_open";
