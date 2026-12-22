//! A course created, published, and its next version opened and edited, in the
//! database at `DATABASE_URL` (the schema `magic_certifications` installed
//! there if it is not):
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo run --example course
//! ```

use magic_certifications::{
    courses, schema, Choice, Content, Error, Item, Lesson, Question, Quiz, Section,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let pool = sqlx::PgPool::connect(&url).await?;
    schema::install(&pool).await?;
    let mut tx = pool.begin().await?;

    let content = Content::new("Using the app")
        .summary("What everyone who uses the app knows.")
        .item(Item::Section(Section::new("start", "Getting started")))
        .item(Item::Lesson(
            Lesson::new("welcome", "Welcome", "videos/welcome.mp4")
                .description("The app, at a glance.")
                .duration(372),
        ))
        .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(
            Question::new(
                "keeps",
                "What does the app keep?",
                [
                    Choice::new("records", "Your records", true),
                    Choice::new("nothing", "Nothing", false),
                ],
            ),
        )));
    let draft = courses::create(&mut tx, &content).await?;
    let published = courses::publish(&mut tx, draft.course, draft.number, None).await?;
    println!(
        "course {}: version {} published",
        published.course, published.number
    );

    let next = courses::open_draft(&mut tx, published.course).await?;
    println!("version {} opened as a draft", next.number);

    // The draft is edited part by part, each named by its key, from the
    // revision the editor read: a write since then would refuse this one.
    let (edited, part) = courses::edit(
        &mut tx,
        next.course,
        next.number,
        Some(next.revision),
        |content| {
            content.add(Item::Lesson(Lesson::new("orders", "Orders", "")))?;
            content.move_item("orders", 0, Some("start"))?;
            Ok::<_, Error>(content.part_of("orders"))
        },
    )
    .await?;
    println!(
        "revision {}: the lesson is at {part:?}, and {} is left before it is published",
        edited.revision,
        edited.content.publish_faults().len()
    );
    println!("{}", serde_json::to_string_pretty(&edited)?);

    // An example leaves nothing behind.
    tx.rollback().await?;
    Ok(())
}
