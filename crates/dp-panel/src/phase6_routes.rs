use crate::importer::{
    apply_import_plan, parse_3xui_sqlite, parse_pasarguard_metadata, safe_extract_zip,
    verify_sha256_manifest, ImportPlan,
};
use crate::routes::{extract_session_cookie, ApiError};
use crate::state::AppState;
use axum::{
    extract::{Path as AxumPath, State},
    http::HeaderMap,
    routing::post,
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use dp_common::crypto::{generate_token, sha256_hex};
use dp_common::error::AppError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn phase6_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/import/dry-run", post(import_dry_run))
        .route("/api/v1/admin/import/{id}/confirm", post(import_confirm))
}

async fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<i64, ApiError> {
    let raw = extract_session_cookie(headers)
        .ok_or_else(|| AppError::Unauthorized("missing admin session".into()))?;
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let sess = db
        .get_session_by_token_hash(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid admin session".into()))?;
    if Utc::now() > sess.expires_at {
        return Err(AppError::Unauthorized("session expired".into()).into());
    }
    let csrf = headers
        .get("X-CSRF-Token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if csrf != sess.csrf_token {
        return Err(AppError::Forbidden("invalid CSRF token".into()).into());
    }
    Ok(sess.admin_id)
}

#[derive(Deserialize)]
struct DryRunReq {
    source: String,      // "3xui" | "pasarguard"
    file_name: String,   // e.g. "x-ui.db" or "backup.zip"
    data_base64: String, // uploaded backup bytes
}

async fn import_dry_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DryRunReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let bytes = STANDARD
        .decode(req.data_base64.trim())
        .map_err(|e| AppError::BadRequest(format!("invalid base64 payload: {e}")))?;

    let staging = state
        .data_dir
        .join("imports")
        .join(format!("job-{}", generate_token(8)));
    std::fs::create_dir_all(&staging).map_err(|e| AppError::Internal(e.into()))?;

    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let existing_clients: HashSet<String> = db
        .list_clients()
        .await?
        .into_iter()
        .map(|c| c.username)
        .collect();
    let existing_tags: HashSet<String> = db
        .list_inbounds()
        .await?
        .into_iter()
        .map(|i| i.tag)
        .collect();

    let (report_json, plan_opt) = match req.source.as_str() {
        "3xui" => {
            let db_file = staging.join("x-ui.db");
            std::fs::write(&db_file, &bytes).map_err(|e| AppError::Internal(e.into()))?;
            let plan = parse_3xui_sqlite(&db_file, &existing_clients, &existing_tags)
                .await
                .map_err(|e| AppError::BadRequest(e.to_string()))?;
            let rj = serde_json::to_string(&plan.report)?;
            (rj, Some(plan))
        }
        "pasarguard" => {
            if req.file_name.ends_with(".zip") {
                safe_extract_zip(&bytes, &staging)
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                verify_sha256_manifest(&staging)
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                let report = parse_pasarguard_metadata(&staging)
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                (serde_json::to_string(&report)?, None)
            } else {
                return Err(AppError::BadRequest("unsupported PasarGuard archive format".into()).into());
            }
        }
        _ => return Err(AppError::BadRequest("unknown import source".into()).into()),
    };

    if let Some(plan) = plan_opt {
        std::fs::write(staging.join("plan.json"), serde_json::to_string(&plan)?)
            .map_err(|e| AppError::Internal(e.into()))?;
    }

    let job_id = db
        .create_import_job(&req.source, &report_json, &staging.display().to_string())
        .await?;
    let report_val: Value = serde_json::from_str(&report_json)?;
    Ok(Json(json!({ "job_id": job_id, "report": report_val })))
}

async fn import_confirm(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(job_id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let job = db
        .get_import_job(job_id)
        .await?
        .ok_or_else(|| AppError::NotFound("import job not found".into()))?;
    if job.status == "completed" {
        return Ok(Json(json!({ "ok": true, "already_completed": true })));
    }
    let plan_path = std::path::Path::new(&job.staging_dir).join("plan.json");
    if !plan_path.exists() {
        return Err(AppError::BadRequest("no executable import plan staged for this job".into()).into());
    }
    let plan: ImportPlan = serde_json::from_str(
        &std::fs::read_to_string(&plan_path).map_err(|e| AppError::Internal(e.into()))?,
    )?;
    let snap = apply_import_plan(db, &state.data_dir, &plan)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let snap_str = snap.as_ref().map(|p| p.display().to_string());
    db.update_import_job_status(job_id, "completed", snap_str.as_deref())
        .await?;
    Ok(Json(json!({ "ok": true, "snapshot": snap_str })))
}
