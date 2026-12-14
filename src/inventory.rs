use axum::{Json, extract::State, http::StatusCode};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::time::Duration as StdDuration;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Deserialize)]
pub struct CreateReservationRequest {
    pub part_id: i32,
    pub customer_session: String,
    pub quantity: i32,
}

#[derive(Serialize, FromRow)]
pub struct Reservation {
    pub id: Uuid,
    pub part_id: i32,
    pub customer_session: String,
    pub quantity: i32,
    pub status: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn reserve_part(
    State(pool): State<PgPool>,
    Json(payload): Json<CreateReservationRequest>,
) -> Result<(StatusCode, Json<Reservation>), AppError> {
    if payload.quantity <= 0 {
        return Err(AppError::BadRequest(
            "Quantity must be greater than 0".to_string(),
        ));
    }

    if payload.customer_session.trim().is_empty() {
        return Err(AppError::BadRequest(
            "customer_session cannot be empty".to_string(),
        ));
    }

    let mut tx = pool.begin().await?;

    let available: Option<i32> =
        sqlx::query_scalar("SELECT stock_available FROM parts WHERE id = $1 FOR UPDATE")
            .bind(payload.part_id)
            .fetch_optional(&mut *tx)
            .await?;

    let available = available.ok_or_else(|| {
        AppError::NotFound(format!("Part with id {} does not exist", payload.part_id))
    })?;

    if available < payload.quantity {
        return Err(AppError::InsufficientStock {
            requested: payload.quantity,
            available,
        });
    }

    sqlx::query(
        "UPDATE parts
         SET stock_available = stock_available - $1,
             stock_reserved = stock_reserved + $1
         WHERE id = $2",
    )
    .bind(payload.quantity)
    .bind(payload.part_id)
    .execute(&mut *tx)
    .await?;

    let reservation_id = Uuid::new_v4();
    let expires_at = Utc::now() + Duration::minutes(15);

    let reservation = sqlx::query_as::<_, Reservation>(
        "INSERT INTO reservations (id, part_id, customer_session, quantity, status, expires_at)
         VALUES ($1, $2, $3, $4, 'ACTIVE', $5)
         RETURNING id, part_id, customer_session, quantity, status, expires_at",
    )
    .bind(reservation_id)
    .bind(payload.part_id)
    .bind(payload.customer_session.trim())
    .bind(payload.quantity)
    .bind(expires_at)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(reservation)))
}

#[derive(FromRow)]
struct ExpiredRow {
    id: Uuid,
    part_id: i32,
    quantity: i32,
}

pub fn spawn_expiration_worker(pool: PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(StdDuration::from_secs(30));

        loop {
            interval.tick().await;

            if let Err(err) = release_expired_reservations(&pool).await {
                eprintln!("Failed to release expired reservations: {err}");
            }
        }
    });
}

async fn release_expired_reservations(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    let expired_rows = sqlx::query_as::<_, ExpiredRow>(
        "SELECT id, part_id, quantity
         FROM reservations
         WHERE status = 'ACTIVE' AND expires_at <= NOW()
         FOR UPDATE SKIP LOCKED",
    )
    .fetch_all(&mut *tx)
    .await?;

    if expired_rows.is_empty() {
        return Ok(());
    }

    for row in &expired_rows {
        sqlx::query("UPDATE reservations SET status = 'EXPIRED' WHERE id = $1")
            .bind(row.id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "UPDATE parts
             SET stock_available = stock_available + $1,
                 stock_reserved = stock_reserved - $1
             WHERE id = $2",
        )
        .bind(row.quantity)
        .bind(row.part_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    println!(
        "Released {} expired inventory reservation(s)",
        expired_rows.len()
    );

    Ok(())
}
