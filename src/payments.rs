//! Idempotent payment checkout and order persistence: converts an active
//! inventory reservation into a paid order inside a single SQL transaction.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::AppError;

// Incoming JSON body for `POST /api/payments/checkout`.
// Notice the client does NOT send the price — the server calculates it from `parts`.
#[derive(Deserialize)]
pub struct CheckoutRequest {
    pub reservation_id: Uuid,
}

// Persisted paid order returned by checkout and `GET /api/orders`.
#[derive(Serialize, FromRow)]
pub struct Order {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub idempotency_key: String,
    pub part_id: i32,
    pub customer_session: String,
    pub quantity: i32,
    pub total_grosze: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

// Internal projection of a locked reservation row during checkout.
#[derive(FromRow)]
struct LockedReservation {
    part_id: i32,
    customer_session: String,
    quantity: i32,
    status: String,
    expires_at: DateTime<Utc>,
}

// Helper query to check whether an order was already created for a given `Idempotency-Key`.
async fn find_order_by_idempotency_key(
    tx: &mut Transaction<'_, Postgres>,
    idempotency_key: &str,
) -> Result<Option<Order>, sqlx::Error> {
    sqlx::query_as::<_, Order>(
        "SELECT id, reservation_id, idempotency_key, part_id, customer_session,
                quantity, total_grosze, status, created_at
         FROM orders
         WHERE idempotency_key = $1",
    )
    .bind(idempotency_key)
    .fetch_optional(&mut **tx)
    .await
}

// Handler for `POST /api/payments/checkout`.
// Requires an `Idempotency-Key` HTTP header so retries never double-charge the customer.
pub async fn checkout(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Json(payload): Json<CheckoutRequest>,
) -> Result<(StatusCode, Json<Order>), AppError> {
    // Extract and validate the `Idempotency-Key` header (case-insensitive in HTTP).
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppError::BadRequest("Missing or invalid Idempotency-Key header".to_string())
        })?
        .to_string();

    let mut tx = pool.begin().await?;

    // Fast path: if this exact payment request was already processed, return the saved order.
    if let Some(existing) = find_order_by_idempotency_key(&mut tx, &idempotency_key).await? {
        if existing.reservation_id != payload.reservation_id {
            return Err(AppError::Conflict(
                "Idempotency-Key was already used for a different reservation".to_string(),
            ));
        }
        return Ok((StatusCode::OK, Json(existing)));
    }

    // Lock the reservation row so concurrent checkout attempts or the background worker
    // cannot modify it while this payment is being finalized.
    let reservation = sqlx::query_as::<_, LockedReservation>(
        "SELECT part_id, customer_session, quantity, status, expires_at
         FROM reservations
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(payload.reservation_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::NotFound(format!(
            "Reservation {} does not exist",
            payload.reservation_id
        ))
    })?;

    // Re-check idempotency after acquiring the lock to handle simultaneous double-clicks.
    if let Some(existing) = find_order_by_idempotency_key(&mut tx, &idempotency_key).await? {
        if existing.reservation_id != payload.reservation_id {
            return Err(AppError::Conflict(
                "Idempotency-Key was already used for a different reservation".to_string(),
            ));
        }
        return Ok((StatusCode::OK, Json(existing)));
    }

    // Verify reservation state and deadline (even if the 30s background worker hasn't run yet).
    if reservation.status != "ACTIVE" {
        return Err(AppError::Conflict(format!(
            "Reservation cannot be paid because its status is {}",
            reservation.status
        )));
    }

    if reservation.expires_at <= Utc::now() {
        return Err(AppError::Conflict(
            "Reservation has expired and can no longer be paid".to_string(),
        ));
    }

    // Lock the part row, read the authoritative unit price, and compute total in grosze.
    let price_grosze: i64 =
        sqlx::query_scalar("SELECT price_grosze FROM parts WHERE id = $1 FOR UPDATE")
            .bind(reservation.part_id)
            .fetch_one(&mut *tx)
            .await?;

    let total_grosze = price_grosze * i64::from(reservation.quantity);

    // Permanently deduct the sold units from `stock_reserved`.
    sqlx::query("UPDATE parts SET stock_reserved = stock_reserved - $1 WHERE id = $2")
        .bind(reservation.quantity)
        .bind(reservation.part_id)
        .execute(&mut *tx)
        .await?;

    // Mark reservation as completed so it will never be expired or paid again.
    sqlx::query("UPDATE reservations SET status = 'COMPLETED' WHERE id = $1")
        .bind(payload.reservation_id)
        .execute(&mut *tx)
        .await?;

    let order_id = Uuid::new_v4();

    let order = sqlx::query_as::<_, Order>(
        "INSERT INTO orders
            (id, reservation_id, idempotency_key, part_id, customer_session, quantity, total_grosze, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'PAID')
         RETURNING id, reservation_id, idempotency_key, part_id, customer_session,
                   quantity, total_grosze, status, created_at",
    )
    .bind(order_id)
    .bind(payload.reservation_id)
    .bind(&idempotency_key)
    .bind(reservation.part_id)
    .bind(&reservation.customer_session)
    .bind(reservation.quantity)
    .bind(total_grosze)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(order)))
}

// Handler for `GET /api/orders` — lists finalized orders newest first.
pub async fn list_orders(State(pool): State<PgPool>) -> Result<Json<Vec<Order>>, AppError> {
    let orders = sqlx::query_as::<_, Order>(
        "SELECT id, reservation_id, idempotency_key, part_id, customer_session,
                quantity, total_grosze, status, created_at
         FROM orders
         ORDER BY created_at DESC",
    )
    .fetch_all(&pool)
    .await?;

    Ok(Json(orders))
}
