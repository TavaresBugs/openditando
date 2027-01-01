//! Port of `app/src/microphones.{h,cpp}` + Linux discovery from `platform_linux.cpp`.

use std::collections::HashSet;
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Microphone {
    pub name: String,
    pub description: String,
}

pub fn parse_pw_dump_json(data: &[u8]) -> Vec<Microphone> {
    let Ok(Value::Array(items)) = serde_json::from_slice::<Value>(data) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for item in items {
        if item.get("type").and_then(Value::as_str) != Some("PipeWire:Interface:Node") {
            continue;
        }
        let Some(props) = item
            .get("info")
            .and_then(|v| v.get("props"))
            .and_then(Value::as_object)
        else {
            continue;
        };
        let media_class = props
            .get("media.class")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !media_class.starts_with("Audio/Source") {
            continue;
        }
        let name = props
            .get("node.name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if name.is_empty() || !seen.insert(name.to_owned()) {
            continue;
        }
        let description = ["node.description", "device.description", "node.nick"]
            .into_iter()
            .find_map(|k| {
                props
                    .get(k)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(name)
            .to_owned();

        out.push(Microphone {
            name: name.to_owned(),
            description,
        });
    }
    out
}

pub fn parse_pactl_sources_json(data: &[u8]) -> Vec<Microphone> {
    let Ok(Value::Array(items)) = serde_json::from_slice::<Value>(data) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for item in items {
        let props = item.get("properties").and_then(Value::as_object);
        if props
            .and_then(|p| p.get("device.class"))
            .and_then(Value::as_str)
            == Some("monitor")
        {
            continue;
        }
        if item
            .get("monitor_source")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if name.is_empty() || !seen.insert(name.to_owned()) {
            continue;
        }
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name)
            .to_owned();

        out.push(Microphone {
            name: name.to_owned(),
            description,
        });
    }
    out
}

pub fn list_microphones() -> Vec<Microphone> {
    let pw_cmd = std::env::var("DITANDO_PW_DUMP").unwrap_or_else(|_| "pw-dump".to_owned());
    if let Ok(out) = Command::new(pw_cmd).arg("Node").output() {
        if out.status.success() {
            return parse_pw_dump_json(&out.stdout);
        }
    }
    if let Ok(out) = Command::new("pactl")
        .args(["-f", "json", "list", "sources"])
        .output()
    {
        if out.status.success() {
            return parse_pactl_sources_json(&out.stdout);
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pipewire_and_deduplicates_sources() {
        let json = br#"[
            {"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Sink","node.name":"spk"}}},
            {"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Source","node.name":"mv7","node.description":"Shure MV7 USB"}}},
            {"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Source","node.name":"mv7","node.description":"Duplicate"}}},
            {"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Source/Virtual","node.name":"virt","node.nick":"Virtual Mic"}}}
        ]"#;
        let list = parse_pw_dump_json(json);
        assert_eq!(
            list,
            vec![
                Microphone {
                    name: "mv7".into(),
                    description: "Shure MV7 USB".into()
                },
                Microphone {
                    name: "virt".into(),
                    description: "Virtual Mic".into()
                },
            ]
        );
    }

    #[test]
    fn parses_pipewire_airpods_bluez_source() {
        let json = br#"[
            {"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Source","node.name":"bluez_input.14:28:76:9A:9B:44","node.description":"AirPods Pro de Jhon"}}}
        ]"#;
        let list = parse_pw_dump_json(json);
        assert_eq!(
            list,
            vec![Microphone {
                name: "bluez_input.14:28:76:9A:9B:44".into(),
                description: "AirPods Pro de Jhon".into()
            }]
        );
    }

    #[test]
    fn parses_pactl_and_skips_monitors() {
        let json = br#"[
            {"name":"alsa_output.monitor","description":"Monitor","properties":{"device.class":"monitor"}},
            {"name":"alsa_input.usb","description":"USB Mic","properties":{"device.class":"sound"}}
        ]"#;
        let list = parse_pactl_sources_json(json);
        assert_eq!(
            list,
            vec![Microphone {
                name: "alsa_input.usb".into(),
                description: "USB Mic".into()
            }]
        );
    }
}
