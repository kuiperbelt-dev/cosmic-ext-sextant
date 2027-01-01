//! "Sound output…": the outputs PipeWire has, named as COSMIC Settings names them, the one in
//! use marked; Enter makes one the default with `wpctl`.

use std::time::Duration;

use serde_json::Value;

use super::{CURRENT_ICON, Context, Def, Job, Step, Work, output, row};
use crate::command_run::on_path;
use crate::engine::Engine;
use crate::fuzzy::Fuzzy;
use crate::layout::Enter;
use crate::providers::{Item, Outcome};

const DUMP: &str = "pw-dump";
const CONTROL: &str = "wpctl";

pub(super) const COMMAND: Def = Def {
    id: "sound",
    title: || word!("command-sound"),
    keywords: || word!("command-sound-keywords"),
    icon: "audio-volume-high",
    probe: || on_path(DUMP) && on_path(CONTROL),
    keeps: false,
    one_line: None,
    open: |_: &Context| Box::new(Sound::default()),
};

#[derive(Debug, Clone, PartialEq)]
struct Device {
    id: u64,
    name: String,
    current: bool,
}

/// The words of a device's name as COSMIC Settings shortens them.
fn shortened(name: &str) -> String {
    let name = name
        .replace("High Definition", "HD")
        .replace("DisplayPort", "DP")
        .replace("Controller", "");
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name of the port in use of the device that `node` belongs to.
fn port<'a>(objects: &'a [Value], node: &Value) -> Option<&'a str> {
    let device = node["device.id"].as_u64()?;
    let part = node["card.profile.device"].as_u64()?;
    let params = &objects.iter().find(|o| o["id"].as_u64() == Some(device))?["info"]["params"];
    let usable = |route: &&Value| route["direction"] == "Output" && route["available"] != "no";
    let list = |name: &str| params[name].as_array().into_iter().flatten();
    list("Route")
        .filter(usable)
        .find(|r| r["device"].as_u64() == Some(part))
        .or_else(|| {
            list("EnumRoute").filter(usable).find(|r| {
                let parts = r["devices"].as_array();
                parts.is_some_and(|d| d.iter().any(|d| d.as_u64() == Some(part)))
            })
        })
        .and_then(|r| r["description"].as_str())
}

/// The outputs in what `pw-dump` prints. A sink that only carries other sinks has the class
/// `Audio/Sink/Internal`, and COSMIC Settings does not list it.
fn devices(dump: &str) -> Vec<Device> {
    let Ok(Value::Array(objects)) = serde_json::from_str(dump) else {
        return Vec::new();
    };
    let default = objects
        .iter()
        .filter(|o| o["props"]["metadata.name"] == "default")
        .flat_map(|o| o["metadata"].as_array().into_iter().flatten())
        .find(|m| m["key"] == "default.audio.sink")
        .and_then(|m| m["value"]["name"].as_str());
    let mut found: Vec<Device> = objects
        .iter()
        .filter_map(|object| {
            let props = &object["info"]["props"];
            if props["media.class"] != "Audio/Sink" {
                return None;
            }
            let text = |key: &str| props[key].as_str().unwrap_or_default();
            let (full, profile) = (text("node.description"), text("device.profile.description"));
            let base = match profile {
                "" => full,
                profile => full.strip_suffix(profile).unwrap_or(full).trim_end(),
            };
            let port = port(&objects, props).unwrap_or(profile);
            let name = match shortened(port) {
                port if port.is_empty() => shortened(base),
                port => format!("{port} - {}", shortened(base)),
            };
            Some(Device {
                id: object["id"].as_u64()?,
                name,
                current: default.is_some() && props["node.name"].as_str() == default,
            })
        })
        .collect();
    // The one in use first, so that Enter on the list as it comes changes nothing.
    found.sort_by(|a, b| (!a.current, &a.name).cmp(&(!b.current, &b.name)));
    found
}

#[derive(Default)]
struct Sound {
    /// None until they are read.
    devices: Option<Vec<Device>>,
    asked: bool,
    fuzzy: Fuzzy,
}

impl Step for Sound {
    fn question(&self) -> String {
        word!("step-sound-question")
    }

    fn line(&self, found: bool) -> String {
        if found || self.devices.is_none() {
            word!("step-sound-line")
        } else {
            word!("step-sound-none")
        }
    }

    fn rows(&mut self, typed: &str, _: &mut Engine) -> Vec<Item> {
        let prepared = self.fuzzy.prepare(typed.trim());
        let listed = self.devices.iter().flatten();
        listed
            .filter(|d| {
                prepared
                    .as_ref()
                    .is_none_or(|q| self.fuzzy.score(q, &d.name).is_some())
            })
            .map(|d| {
                let (note, icon) = if d.current {
                    (Some(word!("sound-current")), CURRENT_ICON)
                } else {
                    (None, "audio-volume-high")
                };
                let key = format!("sound:{}", d.id);
                row(&key, d.name.clone(), note, icon, Enter::Use)
            })
            .collect()
    }

    fn work(&mut self, _: &str) -> Option<Work> {
        if std::mem::replace(&mut self.asked, true) {
            return None;
        }
        Some(Work {
            rest: Duration::ZERO,
            job: Box::new(|| Box::new(output(&[DUMP]).map(|d| devices(&d)).unwrap_or_default())),
        })
    }

    fn found(&mut self, found: super::Found) {
        if let Ok(devices) = found.downcast::<Vec<Device>>() {
            self.devices = Some(*devices);
        }
    }

    fn enter(&mut self, item: &Item, _: &str, _: &mut Engine) -> Outcome {
        let Some(id) = item.key.strip_prefix("sound:") else {
            return Outcome::Nothing;
        };
        Outcome::Wait(Box::new(Job {
            argv: [CONTROL, "set-default", id].map(str::to_string).to_vec(),
            input: None,
            doing: word!("step-sound-line"),
            failed: word!("sound-failed"),
            late: word!("sound-failed"),
        }))
    }
}
