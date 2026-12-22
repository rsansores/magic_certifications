//! The crate's tables, in the schema `magic_certifications`: a list of
//! steps, each as released and never edited, one per [`SCHEMA_VERSION`].

use crate::Error;
use sqlx::{PgConnection, PgPool};

/// The version of the crate's tables, in the schema
/// `magic_certifications`: [`verify`] refuses a database that installed
/// another.
pub const SCHEMA_VERSION: i32 = 7;

/// The steps, in order: the `n`th (from 1) brings the tables from version
/// `n - 1` to `n`.
const MIGRATIONS: [&str; SCHEMA_VERSION as usize] = [
    include_str!("../sql/postgres/1.sql"),
    include_str!("../sql/postgres/2.sql"),
    include_str!("../sql/postgres/3.sql"),
    include_str!("../sql/postgres/4.sql"),
    include_str!("../sql/postgres/5.sql"),
    include_str!("../sql/postgres/6.sql"),
    include_str!("../sql/postgres/7.sql"),
];

/// Installs and upgrades one process at a time ("CERTINST").
const INSTALL_LOCK: i64 = 0x4345_5254_494e_5354;

/// The step to `version` of the schema, as one SQL script that also
/// records the version it brings the database to — `None` for a version no
/// build of the crate has had. [`install`] runs every step a database
/// lacks; an application with migrations of its own runs each in one of
/// its own, in order, every step up to [`SCHEMA_VERSION`], and each later
/// one when a release brings it (its changelog says). A step is never
/// edited once released.
///
/// ```
/// use magic_certifications::schema;
///
/// let first = schema::migration(1).unwrap();
/// assert!(first.starts_with("-- magic_certifications, schema version 1"));
/// assert_eq!(schema::migration(schema::SCHEMA_VERSION + 1), None);
/// ```
#[must_use]
pub fn migration(version: i32) -> Option<String> {
    let step = MIGRATIONS.get(usize::try_from(version.checked_sub(1)?).ok()?)?;
    Some(format!(
        "{step}\nINSERT INTO magic_certifications.version (id, version) VALUES (1, {version}) \
         ON CONFLICT (id) DO UPDATE SET version = excluded.version;\n"
    ))
}

/// Brings the schema `magic_certifications` to this build's version, in
/// one transaction: one process at a time, every missing step or none.
///
/// # Errors
///
/// [`Error::Schema`] for a schema of a later build, or one of that name
/// that is not the crate's; [`Error::Database`] when a step fails.
pub async fn install(pool: &PgPool) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(INSTALL_LOCK)
        .execute(&mut *tx)
        .await?;
    let installed = version(&mut tx).await?.unwrap_or(0);
    if installed > SCHEMA_VERSION {
        return Err(Error::Schema(format!(
            "the schema magic_certifications is version {installed}, from a later build than \
             this one ({SCHEMA_VERSION})"
        )));
    }
    for step in (installed + 1)..=SCHEMA_VERSION {
        let script = migration(step).expect("a step of this build");
        sqlx::raw_sql(&script).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Refuses a database whose schema is not at this build's version: what an
/// application whose migrations install the schema checks once, as it
/// starts.
///
/// # Errors
///
/// [`Error::Schema`] for a schema not installed, of another version, or not
/// the crate's; [`Error::Database`] when the database cannot be read.
pub async fn verify(conn: &mut PgConnection) -> Result<(), Error> {
    match version(conn).await? {
        Some(v) if v == SCHEMA_VERSION => Ok(()),
        Some(v) if v > SCHEMA_VERSION => Err(Error::Schema(format!(
            "the schema magic_certifications is version {v}, from a later build than this one \
             ({SCHEMA_VERSION}): run that build, or a later one"
        ))),
        v => Err(Error::Schema(format!(
            "the schema magic_certifications is {}, and this build needs version \
             {SCHEMA_VERSION}: `schema::install` brings it there, or a migration of yours runs \
             `schema::migration` for each step",
            v.map_or("not installed".to_owned(), |v| format!("version {v}"))
        ))),
    }
}

/// The version of the schema the database has: `None` when there is none.
/// A schema `magic_certifications` that is not the crate's is refused.
async fn version(conn: &mut PgConnection) -> Result<Option<i32>, Error> {
    let (schema, table): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = 'magic_certifications'), \
                to_regclass('magic_certifications.version') IS NOT NULL",
    )
    .fetch_one(&mut *conn)
    .await?;
    if !schema {
        return Ok(None);
    }
    let version = if table {
        sqlx::query_scalar::<_, i32>(
            "SELECT version FROM magic_certifications.version WHERE id = 1",
        )
        .fetch_optional(&mut *conn)
        .await?
    } else {
        None
    };
    version.map(Some).ok_or_else(|| {
        Error::Schema(
            "the database has a schema named `magic_certifications` that is not this crate's: \
             the crate keeps its tables there, so that one needs another name"
                .to_owned(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_records_its_version() {
        assert!(migration(1).unwrap().contains("VALUES (1, 1)"));
        assert_eq!(migration(0), None);
        assert_eq!(migration(-1), None);
        assert_eq!(migration(SCHEMA_VERSION + 1), None);
    }
}
