//! What NVDA's Remote Access protocol is made of, version 2: the kinds of
//! message, the two roles, where a server is, and the link one computer
//! gives another to connect with.
//!
//! The wire: TLS over TCP, port 6837 unless said otherwise; one JSON object
//! per line, ended by a newline; each object says its kind in `type`. A
//! client says its protocol version, then joins a channel by its key in a
//! role, or asks the server for a key. Everything a client sends once it
//! has joined goes to every other client of the channel, with `origin` (the
//! sender's number) added by the server.

/// The version of the protocol NVDA 2025 and later speak.
pub const PROTOCOL_VERSION: u32 = 2;
/// The port a Remote Access server listens on unless it is told another.
pub const SERVER_PORT: u16 = 6837;
/// How a link to a session starts.
pub const URL_PREFIX: &str = "nvdaremote://";

/// The kinds of message, as `type` names them.
pub mod kind {
    pub const PROTOCOL_VERSION: &str = "protocol_version";
    pub const JOIN: &str = "join";
    pub const CHANNEL_JOINED: &str = "channel_joined";
    pub const CLIENT_JOINED: &str = "client_joined";
    pub const CLIENT_LEFT: &str = "client_left";
    pub const GENERATE_KEY: &str = "generate_key";
    pub const KEY: &str = "key";
    pub const SPEAK: &str = "speak";
    pub const CANCEL: &str = "cancel";
    pub const PAUSE_SPEECH: &str = "pause_speech";
    pub const TONE: &str = "tone";
    pub const WAVE: &str = "wave";
    pub const SEND_SAS: &str = "send_SAS";
    pub const INDEX: &str = "index";
    pub const DISPLAY: &str = "display";
    pub const BRAILLE_INPUT: &str = "braille_input";
    pub const SET_BRAILLE_INFO: &str = "set_braille_info";
    pub const SET_DISPLAY_SIZE: &str = "set_display_size";
    pub const SET_CLIPBOARD_TEXT: &str = "set_clipboard_text";
    pub const MOTD: &str = "motd";
    pub const VERSION_MISMATCH: &str = "version_mismatch";
    pub const PING: &str = "ping";
    pub const ERROR: &str = "error";
    pub const NVDA_NOT_CONNECTED: &str = "nvda_not_connected";

    /// The kinds only the server says: one that comes from a client of the
    /// channel is a forgery, and a relay hosted here does not pass it on.
    pub const SERVER_ONLY: [&str; 9] =
        [CHANNEL_JOINED, CLIENT_JOINED, CLIENT_LEFT, GENERATE_KEY, MOTD, VERSION_MISMATCH, ERROR, PING, NVDA_NOT_CONNECTED];
}

/// What a computer does in a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Controls another computer: sends its keys, hears that computer's speech.
    Leader,
    /// Is controlled: types the keys it gets, sends its speech.
    Follower,
}

impl Mode {
    /// The word the protocol has for the role (`connection_type`).
    pub fn wire(self) -> &'static str {
        match self {
            Mode::Leader => "master",
            Mode::Follower => "slave",
        }
    }

    pub fn from_wire(word: &str) -> Option<Mode> {
        match word {
            "master" => Some(Mode::Leader),
            "slave" => Some(Mode::Follower),
            _ => None,
        }
    }

    /// The other role: the one a link given away asks for.
    pub fn other(self) -> Mode {
        match self {
            Mode::Leader => Mode::Follower,
            Mode::Follower => Mode::Leader,
        }
    }
}

/// Where a server is, written "host", "host:port" or "[v6 address]:port".
/// A missing port is [`SERVER_PORT`]. `None` for what names no host.
pub fn parse_address(text: &str) -> Option<(String, u16)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = text.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if after.is_empty() => SERVER_PORT,
            None => return None,
        };
        return (!host.is_empty()).then(|| (host.to_string(), port));
    }
    match text.rsplit_once(':') {
        // More than one colon and no brackets: a v6 address without a port.
        Some((host, _)) if host.contains(':') => Some((text.to_string(), SERVER_PORT)),
        Some((host, port)) => Some((host.to_string(), port.parse().ok()?)).filter(|(h, _)| !h.is_empty()),
        None => Some((text.to_string(), SERVER_PORT)),
    }
}

/// A host and port written as NVDA writes them: the port left out when it
/// is the usual one, a v6 address in brackets. Trusted certificates are
/// kept under this.
pub fn address_text(host: &str, port: u16) -> String {
    let host = if host.contains(':') { format!("[{host}]") } else { host.to_string() };
    if port == SERVER_PORT {
        host
    } else {
        format!("{host}:{port}")
    }
}

/// A link to a session: where, with which key, and in which role the one
/// who opens it joins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub host: String,
    pub port: u16,
    pub key: String,
    pub mode: Mode,
    /// The server's certificate is not checked (a server hosted on a computer).
    pub insecure: bool,
}

impl Link {
    /// The link as NVDA writes it: `nvdaremote://host:port?key=…&mode=…`.
    pub fn to_url(&self) -> String {
        let mut url = format!("{URL_PREFIX}{}?key={}&mode={}", address_text(&self.host, self.port), encode(&self.key), self.mode.wire());
        if self.insecure {
            url.push_str("&insecure=true");
        }
        url
    }

    /// Read a link NVDA wrote. `None` without a host, a key or a known role.
    pub fn from_url(url: &str) -> Option<Link> {
        let rest = url.trim().strip_prefix(URL_PREFIX)?;
        let (place, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (host, port) = parse_address(place.trim_end_matches('/'))?;
        let mut key = None;
        let mut mode = None;
        let mut insecure = false;
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let value = decode(value);
            match name {
                "key" => key = Some(value),
                "mode" => mode = Mode::from_wire(&value.to_lowercase()),
                "insecure" => insecure = value.eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
        let key = key.filter(|k| !k.is_empty())?;
        Some(Link { host, port, key, mode: mode?, insecure })
    }
}

/// A key for a server hosted here, as NVDA makes one: seven digits, the
/// first not 0, from the system's randomness. `None` when that cannot be
/// read: a key that can be guessed is never made.
pub fn local_key() -> Option<String> {
    key_digits(random_bytes())
}

/// Seven digits of a key from random bytes, as NVDA makes one: the first 1
/// to 8, the others 0 to 8. Each digit is as likely as any other: a byte
/// past the last whole run of the digits' range is passed by. `None` when
/// the bytes run out, or too many are passed by.
fn key_digits(mut next: impl FnMut() -> Option<u8>) -> Option<String> {
    let mut key = String::with_capacity(7);
    for _ in 0..1000 {
        if key.len() == 7 {
            return Some(key);
        }
        let (first, range) = if key.is_empty() { (b'1', 8u16) } else { (b'0', 9u16) };
        let byte = u16::from(next()?);
        if byte < 256 - 256 % range {
            key.push(char::from(first + (byte % range) as u8));
        }
    }
    (key.len() == 7).then_some(key)
}

/// The system's random bytes, read as they are needed. `None` once they cannot be.
fn random_bytes() -> impl FnMut() -> Option<u8> {
    use std::io::Read;
    let mut random = std::fs::File::open("/dev/urandom").ok();
    let mut bytes = [0u8; 16];
    let mut at = bytes.len();
    move || {
        if at == bytes.len() {
            random.as_mut()?.read_exact(&mut bytes).ok()?;
            at = 0;
        }
        at += 1;
        Some(bytes[at - 1])
    }
}

/// Percent-encode what a query value may not hold.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(char::from(b)),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(high), Some(low)) => {
                    out.push(high << 4 | low);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).and_then(|v| u8::try_from(v).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_and_written_as_nvda_has_them() {
        assert_eq!(parse_address("nvdaremote.com"), Some(("nvdaremote.com".into(), 6837)));
        assert_eq!(parse_address("example.org:7000"), Some(("example.org".into(), 7000)));
        assert_eq!(parse_address("[::1]:7000"), Some(("::1".into(), 7000)));
        assert_eq!(parse_address("[::1]"), Some(("::1".into(), 6837)));
        assert_eq!(parse_address("fe80::1"), Some(("fe80::1".into(), 6837)));
        assert_eq!(parse_address(""), None);
        assert_eq!(parse_address("host:port"), None);
        assert_eq!(address_text("nvdaremote.com", 6837), "nvdaremote.com");
        assert_eq!(address_text("::1", 7000), "[::1]:7000");
    }

    #[test]
    fn a_link_holds_where_the_key_and_the_role() {
        let link = Link { host: "example.org".into(), port: 7000, key: "a b&c".into(), mode: Mode::Follower, insecure: false };
        let url = link.to_url();
        assert_eq!(url, "nvdaremote://example.org:7000?key=a+b%26c&mode=slave");
        assert_eq!(Link::from_url(&url), Some(link));
        let nvda = Link::from_url("nvdaremote://nvdaremote.com/?key=1234567&mode=master&insecure=true").unwrap();
        assert_eq!((nvda.host.as_str(), nvda.port, nvda.key.as_str(), nvda.mode, nvda.insecure), ("nvdaremote.com", 6837, "1234567", Mode::Leader, true));
        assert_eq!(Link::from_url("nvdaremote://host?mode=master"), None);
        assert_eq!(Link::from_url("https://host?key=1&mode=master"), None);
    }

    #[test]
    fn a_local_key_is_seven_digits_not_starting_with_zero() {
        for _ in 0..50 {
            let key = local_key().unwrap();
            assert_eq!(key.len(), 7);
            assert!(key.chars().all(|c| c.is_ascii_digit() && c != '9'));
            assert!(!key.starts_with('0'));
        }
    }

    #[test]
    fn a_key_is_made_of_bytes_that_favour_no_digit_and_never_of_too_few() {
        // 255: the first digit's 8 (a whole run of eight), then passed by (past the last run of nine).
        let mut bytes = [255u8, 255, 0, 9, 17, 251, 252, 1, 2, 3].into_iter();
        assert_eq!(key_digits(|| bytes.next()).as_deref(), Some("8008812"));
        let mut short = [1u8, 2, 3].into_iter();
        assert_eq!(key_digits(|| short.next()), None);
        assert_eq!(key_digits(|| Some(255)), None, "bytes that are always passed by make no key");
    }
}
