//! A course created, published, and its next version opened, in the
//! database at `DATABASE_URL` (the schema `magic_certifications` installed
//! there if it is not):
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo run --example course
//! ```

use magic_certifications::{
    courses, schema, Choice, Content, Item, Lesson, Question, Quiz, Section,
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
    let published = courses::publish(&mut tx, draft.course, draft.number).await?;
    println!(
        "course {}: version {} published",
        published.course, published.number
    );

    let next = courses::open_draft(&mut tx, published.course).await?;
    println!("version {} opened as a draft", next.number);
    println!("{}", serde_json::to_string_pretty(&next)?);

    // An example leaves nothing behind.
    tx.rollback().await?;
    Ok(())
}
