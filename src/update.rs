//! Port of UpdateCheck, ModrinthSource, GitHubSource and JsonHttp. The original's jars cannot run on Sunrise,
//! so this logs when the original moved past the release this port follows.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::settings::{self, UpdateSource};
use crate::version::{LOADER, ModVersion, PORTED};

const PROJECT_ID: &str = "ozpC8eDC";
const RELEASES: &str = "https://api.github.com/repos/Bram1903/MarlowsCrystalOptimizer/releases?per_page=100";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseChannel {
    Release,
    Beta,
    Alpha,
}

impl ReleaseChannel {
    pub fn from_name(name: &str) -> Self {
        if name.eq_ignore_ascii_case("beta") {
            Self::Beta
        } else if name.eq_ignore_ascii_case("alpha") {
            Self::Alpha
        } else {
            Self::Release
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedBuild {
    pub version: ModVersion,
    pub download_url: String,
    pub channel: ReleaseChannel,
}

/// Every build per source, so turning Experimental Builds on or off needs no new request.
struct Cache {
    builds: [Option<Vec<PublishedBuild>>; 2],
    /// Stands in for the original's `synchronized`, so the lock is never held across a request.
    fetching: [bool; 2],
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { builds: [None, None], fetching: [false, false] });

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Starts the check on its own thread.
pub fn start(minecraft_version: &str) {
    let minecraft_version = minecraft_version.to_owned();
    let spawned = std::thread::Builder::new()
        .name("marlowcrystal-update".to_owned())
        .spawn(move || run(&minecraft_version));
    if let Err(error) = spawned {
        log::warn!("[MarlowCrystal] Could not start the update check: {error}");
    }
}

fn run(minecraft_version: &str) {
    let source = settings::update_source();
    let wanted = {
        let mut cache = lock(&CACHE);
        let i = source as usize;
        if cache.fetching[i] {
            return;
        }
        let wanted = cache.builds[i].is_none();
        cache.fetching[i] = wanted;
        wanted
    };
    if wanted {
        let builds = fetch(source, minecraft_version);
        let mut cache = lock(&CACHE);
        cache.builds[source as usize] = Some(builds);
        cache.fetching[source as usize] = false;
    }

    announce();
}

/// The original also marks the mod in Mod Menu's or NeoForge's mod list. Sunrise's list has no such mark, so the log
/// is the only place that says it.
fn announce() {
    if let Some(build) = available() {
        log::info!(
            "[MarlowCrystal] Version {} is available at {}",
            build.version.to_display_string(),
            build.download_url
        );
    }
}

fn available() -> Option<PublishedBuild> {
    let source = settings::update_source();
    let cache = lock(&CACHE);
    let builds = cache.builds[source as usize].as_deref()?;
    newest(builds, settings::experimental_builds(), &PORTED).cloned()
}

/// The highest build the settings allow, if it is past `current`. Of equal versions the first wins.
fn newest<'a>(builds: &'a [PublishedBuild], experimental: bool, current: &ModVersion) -> Option<&'a PublishedBuild> {
    builds
        .iter()
        .filter(|build| experimental || build.channel == ReleaseChannel::Release)
        .reduce(|best, build| if build.version.is_newer_than(&best.version) { build } else { best })
        .filter(|build| build.version.is_newer_than(current))
}

/// Call after a setting changed (the original's saving of its settings screen).
pub fn settings_saved(minecraft_version: &str) {
    let checked = {
        let cache = lock(&CACHE);
        if cache.builds.iter().all(Option::is_none) {
            return;
        }
        cache.builds[settings::update_source() as usize].is_some()
    };
    // At once when the source was already checked, otherwise once it answers.
    if checked {
        announce();
    } else {
        start(minecraft_version);
    }
}

/// A failed check only logs, and counts as "nothing published" until the game restarts.
fn fetch(source: UpdateSource, minecraft_version: &str) -> Vec<PublishedBuild> {
    log::info!("[MarlowCrystal] Checking {} for updates", source.display_name());
    let builds = match source {
        UpdateSource::Modrinth => get(&modrinth_url(minecraft_version)).and_then(|json| parse_modrinth(&json)),
        UpdateSource::GitHub => get(RELEASES).and_then(|json| parse_github(&json, minecraft_version)),
    };
    builds.unwrap_or_else(|error| {
        log::warn!("[MarlowCrystal] Could not check {} for updates: {error}", source.display_name());
        Vec::new()
    })
}

/// Names the port, so its requests are not counted as the original's.
const USER_AGENT: &str = concat!("marlowcrystal-sunrise/", env!("CARGO_PKG_VERSION"));

fn get(url: &str) -> Result<Value, String> {
    // The default TLS carries its own root certificates, so it needs nothing from the player's system.
    let agent = ureq::AgentBuilder::new().timeout_connect(TIMEOUT).timeout(TIMEOUT).build();
    let host = url.split('/').nth(2).unwrap_or(url);
    let answered = |status: u16| format!("{host} answered with HTTP {status}");
    let response = agent
        .get(url)
        .set("Accept", "application/json")
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(status, _) => answered(status),
            error => error.to_string(),
        })?;
    if response.status() != 200 {
        return Err(answered(response.status()));
    }
    let body = response.into_string().map_err(|error| error.to_string())?;
    serde_json::from_str(&body).map_err(|error| error.to_string())
}

fn encode(value: &str) -> String {
    // Java's URLEncoder: letters, digits and .-*_ stay, a space becomes +.
    value
        .bytes()
        .map(|b| match b {
            b'.' | b'-' | b'*' | b'_' => char::from(b).to_string(),
            b' ' => "+".to_owned(),
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn modrinth_url(minecraft_version: &str) -> String {
    format!(
        "https://api.modrinth.com/v2/project/{PROJECT_ID}/version?loaders={}&game_versions={}",
        encode(&format!("[\"{LOADER}\"]")),
        encode(&format!("[\"{minecraft_version}\"]"))
    )
}

// The original reads these through Gson, where a missing or unusable field throws and fails the whole answer.

fn array(json: &Value) -> Result<&Vec<Value>, String> {
    json.as_array().ok_or_else(|| "expected a JSON array".to_owned())
}

fn field<'a>(json: &'a Value, name: &str) -> Result<&'a Value, String> {
    json.get(name).ok_or_else(|| format!("missing \"{name}\""))
}

fn string(json: &Value, name: &str) -> Result<String, String> {
    match field(json, name)? {
        Value::String(text) => Ok(text.clone()),
        value @ (Value::Number(_) | Value::Bool(_)) => Ok(value.to_string()),
        _ => Err(format!("\"{name}\" is not a string")),
    }
}

fn parse_version(text: &str) -> Result<Option<ModVersion>, String> {
    ModVersion::try_parse(text).map_err(|error| format!("version \"{text}\": {error}"))
}

fn parse_modrinth(json: &Value) -> Result<Vec<PublishedBuild>, String> {
    let mut builds = Vec::new();
    for entry in array(json)? {
        let Some(version) = parse_version(&string(entry, "version_number")?)? else { continue };
        builds.push(PublishedBuild {
            version,
            download_url: format!("https://modrinth.com/mod/{PROJECT_ID}/version/{}", string(entry, "id")?),
            channel: ReleaseChannel::from_name(&string(entry, "version_type")?),
        });
    }
    Ok(builds)
}

fn parse_github(json: &Value, minecraft_version: &str) -> Result<Vec<PublishedBuild>, String> {
    let mut builds = Vec::new();
    for release in array(json)? {
        let Some(version) = parse_version(&string(release, "tag_name")?)? else { continue };
        if !supports(&version, release.get("assets"), minecraft_version)? {
            continue;
        }
        let download_url = string(release, "html_url")?;
        let prerelease = match field(release, "prerelease")? {
            Value::Bool(prerelease) => *prerelease,
            _ => string(release, "prerelease")?.eq_ignore_ascii_case("true"),
        };
        let channel = if prerelease { ReleaseChannel::Beta } else { ReleaseChannel::Release };
        builds.push(PublishedBuild { version, download_url, channel });
    }
    Ok(builds)
}

fn supports(version: &ModVersion, assets: Option<&Value>, minecraft_version: &str) -> Result<bool, String> {
    // Releases before 2.0.0 named their jars by hand, and they were all Fabric.
    if version.major < 2 {
        return Ok(true);
    }

    let Some(assets) = assets else { return Ok(false) };
    for asset in array(assets)? {
        let name = string(asset, "name")?;
        let Some(range) = asset_range(&name) else { continue };
        // Fabric jars kept the name they had before other loaders were supported: no suffix.
        if range.loader.is_some() {
            continue;
        }
        if release_numbers(minecraft_version) != Some(minecraft_version.len()) {
            return Ok(true);
        }

        let upper = range.upper.unwrap_or(range.lower);
        if compare(minecraft_version, range.lower)?.is_ge()
            && (compare(minecraft_version, upper)?.is_le() || minecraft_version.starts_with(&format!("{upper}.")))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Debug, PartialEq, Eq)]
struct AssetRange<'a> {
    lower: &'a str,
    upper: Option<&'a str>,
    loader: Option<&'a str>,
}

/// `\+mc(\d+(?:\.\d+)*)(?:-(\d+(?:\.\d+)*))?(?:-([a-z]+))?\.jar$`, found anywhere in the name.
fn asset_range(name: &str) -> Option<AssetRange<'_>> {
    name.match_indices("+mc").find_map(|(start, _)| {
        let rest = &name[start + 3..];
        let (lower, mut rest) = rest.split_at(release_numbers(rest)?);
        let mut upper = None;
        if let Some(after) = rest.strip_prefix('-')
            && let Some(end) = release_numbers(after)
        {
            upper = Some(&after[..end]);
            rest = &after[end..];
        }
        let mut loader = None;
        if let Some(after) = rest.strip_prefix('-') {
            let end = after.bytes().position(|b| !b.is_ascii_lowercase()).unwrap_or(after.len());
            if end > 0 {
                loader = Some(&after[..end]);
                rest = &after[end..];
            }
        }
        (rest == ".jar").then_some(AssetRange { lower, upper, loader })
    })
}

/// Length of the leading `\d+(?:\.\d+)*`, if `text` starts with one.
fn release_numbers(text: &str) -> Option<usize> {
    let digits = |from: &str| from.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = digits(text);
    if end == 0 {
        return None;
    }
    while let Some(after) = text[end..].strip_prefix('.') {
        let more = digits(after);
        if more == 0 {
            break;
        }
        end += 1 + more;
    }
    Some(end)
}

/// Compares dotted release numbers, a missing part counting as 0.
fn compare(left: &str, right: &str) -> Result<std::cmp::Ordering, String> {
    let mut a = left.split('.');
    let mut b = right.split('.');
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() {
            return Ok(std::cmp::Ordering::Equal);
        }
        let number = |part: Option<&str>| {
            part.map_or(Ok(0), str::parse::<i32>).map_err(|error| format!("version number: {error}"))
        };
        let order = number(x)?.cmp(&number(y)?);
        if order.is_ne() {
            return Ok(order);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn build(version: &str, channel: ReleaseChannel) -> PublishedBuild {
        let download_url = version.to_owned();
        PublishedBuild { version: ModVersion::try_parse(version).unwrap().unwrap(), download_url, channel }
    }

    fn versions(builds: &[PublishedBuild]) -> Vec<String> {
        builds.iter().map(|build| build.version.to_display_string()).collect()
    }

    #[test]
    fn modrinth_answer() {
        let builds = parse_modrinth(&json!([
            {"id": "bGsf0NJz", "version_number": "2.0.0+mc26.1-26.3", "version_type": "release"},
            {"id": "b", "version_number": "2.1.0", "version_type": "BETA"},
            {"id": "a", "version_number": "2.2", "version_type": "alpha"},
            {"id": "u", "version_number": "2.3.0", "version_type": "nightly"},
            {"version_number": "not a version"},
        ]))
        .unwrap();
        assert_eq!(versions(&builds), ["2.0.0", "2.1.0", "2.2.0", "2.3.0"]);
        assert_eq!(builds[0].download_url, "https://modrinth.com/mod/ozpC8eDC/version/bGsf0NJz");
        use ReleaseChannel::{Alpha, Beta, Release};
        assert_eq!(builds.iter().map(|b| b.channel).collect::<Vec<_>>(), [Release, Beta, Alpha, Release]);
    }

    #[test]
    fn modrinth_malformed_answers_fail_whole() {
        for bad in [
            json!({"error": "not_found"}),
            json!(["text"]),
            json!([{"id": "a", "version_type": "release"}]),
            json!([{"version_number": "2.0.2", "version_type": "release"}]),
            json!([{"id": "a", "version_number": "2.0.2"}]),
            json!([{"id": null, "version_number": "2.0.2", "version_type": "release"}]),
            json!([{"id": "a", "version_number": "99999999999.0", "version_type": "release"}]),
        ] {
            assert!(parse_modrinth(&bad).is_err(), "{bad}");
        }
        assert!(parse_modrinth(&json!([])).unwrap().is_empty());
    }

    fn release(tag: &str, prerelease: bool, assets: &[&str]) -> Value {
        let assets: Vec<Value> = assets.iter().map(|name| json!({"name": name})).collect();
        json!({"tag_name": tag, "html_url": format!("https://example/{tag}"), "prerelease": prerelease, "assets": assets})
    }

    #[test]
    fn github_answer() {
        let json = json!([
            release("v2.1.0", true, &["mod-2.1.0+mc26.3.jar"]),
            release("v2.0.2", false, &["notes.txt", "mod-2.0.2+mc26.1-26.3.jar"]),
            release("v2.0.3", false, &["mod-2.0.3+mc26.3-neoforge.jar"]),
            release("v2.0.4", false, &[]),
            {"tag_name": "nightly"},
            {"tag_name": "1.1.0", "html_url": "old", "prerelease": false},
            {"tag_name": "2.5.0", "html_url": "no assets", "prerelease": false},
        ]);
        let builds = parse_github(&json, "26.3").unwrap();
        assert_eq!(versions(&builds), ["2.1.0", "2.0.2", "1.1.0"]);
        assert_eq!(builds[0].channel, ReleaseChannel::Beta);
        assert_eq!(builds[1].channel, ReleaseChannel::Release);
        assert_eq!(builds[1].download_url, "https://example/v2.0.2");
    }

    #[test]
    fn github_malformed_answers_fail_whole() {
        for bad in [
            json!({"message": "rate limited"}),
            json!([{}]),
            json!([{"tag_name": "1.0.0", "prerelease": false}]),
            json!([{"tag_name": "1.0.0", "html_url": "u"}]),
            json!([{"tag_name": "2.0.2", "assets": null}]),
            json!([{"tag_name": "2.0.2", "assets": [{}]}]),
        ] {
            assert!(parse_github(&bad, "26.3").is_err(), "{bad}");
        }
    }

    #[test]
    fn asset_names_in_every_form() {
        let range = |lower, upper, loader| Some(AssetRange { lower, upper, loader });
        assert_eq!(asset_range("a+mc26.3.jar"), range("26.3", None, None));
        assert_eq!(asset_range("a+mc1.21.11.jar"), range("1.21.11", None, None));
        assert_eq!(asset_range("a+mc1.20-1.20.4.jar"), range("1.20", Some("1.20.4"), None));
        assert_eq!(asset_range("a+mc26.3-neoforge.jar"), range("26.3", None, Some("neoforge")));
        assert_eq!(asset_range("a+mc26.1-26.3-neoforge.jar"), range("26.1", Some("26.3"), Some("neoforge")));
        assert_eq!(asset_range("+mc1+mc26.jar"), range("26", None, None));
        for name in [
            "a.jar",
            "a+mc.jar",
            "a+mc26.3.zip",
            "a+mc26.3.jar.asc",
            "a+mc26.3-NeoForge.jar",
            "a+mc26.3-.jar",
            "a+mc26.3-sources-dev.jar",
            "a+mc26..3.jar",
            "a+MC26.3.jar",
        ] {
            assert_eq!(asset_range(name), None, "{name}");
        }
    }

    #[test]
    fn asset_ranges_cover_minecraft_versions() {
        let version = ModVersion::try_parse("2.0.2").unwrap().unwrap();
        let covers = |name: &str, minecraft: &str| {
            supports(&version, Some(&json!([{"name": name}])), minecraft).unwrap()
        };
        assert!(covers("a+mc26.1-26.3.jar", "26.1"));
        assert!(covers("a+mc26.1-26.3.jar", "26.3"));
        assert!(covers("a+mc26.1-26.3.jar", "26.3.1"));
        assert!(!covers("a+mc26.1-26.3.jar", "26.4"));
        assert!(!covers("a+mc26.1-26.3.jar", "26"));
        assert!(covers("a+mc26.3.jar", "26.3.0"));
        assert!(!covers("a+mc26.3.jar", "26.30"));
        // A snapshot's name cannot be placed in a range, so any Fabric jar counts.
        assert!(covers("a+mc1.20.jar", "26w10a"));
        assert!(!covers("a+mc1.20-neoforge.jar", "26w10a"));
    }

    #[test]
    fn newest_respects_the_channel_setting() {
        use ReleaseChannel::{Alpha, Beta, Release};
        let builds = [build("2.0.0", Release), build("2.0.2", Release), build("2.1.0", Beta), build("2.2.0", Alpha)];
        let pick = |experimental| newest(&builds, experimental, &PORTED).map(|b| b.download_url.clone());
        assert_eq!(pick(false).as_deref(), Some("2.0.2"));
        assert_eq!(pick(true).as_deref(), Some("2.2.0"));
        assert_eq!(newest(&[build("2.0.1", Release)], false, &PORTED), None);
        assert_eq!(newest(&[], true, &PORTED), None);
        let tied = [build("2.0.2+abc1234", Release), build("2.0.2", Release)];
        assert_eq!(newest(&tied, false, &PORTED), Some(&tied[0]));
    }

    #[test]
    fn requests_carry_only_the_game_version_and_loader() {
        assert_eq!(
            modrinth_url("26.3"),
            "https://api.modrinth.com/v2/project/ozpC8eDC/version?loaders=%5B%22fabric%22%5D&game_versions=%5B%2226.3%22%5D"
        );
        assert_eq!(USER_AGENT, format!("marlowcrystal-sunrise/{}", env!("CARGO_PKG_VERSION")));
    }

    /// Hits the real network, so it runs only when asked for: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_modrinth() {
        let builds = get(&modrinth_url("26.3")).and_then(|json| parse_modrinth(&json)).unwrap();
        assert!(!builds.is_empty());
    }
}
