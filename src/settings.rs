//! The original's Settings and its settings screens. Sunrise draws the screen (Options > Mods) and saves the
//! values itself, so what is left is declaring them and keeping a copy the other parts can read cheaply.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{ClientSetupContext, Registrar, SettingKey, SettingSpec, SettingValue};

const KEEP_RENDER_KEY: &str = "keep_render";
const UPDATE_SOURCE_KEY: &str = "update_source";
const EXPERIMENTAL_BUILDS_KEY: &str = "experimental_builds";

static KEEP_RENDER: AtomicBool = AtomicBool::new(false);
static GITHUB: AtomicBool = AtomicBool::new(false);
static EXPERIMENTAL_BUILDS: AtomicBool = AtomicBool::new(false);

struct Keys {
    keep_render: Option<SettingKey>,
    update_source: Option<SettingKey>,
    experimental_builds: Option<SettingKey>,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UpdateSource {
    Modrinth,
    GitHub,
}

impl UpdateSource {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::GitHub => "GitHub",
        }
    }
}

pub fn keep_render() -> bool {
    KEEP_RENDER.load(Ordering::Relaxed)
}

pub fn update_source() -> UpdateSource {
    if GITHUB.load(Ordering::Relaxed) { UpdateSource::GitHub } else { UpdateSource::Modrinth }
}

pub fn experimental_builds() -> bool {
    EXPERIMENTAL_BUILDS.load(Ordering::Relaxed)
}

pub fn register(r: &mut dyn Registrar) {
    let keep_render = add(
        r,
        SettingSpec::toggle(KEEP_RENDER_KEY, "marlowcrystal.config.keep_render", false)
            .tooltip("marlowcrystal.config.keep_render.description"),
        "marlowcrystal.config.category.crystals",
    );
    // The original shows the source names as they are; Sunrise wants a translation key per option.
    let update_source = add(
        r,
        SettingSpec::choice(
            UPDATE_SOURCE_KEY,
            "marlowcrystal.config.update_source",
            ["marlowcrystal.config.update_source.modrinth", "marlowcrystal.config.update_source.github"],
            0,
        )
        .tooltip("marlowcrystal.config.update_source.description"),
        "marlowcrystal.config.category.updates",
    );
    let experimental_builds = add(
        r,
        SettingSpec::toggle(EXPERIMENTAL_BUILDS_KEY, "marlowcrystal.config.experimental_builds", false)
            .tooltip("marlowcrystal.config.experimental_builds.description"),
        "marlowcrystal.config.category.updates",
    );
    let _ = KEYS.set(Keys { keep_render, update_source, experimental_builds });
}

fn add(r: &mut dyn Registrar, spec: SettingSpec, category: &str) -> Option<SettingKey> {
    let name = spec.key.clone();
    let key = match r.register_setting(spec) {
        Ok(key) => key,
        Err(error) => {
            log::error!("[MarlowCrystal] Could not register the setting {name}: {error}");
            return None;
        }
    };
    if let Err(error) = r.categorize_setting(&name, category) {
        log::warn!("[MarlowCrystal] Could not categorize the setting {name}: {error}");
    }
    Some(key)
}

/// Reads the saved values, which `changed` only reports once they differ.
pub fn load(cx: &dyn ClientSetupContext) {
    let Some(keys) = KEYS.get() else { return };
    let saved = [
        (KEEP_RENDER_KEY, keys.keep_render),
        (UPDATE_SOURCE_KEY, keys.update_source),
        (EXPERIMENTAL_BUILDS_KEY, keys.experimental_builds),
    ];
    for (name, key) in saved {
        let Some(key) = key else { continue };
        match cx.setting(key) {
            Ok(value) => changed(name, value),
            Err(error) => log::warn!("[MarlowCrystal] Could not read the setting {name}, using its default: {error}"),
        }
    }
}

pub fn changed(key: &str, value: SettingValue) {
    match (key, value) {
        (KEEP_RENDER_KEY, SettingValue::Toggle(on)) => KEEP_RENDER.store(on, Ordering::Relaxed),
        (UPDATE_SOURCE_KEY, SettingValue::Choice(index)) => GITHUB.store(index == 1, Ordering::Relaxed),
        (EXPERIMENTAL_BUILDS_KEY, SettingValue::Toggle(on)) => EXPERIMENTAL_BUILDS.store(on, Ordering::Relaxed),
        _ => {}
    }
}
