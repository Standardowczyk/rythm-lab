use axum::{Json, Router, routing::get};
use serde::Serialize;

// `#[derive(Serialize)]` generates code at compile time that converts
// this Rust struct into a JSON object when returned from an endpoint.
#[derive(Serialize)]
struct Part {
    id: u32,
    name: String,
    category: String,
    price_pln: f64,
    stock: u32,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
}

// Handler for `GET /` and `GET /health`.
// Returning `Json<T>` tells Axum to set the `Content-Type: application/json`
// HTTP header automatically and serialize the struct into the response body.
async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "rythm-lab",
    })
}

// Handler for `GET /api/parts`.
// Currently returns hardcoded sample items; will be replaced by PostgreSQL queries.
async fn list_parts() -> Json<Vec<Part>> {
    let sample_parts = vec![
        Part {
            id: 1,
            name: "Sanwa OBSA-60UK Square Button".to_string(),
            category: "buttons".to_string(),
            price_pln: 65.00,
            stock: 14,
        },
        Part {
            id: 2,
            name: "Omron D2MV-01-1C3 Microswitch (50g)".to_string(),
            category: "switches".to_string(),
            price_pln: 14.50,
            stock: 48,
        },
        Part {
            id: 3,
            name: "RP2040 Rhythm Controller PCB".to_string(),
            category: "electronics".to_string(),
            price_pln: 120.00,
            stock: 5,
        },
    ];

    Json(sample_parts)
}

// Standard `fn main()` in Rust cannot be `async`.
// `#[tokio::main]` wraps our main function in Tokio's asynchronous runtime,
// allowing the server to handle many concurrent network requests efficiently.
#[tokio::main]
async fn main() {
    // 1. `app` (Router): The application's routing table / traffic dispatcher.
    // It maps incoming HTTP paths + methods (e.g., GET /api/parts) to specific Rust functions.
    // If a client requests a path not registered here, `Router` automatically responds with 404.
    let app = Router::new()
        .route("/", get(health_check))
        .route("/health", get(health_check))
        .route("/api/parts", get(list_parts));

    // 2. `listener` (TcpListener): Low-level network socket bound to the OS.
    // `0.0.0.0:3000` means "listen on port 3000 across all network interfaces"
    // (accessible via localhost, 127.0.0.1, or local LAN IP).
    // `.await` pauses execution until the OS confirms the port is reserved for us.
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    println!("Server rythm-lab running on http://localhost:3000");

    // 3. `axum::serve`: The bridge connecting the raw network socket (`listener`)
    // with our HTTP routing logic (`app`). It runs an infinite loop that:
    //   a) Accepts incoming TCP connections from `listener`
    //   b) Parses raw bytes into HTTP requests
    //   c) Passes each request to `app` to find and run the matching handler
    //   d) Sends the serialized HTTP response back to the client
    axum::serve(listener, app)
        .await
        .expect("Server encountered a fatal error");
}
