//! The desktop's sound server for audio ducking, through `pactl`: the
//! PulseAudio protocol, which PulseAudio and PipeWire (`pipewire-pulse`)
//! both take. Its streams of playback ("sink inputs") are listed as JSON,
//! given their volumes as numbers of the server's units, and watched for
//! new ones with `pactl subscribe` while other programs are quieter.

use crate::ducking::{Mixer, Stream};
use futures_util::future::BoxFuture;
use serde_json::Value;
use std::process::Stdio;
use tokio::io::AsyncBufReadExt;
use tokio::process::Command;
use tokio::sync::mpsc;

/// The programs whose streams speak, by the name of their program.
const SPEAKERS: &[&str] = &["auri", "orca", "fenrir", "speech-dispatcher", "espeak", "espeak-ng"];

pub struct Pactl;

impl Mixer for Pactl {
    fn available(&self) -> BoxFuture<'static, bool> {
        Box::pin(async { pactl(&["info"]).await.is_ok() })
    }

    fn streams(&self) -> BoxFuture<'static, Result<Vec<Stream>, String>> {
        Box::pin(async {
            let listed = pactl(&["-f", "json", "list", "sink-inputs"]).await?;
            parse_streams(&listed, std::process::id())
        })
    }

    fn set_volume(&self, index: u32, volume: Vec<u32>) -> BoxFuture<'static, Result<(), String>> {
        Box::pin(async move {
            let mut arguments = vec!["set-sink-input-volume".to_string(), index.to_string()];
            arguments.extend(volume.iter().map(u32::to_string));
            pactl(&arguments.iter().map(String::as_str).collect::<Vec<_>>()).await.map(drop)
        })
    }

    fn new_streams(&self) -> mpsc::Receiver<()> {
        let (tell, told) = mpsc::channel(1);
        tokio::spawn(async move {
            let child = Command::new("pactl")
                .arg("subscribe")
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn();
            let Ok(mut child) = child else { return };
            let Some(out) = child.stdout.take() else { return };
            let mut lines = tokio::io::BufReader::new(out).lines();
            loop {
                tokio::select! {
                    line = lines.next_line() => match line {
                        Ok(Some(line)) if is_new_stream(&line) => {
                            // One waiting is enough: the streams are listed anew for it.
                            let _ = tell.try_send(());
                        }
                        Ok(Some(_)) => {}
                        _ => break,
                    },
                    // Nobody listens any more: `pactl subscribe` ends with it.
                    _ = tell.closed() => break,
                }
            }
        });
        told
    }
}

/// How long `pactl` may take: a sound server that hangs does not hold Auri up.
const PACTL_WITHIN: std::time::Duration = std::time::Duration::from_secs(2);

/// `pactl` with these arguments; what it wrote, or why it failed.
async fn pactl(arguments: &[&str]) -> Result<String, String> {
    let run = Command::new("pactl").args(arguments).env("LC_ALL", "C").stdin(Stdio::null()).kill_on_drop(true).output();
    let out = tokio::time::timeout(PACTL_WITHIN, run)
        .await
        .map_err(|_| format!("pactl {} did not answer", arguments.join(" ")))?
        .map_err(|e| format!("pactl could not be run: {e}"))?;
    if !out.status.success() {
        return Err(format!("pactl {}: {}", arguments.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The audio outputs of the desktop's sound server ("sinks"), each by the
/// name that chooses it and by the words the desktop shows it with. None
/// where the server is not PipeWire: the ALSA library, which Auri plays
/// through, reaches a chosen output only there.
pub async fn outputs() -> Vec<(String, String)> {
    if !pactl(&["info"]).await.is_ok_and(|info| info.contains("PipeWire")) {
        return Vec::new();
    }
    match pactl(&["-f", "json", "list", "sinks"]).await {
        Ok(listed) => parse_outputs(&listed),
        Err(e) => {
            tracing::debug!(error = %e, "the audio outputs could not be listed");
            Vec::new()
        }
    }
}

/// The outputs of `pactl -f json list sinks`.
fn parse_outputs(json: &str) -> Vec<(String, String)> {
    let listed: Value = serde_json::from_str(json).unwrap_or_default();
    let text = |s: &Value, key: &str| s.get(key).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let output = |s: &Value| text(s, "name").map(|name| (name.clone(), text(s, "description").unwrap_or(name)));
    listed.as_array().map(|sinks| sinks.iter().filter_map(output).collect()).unwrap_or_default()
}

/// A line of `pactl subscribe` that says a stream of playback came.
fn is_new_stream(line: &str) -> bool {
    line.starts_with("Event 'new' on sink-input")
}

/// The streams of `pactl -f json list sink-inputs`; those of process `own` speak.
pub fn parse_streams(json: &str, own: u32) -> Result<Vec<Stream>, String> {
    let listed: Value = serde_json::from_str(json).map_err(|e| format!("pactl wrote what is not JSON: {e}"))?;
    let streams = listed.as_array().ok_or("pactl wrote no list")?;
    Ok(streams.iter().filter_map(|s| stream(s, own)).collect())
}

fn stream(s: &Value, own: u32) -> Option<Stream> {
    let index = u32::try_from(s.get("index")?.as_u64()?).ok()?;
    // The channels in their order, which is the order their volumes are set in.
    let volumes = s.get("volume")?;
    let volume = s
        .get("channel_map")?
        .as_str()?
        .split(',')
        .map(|channel| volumes.get(channel.trim())?.get("value")?.as_u64().and_then(|v| u32::try_from(v).ok()))
        .collect::<Option<Vec<u32>>>()?;
    if volume.is_empty() {
        return None;
    }
    let property = |key: &str| s.get("properties").and_then(|p| p.get(key)).and_then(Value::as_str).unwrap_or("");
    let program = property("application.process.binary").rsplit('/').next().unwrap_or("");
    // Streams that speak, and the short sounds of events (gone before they could be given back).
    let spared = property("application.process.id").parse::<u32>().is_ok_and(|pid| pid == own)
        || SPEAKERS.contains(&program)
        || program.starts_with("sd_")
        || property("application.name").starts_with("speech-dispatcher")
        || property("application.name").starts_with("Fenrir")
        || property("media.role").eq_ignore_ascii_case("accessibility")
        || property("media.role").eq_ignore_ascii_case("event");
    // What the server keeps the volume of the next stream by: PulseAudio's
    // stream-restore and WirePlumber's restore-stream look at these in this order.
    let key = ["media.role", "application.id", "application.name", "media.name"]
        .into_iter()
        .find(|name| !property(name).is_empty())
        .map(|name| format!("{name}={}", property(name)))
        .unwrap_or_default();
    Some(Stream { index, volume, spared, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As pactl 17 lists them, with the properties that matter here.
    const LISTED: &str = r#"[
      {"index": 62, "channel_map": "front-left,front-right",
       "volume": {"front-left": {"value": 65536, "value_percent": "100%"}, "front-right": {"value": 32768, "value_percent": "50%"}},
       "properties": {"application.name": "Firefox", "application.process.binary": "firefox", "application.process.id": "4242"}},
      {"index": 63, "channel_map": "mono", "volume": {"mono": {"value": 65536}},
       "properties": {"application.name": "speech-dispatcher-espeak-ng", "application.process.binary": "speech-dispatcher"}},
      {"index": 64, "channel_map": "mono", "volume": {"mono": {"value": 65536}},
       "properties": {"application.name": "speech-dispatcher-dummy", "application.process.binary": "sd_dummy"}},
      {"index": 65, "channel_map": "front-left,front-right",
       "volume": {"front-left": {"value": 40000}, "front-right": {"value": 40000}},
       "properties": {"application.name": "ALSA plug-in [auri]", "application.process.id": "777"}},
      {"index": 66, "channel_map": "mono", "volume": {"mono": {"value": 65536}},
       "properties": {"application.name": "Fenrir sounds", "application.process.binary": "/usr/bin/fenrir"}},
      {"index": 67, "channel_map": "mono", "volume": {"mono": {"value": 50000}}, "properties": {"media.role": "game", "application.name": "Doom"}},
      {"index": 69, "channel_map": "mono", "volume": {"mono": {"value": 50000}}, "properties": {"media.role": "event", "application.name": "Panel"}},
      {"index": 68, "channel_map": "mono", "volume": {}, "properties": {}}
    ]"#;

    #[test]
    fn streams_are_read_with_their_volumes_in_channel_order_and_those_that_speak_known() {
        let streams = parse_streams(LISTED, 777).unwrap();
        let keys: Vec<&str> = streams.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys[0], "application.name=Firefox");
        assert_eq!(keys[5], "media.role=game", "the role before the program, as the server keeps them");
        let seen: Vec<(u32, Vec<u32>, bool)> = streams.into_iter().map(|s| (s.index, s.volume, s.spared)).collect();
        assert_eq!(
            seen,
            [
                (62, vec![65536, 32768], false),
                (63, vec![65536], true),
                (64, vec![65536], true),
                (65, vec![40000, 40000], true),
                (66, vec![65536], true),
                (67, vec![50000], false),
                (69, vec![50000], true),
            ],
            "a stream without its volumes is passed over"
        );
        assert!(parse_streams("Connection failure", 1).is_err());
    }

    #[test]
    fn the_outputs_are_listed_by_name_with_the_words_the_desktop_shows() {
        let listed = r#"[{"index": 1, "name": "alsa_output.usb", "description": "USB Audio"}, {"name": "null", "description": ""}, {"index": 3}]"#;
        let of = |name: &str, words: &str| (name.to_string(), words.to_string());
        assert_eq!(parse_outputs(listed), [of("alsa_output.usb", "USB Audio"), of("null", "null")]);
        assert!(parse_outputs("Connection failure").is_empty());
    }

    #[test]
    fn only_a_new_stream_of_playback_is_news() {
        assert!(is_new_stream("Event 'new' on sink-input #128"));
        assert!(!is_new_stream("Event 'change' on sink-input #128"));
        assert!(!is_new_stream("Event 'new' on source-output #12"));
    }
}
