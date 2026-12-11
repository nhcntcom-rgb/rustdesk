// NTCOM: `NtcomDesk --automation`, a headless client driven by JSON lines on stdin/stdout.
// Protocol: apps/ntcomdesk-mcp/PROTOCOL.md. Used by the ntcomdesk-mcp server.
// v1 core: hello, connect, disconnect, list_sessions, screenshot, mouse, key, text,
// set_control. Other commands answer NOT_IMPLEMENTED for now.

use crate::{
    client::QualityStatus,
    common::input::*,
    ui_session_interface::{io_loop, InvokeUiSession, Session},
};
use base::message_proto::*;
use hbb_common::{
    base64::{engine::general_purpose::STANDARD, Engine as _},
    log,
    rendezvous_proto::ConnType,
};
use serde_json::{json, Value};
#[cfg(all(feature = "vram", feature = "flutter"))]
use std::ffi::c_void;
#[cfg(feature = "flutter")]
use std::sync::atomic::Ordering;
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    sync::{
        atomic::AtomicUsize,
        Arc, Mutex, RwLock,
    },
    time::{Duration, Instant},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const FRAME_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Frame {
    raw: Vec<u8>,
    w: usize,
    h: usize,
    bgra: bool,
    at: Option<Instant>,
}

#[derive(Default)]
struct State {
    connected: bool,
    error: Option<String>,
    displays: Vec<Value>,
    frame: Frame,
}

#[derive(Clone, Default)]
pub struct AutomationHandler {
    state: Arc<Mutex<State>>,
}

impl AutomationHandler {
    fn set_error(&self, msg: String) {
        self.state.lock().unwrap().error = Some(msg);
    }
}

impl InvokeUiSession for AutomationHandler {
    fn set_cursor_data(&self, _cd: CursorData) {}
    fn set_cursor_id(&self, _id: String) {}
    fn set_cursor_position(&self, _cp: CursorPosition) {}
    fn set_display(&self, _x: i32, _y: i32, _w: i32, _h: i32, _cursor_embedded: bool, _scale: f64) {}
    fn switch_display(&self, _display: &SwitchDisplay) {}
    fn set_peer_info(&self, peer_info: &PeerInfo) {
        let mut st = self.state.lock().unwrap();
        st.connected = true;
        st.displays = peer_info
            .displays
            .iter()
            .enumerate()
            .map(|(i, d)| json!({"index": i, "x": d.x, "y": d.y, "width": d.width, "height": d.height}))
            .collect();
    }
    fn set_displays(&self, _displays: &Vec<DisplayInfo>) {}
    fn set_platform_additions(&self, _data: &str) {}
    fn on_connected(&self, _conn_type: ConnType) {
        self.state.lock().unwrap().connected = true;
    }
    fn update_privacy_mode(&self) {}
    fn set_permission(&self, _name: &str, _value: bool) {}
    fn close_success(&self) {}
    fn update_quality_status(&self, _qs: QualityStatus) {}
    fn set_connection_type(&self, _is_secured: bool, _direct: bool, _stream_type: &str) {}
    fn set_fingerprint(&self, _fingerprint: String) {}
    fn job_error(&self, _id: i32, _err: String, _file_num: i32) {}
    fn job_done(&self, _id: i32, _file_num: i32) {}
    fn clear_all_jobs(&self) {}
    fn new_message(&self, _msg: String) {}
    fn update_transfer_list(&self) {}
    fn load_last_job(&self, _cnt: i32, _job_json: &str, _auto_start: bool) {}
    fn update_folder_files(
        &self,
        _id: i32,
        _entries: &Vec<FileEntry>,
        _path: String,
        _is_local: bool,
        _only_count: bool,
    ) {
    }
    fn confirm_delete_files(&self, _id: i32, _i: i32, _name: String) {}
    fn override_file_confirm(
        &self,
        _id: i32,
        _file_num: i32,
        _to: String,
        _is_upload: bool,
        _is_identical: bool,
    ) {
    }
    fn update_block_input_state(&self, _on: bool) {}
    fn job_progress(&self, _id: i32, _file_num: i32, _speed: f64, _finished_size: f64) {}
    fn adapt_size(&self) {}
    fn on_rgba(&self, _display: usize, rgba: &mut scrap::ImageRgb) {
        let mut st = self.state.lock().unwrap();
        st.frame = Frame {
            raw: rgba.raw.clone(),
            w: rgba.w,
            h: rgba.h,
            // ARGB as a u32 on little endian is B,G,R,A in memory.
            bgra: matches!(rgba.fmt, scrap::ImageFormat::ARGB),
            at: Some(Instant::now()),
        };
    }
    fn msgbox(&self, msgtype: &str, title: &str, text: &str, _link: &str, _retry: bool) {
        log::info!("automation msgbox {msgtype}: {title}: {text}");
        if msgtype.contains("error") || msgtype.contains("password") {
            self.set_error(format!("{title}: {text}"));
        }
    }
    fn cancel_msgbox(&self, _tag: &str) {}
    fn switch_back(&self, _id: &str) {}
    fn portable_service_running(&self, _running: bool) {}
    fn on_voice_call_started(&self) {}
    fn on_voice_call_closed(&self, _reason: &str) {}
    fn on_voice_call_waiting(&self) {}
    fn on_voice_call_incoming(&self) {}
    fn get_rgba(&self, _display: usize) -> *const u8 {
        std::ptr::null()
    }
    fn next_rgba(&self, _display: usize) {}
    #[cfg(all(feature = "vram", feature = "flutter"))]
    fn on_texture(&self, _display: usize, _texture: *mut c_void) {}
    fn set_multiple_windows_session(&self, _sessions: Vec<WindowsSession>) {}
    fn set_current_display(&self, _disp_idx: i32) {}
    #[cfg(feature = "flutter")]
    fn is_multi_ui_session(&self) -> bool {
        false
    }
    fn update_record_status(&self, _start: bool) {}
    fn printer_request(&self, _id: i32, _path: String) {}
    fn handle_screenshot_resp(&self, _sid: String, _msg: String) {}
    fn handle_terminal_response(&self, _response: TerminalResponse) {}
}

struct Entry {
    peer: String,
    session: Session<AutomationHandler>,
    agent_control: bool,
}

type Reply = Result<Value, (&'static str, String)>;

fn err(code: &'static str, msg: impl Into<String>) -> Reply {
    Err((code, msg.into()))
}

fn wait_until(timeout: Duration, mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn connect(peer: &str, password: &str, view_only: bool) -> Result<(Session<AutomationHandler>, Value), (&'static str, String)> {
    let session: Session<AutomationHandler> = Session {
        password: password.to_owned(),
        server_keyboard_enabled: Arc::new(RwLock::new(true)),
        server_file_transfer_enabled: Arc::new(RwLock::new(true)),
        server_clipboard_enabled: Arc::new(RwLock::new(true)),
        reconnect_count: Arc::new(AtomicUsize::new(0)),
        ..Default::default()
    };
    #[cfg(feature = "flutter")]
    session.use_texture_render.store(false, Ordering::Relaxed);
    session.lc.write().unwrap().initialize(
        peer.to_owned(),
        ConnType::DEFAULT_CONN,
        None,
        false,
        None,
        None,
        None,
        "",
    );
    if view_only {
        // TODO(ntcom): map to the per-peer view-only option once exposed here.
        log::info!("automation: view_only requested for {peer}");
    }
    let s = session.clone();
    std::thread::spawn(move || {
        let round = s.connection_round_state.lock().unwrap().new_round();
        io_loop(s, round);
    });
    let state = session.ui_handler.state.clone();
    let done = wait_until(CONNECT_TIMEOUT, || {
        let st = state.lock().unwrap();
        st.connected || st.error.is_some()
    });
    let st = state.lock().unwrap();
    if let Some(e) = st.error.clone() {
        drop(st);
        session.close();
        return Err(("CONNECT_FAILED", e));
    }
    if !done {
        drop(st);
        session.close();
        return Err(("TIMEOUT", "connection timed out".to_owned()));
    }
    let displays = json!(st.displays);
    drop(st);
    Ok((session, displays))
}

fn screenshot(h: &AutomationHandler) -> Reply {
    let since = Instant::now();
    // Prefer a frame newer than the request; fall back to the latest one.
    wait_until(FRAME_TIMEOUT, || {
        h.state.lock().unwrap().frame.at.map_or(false, |t| t >= since)
    });
    let st = h.state.lock().unwrap();
    let f = &st.frame;
    if f.at.is_none() || f.w == 0 || f.h == 0 {
        return err("NO_FRAME", "no video frame received yet");
    }
    let stride = f.raw.len() / f.h;
    let mut rgba = Vec::with_capacity(f.w * f.h * 4);
    for row in f.raw.chunks(stride).take(f.h) {
        for px in row[..f.w * 4].chunks_exact(4) {
            if f.bgra {
                rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
            } else {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
    }
    let mut png = Vec::new();
    if let Err(e) = repng::encode(&mut png, f.w as _, f.h as _, &rgba) {
        return err("ENCODE_FAILED", e.to_string());
    }
    Ok(json!({"png_base64": STANDARD.encode(png), "width": f.w, "height": f.h}))
}

fn mouse(s: &Session<AutomationHandler>, p: &Value) -> Reply {
    let x = p["x"].as_i64().unwrap_or(0) as i32;
    let y = p["y"].as_i64().unwrap_or(0) as i32;
    let button = match p["button"].as_str().unwrap_or("left") {
        "right" => MOUSE_BUTTON_RIGHT,
        "middle" => MOUSE_BUTTON_WHEEL,
        _ => MOUSE_BUTTON_LEFT,
    };
    let send = |mask: i32, x: i32, y: i32| s.send_mouse(mask, x, y, false, false, false, false);
    match p["action"].as_str().unwrap_or("") {
        "move" => send(MOUSE_TYPE_MOVE, x, y),
        "down" => send((button << 3) | MOUSE_TYPE_DOWN, x, y),
        "up" => send((button << 3) | MOUSE_TYPE_UP, x, y),
        "click" | "double_click" => {
            let n = if p["action"] == "double_click" { 2 } else { 1 };
            send(MOUSE_TYPE_MOVE, x, y);
            for _ in 0..n {
                send((button << 3) | MOUSE_TYPE_DOWN, x, y);
                send((button << 3) | MOUSE_TYPE_UP, x, y);
            }
        }
        "scroll" => send(
            MOUSE_TYPE_WHEEL,
            p["dx"].as_i64().unwrap_or(0) as i32,
            p["dy"].as_i64().unwrap_or(0) as i32,
        ),
        other => return err("BAD_ARGS", format!("unknown mouse action {other}")),
    }
    Ok(json!({}))
}

fn key_name(k: &str) -> String {
    match k.to_ascii_lowercase().as_str() {
        "enter" | "return" => "VK_RETURN".into(),
        "tab" => "VK_TAB".into(),
        "esc" | "escape" => "VK_ESCAPE".into(),
        "backspace" => "VK_BACK".into(),
        "delete" | "del" => "VK_DELETE".into(),
        "space" => "VK_SPACE".into(),
        "up" => "VK_UP".into(),
        "down" => "VK_DOWN".into(),
        "left" => "VK_LEFT".into(),
        "right" => "VK_RIGHT".into(),
        "home" => "VK_HOME".into(),
        "end" => "VK_END".into(),
        "pageup" => "VK_PRIOR".into(),
        "pagedown" => "VK_NEXT".into(),
        f if f.len() <= 3 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => {
            format!("VK_F{}", &f[1..])
        }
        _ => k.to_owned(),
    }
}

fn key(s: &Session<AutomationHandler>, p: &Value) -> Reply {
    let keys: Vec<String> = p["keys"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let Some((last, mods)) = keys.split_last() else {
        return err("BAD_ARGS", "keys is empty");
    };
    let has = |m: &[&str]| mods.iter().any(|k| m.contains(&k.to_ascii_lowercase().as_str()));
    s.input_key(
        &key_name(last),
        false,
        true,
        has(&["alt"]),
        has(&["ctrl", "control"]),
        has(&["shift"]),
        has(&["cmd", "command", "win", "meta", "super"]),
    );
    Ok(json!({}))
}

fn handle(sessions: &mut HashMap<String, Entry>, next: &mut usize, cmd: &str, p: &Value) -> Reply {
    if cmd == "hello" {
        return Ok(json!({"version": crate::VERSION, "protocol": 1}));
    }
    if cmd == "list_sessions" {
        let list: Vec<Value> = sessions
            .iter()
            .map(|(k, e)| json!({"session": k, "peer": e.peer, "control": if e.agent_control {"agent"} else {"human"}}))
            .collect();
        return Ok(json!({ "sessions": list }));
    }
    if cmd == "connect" {
        let Some(peer) = p["peer"].as_str() else {
            return err("BAD_ARGS", "peer is required");
        };
        let (session, displays) = connect(
            peer,
            p["password"].as_str().unwrap_or(""),
            p["view_only"].as_bool().unwrap_or(false),
        )?;
        *next += 1;
        let id = format!("s{next}");
        sessions.insert(id.clone(), Entry { peer: peer.to_owned(), session, agent_control: true });
        return Ok(json!({"session": id, "displays": displays}));
    }
    let sid = p["session"].as_str().unwrap_or("");
    let Some(e) = sessions.get_mut(sid) else {
        return err("NO_SESSION", format!("unknown session {sid}"));
    };
    let input_cmd = matches!(cmd, "mouse" | "key" | "text" | "clipboard_set" | "files_transfer");
    if input_cmd && !e.agent_control {
        return err("HUMAN_IN_CONTROL", "a human holds control of this session");
    }
    match cmd {
        "disconnect" => {
            e.session.close();
            sessions.remove(sid);
            Ok(json!({}))
        }
        "screenshot" => screenshot(&e.session.ui_handler),
        "mouse" => mouse(&e.session, p),
        "key" => key(&e.session, p),
        "text" => {
            e.session.input_string(p["text"].as_str().unwrap_or(""));
            Ok(json!({}))
        }
        "set_control" => {
            e.agent_control = p["agent"].as_bool().unwrap_or(true);
            Ok(json!({}))
        }
        _ => err("NOT_IMPLEMENTED", format!("{cmd} is not implemented in this NtcomDesk version")),
    }
}

/// Entry point for `NtcomDesk --automation`.
pub fn run() {
    let mut sessions: HashMap<String, Entry> = HashMap::new();
    let mut next = 0usize;
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("automation: bad JSON: {e}");
                continue;
            }
        };
        let id = req["id"].clone();
        let cmd = req["cmd"].as_str().unwrap_or("").to_owned();
        let out = match handle(&mut sessions, &mut next, &cmd, &req) {
            Ok(result) => json!({"id": id, "ok": true, "result": result}),
            Err((code, message)) => json!({"id": id, "ok": false, "error": {"code": code, "message": message}}),
        };
        let mut lock = stdout.lock();
        let _ = writeln!(lock, "{out}");
        let _ = lock.flush();
    }
    for (_, e) in sessions.drain() {
        e.session.close();
    }
}
