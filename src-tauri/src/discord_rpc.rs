use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{
    Activity, ActivityType, Assets, Party, Secrets, StatusDisplayType, Timestamps,
};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::nav::MUSIC_HOME_URL;

pub const DISCORD_APP_ID: &str = "1448282290965970975";
pub const DEFAULT_ASSET_KEY: &str = "uwupad_logo";
const IDLE_CLEAR_SECS: u64 = 300;
const RECONNECT_INTERVAL_SECS: u64 = 5;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PlaybackState {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub track_url: Option<String>,
    #[serde(default)]
    pub current_time: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default = "default_rate")]
    pub playback_rate: f64,
    pub is_playing: bool,
}

fn default_rate() -> f64 {
    1.0
}

enum RpcCommand {
    Update(PlaybackState),
    Clear,
    Shutdown,
}

pub type JoinCallback = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Clone)]
pub struct DiscordRpcManager {
    tx: Sender<RpcCommand>,
}

impl DiscordRpcManager {
    pub fn spawn(on_join: JoinCallback) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("uwupad-discord-rpc".into())
            .spawn(move || run_rpc_loop(rx, on_join))
            .expect("failed to spawn Discord RPC thread");
        Self { tx }
    }

    pub fn update(&self, state: PlaybackState) {
        let _ = self.tx.send(RpcCommand::Update(state));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(RpcCommand::Clear);
    }
}

impl Drop for DiscordRpcManager {
    fn drop(&mut self) {
        let _ = self.tx.send(RpcCommand::Shutdown);
    }
}

/// Computes Unix epoch `(start, end)` timestamps in milliseconds scaled by `playback_rate`.
/// Returns `None` when duration/current_time are invalid or zero.
pub fn compute_timestamps(
    now_ms: i64,
    current_time: f64,
    duration: f64,
    playback_rate: f64,
) -> Option<(i64, i64)> {
    if !duration.is_finite() || duration <= 0.0 || !current_time.is_finite() || current_time < 0.0
    {
        return None;
    }
    let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
        playback_rate.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let pos = current_time.clamp(0.0, duration);
    let elapsed_ms = ((pos / rate) * 1000.0).round() as i64;
    let remaining_ms = (((duration - pos) / rate) * 1000.0).round() as i64;
    let start = now_ms - elapsed_ms;
    let end = now_ms + remaining_ms;
    if end > start {
        Some((start, end))
    } else {
        None
    }
}

/// Discord requires presence strings to be 2..=128 characters.
pub fn sanitize_discord_str(input: &str, fallback: &str) -> String {
    let trimmed = input.trim();
    let base = if trimmed.is_empty() { fallback } else { trimmed };
    let mut out: String = base.chars().take(128).collect();
    if out.chars().count() < 2 {
        out.push(' ');
    }
    out
}

fn safe_https_url(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim)
        .filter(|u| u.starts_with("https://") && u.len() <= 512)
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn is_placeholder_state(state: &PlaybackState) -> bool {
    if state.is_playing || state.duration > 0.0 {
        return false;
    }
    let t = state.title.trim().to_ascii_lowercase();
    t.is_empty() || t == "select a track" || t == "выберите трек"
}

/// Extracts a numeric track ID from URLs like `https://uwupad.me/music/track/12345`.
pub fn extract_track_id(track_url: &str) -> Option<&str> {
    let trimmed = track_url.split(&['?', '#'][..]).next().unwrap_or(track_url);
    let rest = trimmed
        .strip_prefix("https://uwupad.me/music/track/")
        .or_else(|| trimmed.strip_prefix("https://www.uwupad.me/music/track/"))?;
    let id = rest.trim_end_matches('/');
    if !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()) {
        Some(id)
    } else {
        None
    }
}

pub fn build_join_secret(track_url: &str) -> String {
    match extract_track_id(track_url) {
        Some(id) => format!("track:{id}"),
        None => "music".to_string(),
    }
}

pub fn resolve_join_url(secret: &str) -> String {
    if let Some(id) = secret.strip_prefix("track:") {
        if !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()) {
            return format!("https://uwupad.me/music/track/{id}");
        }
    }
    MUSIC_HOME_URL.to_string()
}

fn handle_ipc_event(resp: &Value, on_join: &JoinCallback) {
    if resp.get("evt").and_then(|v| v.as_str()) == Some("ACTIVITY_JOIN") {
        if let Some(secret) = resp
            .get("data")
            .and_then(|d| d.get("secret"))
            .and_then(|s| s.as_str())
        {
            on_join(resolve_join_url(secret));
        }
    }
}

fn subscribe_activity_join(client: &mut DiscordIpcClient) -> Result<(), String> {
    client
        .send(
            json!({
                "cmd": "SUBSCRIBE",
                "evt": "ACTIVITY_JOIN",
                "nonce": "sub-activity-join"
            }),
            1,
        )
        .map_err(|e| format!("subscribe ACTIVITY_JOIN failed: {e}"))?;
    if let Ok((_op, resp)) = client.recv() {
        if resp.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
            eprintln!("[discord-rpc] SUBSCRIBE ACTIVITY_JOIN ERROR: {resp}");
        }
    }
    Ok(())
}

fn build_activity<'a>(
    details: &'a str,
    state_text: &'a str,
    large_image: &'a str,
    track_url: &'a str,
    party_id: &'a str,
    join_secret: &'a str,
    is_playing: bool,
    timestamps: Option<(i64, i64)>,
) -> Activity<'a> {
    let assets = Assets::new()
        .large_image(large_image)
        .large_url(track_url);

    let mut activity = Activity::new()
        .activity_type(ActivityType::Listening)
        .status_display_type(StatusDisplayType::Name)
        .details(details)
        .details_url(track_url)
        .state(state_text)
        .assets(assets)
        .party(Party::new().id(party_id).size([1, 16]))
        .secrets(Secrets::new().join(join_secret));

    if is_playing {
        if let Some((start, end)) = timestamps {
            activity = activity.timestamps(Timestamps::new().start(start).end(end));
        }
    }
    activity
}

fn send_activity(
    client: &mut DiscordIpcClient,
    state: &PlaybackState,
    on_join: &JoinCallback,
) -> Result<(), String> {
    if is_placeholder_state(state) {
        return Ok(());
    }

    let details = sanitize_discord_str(&state.title, "Unknown Title");
    let raw_artist = sanitize_discord_str(&state.artist, "UwUpad Music");
    let state_text = if state.is_playing {
        raw_artist
    } else {
        sanitize_discord_str(&format!("Paused • {raw_artist}"), "Paused")
    };

    let large_image = safe_https_url(state.artwork_url.as_deref()).unwrap_or(DEFAULT_ASSET_KEY);
    let track_url = safe_https_url(state.track_url.as_deref()).unwrap_or(MUSIC_HOME_URL);
    let join_secret = build_join_secret(track_url);
    let party_id = format!("uwupad-{join_secret}");
    let timestamps = if state.is_playing {
        compute_timestamps(
            now_unix_ms(),
            state.current_time,
            state.duration,
            state.playback_rate,
        )
    } else {
        None
    };

    let activity = build_activity(
        &details,
        &state_text,
        large_image,
        track_url,
        &party_id,
        &join_secret,
        state.is_playing,
        timestamps,
    );

    client
        .set_activity(activity)
        .map_err(|e| format!("set_activity failed: {e}"))?;

    if let Ok((_op, resp)) = client.recv() {
        handle_ipc_event(&resp, on_join);
        let is_err = resp.get("evt").and_then(|v| v.as_str()) == Some("ERROR");
        if is_err {
            eprintln!("[discord-rpc] ERROR response: {resp}");
            if large_image != DEFAULT_ASSET_KEY {
                let fallback = build_activity(
                    &details,
                    &state_text,
                    DEFAULT_ASSET_KEY,
                    track_url,
                    &party_id,
                    &join_secret,
                    state.is_playing,
                    timestamps,
                );
                client
                    .set_activity(fallback)
                    .map_err(|e| format!("fallback set_activity failed: {e}"))?;
                if let Ok((_op, fb_resp)) = client.recv() {
                    handle_ipc_event(&fb_resp, on_join);
                }
            }
        }
    }

    Ok(())
}

fn try_connect(
    latest_state: Option<&PlaybackState>,
    on_join: &JoinCallback,
) -> Option<DiscordIpcClient> {
    let mut next = DiscordIpcClient::new(DISCORD_APP_ID);
    if let Err(err) = next.connect() {
        eprintln!("[discord-rpc] connect failed: {err}");
        return None;
    }
    let _ = subscribe_activity_join(&mut next);
    if let Some(s) = latest_state {
        if send_activity(&mut next, s, on_join).is_err() {
            let _ = next.close();
            return None;
        }
    }
    Some(next)
}

fn run_rpc_loop(rx: mpsc::Receiver<RpcCommand>, on_join: JoinCallback) {
    let mut client: Option<DiscordIpcClient> = try_connect(None, &on_join);
    let mut last_connect_attempt = Instant::now();
    let mut latest_state: Option<PlaybackState> = None;
    let mut paused_since: Option<Instant> = None;

    loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(RpcCommand::Shutdown) => {
                if let Some(mut c) = client.take() {
                    let _ = c.clear_activity();
                    let _ = c.close();
                }
                break;
            }
            Ok(RpcCommand::Clear) => {
                latest_state = None;
                paused_since = None;
                if let Some(ref mut c) = client {
                    if c.clear_activity().is_err() {
                        let _ = c.close();
                        client = None;
                    }
                }
            }
            Ok(RpcCommand::Update(state)) => {
                if state.is_playing {
                    paused_since = None;
                } else if paused_since.is_none() {
                    paused_since = Some(Instant::now());
                }
                latest_state = Some(state);

                if let Some(ref mut c) = client {
                    if let Some(ref s) = latest_state {
                        if send_activity(c, s, &on_join).is_err() {
                            let _ = c.close();
                            client = None;
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        // Clear activity after being paused/idle for IDLE_CLEAR_SECS
        if let Some(since) = paused_since {
            if since.elapsed() >= Duration::from_secs(IDLE_CLEAR_SECS) {
                latest_state = None;
                paused_since = None;
                if let Some(ref mut c) = client {
                    if c.clear_activity().is_err() {
                        let _ = c.close();
                        client = None;
                    }
                }
            }
        }

        // Background reconnect loop if Discord is not connected yet
        if client.is_none()
            && last_connect_attempt.elapsed() >= Duration::from_secs(RECONNECT_INTERVAL_SECS)
        {
            last_connect_attempt = Instant::now();
            client = try_connect(latest_state.as_ref(), &on_join);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_normal_speed() {
        assert_eq!(
            compute_timestamps(1_000_000, 30.0, 180.0, 1.0),
            Some((970_000, 1_150_000))
        );
    }

    #[test]
    fn timestamps_nightcore_speed() {
        // 1.25x: 50s elapsed -> 40s real, 150s remaining -> 120s real
        assert_eq!(
            compute_timestamps(1_000_000, 50.0, 200.0, 1.25),
            Some((960_000, 1_120_000))
        );
    }

    #[test]
    fn timestamps_slowed_reverb_speed() {
        // 0.85x: 85s elapsed -> 100s real, 85s remaining -> 100s real
        assert_eq!(
            compute_timestamps(1_000_000, 85.0, 170.0, 0.85),
            Some((900_000, 1_100_000))
        );
    }

    #[test]
    fn timestamps_invalid_inputs() {
        assert_eq!(compute_timestamps(1_000_000, 0.0, 0.0, 1.0), None);
        assert_eq!(compute_timestamps(1_000_000, -5.0, 120.0, 1.0), None);
        assert_eq!(compute_timestamps(1_000_000, 10.0, f64::NAN, 1.0), None);
        assert_eq!(compute_timestamps(1_000_000, 10.0, f64::INFINITY, 1.0), None);
    }

    #[test]
    fn sanitize_discord_str_bounds() {
        assert_eq!(sanitize_discord_str("", "Fallback"), "Fallback");
        assert_eq!(sanitize_discord_str("   ", "Fallback"), "Fallback");
        assert_eq!(sanitize_discord_str("X", "Fallback"), "X ");
        let long = "a".repeat(200);
        assert_eq!(sanitize_discord_str(&long, "Fallback").chars().count(), 128);
    }

    #[test]
    fn join_secret_roundtrip() {
        assert_eq!(
            extract_track_id("https://uwupad.me/music/track/12345"),
            Some("12345")
        );
        assert_eq!(
            extract_track_id("https://www.uwupad.me/music/track/98765/?ref=dc"),
            Some("98765")
        );
        assert_eq!(extract_track_id("https://uwupad.me/music"), None);
        assert_eq!(
            extract_track_id("https://uwupad.me/music/track/notanid"),
            None
        );
        assert_eq!(
            build_join_secret("https://uwupad.me/music/track/42"),
            "track:42"
        );
        assert_eq!(build_join_secret("https://uwupad.me/music"), "music");
        assert_eq!(
            resolve_join_url("track:42"),
            "https://uwupad.me/music/track/42"
        );
        assert_eq!(resolve_join_url("track:bad!"), MUSIC_HOME_URL);
        assert_eq!(resolve_join_url("music"), MUSIC_HOME_URL);
    }

    #[test]
    #[ignore]
    fn live_discord_rpc_smoke() {
        let mut client = DiscordIpcClient::new(DISCORD_APP_ID);
        client
            .connect()
            .expect("failed to connect to local Discord IPC");

        client
            .send(
                json!({
                    "cmd": "SUBSCRIBE",
                    "evt": "ACTIVITY_JOIN",
                    "nonce": "sub-activity-join"
                }),
                1,
            )
            .expect("failed to send SUBSCRIBE ACTIVITY_JOIN");
        let (sub_op, sub_resp) = client.recv().expect("failed to recv SUBSCRIBE response");
        println!("LIVE SUB RESP (op={sub_op}): {sub_resp}");

        let now_ms = now_unix_ms();
        let timestamps = compute_timestamps(now_ms, 16.0, 155.0, 1.0);
        let activity = build_activity(
            "Smoke Test Track",
            "UwUpad Test Artist",
            DEFAULT_ASSET_KEY,
            "https://uwupad.me/music/track/12345",
            "uwupad-track:12345",
            "track:12345",
            true,
            timestamps,
        );
        client
            .set_activity(activity)
            .expect("failed to send SET_ACTIVITY");
        let (op, resp) = client.recv().expect("failed to recv SET_ACTIVITY response");
        println!("LIVE RPC RESP (op={op}): {resp}");
        assert_ne!(
            resp.get("evt").and_then(|v| v.as_str()),
            Some("ERROR"),
            "Discord returned ERROR: {resp}"
        );
        let _ = client.clear_activity();
        let _ = client.recv();
        let _ = client.close();
    }
}
