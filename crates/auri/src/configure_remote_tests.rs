//! The settings of Remote Access as the settings window gets them: what
//! each requires, and the automatic connection refused without what it needs.

use super::*;

#[tokio::test]
async fn remote_access_has_nvdas_settings_each_changed_only_where_nvda_lets_it_be() {
    let f = fixture("remote", Some("[general]\nlanguage = \"tr\"\n"));
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    let setting = |key: &str| d.settings.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("{key}")).clone();
    assert_eq!(setting("remote.enabled").value, json!(false), "NVDA's default: off");
    assert_eq!(setting("remote.enabled").label, "Uzaktan Erişimi Etkinleştir");
    assert_eq!(setting("remote.confirm_disconnect_as_follower").value, json!(true));
    assert!(d.categories.iter().any(|c| c.id == "remote" && c.label == "Uzaktan erişim"));
    // The group needs Remote Access on, the automatic connection needs its check box, the host or the port its server.
    assert_eq!(setting("remote.mute_on_local_control").requires, vec![("remote.enabled".to_string(), json!(true))]);
    assert_eq!(setting("remote.key").requires.len(), 2);
    assert!(setting("remote.host").requires.contains(&("remote.server".to_string(), json!("existing"))));
    assert!(setting("remote.port").requires.contains(&("remote.server".to_string(), json!("local"))));
    assert!(setting("speech.rate").requires.is_empty());
    // What only Eloquence has.
    assert_eq!(setting("speech.head_size").requires, vec![("speech.synthesizer".to_string(), json!("eloquence"))]);
    assert_eq!(setting("speech.wideband").requires.len(), 2, "and a rate that has room for it");
    // NVDA's eSpeak NG settings, shown while a synthesizer in Auri itself speaks.
    for key in ["speech.rate_boost", "speech.inflection"] {
        assert_eq!(setting(key).requires, vec![("speech.synthesizer".to_string(), json!({"one_of": ["espeak", "eloquence"]}))]);
    }
    // An automatic connection without its host or key is refused, with NVDA's words.
    let refused: ConfigSetResult = f.call("config.set", json!({"values": {"remote.enabled": true, "remote.autoconnect": true, "remote.key": "1234"}})).await;
    assert!(!refused.applied);
    assert_eq!(refused.problems[0].key, "remote.host");
    assert!(refused.problems[0].message.starts_with("Auri başladıktan sonra, varolan bir sunucuya"));
    let local: ConfigSetResult = f.call("config.set", json!({"values": {"remote.enabled": true, "remote.autoconnect": true, "remote.server": "local"}})).await;
    assert_eq!(local.problems[0].key, "remote.key");
    let done: ConfigSetResult =
        f.call("config.set", json!({"values": {"remote.enabled": true, "remote.autoconnect": true, "remote.server": "local", "remote.key": "1234567"}})).await;
    assert!(done.applied, "{done:?}");
    assert!(f.file().contains("[remote]\nenabled = true\nautoconnect = true\nserver = \"local\"\nkey = \"1234567\"\n"), "{}", f.file());
}

#[tokio::test]
async fn a_file_whose_automatic_connection_lacks_its_key_still_lets_other_settings_change() {
    // Written by hand, or before the check: Remote Access's own settings are what is refused.
    let f = fixture("remote-file", Some("[remote]\nenabled = true\nautoconnect = true\n"));
    let rate: ConfigSetResult = f.call("config.set", json!({"values": {"speech.rate": 60}})).await;
    assert!(rate.applied, "{rate:?}");
    let still: ConfigSetResult = f.call("config.set", json!({"values": {"remote.mode": "leader"}})).await;
    assert!(!still.applied);
    assert_eq!(still.problems[0].key, "remote.host");
}
