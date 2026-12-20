mod error;
mod inventory;
mod payments;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Serialize;
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};
use std::env;

use crate::error::AppError;

#[derive(Serialize, FromRow)]
struct Part {
    id: i32,
    sku: String,
    name: String,
    category: String,
    specs: String,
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

async fn list_parts(State(pool): State<PgPool>) -> Result<Json<Vec<Part>>, AppError> {
    let parts = sqlx::query_as::<_, Part>(
        "SELECT id, sku, name, category, specs, price_grosze, stock_available, stock_reserved
         FROM parts
         ORDER BY id ASC",
    )
    .fetch_all(&pool)
    .await?;

    Ok(Json(parts))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let database_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env or environment variables");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run database migrations");

    inventory::spawn_expiration_worker(pool.clone());

    let app = Router::new()
        .route("/", get(health_check))
        .route("/health", get(health_check))
        .route("/api/parts", get(list_parts))
        .route("/api/reservations", post(inventory::reserve_part))
        .route("/api/payments/checkout", post(payments::checkout))
        .route("/api/orders", get(payments::list_orders))
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    println!("Server rythm-lab running on http://localhost:3000");

    axum::serve(listener, app)
        .await
        .expect("Server encountered a fatal error");
}
