# rythm-lab

Asynchronous e-commerce backend built in Rust for DIY rhythm game controller hardware (arcade buttons, microswitches, RP2040 PCBs, rotary encoders, and enclosures).

## Key Features
- **Hardware Catalog (`GET /api/parts`):** Stores prices in integer minor units (`price_grosze: i64`) to prevent floating-point rounding errors and separates `stock_available` from `stock_reserved`.
- **Atomic Real-Time Inventory Reservations (`POST /api/reservations`):** Uses PostgreSQL row-level locking (`SELECT ... FOR UPDATE`) inside explicit SQL transactions to prevent race conditions and overselling, with a 15-minute TTL.
- **Background Expiration Worker:** A detached Tokio task (`tokio::spawn`) runs every 30 seconds using `FOR UPDATE SKIP LOCKED` to expire unpaid reservations and return stock to `stock_available`.
- **Idempotent Payment Checkout (`POST /api/payments/checkout`):** Requires an `Idempotency-Key` header so retried requests or double-clicks never double-charge or duplicate orders. Calculates totals strictly server-side.

## Tech Stack
- **Rust** (`tokio`, `axum`, `serde`, `thiserror`, `uuid`, `chrono`, `dotenvy`)
- **PostgreSQL 17** via `sqlx` (raw async SQL + automated migrations in `./migrations`)
- **Docker Compose** for local database provisioning

## Quick Start

```bash
git clone [https://github.com/Standardowczyk/rythm-lab.git](https://github.com/Standardowczyk/rythm-lab.git)
cd rythm-lab
cp .env.example .env
docker compose up -d
cargo run
