use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::Serialize;
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};
use std::env;

// `FromRow` allows `sqlx` to map columns from a PostgreSQL row directly
// into fields of this Rust struct by matching their names.
#[derive(Serialize, FromRow)]
struct Part {
    id: i32,
    sku: String,
    name: String,
    category: String,
    specs: String,
    // Always store money as integer minor units (grosze/cents) to avoid float rounding bugs.
    price_grosze: i64,
    stock_available: i32,
    stock_reserved: i32,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "rythm-lab",
    })
}

// `State(pool): State<PgPool>` extracts the shared database connection pool
// attached to the `Router` in `main()`.
// Returning `Result<OkType, ErrType>` lets Axum automatically send `200 OK` with JSON
// on success, or `500 Internal Server Error` if the database query fails.
async fn list_parts(State(pool): State<PgPool>) -> Result<Json<Vec<Part>>, StatusCode> {
    let parts = sqlx::query_as::<_, Part>(
        "SELECT id, sku, name, category, specs, price_grosze, stock_available, stock_reserved
         FROM parts
         ORDER BY id ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|err| {
        eprintln!("Database error while fetching parts: {err}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(parts))
}

#[tokio::main]
async fn main() {
    // Load variables from `.env` file into the process environment.
    dotenvy::dotenv().ok();

    let database_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env or environment variables");

    // Create a connection pool (`PgPool`). Opening a new TCP/TLS connection to Postgres
    // for every HTTP request is slow; a pool keeps up to 5 connections open and reuses them.
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to connect to PostgreSQL");

    // Automatically run any pending SQL files from `./migrations` at startup.
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run database migrations");

    // `.with_state(pool)` makes the connection pool available to all route handlers.
    // `PgPool` uses an `Arc` internally, so cloning it per request is cheap (pointer copy).
    let app = Router::new()
        .route("/", get(health_check))
        .route("/health", get(health_check))
        .route("/api/parts", get(list_parts))
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    println!("Server rythm-lab running on http://localhost:3000");

    axum::serve(listener, app)
        .await
        .expect("Server encountered a fatal error");
}
