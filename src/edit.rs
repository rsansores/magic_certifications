//! A draft edited part by part: a lesson, a quiz, a section or a question
//! added, replaced, moved or removed in a [`Content`], each by its key,
//! which never changes, and each checked as the whole content is before it
//! is saved — an edit that is refused leaves the content as it was.
//! [`courses::edit`](crate::courses::edit) makes one, or several, on a draft
//! in the database.

use crate::model::{Content, Item, Question, Quiz};
use crate::Error;

impl Content {
    /// Where the lesson, quiz or section `key` is, as a refusal names it:
    /// `syllabus[3]`. None when the syllabus has none of the key.
    #[must_use]
    pub fn part_of(&self, key: &str) -> Option<String> {
        let at = self.position(key)?;
        Some(format!("syllabus[{at}]"))
    }

    /// Where the question `question` of the quiz `quiz` is, as a refusal
    /// names it: `syllabus[3].questions[0]`. None when there is none.
    #[must_use]
    pub fn question_part(&self, quiz: &str, question: &str) -> Option<String> {
        let at = self.position(quiz)?;
        let Item::Quiz(found) = &self.syllabus[at] else {
            return None;
        };
        let asked = found.questions.iter().position(|q| q.key == question)?;
        Some(format!("syllabus[{at}].questions[{asked}]"))
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.syllabus.iter().position(|item| item.key() == key)
    }

    /// Makes `change` on a copy, and keeps it only when the content still
    /// [checks](Content::check).
    fn changed<T>(
        &mut self,
        change: impl FnOnce(&mut Content) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut next = self.clone();
        let out = change(&mut next)?;
        next.check()?;
        *self = next;
        Ok(out)
    }

    fn quiz_mut(&mut self, key: &str) -> Result<&mut Quiz, Error> {
        self.syllabus
            .iter_mut()
            .find_map(|item| match item {
                Item::Quiz(quiz) if quiz.key == key => Some(quiz),
                _ => None,
            })
            .ok_or_else(|| Error::NoQuiz(key.to_owned()))
    }

    /// Adds `item` at the end of the syllabus, under its last section when
    /// it has any ([`Content::move_item`] places it elsewhere).
    ///
    /// ```
    /// use magic_certifications::{Content, Item, Lesson, Section};
    ///
    /// let mut draft = Content::new("Using the app");
    /// draft.add(Item::Section(Section::new("start", "Getting started"))).unwrap();
    /// draft.add(Item::Lesson(Lesson::new("welcome", "Welcome", ""))).unwrap();
    /// assert_eq!(draft.part_of("welcome").as_deref(), Some("syllabus[1]"));
    /// // A key the syllabus has already is refused, and nothing changes.
    /// assert!(draft.add(Item::Section(Section::new("welcome", "Again"))).is_err());
    /// assert_eq!(draft.syllabus.len(), 2);
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when the content no longer
    /// [checks](Content::check): the item itself, at `syllabus[i]…`, its key
    /// another's, or a syllabus of more than
    /// [`MOST_ITEMS`](crate::limits::MOST_ITEMS).
    pub fn add(&mut self, item: Item) -> Result<(), Error> {
        self.changed(|content| {
            content.syllabus.push(item);
            Ok(())
        })
    }

    /// Replaces the lesson, quiz or section of `item`'s key with `item`,
    /// where it is: its key stays, and so does its kind. A quiz is replaced
    /// with its pool; one question of it with [`Content::set_question`].
    ///
    /// # Errors
    ///
    /// [`Error::NoLesson`], [`Error::NoQuiz`] or [`Error::NoSection`] when
    /// the syllabus has none of that key and kind; [`Error::Refused`] when
    /// the content no longer [checks](Content::check).
    pub fn set(&mut self, item: Item) -> Result<(), Error> {
        self.changed(|content| {
            let key = item.key().to_owned();
            let held = content
                .syllabus
                .iter_mut()
                .find(|held| held.key() == key)
                .filter(|held| std::mem::discriminant(*held) == std::mem::discriminant(&item));
            match held {
                Some(held) => {
                    *held = item;
                    Ok(())
                }
                None => Err(match item {
                    Item::Lesson(_) => Error::NoLesson(key),
                    Item::Quiz(_) => Error::NoQuiz(key),
                    Item::Section(_) => Error::NoSection(key),
                }),
            }
        })
    }

    /// Removes the lesson, quiz or section `key`, and answers it. A
    /// section is removed alone: the lessons and quizzes under it stay
    /// where they are, under the section before it, or under none.
    ///
    /// # Errors
    ///
    /// [`Error::NoItem`].
    pub fn remove(&mut self, key: &str) -> Result<Item, Error> {
        self.changed(|content| {
            let at = content
                .position(key)
                .ok_or_else(|| Error::NoItem(key.to_owned()))?;
            Ok(content.syllabus.remove(at))
        })
    }

    /// Moves the lesson or quiz `key` to `position`, from 0: among the
    /// lessons and quizzes of the section `section` when one is given — 0
    /// is right under its heading — and in the whole syllabus otherwise,
    /// counted without the item moved. A position past the end is the end.
    ///
    /// ```
    /// use magic_certifications::{Content, Item, Lesson, Section};
    ///
    /// let mut draft = Content::new("Using the app")
    ///     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "")))
    ///     .item(Item::Section(Section::new("start", "Getting started")))
    ///     .item(Item::Lesson(Lesson::new("orders", "Orders", "")));
    /// draft.move_item("welcome", 1, Some("start")).unwrap();
    /// let keys: Vec<&str> = draft.syllabus.iter().map(Item::key).collect();
    /// assert_eq!(keys, ["start", "orders", "welcome"]);
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::NoItem`] when the syllabus has no lesson nor quiz of the
    /// key — a section moves with [`Content::move_section`];
    /// [`Error::NoSection`].
    pub fn move_item(
        &mut self,
        key: &str,
        position: usize,
        section: Option<&str>,
    ) -> Result<(), Error> {
        self.changed(|content| {
            let at = content
                .position(key)
                .filter(|at| !matches!(content.syllabus[*at], Item::Section(_)))
                .ok_or_else(|| Error::NoItem(key.to_owned()))?;
            let item = content.syllabus.remove(at);
            let syllabus = &mut content.syllabus;
            let to = match section {
                None => position.min(syllabus.len()),
                Some(section) => {
                    let heading = syllabus
                        .iter()
                        .position(|i| matches!(i, Item::Section(s) if s.key == section))
                        .ok_or_else(|| Error::NoSection(section.to_owned()))?;
                    let holds = syllabus[heading + 1..]
                        .iter()
                        .take_while(|i| !matches!(i, Item::Section(_)))
                        .count();
                    heading + 1 + position.min(holds)
                }
            };
            syllabus.insert(to, item);
            Ok(())
        })
    }

    /// Moves the section `key`, with the lessons and quizzes under it, to
    /// `position` among the sections, from 0. A position past the last is
    /// the last. What comes before the first section stays first.
    ///
    /// # Errors
    ///
    /// [`Error::NoSection`].
    pub fn move_section(&mut self, key: &str, position: usize) -> Result<(), Error> {
        self.changed(|content| {
            let is_section = |item: &Item| matches!(item, Item::Section(_));
            let start = content
                .syllabus
                .iter()
                .position(|i| matches!(i, Item::Section(s) if s.key == key))
                .ok_or_else(|| Error::NoSection(key.to_owned()))?;
            let end = content.syllabus[start + 1..]
                .iter()
                .position(is_section)
                .map_or(content.syllabus.len(), |next| start + 1 + next);
            let block: Vec<Item> = content.syllabus.drain(start..end).collect();
            // Where the section now at `position` starts, or the end.
            let to = content
                .syllabus
                .iter()
                .enumerate()
                .filter(|(_, item)| is_section(item))
                .map(|(at, _)| at)
                .nth(position)
                .unwrap_or(content.syllabus.len());
            content.syllabus.splice(to..to, block);
            Ok(())
        })
    }

    /// Adds `question` at the end of the pool of the quiz `quiz`.
    ///
    /// # Errors
    ///
    /// [`Error::NoQuiz`]; [`Error::Refused`] when the content no longer
    /// [checks](Content::check): the question itself, at
    /// `syllabus[i].questions[j]…`, its key another's, or a pool of more
    /// than [`MOST_QUESTIONS`](crate::limits::MOST_QUESTIONS).
    pub fn add_question(&mut self, quiz: &str, question: Question) -> Result<(), Error> {
        self.changed(|content| {
            content.quiz_mut(quiz)?.questions.push(question);
            Ok(())
        })
    }

    /// Replaces the question of `question`'s key in the pool of the quiz
    /// `quiz` with `question`, where it is: its key stays.
    ///
    /// # Errors
    ///
    /// [`Error::NoQuiz`]; [`Error::NoQuestion`]; [`Error::Refused`] when the
    /// content no longer [checks](Content::check).
    pub fn set_question(&mut self, quiz: &str, question: Question) -> Result<(), Error> {
        self.changed(|content| {
            let held = content
                .quiz_mut(quiz)?
                .questions
                .iter_mut()
                .find(|held| held.key == question.key)
                .ok_or_else(|| Error::NoQuestion(question.key.clone()))?;
            *held = question;
            Ok(())
        })
    }

    /// Moves the question `question` of the quiz `quiz` to `position` in
    /// its pool, from 0. A position past the end is the end.
    ///
    /// # Errors
    ///
    /// [`Error::NoQuiz`]; [`Error::NoQuestion`].
    pub fn move_question(
        &mut self,
        quiz: &str,
        question: &str,
        position: usize,
    ) -> Result<(), Error> {
        self.changed(|content| {
            let questions = &mut content.quiz_mut(quiz)?.questions;
            let at = questions
                .iter()
                .position(|q| q.key == question)
                .ok_or_else(|| Error::NoQuestion(question.to_owned()))?;
            let moved = questions.remove(at);
            questions.insert(position.min(questions.len()), moved);
            Ok(())
        })
    }

    /// Removes the question `question` from the pool of the quiz `quiz`,
    /// and answers it. A draft's quiz may hold fewer questions than it
    /// draws: publishing refuses it ([`Content::publish_faults`]).
    ///
    /// # Errors
    ///
    /// [`Error::NoQuiz`]; [`Error::NoQuestion`].
    pub fn remove_question(&mut self, quiz: &str, question: &str) -> Result<Question, Error> {
        self.changed(|content| {
            let questions = &mut content.quiz_mut(quiz)?.questions;
            let at = questions
                .iter()
                .position(|q| q.key == question)
                .ok_or_else(|| Error::NoQuestion(question.to_owned()))?;
            Ok(questions.remove(at))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::{content, question};
    use crate::{Content, Error, InvalidCode, Item, Lesson, Quiz, Section};

    fn keys(content: &Content) -> Vec<&str> {
        content.syllabus.iter().map(Item::key).collect()
    }

    fn refused<T: std::fmt::Debug>(result: Result<T, Error>) -> (String, InvalidCode) {
        match result {
            Err(Error::Refused(invalid)) => (invalid.part().to_owned(), invalid.code()),
            other => panic!("not refused: {other:?}"),
        }
    }

    /// `a`, then the section `one` over `b` and `c`, then `two` over `d`.
    fn sectioned() -> Content {
        let lesson = |key: &str| Item::Lesson(Lesson::new(key, key, ""));
        Content::new("Course")
            .item(lesson("a"))
            .item(Item::Section(Section::new("one", "One")))
            .item(lesson("b"))
            .item(lesson("c"))
            .item(Item::Section(Section::new("two", "Two")))
            .item(lesson("d"))
    }

    #[test]
    fn an_item_is_added_at_the_end_and_checked_as_the_whole_content_is() {
        let mut draft = content();
        draft
            .add(Item::Lesson(Lesson::new("next", "Next", "")))
            .unwrap();
        assert_eq!(keys(&draft), ["welcome", "basics", "next"]);
        assert_eq!(draft.part_of("next").as_deref(), Some("syllabus[2]"));
        assert_eq!(draft.part_of("gone"), None);

        let before = draft.clone();
        assert_eq!(
            refused(draft.add(Item::Lesson(Lesson::new("welcome", "Again", "")))),
            ("syllabus[3].key".into(), InvalidCode::DuplicateKey)
        );
        assert_eq!(
            refused(draft.add(Item::Quiz(Quiz::new("more", "More", 0)))),
            ("syllabus[3].draws".into(), InvalidCode::Draws)
        );
        assert_eq!(draft, before);

        let mut full = Content::new("Full");
        for i in 0..crate::limits::MOST_ITEMS {
            full.syllabus
                .push(Item::Lesson(Lesson::new(format!("l{i}"), "Lesson", "")));
        }
        assert_eq!(
            refused(full.add(Item::Lesson(Lesson::new("one-more", "Lesson", "")))),
            ("syllabus".into(), InvalidCode::TooMany)
        );
    }

    #[test]
    fn an_item_is_replaced_where_it_is_by_its_key_and_its_kind() {
        let mut draft = content();
        draft
            .set(Item::Lesson(
                Lesson::new("welcome", "Welcome back", "videos/again.mp4").duration(90),
            ))
            .unwrap();
        assert_eq!(keys(&draft), ["welcome", "basics"]);
        assert_eq!(draft.syllabus[0].title(), "Welcome back");

        let before = draft.clone();
        assert_eq!(
            refused(draft.set(Item::Lesson(Lesson::new("welcome", " ", "")))),
            ("syllabus[0].title".into(), InvalidCode::Empty)
        );
        assert!(matches!(
            draft.set(Item::Lesson(Lesson::new("basics", "A quiz's key", ""))),
            Err(Error::NoLesson(key)) if key == "basics"
        ));
        assert!(matches!(
            draft.set(Item::Quiz(Quiz::new("welcome", "A lesson's key", 1))),
            Err(Error::NoQuiz(key)) if key == "welcome"
        ));
        assert!(matches!(
            draft.set(Item::Section(Section::new("nowhere", "No such"))),
            Err(Error::NoSection(key)) if key == "nowhere"
        ));
        assert_eq!(draft, before);
    }

    #[test]
    fn an_item_moves_in_the_syllabus_or_into_a_section() {
        let mut draft = sectioned();
        draft.move_item("d", 0, None).unwrap();
        assert_eq!(keys(&draft), ["d", "a", "one", "b", "c", "two"]);
        // Past the end is the end.
        draft.move_item("d", 99, None).unwrap();
        assert_eq!(keys(&draft), ["a", "one", "b", "c", "two", "d"]);
        // Into a section: right under its heading, between its items, at
        // its end.
        draft.move_item("a", 0, Some("two")).unwrap();
        assert_eq!(keys(&draft), ["one", "b", "c", "two", "a", "d"]);
        draft.move_item("d", 1, Some("one")).unwrap();
        assert_eq!(keys(&draft), ["one", "b", "d", "c", "two", "a"]);
        draft.move_item("a", 99, Some("one")).unwrap();
        assert_eq!(keys(&draft), ["one", "b", "d", "c", "a", "two"]);
        // Within its own section, counted without it.
        draft.move_item("a", 0, Some("one")).unwrap();
        assert_eq!(keys(&draft), ["one", "a", "b", "d", "c", "two"]);

        let before = draft.clone();
        assert!(matches!(
            draft.move_item("one", 0, None),
            Err(Error::NoItem(key)) if key == "one"
        ));
        assert!(matches!(
            draft.move_item("zz", 0, None),
            Err(Error::NoItem(_))
        ));
        assert!(matches!(
            draft.move_item("a", 0, Some("b")),
            Err(Error::NoSection(key)) if key == "b"
        ));
        assert_eq!(draft, before);
    }

    #[test]
    fn a_section_moves_with_its_items_and_is_removed_without_them() {
        let mut draft = sectioned();
        draft.move_section("two", 0).unwrap();
        assert_eq!(keys(&draft), ["a", "two", "d", "one", "b", "c"]);
        draft.move_section("two", 99).unwrap();
        assert_eq!(keys(&draft), ["a", "one", "b", "c", "two", "d"]);
        draft.move_section("one", 1).unwrap();
        assert_eq!(keys(&draft), ["a", "two", "d", "one", "b", "c"]);
        assert!(matches!(
            draft.move_section("a", 0),
            Err(Error::NoSection(key)) if key == "a"
        ));

        // Removed, its items stay, under the section before.
        let removed = draft.remove("one").unwrap();
        assert_eq!(removed.key(), "one");
        assert_eq!(keys(&draft), ["a", "two", "d", "b", "c"]);
        draft.remove("d").unwrap();
        assert_eq!(keys(&draft), ["a", "two", "b", "c"]);
        assert!(matches!(draft.remove("d"), Err(Error::NoItem(key)) if key == "d"));
    }

    #[test]
    fn a_question_is_added_replaced_moved_and_removed_by_its_key() {
        let mut draft = content();
        draft.add_question("basics", question("q4")).unwrap();
        assert_eq!(
            draft.question_part("basics", "q4").as_deref(),
            Some("syllabus[1].questions[3]")
        );
        assert_eq!(draft.question_part("basics", "q9"), None);
        assert_eq!(draft.question_part("welcome", "q1"), None);

        let mut reworded = question("q2");
        reworded.text = "Reworded?".into();
        draft.set_question("basics", reworded).unwrap();
        draft.move_question("basics", "q4", 0).unwrap();
        draft.move_question("basics", "q1", 99).unwrap();
        let Item::Quiz(quiz) = &draft.syllabus[1] else {
            unreachable!()
        };
        let pool: Vec<(&str, &str)> = quiz
            .questions
            .iter()
            .map(|q| (q.key.as_str(), q.text.as_str()))
            .collect();
        assert_eq!(
            pool,
            [
                ("q4", "Question q4?"),
                ("q2", "Reworded?"),
                ("q3", "Question q3?"),
                ("q1", "Question q1?")
            ]
        );

        let before = draft.clone();
        assert_eq!(
            refused(draft.add_question("basics", question("q3"))),
            (
                "syllabus[1].questions[4].key".into(),
                InvalidCode::DuplicateKey
            )
        );
        let mut none_correct = question("q3");
        none_correct.choices[0].correct = false;
        let refusal = draft.set_question("basics", none_correct).unwrap_err();
        let Error::Refused(refusal) = refusal else {
            unreachable!()
        };
        assert_eq!(refusal.code(), InvalidCode::NoCorrectChoice);
        let part = draft.question_part("basics", "q3").unwrap();
        assert_eq!(refusal.within(&part), Some("choices"));
        assert_eq!(refusal.within("syllabus[1].questions[20]"), None);
        assert!(matches!(
            draft.add_question("welcome", question("q9")),
            Err(Error::NoQuiz(key)) if key == "welcome"
        ));
        assert!(matches!(
            draft.set_question("basics", question("q9")),
            Err(Error::NoQuestion(key)) if key == "q9"
        ));
        assert!(matches!(
            draft.move_question("basics", "q9", 0),
            Err(Error::NoQuestion(_))
        ));
        assert!(matches!(
            draft.remove_question("basics", "q9"),
            Err(Error::NoQuestion(_))
        ));
        assert_eq!(draft, before);

        // A draft's pool may hold fewer than it draws: publishing says so.
        for key in ["q1", "q2", "q3"] {
            draft.remove_question("basics", key).unwrap();
        }
        assert_eq!(draft.publish_faults().len(), 1);
    }
}
