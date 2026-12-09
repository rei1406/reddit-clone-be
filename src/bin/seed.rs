//! Seeder: loads `seeds/seed.sql` into the database.
//!
//! Run on demand: `cargo run --bin seed`. Kept out of the migrations so a plain
//! `cargo run` (migrations only) never inserts dummy data. Requires the schema
//! to already exist, so run the app/server once first.

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let pool = sqlx::PgPool::connect(&database_url)
        .await
        .expect("failed to connect to database");

    sqlx::raw_sql(include_str!("../../seeds/seed.sql"))
        .execute(&pool)
        .await
        .expect("failed to run seed");

    println!("seeded");
}
