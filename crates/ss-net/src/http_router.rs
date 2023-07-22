use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{json, Value};
use ss_rules::{builtin_puzzles, extended_puzzle_pack, tournament_board_presets, BoardSpec};
use ss_search::{analyze_tactical_patterns, inspect_candidate_tradeoffs, ShotNoiseProfile};
use ss_physics::SurfaceProfile;

use crate::room::RoomManager;
use crate::spectator::SpectatorHub;

pub struct HttpResponse {
    pub status: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn json_ok(val: &Value) -> Self {
        let body = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status: "200 OK",
            content_type: "application/json",
            body,
        }
    }

    pub fn json_err(status: &'static str, msg: &str) -> Self {
        let body = serde_json::to_vec(&json!({ "ok": false, "error": msg }))
            .unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
        Self {
            status,
            content_type: "application/json",
            body,
        }
    }
}

/// Resolves extended v1 REST routes (`/api/v1/*`) and hardened static file serving.
pub fn handle_extended_route(
    method: &str,
    full_target: &str,
    path: &str,
    body: &[u8],
    mgr: &RoomManager,
    spectators: &SpectatorHub,
    web_dir: &Path,
) -> Option<HttpResponse> {
    if method == "GET" && path == "/api/v1/health" {
        return Some(HttpResponse::json_ok(&json!({
            "ok": true,
            "service": "striker-slate",
            "api_version": "v1",
            "spectator_rooms": spectators.active_room_count(),
        })));
    }

    if method == "GET" && path == "/api/v1/puzzles" {
        let spec = BoardSpec::icf_standard();
        let mut all = builtin_puzzles(&spec);
        all.extend(extended_puzzle_pack(&spec));
        let rows: Vec<Value> = all
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "title": p.title,
                    "description": p.description,
                    "objective": p.objective,
                    "max_shots": p.max_shots,
                })
            })
            .collect();
        return Some(HttpResponse::json_ok(&json!({ "ok": true, "puzzles": rows })));
    }

    if method == "GET" && path == "/api/v1/presets" {
        let spec = BoardSpec::icf_standard();
        let presets = tournament_board_presets(&spec);
        let rows: Vec<Value> = presets
            .iter()
            .map(|pr| {
                json!({
                    "id": pr.id,
                    "title": pr.title,
                    "description": pr.description,
                })
            })
            .collect();
        return Some(HttpResponse::json_ok(&json!({ "ok": true, "presets": rows })));
    }

    if method == "GET" && path == "/api/v1/spectate" {
        let room_id = extract_query_param(full_target, "room").unwrap_or_default();
        if let Some(feed) = spectators.latest_feed(&room_id) {
            return Some(HttpResponse::json_ok(&json!({ "ok": true, "feed": feed })));
        }
        return Some(HttpResponse::json_err("404 Not Found", "spectator feed not found"));
    }

    if method == "GET" && path == "/api/v1/coach/room" {
        let room_id = extract_query_param(full_target, "room").unwrap_or_default();
        match mgr.get_snapshot(&room_id) {
            Ok(snap) => {
                // Use room snapshot directly if room lookup succeeds
                let mut rows = Vec::new();
                if let Ok(state) = mgr.export_state_clone(&room_id) {
                    let surf = SurfaceProfile::tournament_powdered();
                    let cfg = ss_physics::PhysicsConfig {
                        surface: surf,
                        ..Default::default()
                    };
                    let noise = ShotNoiseProfile::for_difficulty(ss_search::BotDifficulty::Master);
                    let tradeoffs = inspect_candidate_tradeoffs(&state, &cfg, &noise, 4);
                    for row in tradeoffs.into_iter().take(5) {
                        rows.push(json!(row));
                    }
                    let patterns = analyze_tactical_patterns(&state, state.active_team());
                    return Some(HttpResponse::json_ok(&json!({
                        "ok": true,
                        "room_id": snap.room_id,
                        "seq": snap.seq,
                        "patterns": patterns,
                        "candidates": rows,
                    })));
                }
                return Some(HttpResponse::json_ok(&json!({
                    "ok": true,
                    "room_id": snap.room_id,
                    "seq": snap.seq,
                    "candidates": rows,
                })));
            }
            Err(e) => return Some(HttpResponse::json_err("404 Not Found", &e.to_string())),
        }
    }

    if method == "POST" && path == "/api/v1/coach/evaluate-csn" {
        let v: Value = match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(e) => return Some(HttpResponse::json_err("400 Bad Request", &e.to_string())),
        };
        let csn_text = v.get("csn").and_then(|x| x.as_str()).unwrap_or("");
        match ss_rules::CsnDocument::parse_text(csn_text) {
            Ok(doc) => {
                return Some(HttpResponse::json_ok(&json!({
                    "ok": true,
                    "moves": doc.moves.len(),
                    "profile": doc.profile_kind,
                    "round_trip": doc.format_text(),
                })));
            }
            Err(e) => return Some(HttpResponse::json_err("400 Bad Request", &e.to_string())),
        }
    }

    if method == "GET" && !path.starts_with("/api/") {
        return Some(serve_safe_static(web_dir, path));
    }

    None
}

/// Safely serves files within `web_dir`, rejecting parent traversal or absolute escape attempts.
pub fn serve_safe_static(web_dir: &Path, req_path: &str) -> HttpResponse {
    let clean = req_path.split('?').next().unwrap_or(req_path).trim_start_matches('/');
    let rel_str = if clean.is_empty() { "index.html" } else { clean };

    let rel_path = PathBuf::from(rel_str);
    for comp in rel_path.components() {
        if !matches!(comp, Component::Normal(_)) {
            return HttpResponse::json_err("403 Forbidden", "path traversal rejected");
        }
    }

    let full = web_dir.join(&rel_path);
    match fs::read(&full) {
        Ok(bytes) => {
            let ctype = mime_for_path(&full);
            HttpResponse {
                status: "200 OK",
                content_type: ctype,
                body: bytes,
            }
        }
        Err(_) => HttpResponse::json_err("404 Not Found", "static resource not found"),
    }
}

pub fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

pub fn extract_query_param(target: &str, key: &str) -> Option<String> {
    let (_, q) = target.split_once('?')?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_router_blocks_parent_traversal() {
        let dir = Path::new("/tmp/nonexistent-web-dir");
        let resp = serve_safe_static(dir, "/../../etc/passwd");
        assert_eq!(resp.status, "403 Forbidden");
    }
}
