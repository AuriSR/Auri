//! A user-invoked, real-audio smoke test.
//!
//! Speaks one sentence through the speech server on its own connection and
//! reports what the protocol shows. It never cancels other clients' speech
//! and does not start the screen reader. Whether the sentence was *heard*,
//! and how soon, is for the user to judge: audible latency cannot be measured
//! from here.

use auri_speech::ssip::{SsipBackend, SsipConfig};
use auri_speech::{Backend, BackendEvent};
use clap::Args;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Args, Clone, Debug)]
pub struct SpeechTestArgs {
    /// What to say.
    #[arg(long, default_value = "Auri speech test. If you can hear this, speech output works.")]
    text: String,
    #[arg(long)]
    speech_socket: Option<PathBuf>,
    #[arg(long)]
    speech_module: Option<String>,
    #[arg(long)]
    speech_language: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    speech_rate: Option<i8>,
}

pub async fn speech_test(a: SpeechTestArgs) -> u8 {
    let cfg = SsipConfig {
        socket: a.speech_socket,
        autospawn: true,
        settings: auri_speech::SpeechSettings {
            output_module: a.speech_module,
            language: a.speech_language,
            rate: a.speech_rate,
            ..Default::default()
        },
    };
    let t0 = Instant::now();
    let mut backend = match SsipBackend::connect(cfg).await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("auri: cannot reach the speech server: {e}");
            return crate::run::EXIT_NO_SPEECH;
        }
    };
    println!("connected to the speech server in {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
    let t1 = Instant::now();
    if let Err(e) = backend.speak(1, &a.text).await {
        eprintln!("auri: the speech server rejected the request: {e}");
        return crate::run::EXIT_NO_SPEECH;
    }
    println!("request accepted after {:.1} ms", t1.elapsed().as_secs_f64() * 1000.0);
    let (mut began, mut ended) = (None, None);
    let limit = Duration::from_secs(20);
    while ended.is_none() && t1.elapsed() < limit {
        match tokio::time::timeout(limit, backend.next_event()).await {
            Ok(Some(BackendEvent::Began(1))) => began = Some(t1.elapsed()),
            Ok(Some(BackendEvent::Ended(1))) | Ok(Some(BackendEvent::Cancelled(1))) => ended = Some(t1.elapsed()),
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => break,
        }
    }
    backend.close().await;
    match began {
        Some(b) => println!("engine reported it began speaking after {:.1} ms (protocol event, not audible sound)", b.as_secs_f64() * 1000.0),
        None => println!("the engine sent no begin event"),
    }
    match ended {
        Some(e) => println!("engine reported it finished after {:.1} ms", e.as_secs_f64() * 1000.0),
        None => println!("the engine sent no end event within {} s", limit.as_secs()),
    }
    println!("Did you hear the sentence? Audible latency cannot be measured by this command.");
    crate::run::EXIT_OK
}
