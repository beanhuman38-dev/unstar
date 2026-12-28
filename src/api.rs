use crate::state::AppState;
use axum::extract::{Json, Path};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::Router;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router<()> {
    let list_state = state.clone();
    let add_state = state.clone();
    let del_state = state.clone();
    let models_state = state.clone();
    let status_state = state;

    Router::<()>::new()
        .route(
            "/api/providers",
            get(move || {
                let state = list_state.clone();
                async move { list_providers(&state).await }
            })
            .post(move |Json(payload): Json<Value>| {
                let state = add_state.clone();
                async move {
                    let res = add_provider(&state, payload).await;
                    if res.is_ok() {
                        let state_clone = state.clone();
                        tokio::spawn(async move {
                            let _ = crate::sync::sync_once(state_clone).await;
                        });
                    }
                    res
                }
            }),
        )
        .route(
            "/api/providers/:name",
            delete(move |Path(name): Path<String>| {
                let state = del_state.clone();
                async move { remove_provider(&state, &name).await }
            }),
        )
        .route(
            "/api/models",
            get(move || {
                let state = models_state.clone();
                async move { list_models(&state).await }
            }),
        )
        .route(
            "/api/status",
            get(move || {
                let state = status_state.clone();
                async move { status(&state).await }
            }),
        )
}

/// GET /api/providers — list all configured providers.
async fn list_providers(state: &AppState) -> impl axum::response::IntoResponse {
    Json(json!(state.providers_list()))
}

/// POST /api/providers — add a new provider at runtime.
async fn add_provider(state: &AppState, payload: Value) -> Result<Json<Value>, StatusCode> {
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_string();
    let base_url = payload
        .get("base_url")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_string();
    let keys: Vec<String> = payload
        .get("keys")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let free_suffix: Option<String> = payload
        .get("free_suffix")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let enabled = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);

    if let Err(_e) = state.add_provider(&name, base_url, keys, free_suffix, enabled) {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(Json(json!({ "ok": true, "name": name })))
}

/// DELETE /api/providers/:name — remove a provider and its models.
async fn remove_provider(state: &AppState, name: &str) -> Result<Json<Value>, StatusCode> {
    if state.remove_provider(name) {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

/// GET /api/models — list all models with provider info and status.
async fn list_models(state: &AppState) -> impl axum::response::IntoResponse {
    Json(json!(state.models_list()))
}

/// GET /api/status — overall daemon status.
async fn status(state: &AppState) -> impl axum::response::IntoResponse {
    let _ = state;
    Json(json!({ "ok": true }))
}
