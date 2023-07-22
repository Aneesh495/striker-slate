use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde_json::json;
use ss_rules::{builtin_puzzles, BoardSpec};

use crate::http_router::handle_extended_route;
use crate::protocol::{BotSuggestReq, CreateRoomReq, NetError, SubmitShotReq};
use crate::room::RoomManager;
use crate::spectator::SpectatorHub;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub web_dir: PathBuf,
    pub journal_dir: Option<PathBuf>,
}

type WsClients = Arc<Mutex<HashMap<String, Vec<Arc<Mutex<TcpStream>>>>>>;

/// Runs the blocking HTTP/1.1 + RFC-6455 WebSocket game server.
pub fn serve_blocking(cfg: ServerConfig) -> std::io::Result<()> {
    let addr = format!("{}:{}", cfg.host, cfg.port);
    let listener = TcpListener::bind(&addr)?;
    let mgr = RoomManager::new(cfg.journal_dir.as_deref())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
    let ws_clients: WsClients = Arc::new(Mutex::new(HashMap::new()));
    let spectators = SpectatorHub::new();

    println!("Striker Slate server listening on http://{addr}");

    for stream in listener.incoming() {
        match stream {
            Ok(st) => {
                let mgr_c = mgr.clone();
                let web_c = cfg.web_dir.clone();
                let ws_c = ws_clients.clone();
                let spec_c = spectators.clone();
                thread::spawn(move || {
                    let _ = handle_connection(st, mgr_c, &web_c, ws_c, spec_c);
                });
            }
            Err(err) => {
                eprintln!("accept error: {err}");
            }
        }
    }
    Ok(())
}

fn handle_connection(
    mut stream: TcpStream,
    mgr: RoomManager,
    web_dir: &Path,
    ws_clients: WsClients,
    spectators: SpectatorHub,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = req_line.trim_end().split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let target = parts[1];

    let mut headers: HashMap<String, String> = HashMap::new();
    loop {
        let mut hline = String::new();
        if reader.read_line(&mut hline)? == 0 {
            break;
        }
        let trimmed = hline.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    // Handle WebSocket upgrade on `/ws?room=<id>`
    if headers
        .get("upgrade")
        .map_or(false, |v| v.eq_ignore_ascii_case("websocket"))
        && target.starts_with("/ws")
    {
        if let Some(ws_key) = headers.get("sec-websocket-key") {
            let room_id = extract_query_param(target, "room").unwrap_or_default();
            let accept = compute_ws_accept(ws_key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            stream.write_all(resp.as_bytes())?;
            stream.flush()?;

            let shared = Arc::new(Mutex::new(stream));
            {
                let mut map = ws_clients.lock().unwrap();
                map.entry(room_id.clone()).or_default().push(shared.clone());
            }
            if let Ok(snap) = mgr.get_snapshot(&room_id) {
                if let Ok(txt) = serde_json::to_string(&json!({ "type": "snapshot", "snapshot": snap })) {
                    let _ = send_ws_text(&shared, &txt);
                }
            }
            // Keep reading frames until disconnect
            let mut r = reader;
            while let Some(msg) = read_ws_frame(&mut r) {
                if msg == "ping" {
                    let _ = send_ws_text(&shared, "{\"type\":\"pong\"}");
                }
            }
            return Ok(());
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        .min(2 * 1024 * 1024);
    let mut body_bytes = vec![0_u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body_bytes)?;
    }

    let path_only = target.split('?').next().unwrap_or(target);
    let (status, ctype, payload) = route_http(
        method,
        target,
        path_only,
        &body_bytes,
        &mgr,
        web_dir,
        &ws_clients,
        &spectators,
    );

    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&payload)?;
    stream.flush()
}

fn broadcast_snapshot(ws_clients: &WsClients, room_id: &str, snap: &crate::protocol::RoomSnapshotView) {
    let payload = match serde_json::to_string(&json!({ "type": "snapshot", "snapshot": snap })) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut map = ws_clients.lock().unwrap();
    if let Some(list) = map.get_mut(room_id) {
        list.retain(|st| send_ws_text(st, &payload).is_ok());
    }
}

fn route_http(
    method: &str,
    full_target: &str,
    path: &str,
    body: &[u8],
    mgr: &RoomManager,
    web_dir: &Path,
    ws_clients: &WsClients,
    spectators: &SpectatorHub,
) -> (&'static str, &'static str, Vec<u8>) {
    if method == "OPTIONS" {
        return ("204 No Content", "text/plain", Vec::new());
    }
    if let Some(ext) = handle_extended_route(method, full_target, path, body, mgr, spectators, web_dir) {
        return (ext.status, ext.content_type, ext.body);
    }
    if method == "GET" && path == "/api/health" {
        return json_ok(&json!({ "ok": true, "service": "striker-slate" }));
    }
    if method == "GET" && path == "/api/puzzles" {
        let mut puzzles = builtin_puzzles(&BoardSpec::icf_standard());
        puzzles.extend(ss_rules::extended_puzzle_pack(&BoardSpec::icf_standard()));
        return json_ok(&puzzles);
    }
    if method == "POST" && path == "/api/rooms/custom" {
        let req: crate::protocol_v2::CustomBoardReq = match serde_json::from_slice(body) {
            Ok(r) => r,
            Err(e) => return json_err("400 Bad Request", &format!("invalid JSON: {e}")),
        };
        return match crate::protocol_v2::create_custom_board_room(mgr, req) {
            Ok(resp) => json_ok(&resp),
            Err(e) => net_err_resp(e),
        };
    }
    if method == "POST" && path == "/api/rooms" {
        let req: CreateRoomReq = match serde_json::from_slice(body) {
            Ok(r) => r,
            Err(e) => return json_err("400 Bad Request", &format!("invalid JSON: {e}")),
        };
        return match mgr.create_room(req) {
            Ok(resp) => json_ok(&resp),
            Err(e) => net_err_resp(e),
        };
    }

    if let Some(rest) = path.strip_prefix("/api/rooms/") {
        let segs: Vec<&str> = rest.split('/').collect();
        let room_id = segs[0];
        if segs.len() == 1 && method == "GET" {
            return match mgr.get_snapshot(room_id) {
                Ok(snap) => json_ok(&snap),
                Err(e) => net_err_resp(e),
            };
        }
        if segs.len() == 2 {
            match (method, segs[1]) {
                ("POST", "shot") => {
                    let req: SubmitShotReq = match serde_json::from_slice(body) {
                        Ok(r) => r,
                        Err(e) => return json_err("400 Bad Request", &format!("invalid JSON: {e}")),
                    };
                    return match mgr.submit_shot(room_id, req) {
                        Ok(resp) => {
                            broadcast_snapshot(ws_clients, room_id, &resp.snapshot);
                            json_ok(&resp)
                        }
                        Err(e) => net_err_resp(e),
                    };
                }
                ("POST", "bot-suggest") => {
                    let req: BotSuggestReq = serde_json::from_slice(body).unwrap_or(BotSuggestReq {
                        schema_version: 1,
                        difficulty: None,
                        strategy: None,
                    });
                    return match mgr.suggest_bot_shot(room_id, req) {
                        Ok(resp) => json_ok(&resp),
                        Err(e) => net_err_resp(e),
                    };
                }
                ("POST", "bot-step") => {
                    return match mgr.execute_bot_step(room_id) {
                        Ok(resp) => {
                            broadcast_snapshot(ws_clients, room_id, &resp.snapshot);
                            spectators.publish_turn(
                                room_id,
                                resp.snapshot.clone(),
                                0,
                                "Bot shot executed".to_string(),
                                None,
                            );
                            json_ok(&resp)
                        }
                        Err(e) => net_err_resp(e),
                    };
                }
                ("POST", "next-board") => {
                    return match mgr.advance_next_board(room_id) {
                        Ok(snap) => {
                            broadcast_snapshot(ws_clients, room_id, &snap);
                            spectators.publish_turn(
                                room_id,
                                snap.clone(),
                                0,
                                "Next board started".to_string(),
                                None,
                            );
                            json_ok(&snap)
                        }
                        Err(e) => net_err_resp(e),
                    };
                }
                ("GET", "sync") => {
                    let from_ply = extract_query_param(full_target, "from_ply")
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    return match mgr.sync_since(room_id, from_ply) {
                        Ok(resp) => json_ok(&resp),
                        Err(e) => net_err_resp(e),
                    };
                }
                ("GET", "replay") => {
                    return match mgr.export_replay(room_id) {
                        Ok(resp) => json_ok(&resp),
                        Err(e) => net_err_resp(e),
                    };
                }
                ("GET", "analysis") => {
                    return match mgr.analyze_room(room_id) {
                        Ok(resp) => json_ok(&resp),
                        Err(e) => net_err_resp(e),
                    };
                }
                _ => {}
            }
        }
    }

    json_err("404 Not Found", &format!("no route for {method} {path}"))
}

fn json_ok<T: serde::Serialize>(val: &T) -> (&'static str, &'static str, Vec<u8>) {
    let bytes = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    ("200 OK", "application/json", bytes)
}

fn json_err(status: &'static str, msg: &str) -> (&'static str, &'static str, Vec<u8>) {
    let bytes = serde_json::to_vec(&json!({ "error": msg })).unwrap_or_default();
    (status, "application/json", bytes)
}

fn net_err_resp(err: NetError) -> (&'static str, &'static str, Vec<u8>) {
    let status = match err {
        NetError::RoomNotFound { .. } => "404 Not Found",
        NetError::UnauthorizedToken { .. } => "403 Forbidden",
        NetError::SequenceMismatch { .. } => "409 Conflict",
        _ => "400 Bad Request",
    };
    json_err(status, &err.to_string())
}

fn extract_query_param(target: &str, key: &str) -> Option<String> {
    let (_, query) = target.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn compute_ws_accept(client_key: &str) -> String {
    let mut input = client_key.trim().as_bytes().to_vec();
    input.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = sha1_digest(&input);
    BASE64.encode(digest)
}

fn send_ws_text(stream: &Arc<Mutex<TcpStream>>, text: &str) -> std::io::Result<()> {
    let bytes = text.as_bytes();
    let mut frame = Vec::with_capacity(bytes.len() + 10);
    frame.push(0x81); // FIN + text frame
    if bytes.len() <= 125 {
        frame.push(bytes.len() as u8);
    } else if bytes.len() <= 65535 {
        frame.push(126);
        frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    }
    frame.extend_from_slice(bytes);
    let mut guard = stream.lock().unwrap();
    guard.write_all(&frame)?;
    guard.flush()
}

fn read_ws_frame(reader: &mut BufReader<TcpStream>) -> Option<String> {
    let mut hdr = [0_u8; 2];
    reader.read_exact(&mut hdr).ok()?;
    let opcode = hdr[0] & 0x0F;
    if opcode == 0x8 {
        return None;
    }
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as u64;
    if len == 126 {
        let mut ext = [0_u8; 2];
        reader.read_exact(&mut ext).ok()?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0_u8; 8];
        reader.read_exact(&mut ext).ok()?;
        len = u64::from_be_bytes(ext);
    }
    if len > 1_048_576 {
        return None;
    }
    let mut mask = [0_u8; 4];
    if masked {
        reader.read_exact(&mut mask).ok()?;
    }
    let mut data = vec![0_u8; len as usize];
    reader.read_exact(&mut data).ok()?;
    if masked {
        for (i, b) in data.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
    }
    String::from_utf8(data).ok()
}

/// Minimal RFC-3174 SHA-1 implementation used solely for the RFC-6455 WebSocket handshake.
fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0_u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999_u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1_u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC_u32),
                _ => (b ^ c ^ d, 0xCA62C1D6_u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0_u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}
