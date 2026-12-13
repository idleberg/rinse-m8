use chrono::{DateTime, Months, NaiveDate};
use chrono_tz::Europe::London;
use futures_util::StreamExt;
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub id: String,
    /// The episode's slug on rinse.fm. Missing from cache entries saved before it existed.
    pub slug: Option<String>,
    pub title: String,
    pub show_id: String,
    pub show_slug: String,
    pub show_title: String,
    /// What sets this episode apart from the show's others, such as a guest or a special.
    pub display_title: Option<String>,
    pub station: String,
    /// London broadcast date, `YYYY-MM-DD`.
    pub date: String,
    /// London start time, `HH:MM`.
    pub time: String,
    /// Minutes.
    pub length: u32,
    pub rebroadcast: bool,
    pub genres: Vec<String>,
    /// Set only when the episode has a downloadable mp3.
    pub mp3: Option<String>,
    /// Whether the episode has ever appeared in the schedule feed. Cache entries from before the mark count as scheduled.
    #[serde(default = "scheduled_by_default")]
    pub scheduled: bool,
    /// Whether the last check of `mp3` found it: `Some(false)` for a 404, `None` until a check gets a 200 or 404.
    pub mp3_found: Option<bool>,
    /// The episode's own artwork, served through the `image` scheme. Missing from cache entries saved before it existed.
    pub image: Option<String>,
    /// The show's artwork, served through the `image` scheme. Missing from cache entries saved before it existed.
    pub show_image: Option<String>,
}

fn scheduled_by_default() -> bool {
    true
}

impl Episode {
    /// Whether the episode has an mp3 that wasn't missing at its last check.
    pub fn available(&self) -> bool {
        self.mp3.is_some() && self.mp3_found != Some(false)
    }

    /// Whether the update on London date `today` checks the mp3: on every update while the episode is under a month
    /// old, since Rinse still fixes or removes files then, and after that only until a check gets an answer.
    pub fn check_due(&self, today: NaiveDate) -> bool {
        let cutoff = today.checked_sub_months(Months::new(1));
        let recent = NaiveDate::parse_from_str(&self.date, "%Y-%m-%d")
            .is_ok_and(|date| cutoff.is_none_or(|cutoff| date > cutoff));

        self.mp3.is_some() && (recent || self.mp3_found.is_none())
    }
}

/// The episode to store for `fetched`: its fresh fields, keeping the schedule mark of the `cached` copy
/// and its check result while the mp3 link stays the same. A fetch without an mp3 keeps the cached link, since
/// Rinse's show feed sometimes sends a placeholder; if the file is really gone, its check fails.
pub fn merge_episode(cached: Option<Episode>, fetched: Episode) -> Episode {
    let mp3 = fetched
        .mp3
        .or_else(|| cached.as_ref().and_then(|e| e.mp3.clone()));

    Episode {
        scheduled: fetched.scheduled || cached.as_ref().is_some_and(|e| e.scheduled),
        mp3_found: cached.filter(|e| e.mp3 == mp3).and_then(|e| e.mp3_found),
        mp3,
        ..fetched
    }
}

/// Merges each of `fetched` into its copy from `cached`, or into an earlier copy in `fetched`, so the schedule and
/// show copies of one episode combine instead of the later replacing the earlier.
pub fn merge_episodes(
    fetched: Vec<Episode>,
    cached: impl Fn(&str) -> Option<Episode>,
) -> Vec<Episode> {
    let mut merged = BTreeMap::new();

    for episode in fetched {
        let earlier = merged.remove(&episode.id).or_else(|| cached(&episode.id));

        merged.insert(episode.id.clone(), merge_episode(earlier, episode));
    }

    merged.into_values().collect()
}

/// Everything kept in the settings store, one store key per field.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub subscriptions: Vec<Subscription>,
    /// Ids of episodes that must never trigger a notification.
    pub seen: BTreeSet<String>,
    /// The folder the user chose, or None for `default_folder`.
    pub download_folder: Option<PathBuf>,
    /// `Rinse M8` in the OS music folder, if there is one. Never stored, so a change to it reaches everyone who never
    /// chose a folder; `load_settings` fills it in.
    #[serde(skip)]
    pub default_folder: Option<PathBuf>,
    /// Which subscribed shows the poller downloads new episodes of, into `folder()`. Stored under a new key, so
    /// older versions keep reading their own `autoDownload` boolean.
    pub auto_downloads: AutoDownloads,
    /// Slugs of the shows enabled for auto-download while `auto_downloads` is `Selected`. Kept apart from
    /// `subscriptions`, like `seen`, so an unsubscribe keeps them.
    pub auto_download_shows: BTreeSet<String>,
    /// Whether new downloads go into a folder named after their show inside `download_folder`.
    pub group_by_show: bool,
    /// Whether closing the window hides it behind a menu bar or tray icon instead of quitting.
    pub keep_running: bool,
    /// Whether the Dock icon shows how many episodes the Dashboard's Latest lists.
    pub unseen_badge: bool,
    /// Whether the player empties once the last episode ends, with nothing queued or repeating.
    pub clear_player: bool,
    /// Hours between updates of the schedule and the subscribed shows.
    pub update_interval: u32,
    /// Hours between checks for a new app version, or 0 to check only at launch.
    pub app_update_interval: u32,
    /// Weeks after which an episode counts as seen on the Dashboard, or 0 for never.
    pub seen_after: u32,
    /// How show and episode artwork looks in the Player tab and the show view.
    pub image_style: ImageStyle,
    /// The order of the Dashboard's show sections.
    pub show_order: ShowOrder,
    /// What PLAY on an episode row does while another episode plays.
    pub play_behaviour: PlayBehaviour,
}

/// Which subscribed shows get their new episodes downloaded, set in Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoDownloads {
    /// Downloads nothing; notifications offer a Download button instead.
    #[default]
    Off,
    /// The shows marked for auto-download.
    Selected,
    /// Every subscribed show.
    All,
}

/// Turns the `autoDownload` boolean of older versions into `autoDownloads`, unless that is already stored. A ticked box
/// without a download folder downloaded nothing, so it stays off.
pub fn migrate(fields: &mut serde_json::Map<String, serde_json::Value>) {
    let ticked = fields.get("autoDownload") == Some(&serde_json::Value::Bool(true));
    let folder = fields.get("downloadFolder").is_some_and(|f| !f.is_null());

    if ticked && folder && !fields.contains_key("autoDownloads") {
        fields.insert("autoDownloads".into(), "all".into());
    }
}

/// What PLAY on an episode row does while another episode plays, set in Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayBehaviour {
    /// Asks whether to play or queue it.
    #[default]
    Ask,
    /// Plays it instead of the current episode.
    Play,
    /// Appends it to the play queue.
    Queue,
}

/// The order of the Dashboard's show sections, set in Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShowOrder {
    /// The order the shows were subscribed to.
    #[default]
    Subscribed,
    /// A–Z by show title.
    Alphabetical,
    /// By the newest episode each section shows, newest first.
    LastUpdated,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            subscriptions: Vec::new(),
            seen: BTreeSet::new(),
            download_folder: None,
            default_folder: None,
            auto_downloads: AutoDownloads::Off,
            auto_download_shows: BTreeSet::new(),
            group_by_show: false,
            keep_running: true,
            unseen_badge: true,
            clear_player: false,
            update_interval: 6,
            app_update_interval: 24,
            seen_after: 0,
            image_style: ImageStyle::Original,
            show_order: ShowOrder::Subscribed,
            play_behaviour: PlayBehaviour::Ask,
        }
    }
}

/// Whether an update is due at `now`, `interval` hours after the one at `last`, both in Unix seconds.
/// Allows a few minutes' slack, so an update that ran just past the hour doesn't push the next one back by an hour.
pub fn update_due(last: i64, now: i64, interval: u32) -> bool {
    now + 5 * 60 >= last + i64::from(interval) * 60 * 60
}

/// A followed show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subscription {
    pub slug: String,
    pub title: String,
}

impl Settings {
    /// Follows the show and marks its `episodes` that are already available as seen,
    /// so subscribing never floods notifications.
    pub fn subscribe(&mut self, slug: &str, title: &str, episodes: &[Episode]) {
        self.unsubscribe(slug);
        self.subscriptions.push(Subscription {
            slug: slug.into(),
            title: title.into(),
        });
        self.seen.extend(
            episodes
                .iter()
                .filter(|e| e.available())
                .map(|e| e.id.clone()),
        );
    }

    /// Stops following the show. Its seen ids stay, so resubscribing never re-notifies them.
    pub fn unsubscribe(&mut self, slug: &str) {
        self.subscriptions.retain(|s| s.slug != slug);
    }

    /// Enables auto-download for the `imported` shows that carry it and returns the ones not yet subscribed, in file
    /// order. The flags are kept apart from subscriptions, so they're set even when subscribing to their show fails.
    pub fn import_subscriptions(
        &mut self,
        imported: Vec<ExportedSubscription>,
    ) -> Vec<Subscription> {
        self.auto_download_shows.extend(
            imported
                .iter()
                .filter(|s| s.auto_download)
                .map(|s| s.show.slug.clone()),
        );

        imported
            .into_iter()
            .map(|s| s.show)
            .filter(|show| !self.subscriptions.iter().any(|s| s.slug == show.slug))
            .collect()
    }

    /// Where downloads go: the chosen folder, else the default one, if any.
    pub fn folder(&self) -> Option<&Path> {
        self.download_folder
            .as_deref()
            .or(self.default_folder.as_deref())
    }

    /// Whether the poller downloads the show's new episodes. Only subscribed shows are polled, so this doesn't check
    /// the subscription.
    pub fn auto_downloads_show(&self, slug: &str) -> bool {
        self.folder().is_some()
            && match self.auto_downloads {
                AutoDownloads::Off => false,
                AutoDownloads::Selected => self.auto_download_shows.contains(slug),
                AutoDownloads::All => true,
            }
    }
}

/// The major version of the export file. Bump it only for changes older apps can't read.
const EXPORT_VERSION: u32 = 1;

/// An export file. A section the file lacks is None: one left unticked on export, or newer than the app that wrote it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Export {
    /// Always `EXPORT_VERSION`, as `parse_export` checks.
    pub version: u32,
    /// Every subscribed show, in subscription order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscriptions: Option<Vec<ExportedSubscription>>,
    /// The loved episodes in full, as cached, in loved order: another machine's cache lacks them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub favourites: Option<Vec<Episode>>,
    /// The preferences that make sense on another machine, checked only when imported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<serde_json::Map<String, serde_json::Value>>,
}

/// A subscribed show in an export file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedSubscription {
    #[serde(flatten)]
    pub show: Subscription,
    /// Whether the show is enabled for auto-download. Written only when it is, as older files lack it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_download: bool,
}

/// The sections ticked in the Export dialog. The views put together the favourites and settings, as only they hold the
/// loves, theme and appearance.
#[derive(Debug, Default, Deserialize)]
pub struct Sections {
    pub subscriptions: bool,
    pub favourites: Option<Vec<Episode>>,
    pub settings: Option<serde_json::Map<String, serde_json::Value>>,
}

/// The ticked sections of `settings` as an export file.
pub fn export(settings: &Settings, sections: Sections) -> Result<String, String> {
    let subscriptions = sections.subscriptions.then(|| {
        settings
            .subscriptions
            .iter()
            .map(|show| ExportedSubscription {
                show: show.clone(),
                auto_download: settings.auto_download_shows.contains(&show.slug),
            })
            .collect()
    });

    serde_json::to_string_pretty(&Export {
        version: EXPORT_VERSION,
        subscriptions,
        favourites: sections.favourites,
        settings: sections.settings,
    })
    .map_err(|e| e.to_string())
}

/// An export file. The version is checked first, so a newer format fails on it, not on its shape.
pub fn parse_export(json: &str) -> Result<Export, String> {
    let file: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let version = &file["version"];

    if version.is_null() {
        return Err("the file has no version".into());
    }

    if *version != EXPORT_VERSION {
        return Err(format!("unsupported file version {version}"));
    }

    let export: Export = serde_json::from_value(file).map_err(|e| e.to_string())?;

    // Both go into a download's file name, so a shared file mustn't steer it out of the download folder
    for episode in export.favourites.iter().flatten() {
        let safe_id = !episode.id.is_empty()
            && episode
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');

        if !safe_id || NaiveDate::parse_from_str(&episode.date, "%Y-%m-%d").is_err() {
            return Err(format!("malformed favourite {:?}", episode.id));
        }
    }

    Ok(export)
}

/// The available episodes of subscribed shows that haven't been seen, i.e. the ones to notify about.
pub fn new_episodes(
    subscriptions: &[Subscription],
    seen: &BTreeSet<String>,
    episodes: Vec<Episode>,
) -> Vec<Episode> {
    episodes
        .into_iter()
        .filter(|e| {
            e.available()
                && !seen.contains(&e.id)
                && subscriptions.iter().any(|s| s.slug == e.show_slug)
        })
        .collect()
}

/// The `downloaded` episodes found in `cache`, most recently downloaded first. Ids the cache lacks are left out.
pub fn previous_downloads(downloaded: &[String], cache: &[Episode]) -> Vec<Episode> {
    let mut cache: BTreeMap<_, _> = cache.iter().map(|e| (&e.id, e)).collect();

    downloaded
        .iter()
        .rev()
        .filter_map(|id| cache.remove(id).cloned())
        .collect()
}

/// The episodes waiting to be downloaded, worked strictly one at a time in arrival order.
/// Sent to the frontend and saved to disk as is on every change.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DownloadQueue {
    pub current: Option<Download>,
    /// Of `current`, once the server has reported a size.
    pub percent: Option<u8>,
    pub waiting: VecDeque<Download>,
    /// Downloads that failed, oldest first, until they're retried or removed. Saved under a new key, so the single
    /// `failed` of queues saved before it is ignored.
    #[serde(default)]
    pub failures: Vec<Download>,
    /// Ids of every episode the app has finished downloading, oldest first; defaults for queues saved before it existed.
    /// Queues saved while it was a set have it in id order instead, the closest to download order they can give.
    #[serde(default)]
    pub downloaded: Vec<String>,
}

/// A queued episode and the folder it was queued with, which later folder changes don't move.
/// Flattened, so the frontend sees an `Episode` with an extra `folder`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Download {
    #[serde(flatten)]
    pub episode: Episode,
    pub folder: PathBuf,
}

impl DownloadQueue {
    /// The queue saved by a previous run, with its interrupted download first in line again.
    pub fn restore(mut saved: DownloadQueue) -> DownloadQueue {
        if let Some(current) = saved.current.take() {
            saved.waiting.push_front(current);
        }

        saved.percent = None;

        saved
    }

    /// Adds the download unless its episode is already waiting or downloading; returns whether it was added.
    /// A failed episode is retried instead, in the folder it was first queued with.
    pub fn push(&mut self, download: Download) -> bool {
        if self.retry(&download.episode.id) {
            return true;
        }

        let mut queued = self.current.iter().chain(&self.waiting);

        if queued.any(|d| d.episode.id == download.episode.id) {
            return false;
        }

        self.waiting.push_back(download);

        true
    }

    /// Drops the episode from the waiting downloads or the failures; returns it if it was there.
    /// The running one stays, since stopping it is `cancel`.
    pub fn remove(&mut self, id: &str) -> Option<Download> {
        if let Some(index) = self.waiting.iter().position(|d| d.episode.id == id) {
            return self.waiting.remove(index);
        }

        let index = self.failures.iter().position(|d| d.episode.id == id)?;

        Some(self.failures.remove(index))
    }

    /// Moves the waiting episode to `index` among the waiting downloads; returns whether it moved.
    pub fn move_to(&mut self, id: &str, index: usize) -> bool {
        if index >= self.waiting.len() {
            return false;
        }

        let Some(from) = self.waiting.iter().position(|d| d.episode.id == id) else {
            return false;
        };

        let download = self.waiting.remove(from).unwrap();
        self.waiting.insert(index, download);

        true
    }

    /// Moves the failed episode to the front of the waiting downloads; returns whether it had failed.
    pub fn retry(&mut self, id: &str) -> bool {
        let Some(index) = self.failures.iter().position(|d| d.episode.id == id) else {
            return false;
        };

        let download = self.failures.remove(index);
        self.waiting.push_front(download);

        true
    }

    /// Moves every failure to the front of the waiting downloads, oldest first; returns whether there were any.
    pub fn retry_all(&mut self) -> bool {
        if self.failures.is_empty() {
            return false;
        }

        for download in self.failures.drain(..).rev() {
            self.waiting.push_front(download);
        }

        true
    }

    /// Starts the oldest waiting download, unless one is still running.
    pub fn next(&mut self) -> Option<Download> {
        if self.current.is_some() {
            return None;
        }

        self.current = Some(self.waiting.pop_front()?);
        self.percent = None;

        self.current.clone()
    }

    /// Drops the current download without failing it, since the user stopped it; returns whether one was running.
    pub fn cancel(&mut self) -> bool {
        self.percent = None;

        self.current.take().is_some()
    }

    /// Ends the current download, recording it as downloaded if it `succeeded` and as a failure if not.
    pub fn finish(&mut self, succeeded: bool) {
        let Some(current) = self.current.take() else {
            return;
        };

        if succeeded {
            self.mark_downloaded(current.episode.id);
        } else {
            self.failures.push(current);
        }
    }

    /// Records the episode as downloaded just now, moving it to the end if it was already recorded.
    pub fn mark_downloaded(&mut self, id: String) {
        self.downloaded.retain(|d| *d != id);
        self.downloaded.push(id);
    }
}

/// Schedule and show responses both carry an `episodes` list of the same shape.
#[derive(Deserialize)]
struct RawResponse {
    episodes: Vec<RawEpisode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEpisode {
    id: String,
    slug: String,
    title: String,
    display_title: Option<String>,
    episode_date: Option<String>,
    episode_time: Option<String>,
    episode_length: Option<u32>,
    is_rebroadcast: bool,
    genre_tag: Vec<RawGenre>,
    file_url: Option<String>,
    channel: Vec<RawChannel>,
    parent_show: Vec<RawShow>,
    #[serde(default, deserialize_with = "null_as_empty")]
    featured_image: Vec<RawImage>,
}

/// Reads `null` as an empty list, so artwork Rinse sends as `null` or leaves out never fails the whole response.
fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<Vec<T>>::deserialize(deserializer).map(Option::unwrap_or_default)
}

/// The show response's `entry`, the show itself.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEntry {
    description: Option<String>,
    featured_image: Vec<RawImage>,
}

#[derive(Deserialize)]
struct RawImage {
    filename: String,
}

#[derive(Deserialize)]
struct RawShowResponse {
    entry: RawEntry,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawShow {
    id: String,
    slug: String,
    title: String,
    #[serde(default, deserialize_with = "null_as_empty")]
    featured_image: Vec<RawImage>,
}

/// One page of the show index.
#[derive(Deserialize)]
struct RawShowIndex {
    entries: Vec<RawIndexShow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawIndexShow {
    slug: String,
    title: String,
    genre_tag: Vec<RawGenre>,
    channel: Vec<RawChannel>,
}

#[derive(Deserialize)]
struct RawChannel {
    slug: String,
}

#[derive(Deserialize)]
struct RawGenre {
    title: String,
}

/// Maps a raw schedule or show response.
pub fn map_episodes(json: &str) -> serde_json::Result<Vec<Episode>> {
    let raw: RawResponse = serde_json::from_str(json)?;

    Ok(raw.episodes.into_iter().filter_map(map_episode).collect())
}

/// What Rinse says about a show besides its episodes, each field only when it provides one.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowDetails {
    /// Served through the `image` scheme, which caches it on disk.
    pub image: Option<String>,
    /// HTML, which must never be injected into the page as is.
    pub description: Option<String>,
}

/// Writes `details` into a show's cached record, keeping the record's other fields and any detail the refresh lacks.
pub fn update_show_record(
    record: Option<serde_json::Value>,
    details: &ShowDetails,
) -> serde_json::Value {
    let mut record = match record {
        Some(serde_json::Value::Object(record)) => record,
        _ => serde_json::Map::new(),
    };

    if let Ok(serde_json::Value::Object(details)) = serde_json::to_value(details) {
        record.extend(details.into_iter().filter(|(_, v)| !v.is_null()));
    }

    serde_json::Value::Object(record)
}

/// The newest episode date of each show in `episodes`, keyed by show slug.
pub fn last_aired(episodes: &[Episode]) -> BTreeMap<&str, &str> {
    let mut newest = BTreeMap::new();

    for episode in episodes {
        let date = newest.entry(episode.show_slug.as_str()).or_insert("");

        if episode.date.as_str() > *date {
            *date = &episode.date;
        }
    }

    newest
}

/// Moves a show's cached record's last aired date forward to `date`, never backwards.
pub fn record_last_aired(record: Option<serde_json::Value>, date: &str) -> serde_json::Value {
    let mut record = match record {
        Some(serde_json::Value::Object(record)) => record,
        _ => serde_json::Map::new(),
    };

    if record
        .get("lastAired")
        .and_then(|v| v.as_str())
        .is_none_or(|aired| aired < date)
    {
        record.insert("lastAired".into(), date.into());
    }

    serde_json::Value::Object(record)
}

/// Each show's last aired date as of the last `mise seed`, keyed by show slug. Never copied into the show records, so
/// a newer release's seed replaces the old one in full.
pub fn last_aired_seed() -> BTreeMap<String, String> {
    serde_json::from_str(include_str!("../last-aired.json")).expect("valid last aired seed")
}

/// Each show's last aired date, the later of its `seed` date and its show record's, keyed by show slug.
pub fn merge_last_aired(
    mut seed: BTreeMap<String, String>,
    records: Vec<(String, serde_json::Value)>,
) -> BTreeMap<String, String> {
    for (slug, record) in records {
        if let Some(recorded) = record.get("lastAired").and_then(|v| v.as_str()) {
            let date = seed.entry(slug).or_default();

            if recorded > date.as_str() {
                *date = recorded.into();
            }
        }
    }

    seed
}

#[derive(Debug, Serialize)]
pub struct ShowPage {
    pub details: ShowDetails,
    pub episodes: Vec<Episode>,
}

/// Maps a raw show response. Details Rinse sends in an unexpected shape are left out, never failing the episodes.
pub fn map_show(json: &str) -> serde_json::Result<ShowPage> {
    let details = serde_json::from_str::<RawShowResponse>(json)
        .map(|raw| ShowDetails {
            image: image_url(raw.entry.featured_image),
            description: raw.entry.description.filter(|d| !d.trim().is_empty()),
        })
        .unwrap_or_default();

    Ok(ShowPage {
        details,
        episodes: map_episodes(json)?,
    })
}

/// The first of Rinse's `featuredImage` list as an `image` scheme URL, or `None` when the list is empty.
fn image_url(images: Vec<RawImage>) -> Option<String> {
    let image = images.into_iter().next()?;
    let mut url = reqwest::Url::parse(IMAGE_SCHEME_BASE).expect("valid base url");

    url.path_segments_mut()
        .expect("base url has a path")
        .push(&image.filename);

    Some(url.into())
}

/// A show in the show directory, every show Rinse lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectoryShow {
    pub slug: String,
    pub title: String,
    /// Empty for a show without a channel.
    pub station: String,
    pub genres: Vec<String>,
}

/// Maps one raw show index page. An empty list marks the end of the index.
pub fn map_show_index(json: &str) -> serde_json::Result<Vec<DirectoryShow>> {
    let raw: RawShowIndex = serde_json::from_str(json)?;

    Ok(raw
        .entries
        .into_iter()
        .map(|show| DirectoryShow {
            slug: show.slug,
            title: show.title,
            station: show
                .channel
                .first()
                .map_or("", |c| station_name(&c.slug))
                .into(),
            genres: show.genre_tag.into_iter().map(|t| t.title).collect(),
        })
        .collect())
}

/// The station a channel slug stands for; slugs that aren't one of the four stations pass through.
fn station_name(slug: &str) -> &str {
    match slug {
        "uk" => "Rinse FM",
        "france" => "Rinse FR",
        "kool" => "Kool FM",
        "swu" => "SWU FM",
        other => other,
    }
}

/// Skips episodes without a channel, show, time or parseable date, which can't be placed in the table.
fn map_episode(raw: RawEpisode) -> Option<Episode> {
    let station = station_name(&raw.channel.first()?.slug).to_string();

    let show = raw.parent_show.into_iter().next()?;
    let london = |s: &str| {
        DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|d| d.with_timezone(&London))
    };

    // episodeDate is London midnight in UTC. episodeTime is the London wall-clock time put on
    // today's date and converted with today's offset, so convert it back with that same offset:
    // the broadcast date's offset would shift BST episodes by an hour.
    let date = london(raw.episode_date.as_deref()?)?
        .format("%Y-%m-%d")
        .to_string();
    let time = london(raw.episode_time.as_deref()?)?
        .format("%H:%M")
        .to_string();

    Some(Episode {
        id: raw.id,
        slug: Some(raw.slug),
        title: raw.title,
        show_id: show.id,
        show_slug: show.slug,
        show_title: show.title,
        display_title: raw.display_title.filter(|t| !t.trim().is_empty()),
        station,
        date,
        time,
        length: raw.episode_length.unwrap_or(0),
        rebroadcast: raw.is_rebroadcast,
        genres: raw.genre_tag.into_iter().map(|t| t.title).collect(),
        mp3: raw.file_url.filter(|url| url.ends_with(".mp3")),
        scheduled: false,
        mp3_found: None,
        image: image_url(raw.featured_image),
        show_image: image_url(show.featured_image),
    })
}

pub async fn fetch_schedule() -> Result<Vec<Episode>, String> {
    let mut episodes = fetch_episodes("https://www.rinse.fm/api/query/v1/schedule").await?;

    for episode in &mut episodes {
        episode.scheduled = true;
    }

    Ok(episodes)
}

/// The show's details and every episode of it that isn't flagged as a rebroadcast.
pub async fn fetch_show(slug: &str) -> Result<ShowPage, String> {
    let json = fetch_text(&format!("https://www.rinse.fm/api/query/v1/shows/{slug}")).await?;

    map_show(&json).map_err(|e| e.to_string())
}

/// Every show Rinse lists, walking the index one page at a time until a page adds no new show, which an empty page
/// and an API that repeats its last page past the end both do. Any failed page fails the whole walk, so a partial
/// directory is never returned.
pub async fn fetch_show_directory() -> Result<Vec<DirectoryShow>, String> {
    let mut shows = Vec::new();
    // A show added mid-walk shifts later pages, repeating a show the list keys by slug
    let mut slugs = BTreeSet::new();

    // `offset` is a page index, not an item offset
    for page in 0.. {
        let url = format!("https://www.rinse.fm/api/query/v1/shows/filter?offset={page}");
        let entries = map_show_index(&fetch_text(&url).await?).map_err(|e| e.to_string())?;
        let before = shows.len();

        shows.extend(
            entries
                .into_iter()
                .filter(|show| slugs.insert(show.slug.clone())),
        );

        if shows.len() == before {
            break;
        }
    }

    Ok(shows)
}

/// One client for every request, Last.fm's included, so requests to one host reuse its connection.
pub static HTTP: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

const IMAGE_BASE: &str = "https://rinse-platform-assets.s3.amazonaws.com/images";

/// Where the webview reaches the `image` scheme, which Windows only allows over http.
#[cfg(windows)]
const IMAGE_SCHEME_BASE: &str = "http://image.localhost";
#[cfg(not(windows))]
const IMAGE_SCHEME_BASE: &str = "image://localhost";

/// Returns the show image `name` from `cache`, fetching it from Rinse the first time.
/// `name` is the percent-encoded filename, which doubles as the file's name in `cache`.
/// Rinse never reuses a filename for a new image, so a cached one never goes stale.
pub async fn cached_image(name: &str, cache: &Path) -> Result<Vec<u8>, String> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        return Err(format!("invalid image name: {name}"));
    }

    let path = cache.join(name);

    if let Ok(bytes) = tokio::fs::read(&path).await {
        return Ok(bytes);
    }

    let bytes = HTTP
        .get(format!("{IMAGE_BASE}/{name}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    let bytes = tokio::task::spawn_blocking(move || shrink_image(bytes.into()))
        .await
        .map_err(|e| e.to_string())?;

    write_cached(cache, name, &bytes).await?;

    Ok(bytes)
}

/// Returns the show image `name` from `cache` in `style`. A styled copy is made from the cached original the first
/// time and saved next to it as `{name}.{style}`.
pub async fn styled_image(name: &str, style: ImageStyle, cache: &Path) -> Result<Vec<u8>, String> {
    let original = cached_image(name, cache).await?;

    if style == ImageStyle::Original {
        return Ok(original);
    }

    let styled_name = format!("{name}.{}", style.as_str());

    if let Ok(bytes) = tokio::fs::read(cache.join(&styled_name)).await {
        return Ok(bytes);
    }

    let bytes = tokio::task::spawn_blocking(move || style_image(original, style))
        .await
        .map_err(|e| e.to_string())?;

    write_cached(cache, &styled_name, &bytes).await?;

    Ok(bytes)
}

/// Saves `bytes` as `name` in `cache`, written aside and renamed so a crash never leaves a truncated image behind.
async fn write_cached(cache: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let part = cache.join(format!("{name}.part"));

    tokio::fs::create_dir_all(cache)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::write(&part, bytes)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::rename(&part, cache.join(name))
        .await
        .map_err(|e| e.to_string())
}

/// How artwork looks, set in Settings and passed to the `image` scheme as `?style=`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageStyle {
    #[default]
    Original,
    /// Atkinson-dithered to pure black and white, as PNG, since JPEG would smear the dot pattern.
    Dithered,
    /// Shades of gray, in the original's format.
    Grayscale,
}

impl ImageStyle {
    fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Dithered => "dithered",
            Self::Grayscale => "grayscale",
        }
    }

    /// The `style` in an `image` scheme URL's query, or `Original` when it's missing or unknown.
    pub fn from_query(query: Option<&str>) -> Self {
        let style = query
            .into_iter()
            .flat_map(|q| q.split('&'))
            .find_map(|pair| pair.strip_prefix("style="));

        [Self::Dithered, Self::Grayscale]
            .into_iter()
            .find(|s| Some(s.as_str()) == style)
            .unwrap_or_default()
    }
}

/// Restyles an image. Bytes that don't decode, or the `Original` style, come back as they were.
pub fn style_image(bytes: Vec<u8>, style: ImageStyle) -> Vec<u8> {
    if style == ImageStyle::Original {
        return bytes;
    }

    let Ok(format) = image::guess_format(&bytes) else {
        return bytes;
    };
    let Ok(decoded) = image::load_from_memory_with_format(&bytes, format) else {
        return bytes;
    };
    let (styled, format) = match style {
        ImageStyle::Original => unreachable!(),
        ImageStyle::Dithered => (
            image::DynamicImage::ImageLuma8(atkinson(decoded.to_luma8())),
            image::ImageFormat::Png,
        ),
        ImageStyle::Grayscale => (image::DynamicImage::ImageLuma8(decoded.to_luma8()), format),
    };
    let mut out = Vec::new();

    match styled.write_to(&mut std::io::Cursor::new(&mut out), format) {
        Ok(()) => out,
        Err(_) => bytes,
    }
}

/// Atkinson dithering: each pixel becomes black or white, and 1/8 of its error goes to each of six neighbours.
fn atkinson(mut gray: image::GrayImage) -> image::GrayImage {
    let (width, height) = (gray.width() as i64, gray.height() as i64);
    let mut levels: Vec<i16> = gray.as_raw().iter().map(|&v| v.into()).collect();

    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) as usize;
            let new = if levels[i] >= 128 { 255 } else { 0 };
            let error = (levels[i] - new) / 8;

            levels[i] = new;

            for (dx, dy) in [(1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                let (nx, ny) = (x + dx, y + dy);

                if (0..width).contains(&nx) && ny < height {
                    levels[(ny * width + nx) as usize] += error;
                }
            }
        }
    }

    for (pixel, level) in gray.iter_mut().zip(levels) {
        *pixel = level as u8;
    }

    gray
}

/// The largest shorter side a cached image keeps: the Player tab's 280px square cover at 2×.
pub const IMAGE_MAX_SHORT_SIDE: u32 = 560;

/// Scales an image down, keeping its format and aspect ratio, until its shorter side is at most `IMAGE_MAX_SHORT_SIDE`.
/// Bytes that don't decode, or an image already within the limit, come back as they were.
pub fn shrink_image(bytes: Vec<u8>) -> Vec<u8> {
    let Ok(format) = image::guess_format(&bytes) else {
        return bytes;
    };
    let Ok(decoded) = image::load_from_memory_with_format(&bytes, format) else {
        return bytes;
    };
    let (width, height) = (decoded.width() as u64, decoded.height() as u64);
    let shorter = width.min(height);

    if shorter <= IMAGE_MAX_SHORT_SIDE as u64 {
        return bytes;
    }

    let scale = |side: u64| ((side * IMAGE_MAX_SHORT_SIDE as u64 + shorter / 2) / shorter) as u32;
    let resized = decoded.resize_exact(
        scale(width),
        scale(height),
        image::imageops::FilterType::Lanczos3,
    );
    let mut shrunk = Vec::new();

    match resized.write_to(&mut std::io::Cursor::new(&mut shrunk), format) {
        Ok(()) => shrunk,
        Err(_) => bytes,
    }
}

/// The bytes the image cache takes up on disk, or 0 if it doesn't exist yet.
pub fn image_cache_size(cache: &Path) -> u64 {
    std::fs::read_dir(cache)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.metadata().ok())
        .map(|metadata| metadata.len())
        .sum()
}

const IMAGE_CACHE_PREFIX: &str = "images";

/// The image cache inside the app's cache folder `root`, named after the size limit its images are shrunk to.
pub fn image_cache_dir(root: &Path) -> PathBuf {
    root.join(format!("{IMAGE_CACHE_PREFIX}-{IMAGE_MAX_SHORT_SIDE}"))
}

/// The app identifier before 0.15, whose data folder sits next to the current one.
const OLD_IDENTIFIER: &str = "org.idleberg.rinse-m8";

/// Every file the store plugin writes, in the app's data folder.
const STORE_FILES: [&str; 7] = [
    "directory.json",
    "downloads.json",
    "episodes.json",
    "lastfm.json",
    "player.json",
    "settings.json",
    "shows.json",
];

/// Copies the store files that the data folder `data` lacks from the old identifier's folder beside it. The old folder stays as a backup.
pub fn migrate_store_files(data: &Path) {
    let Some(old) = data.parent().map(|parent| parent.join(OLD_IDENTIFIER)) else {
        return;
    };

    if !old.is_dir() {
        return;
    }

    if let Err(e) = std::fs::create_dir_all(data) {
        eprintln!("creating {data:?} failed: {e}");
        return;
    }

    for name in STORE_FILES {
        let (source, target) = (old.join(name), data.join(name));

        if source.exists() && !target.exists() {
            if let Err(e) = std::fs::copy(&source, &target) {
                eprintln!("copying {source:?} to {target:?} failed: {e}");
            }
        }
    }
}

/// Deletes the image caches in `root` that hold images shrunk to another limit, or none at all.
pub fn remove_stale_image_caches(root: &Path) {
    let current = image_cache_dir(root);

    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();

        if path != current
            && entry
                .file_name()
                .to_string_lossy()
                .starts_with(IMAGE_CACHE_PREFIX)
        {
            if let Err(e) = clear_image_cache(&path) {
                eprintln!("removing the stale image cache {path:?} failed: {e}");
            }
        }
    }
}

/// Deletes every cached image. An image downloading meanwhile fails to land and is fetched again next time.
pub fn clear_image_cache(cache: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(cache) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// The folder of custom themes, in the app's config folder.
const THEMES: &str = "themes";

/// The stylesheet that makes a folder in `themes` a custom theme.
const THEME_CSS: &str = "theme.css";

/// The custom themes folder in the config folder `config`.
pub fn themes_dir(config: &Path) -> PathBuf {
    config.join(THEMES)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct CustomTheme {
    /// The folder name. Never used as `data-skin`, so a folder can't turn on a built-in theme's rules.
    pub id: String,
    /// From the `@name` tag in the header, or the folder name without one.
    pub name: String,
    /// The `@extends` tag: a built-in theme to build on. Not validated, since the frontend owns the built-in list.
    pub extends: Option<String>,
    pub path: PathBuf,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct CustomThemes {
    pub themes: Vec<CustomTheme>,
    /// One message per `theme.css` that couldn't be read. The other themes still load.
    pub failures: Vec<String>,
}

/// The custom themes in the config folder `config`, sorted by name case-insensitively. Folders without `theme.css` are
/// skipped, and a missing themes folder has none.
pub fn read_custom_themes(config: &Path) -> Result<CustomThemes, String> {
    let entries = match std::fs::read_dir(themes_dir(config)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(CustomThemes::default()),
        Err(e) => return Err(format!("Reading the {THEMES} folder failed: {e}")),
    };
    let mut listed = CustomThemes::default();

    // Stray files, such as .DS_Store, are skipped like folders without theme.css
    for entry in entries.flatten().filter(|entry| entry.path().is_dir()) {
        let id = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path().join(THEME_CSS);

        match std::fs::read_to_string(&path) {
            Ok(css) => listed.themes.push(CustomTheme {
                name: theme_tag(&css, "@name").unwrap_or_else(|| id.clone()),
                extends: theme_tag(&css, "@extends"),
                id,
                path,
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => listed
                .failures
                .push(format!("Reading {THEMES}/{id}/{THEME_CSS} failed: {e}")),
        }
    }

    listed.themes.sort_by_key(|theme| theme.name.to_lowercase());

    Ok(listed)
}

/// The value of `tag`, such as `@name`, in a WordPress-style `/* … */` comment at the start of `css`.
fn theme_tag(css: &str, tag: &str) -> Option<String> {
    let header = css
        .trim_start_matches('\u{feff}')
        .trim_start()
        .strip_prefix("/*")?;
    let header = &header[..header.find("*/")?];

    header.lines().find_map(|line| {
        let value = line
            .trim()
            .trim_start_matches('*')
            .trim()
            .strip_prefix(tag)?;

        (value.starts_with(char::is_whitespace) && !value.trim().is_empty())
            .then(|| value.trim().to_string())
    })
}

async fn fetch_episodes(url: &str) -> Result<Vec<Episode>, String> {
    map_episodes(&fetch_text(url).await?).map_err(|e| e.to_string())
}

async fn fetch_text(url: &str) -> Result<String, String> {
    HTTP.get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())
}

/// Asks Rinse for the episode's mp3 without transferring it. A network error counts as available, like any status
/// but 404, so only a missing file hides an episode.
pub async fn check_mp3(episode: &Episode) -> Option<bool> {
    let url = episode.mp3.as_deref()?;
    let response = HTTP
        .head(url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .ok()?;

    check_result(response.status())
}

/// What a check that got `status` records as the episode's `mp3_found`.
fn check_result(status: StatusCode) -> Option<bool> {
    match status {
        StatusCode::OK => Some(true),
        StatusCode::NOT_FOUND => Some(false),
        _ => None,
    }
}

/// Streams the episode's mp3 into a `.part` file in `folder` chunk by chunk and renames it to `.mp3` once it's whole,
/// calling `on_progress` whenever the percent changes, which it can only do when the server reports a size.
/// An existing `.part` file is resumed from its size; a failed download keeps it for the next attempt. `folder` is
/// created if missing. A file already saved under the episode's name counts as downloaded and isn't fetched again.
pub async fn download(
    episode: &Episode,
    folder: &Path,
    mut on_progress: impl FnMut(u8),
) -> Result<(), String> {
    let path = folder.join(file_name(episode));

    if path.is_file() {
        return Ok(());
    }

    let url = episode.mp3.as_deref().ok_or("episode has no mp3")?;

    tokio::fs::create_dir_all(folder)
        .await
        .map_err(|e| e.to_string())?;

    let part = part_path(episode, folder);
    let mut offset = tokio::fs::metadata(&part)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    let mut response = request(url, offset).await?;

    if offset > 0 {
        let content_range = response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok());

        if !resumes(response.status(), content_range, offset) {
            offset = 0;

            // Only a 200 carries the whole file; a 416, an error or a 206 from elsewhere needs asking again for all of it.
            if response.status() != StatusCode::OK {
                response = request(url, 0).await?;
            }
        }
    }

    let response = response.error_for_status().map_err(|e| e.to_string())?;
    let total = response
        .content_length()
        .filter(|&n| n > 0)
        .map(|n| offset + n);
    let mut stream = response.bytes_stream();
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .open(&part)
        .await
        .map_err(|e| e.to_string())?;
    let mut written = offset;
    let mut percent = None;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;

        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        written += chunk.len() as u64;

        if let Some(total) = total {
            let now = (written * 100 / total).min(100) as u8;

            if percent != Some(now) {
                percent = Some(now);
                on_progress(now);
            }
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;

    if let Some(total) = total.filter(|&total| total != written) {
        return Err(format!("got {written} of {total} bytes"));
    }

    tokio::fs::rename(&part, &path)
        .await
        .map_err(|e| e.to_string())
}

/// Where `download` writes the episode until it's whole.
pub fn part_path(episode: &Episode, folder: &Path) -> PathBuf {
    folder.join(file_name(episode)).with_extension("mp3.part")
}

/// Requests the file from byte `offset` on, or all of it when that's zero.
async fn request(url: &str, offset: u64) -> Result<reqwest::Response, String> {
    let mut builder = HTTP.get(url);

    if offset > 0 {
        builder = builder.header(RANGE, format!("bytes={offset}-"));
    }

    builder.send().await.map_err(|e| e.to_string())
}

/// Whether the answer to a range request from `offset` continues the partial file: anything but a `206`
/// starting at that offset means starting over.
fn resumes(status: StatusCode, content_range: Option<&str>, offset: u64) -> bool {
    status == StatusCode::PARTIAL_CONTENT
        && content_range.is_some_and(|r| r.starts_with(&format!("bytes {offset}-")))
}

/// The show title with characters that are unsafe in file names on any OS removed; names both the show folder and
/// the show part of `file_name`.
pub fn show_folder(episode: &Episode) -> String {
    let show: String = episode
        .show_title
        .chars()
        .filter(|c| !c.is_control() && !r#"/\:*?"<>|"#.contains(*c))
        .collect();

    show.trim().to_string()
}

/// `<Show> - <YYYY-MM-DD> <id>.mp3`, the show part cleaned by `show_folder`. The id tells apart episodes of one show
/// on one day.
pub fn file_name(episode: &Episode) -> String {
    format!(
        "{} - {} {}.mp3",
        show_folder(episode),
        episode.date,
        episode.id
    )
}

/// Where a download of the episode is saved: its `show_folder` inside `folder` when grouping by show, else `folder`.
/// Trailing dots and spaces are dropped, since Windows rejects them and `..` would leave `folder`; a show folder
/// left empty means `folder` itself.
pub fn save_folder(folder: &Path, episode: &Episode, group_by_show: bool) -> PathBuf {
    if group_by_show {
        folder.join(show_folder(episode).trim_end_matches(['.', ' ']))
    } else {
        folder.to_path_buf()
    }
}

/// Where the episode's download sits, if it's under its `file_name` in `folder` or in its `show_folder` there; the
/// place `group_by_show` saves to wins. Without one, the download of any repeat in `cache` with the same `mp3`, flagged
/// as a rebroadcast or not; `original` in episodes.ts matches episodes by `mp3` for share links. Paths aren't tracked, so a file that
/// was moved, renamed or saved to an earlier folder isn't found.
pub fn downloaded_file(
    folder: &Path,
    episode: &Episode,
    group_by_show: bool,
    cache: &[Episode],
) -> Option<PathBuf> {
    file_named_for(folder, episode, group_by_show).or_else(|| {
        let mp3 = episode.mp3.as_ref()?;

        cache
            .iter()
            .filter(|e| e.id != episode.id && e.mp3.as_ref() == Some(mp3))
            .find_map(|e| file_named_for(folder, e, group_by_show))
    })
}

/// The episode's download under its own `file_name`, as `downloaded_file` looks for it.
fn file_named_for(folder: &Path, episode: &Episode, group_by_show: bool) -> Option<PathBuf> {
    let name = file_name(episode);

    [group_by_show, !group_by_show]
        .into_iter()
        .map(|grouped| save_folder(folder, episode, grouped).join(&name))
        .find(|path| path.is_file())
}

/// Renames downloads and partial downloads in `folder` and its show folders that still have the old
/// `<Show> - <YYYY-MM-DD>` name to their episode's `file_name`.
pub fn rename_old_downloads(folder: &Path, cache: &[Episode], downloaded: &[String]) {
    let mut by_old_name: BTreeMap<String, Vec<&Episode>> = BTreeMap::new();

    for episode in cache {
        let old_name = format!("{} - {}", show_folder(episode), episode.date);

        by_old_name.entry(old_name).or_default().push(episode);
    }

    let show_folders = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir());

    for dir in std::iter::once(folder.to_path_buf()).chain(show_folders) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };

        for path in entries.flatten().map(|entry| entry.path()) {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };

            // `rest` keeps `.part` on a partial download
            let Some((old_name, rest @ ("" | ".part"))) = name.rsplit_once(".mp3") else {
                continue;
            };

            let Some(episode) = by_old_name
                .get(old_name)
                .and_then(|candidates| owner(candidates, downloaded))
            else {
                continue;
            };

            let target = dir.join(format!("{}{rest}", file_name(episode)));

            // Never onto an existing file, which a rename would replace, losing a download
            if !path.is_file() || target.exists() {
                continue;
            }

            if let Err(e) = std::fs::rename(&path, &target) {
                eprintln!("renaming {path:?} to {target:?} failed: {e}");
            }
        }
    }
}

/// Which of the cached episodes that share an old name the file holds: the only one, else the one earliest in
/// `downloaded`, since the others were only marked as downloaded by its name.
fn owner<'a>(candidates: &[&'a Episode], downloaded: &[String]) -> Option<&'a Episode> {
    if let [only] = candidates {
        return Some(only);
    }

    downloaded
        .iter()
        .find_map(|id| candidates.iter().find(|e| e.id == *id).copied())
}

impl Settings {
    /// The episode's `downloaded_file` in the download folder, if there is one.
    pub fn downloaded_file(&self, episode: &Episode, cache: &[Episode]) -> Option<PathBuf> {
        downloaded_file(self.folder()?, episode, self.group_by_show, cache)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<Episode> {
        map_episodes(include_str!("../tests/fixtures/schedule.json")).unwrap()
    }

    fn episode(id: &str) -> Episode {
        fixture().into_iter().find(|e| e.id == id).unwrap()
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();

        image::RgbImage::new(width, height)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();

        bytes
    }

    #[test]
    fn a_show_record_takes_the_refreshed_details_and_keeps_what_the_refresh_lacks() {
        let record =
            serde_json::json!({ "image": "old", "description": "old", "lastAired": "2026-01-01" });
        let details = ShowDetails {
            image: Some("new".into()),
            description: None,
        };

        assert_eq!(
            update_show_record(Some(record), &details),
            serde_json::json!({ "image": "new", "description": "old", "lastAired": "2026-01-01" })
        );
    }

    #[test]
    fn last_aired_picks_the_newest_date_per_show() {
        let aired = |slug: &str, date: &str| Episode {
            show_slug: slug.into(),
            date: date.into(),
            ..episode("2319625")
        };
        let episodes = [
            aired("a", "2026-03-01"),
            aired("b", "2026-01-01"),
            aired("a", "2026-04-01"),
            aired("a", "2026-02-01"),
        ];

        assert_eq!(
            last_aired(&episodes),
            BTreeMap::from([("a", "2026-04-01"), ("b", "2026-01-01")])
        );
    }

    #[test]
    fn a_show_record_takes_a_newer_last_aired_date_but_never_an_older_one() {
        let record = serde_json::json!({ "image": "old", "lastAired": "2026-02-01" });

        assert_eq!(
            record_last_aired(Some(record.clone()), "2026-03-01"),
            serde_json::json!({ "image": "old", "lastAired": "2026-03-01" })
        );
        assert_eq!(
            record_last_aired(Some(record.clone()), "2026-01-01"),
            record
        );
        assert_eq!(
            record_last_aired(None, "2026-01-01"),
            serde_json::json!({ "lastAired": "2026-01-01" })
        );
    }

    #[test]
    fn the_last_aired_seed_maps_slugs_to_dates() {
        for (slug, date) in last_aired_seed() {
            assert!(!slug.is_empty());
            assert!(
                NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_ok(),
                "{slug}: {date}"
            );
        }
    }

    #[test]
    fn a_shows_last_aired_date_is_the_later_of_its_seed_and_recorded_dates() {
        let seed = BTreeMap::from([
            ("old-seed".to_string(), "2026-01-01".to_string()),
            ("new-seed".to_string(), "2026-05-01".to_string()),
            ("seed-only".to_string(), "2026-02-01".to_string()),
        ]);
        let records = vec![
            (
                "old-seed".to_string(),
                serde_json::json!({ "lastAired": "2026-03-01" }),
            ),
            (
                "new-seed".to_string(),
                serde_json::json!({ "lastAired": "2026-04-01" }),
            ),
            (
                "recorded-only".to_string(),
                serde_json::json!({ "lastAired": "2026-06-01" }),
            ),
            ("undated".to_string(), serde_json::json!({ "image": "x" })),
        ];

        assert_eq!(
            merge_last_aired(seed, records),
            BTreeMap::from([
                ("old-seed".to_string(), "2026-03-01".to_string()),
                ("new-seed".to_string(), "2026-05-01".to_string()),
                ("seed-only".to_string(), "2026-02-01".to_string()),
                ("recorded-only".to_string(), "2026-06-01".to_string()),
            ])
        );
    }

    #[test]
    fn shrinks_an_image_to_its_shorter_side_limit() {
        let shrunk = image::load_from_memory(&shrink_image(png(2000, 1000))).unwrap();

        assert_eq!((shrunk.width(), shrunk.height()), (1120, 560));
    }

    #[test]
    fn leaves_a_small_image_untouched() {
        assert_eq!(shrink_image(png(300, 200)), png(300, 200));
    }

    #[test]
    fn leaves_non_image_bytes_untouched() {
        assert_eq!(shrink_image(b"not an image".to_vec()), b"not an image");
    }

    fn encoded(image: image::RgbImage, format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();

        image
            .write_to(&mut std::io::Cursor::new(&mut bytes), format)
            .unwrap();

        bytes
    }

    #[test]
    fn dithering_a_mid_gray_image_gives_black_and_white() {
        let gray = encoded(
            image::RgbImage::from_pixel(32, 32, image::Rgb([128, 128, 128])),
            image::ImageFormat::Jpeg,
        );
        let dithered = style_image(gray, ImageStyle::Dithered);
        let decoded = image::load_from_memory(&dithered).unwrap().to_luma8();
        let values: BTreeSet<u8> = decoded.pixels().map(|p| p.0[0]).collect();

        assert_eq!(
            image::guess_format(&dithered).unwrap(),
            image::ImageFormat::Png
        );
        assert_eq!(values, BTreeSet::from([0, 255]));
    }

    #[test]
    fn grayscale_keeps_the_format_and_drops_the_colour() {
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::WebP,
        ] {
            let red = encoded(
                image::RgbImage::from_pixel(8, 8, image::Rgb([200, 30, 30])),
                format,
            );
            let gray = style_image(red, ImageStyle::Grayscale);
            let decoded = image::load_from_memory(&gray).unwrap().to_rgb8();

            assert_eq!(image::guess_format(&gray).unwrap(), format);
            assert!(decoded
                .pixels()
                .all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]));
        }
    }

    #[test]
    fn styling_leaves_non_image_bytes_untouched() {
        for style in [
            ImageStyle::Original,
            ImageStyle::Dithered,
            ImageStyle::Grayscale,
        ] {
            assert_eq!(
                style_image(b"not an image".to_vec(), style),
                b"not an image"
            );
        }
    }

    #[test]
    fn the_style_comes_from_the_query() {
        assert_eq!(ImageStyle::from_query(None), ImageStyle::Original);
        assert_eq!(
            ImageStyle::from_query(Some("style=dithered")),
            ImageStyle::Dithered
        );
        assert_eq!(
            ImageStyle::from_query(Some("a=b&style=grayscale")),
            ImageStyle::Grayscale
        );
        assert_eq!(
            ImageStyle::from_query(Some("style=sepia")),
            ImageStyle::Original
        );
    }

    #[test]
    fn maps_every_episode() {
        assert_eq!(fixture().len(), 200);
    }

    #[test]
    fn only_mp3_urls_are_available() {
        assert_eq!(episode("2319625").mp3, None);
        assert_eq!(episode("2319596").mp3, None);
        assert_eq!(
            episode("2319482").mp3.as_deref(),
            Some("https://replay.rinse.fm/uk/SKVibemaker291026.mp3")
        );
    }

    #[test]
    fn maps_station_slugs_to_names() {
        assert_eq!(episode("2319482").station, "Rinse FM");
        assert_eq!(episode("2318276").station, "Rinse FR");
        assert_eq!(episode("2319563").station, "Kool FM");
        assert_eq!(episode("2319238").station, "SWU FM");
    }

    #[test]
    fn populates_show_fields() {
        let e = episode("2315290");

        assert_eq!(e.show_id, "2071218");
        assert_eq!(e.show_slug, "dubquake-records");
        assert_eq!(e.show_title, "Dubquake Records");
        assert_eq!(e.genres, ["Dub", "Reggae"]);
    }

    #[test]
    fn maps_the_episode_and_show_images() {
        let e = episode("2315290");

        assert_eq!(
            e.image,
            Some(format!("{IMAGE_SCHEME_BASE}/Dubquake-Records_O.B.F-x-Terremoto-Sao-Paolo-Special_Artwork-Zach-ODwyer.jpg"))
        );
        assert_eq!(
            e.show_image,
            Some(format!(
                "{IMAGE_SCHEME_BASE}/Dubquake-Records-Rinse-FR-Class-Of-2025_Original.jpg"
            ))
        );
    }

    #[test]
    fn an_episode_without_artwork_has_no_images() {
        let e = episode("2319504");

        assert_eq!(e.image, None);
        assert_eq!(e.show_image, None);
    }

    #[test]
    fn maps_the_episode_slug() {
        assert_eq!(
            episode("2315290").slug.as_deref(),
            Some("dubquake-records-25-10-2026-1600")
        );
        assert!(show_fixture().iter().all(|e| e.slug.is_some()));
    }

    #[test]
    fn cache_entries_without_a_slug_load_without_one() {
        let mut value = serde_json::to_value(episode("2315290")).unwrap();

        value.as_object_mut().unwrap().remove("slug");

        let e: Episode = serde_json::from_value(value).unwrap();

        assert_eq!(e.slug, None);
    }

    #[test]
    fn a_null_or_missing_featured_image_counts_as_none() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/show.json")).unwrap();

        json["episodes"][0]["featuredImage"] = serde_json::json!(null);
        json["episodes"][0]["parentShow"][0]
            .as_object_mut()
            .unwrap()
            .remove("featuredImage");

        let episodes = map_episodes(&json.to_string()).unwrap();

        assert_eq!(episodes.len(), show_fixture().len());
        assert_eq!(episodes[0].image, None);
        assert_eq!(episodes[0].show_image, None);
    }

    #[test]
    fn cache_entries_without_images_load_without_them() {
        let mut value = serde_json::to_value(episode("2315290")).unwrap();

        value.as_object_mut().unwrap().remove("image");
        value.as_object_mut().unwrap().remove("showImage");

        let e: Episode = serde_json::from_value(value).unwrap();

        assert_eq!(e.image, None);
        assert_eq!(e.show_image, None);
    }

    #[test]
    fn display_title_is_set_only_when_rinse_provides_one() {
        let episodes = show_fixture();

        assert_eq!(
            episodes[0].display_title.as_deref(),
            Some("O.B.F x Terremoto - São Paulo Special")
        );
        assert_eq!(episodes[1].display_title, None);
    }

    #[test]
    fn date_is_the_london_date() {
        // episodeDate 2026-10-24T23:00Z is London midnight on 25 Oct (BST).
        assert_eq!(episode("2315290").date, "2026-10-25");

        // episodeDate 2026-10-29T00:00Z is London midnight on 29 Oct (GMT).
        assert_eq!(episode("2319482").date, "2026-10-29");
    }

    #[test]
    fn time_comes_from_episode_time_without_its_date() {
        // episodeTime is 2026-10-29T16:00Z, four days after the broadcast date.
        let e = episode("2315290");

        assert_eq!(e.date, "2026-10-25");
        assert_eq!(e.time, "16:00");
    }

    #[test]
    fn time_is_formatted_in_london() {
        let json = include_str!("../tests/fixtures/schedule.json")
            .replace("2026-10-29T16:00:00+00:00", "2026-07-01T16:00:00+00:00");
        let e = map_episodes(&json)
            .unwrap()
            .into_iter()
            .find(|e| e.id == "2315290")
            .unwrap();

        assert_eq!(e.time, "17:00");
    }

    #[test]
    fn maps_show_episodes_like_the_schedule() {
        let episodes = map_episodes(include_str!("../tests/fixtures/show.json")).unwrap();
        let ids: Vec<_> = episodes.iter().map(|e| e.id.as_str()).collect();

        assert_eq!(ids, ["2315290", "2284193", "2241796", "2101661"]);
        assert_eq!(episodes[0], episode("2315290"));
        assert_eq!(episodes[1].mp3, None);
        // episodeDate 2026-07-01T23:00Z is London midnight on 2 Jul (BST).
        assert_eq!(episodes[1].date, "2026-07-02");
        assert_eq!(
            episodes[2].mp3.as_deref(),
            Some("https://replay.rinse.fm/france/Dubquake220226(320).mp3")
        );
        assert_eq!(episodes[2].date, "2026-02-22");
        assert_eq!(episodes[3].mp3, None);
    }

    fn show_fixture() -> Vec<Episode> {
        map_episodes(include_str!("../tests/fixtures/show.json")).unwrap()
    }

    #[test]
    fn maps_the_show_image_and_description() {
        let show = map_show(include_str!("../tests/fixtures/show.json")).unwrap();

        assert_eq!(
            show.details.image,
            Some(format!(
                "{IMAGE_SCHEME_BASE}/Dubquake-Records-Rinse-FR-Class-Of-2025_Original.jpg"
            ))
        );
        assert!(show
            .details
            .description
            .unwrap()
            .starts_with("<p>Founded by O.B.F Sound System"));
        assert_eq!(show.episodes, show_fixture());
    }

    #[test]
    fn a_show_without_image_or_description_has_neither() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/show.json")).unwrap();

        json["entry"]["featuredImage"] = serde_json::json!([]);
        json["entry"]["description"] = serde_json::json!(null);

        let show = map_show(&json.to_string()).unwrap();

        assert_eq!(show.details, ShowDetails::default());
    }

    #[test]
    fn malformed_show_details_still_map_the_episodes() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/show.json")).unwrap();

        json["entry"]["featuredImage"] = serde_json::json!(null);

        let show = map_show(&json.to_string()).unwrap();

        assert_eq!(show.details, ShowDetails::default());
        assert_eq!(show.episodes, show_fixture());
    }

    #[test]
    fn episodes_without_a_date_are_skipped() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/show.json")).unwrap();

        json["episodes"][0]["episodeDate"] = serde_json::json!(null);

        let episodes = map_show(&json.to_string()).unwrap().episodes;

        assert_eq!(episodes.len(), show_fixture().len() - 1);
    }

    #[test]
    fn the_image_filename_is_percent_encoded() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/show.json")).unwrap();

        json["entry"]["featuredImage"][0]["filename"] = serde_json::json!("a b#?.jpg");

        assert_eq!(
            map_show(&json.to_string()).unwrap().details.image,
            Some(format!("{IMAGE_SCHEME_BASE}/a%20b%23%3F.jpg"))
        );
    }

    #[test]
    fn a_cached_image_name_cannot_leave_the_cache() {
        let cache = std::env::temp_dir();

        for name in ["", ".", "..", "../x.jpg", "a/b.jpg", "..\\x.jpg"] {
            assert!(tauri::async_runtime::block_on(cached_image(name, &cache)).is_err());
        }
    }

    #[test]
    fn clearing_the_image_cache_empties_it() {
        let cache = std::env::temp_dir().join(format!("rinse-images-{}", std::process::id()));

        assert_eq!(image_cache_size(&cache), 0);

        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("a.jpg"), [0; 3]).unwrap();
        std::fs::write(cache.join("b.jpg"), [0; 4]).unwrap();

        assert_eq!(image_cache_size(&cache), 7);

        clear_image_cache(&cache).unwrap();

        assert_eq!(image_cache_size(&cache), 0);
        clear_image_cache(&cache).unwrap();
    }

    /// A temporary folder, deleted when the test ends, whether it passes or not.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();

            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lists_the_custom_themes_by_name() {
        let config = TempDir::new("rinse-custom-themes");
        let themes = config.0.join(THEMES);
        let theme = |id: &str, css: &str| {
            std::fs::create_dir_all(themes.join(id)).unwrap();
            std::fs::write(themes.join(id).join(THEME_CSS), css).unwrap();
        };

        // No themes folder
        assert_eq!(read_custom_themes(&config.0), Ok(CustomThemes::default()));

        // A folder without theme.css, and a stray file
        std::fs::create_dir_all(themes.join("empty")).unwrap();
        std::fs::write(themes.join(".DS_Store"), "").unwrap();

        theme(
            "solarized",
            "/**\n * @name Solarized\n * @author Someone\n * @extends graphix\n */\n:root { --paper: #fdf6e3 }",
        );
        theme("blank", ":root { --paper: white }");
        theme("zen", "/* @name  alpine  */");

        // A folder where theme.css should be can't be read
        std::fs::create_dir_all(themes.join("broken").join(THEME_CSS)).unwrap();

        let listed = read_custom_themes(&config.0).unwrap();
        let entry = |id: &str, name: &str, extends: Option<&str>| CustomTheme {
            id: id.into(),
            name: name.into(),
            extends: extends.map(Into::into),
            path: themes.join(id).join(THEME_CSS),
        };

        assert_eq!(
            listed.themes,
            [
                entry("zen", "alpine", None),
                entry("blank", "blank", None),
                entry("solarized", "Solarized", Some("graphix")),
            ]
        );
        assert_eq!(listed.failures.len(), 1);
        assert!(listed.failures[0].contains("broken"));
    }

    #[test]
    fn copies_missing_store_files_from_the_old_data_folder() {
        let root = TempDir::new("rinse-migrate");
        let (old, new) = (root.0.join(OLD_IDENTIFIER), root.0.join("new"));

        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("settings.json"), "old").unwrap();
        std::fs::write(old.join("shows.json"), "old").unwrap();
        std::fs::write(old.join("notes.json"), "old").unwrap();
        std::fs::write(new.join("shows.json"), "new").unwrap();

        migrate_store_files(&new);

        let read = |name: &str| std::fs::read_to_string(new.join(name)).ok();
        assert_eq!(read("settings.json").as_deref(), Some("old"));
        assert_eq!(read("shows.json").as_deref(), Some("new"));
        assert_eq!(read("notes.json"), None);
        assert_eq!(read("episodes.json"), None);
    }

    #[test]
    fn migrating_without_an_old_data_folder_creates_nothing() {
        let root = TempDir::new("rinse-migrate-none");
        let new = root.0.join("new");

        migrate_store_files(&new);

        assert!(!new.exists());
    }

    #[test]
    fn maps_every_show_in_a_show_index_page() {
        let shows = map_show_index(include_str!("../tests/fixtures/shows.json")).unwrap();
        let show = |slug: &str| shows.iter().find(|s| s.slug == slug).unwrap();

        assert_eq!(shows.len(), 20);
        assert_eq!(
            *show("guava"),
            DirectoryShow {
                slug: "guava".into(),
                title: "Guava".into(),
                station: "Rinse FM".into(),
                genres: vec!["Bass".into(), "House".into(), "Techno".into()],
            }
        );
        assert_eq!(show("grown-ass-folks-melodies").station, "Rinse FR");
        assert_eq!(show("halogenix").station, "Kool FM");
        assert_eq!(show("harmonia").station, "SWU FM");
        assert!(show("harmonia").genres.is_empty());
        // A channel that isn't one of the four stations passes through as its slug.
        assert_eq!(show("hannah").station, "radio-alhara");
        // A show without a channel is still listed, so it can be followed.
        assert_eq!(show("hannah-wants").station, "");
    }

    #[test]
    fn the_last_show_index_page_is_empty() {
        assert_eq!(map_show_index(r#"{"entries":[]}"#).unwrap(), []);
    }

    #[test]
    fn an_empty_store_keeps_running_in_the_menu_bar() {
        let settings: Settings = serde_json::from_str("{}").unwrap();

        assert!(settings.keep_running);
    }

    #[test]
    fn an_empty_store_updates_every_6_hours() {
        let settings: Settings = serde_json::from_str("{}").unwrap();

        assert_eq!(settings.update_interval, 6);
    }

    #[test]
    fn an_empty_store_checks_for_app_updates_every_24_hours() {
        let settings: Settings = serde_json::from_str("{}").unwrap();

        assert_eq!(settings.app_update_interval, 24);
    }

    #[test]
    fn an_empty_store_orders_shows_by_subscription() {
        let settings: Settings = serde_json::from_str("{}").unwrap();

        assert_eq!(settings.show_order, ShowOrder::Subscribed);
    }

    #[test]
    fn last_updated_show_order_is_saved_as_the_frontend_names_it() {
        let settings: Settings = serde_json::from_str(r#"{"showOrder":"lastUpdated"}"#).unwrap();

        assert_eq!(settings.show_order, ShowOrder::LastUpdated);
    }

    /// The settings an older store's `json` loads as.
    fn migrated(json: &str) -> Settings {
        let mut fields = serde_json::from_str(json).unwrap();

        migrate(&mut fields);

        serde_json::from_value(fields.into()).unwrap()
    }

    #[test]
    fn an_empty_store_auto_downloads_nothing() {
        assert_eq!(migrated("{}").auto_downloads, AutoDownloads::Off);
    }

    #[test]
    fn a_ticked_auto_download_box_with_a_folder_downloads_all_subscribed_shows() {
        let settings = migrated(r#"{"autoDownload":true,"downloadFolder":"/m"}"#);

        assert_eq!(settings.auto_downloads, AutoDownloads::All);
    }

    #[test]
    fn an_unticked_auto_download_box_downloads_nothing() {
        let settings = migrated(r#"{"autoDownload":false,"downloadFolder":"/m"}"#);

        assert_eq!(settings.auto_downloads, AutoDownloads::Off);
    }

    #[test]
    fn a_ticked_auto_download_box_without_a_folder_downloads_nothing() {
        assert_eq!(
            migrated(r#"{"autoDownload":true}"#).auto_downloads,
            AutoDownloads::Off
        );
        assert_eq!(
            migrated(r#"{"autoDownload":true,"downloadFolder":null}"#).auto_downloads,
            AutoDownloads::Off
        );
    }

    #[test]
    fn a_stored_auto_downloads_choice_wins_over_the_old_box() {
        let settings =
            migrated(r#"{"autoDownloads":"selected","autoDownload":true,"downloadFolder":"/m"}"#);

        assert_eq!(settings.auto_downloads, AutoDownloads::Selected);
    }

    #[test]
    fn saving_leaves_the_old_auto_download_box_for_older_versions() {
        let fields = serde_json::to_value(Settings::default()).unwrap();

        assert_eq!(fields["autoDownloads"], "off");
        assert!(fields.get("autoDownload").is_none());
    }

    #[test]
    fn an_empty_store_asks_what_play_does() {
        let settings: Settings = serde_json::from_str("{}").unwrap();

        assert_eq!(settings.play_behaviour, PlayBehaviour::Ask);
    }

    const HOUR: i64 = 60 * 60;

    #[test]
    fn an_update_is_due_once_the_interval_has_passed() {
        assert!(!update_due(0, 5 * HOUR, 6));
        assert!(update_due(0, 6 * HOUR, 6));
        assert!(update_due(0, 7 * HOUR, 6));
    }

    #[test]
    fn an_update_a_few_seconds_past_the_hour_doesnt_delay_the_next() {
        assert!(update_due(12 * HOUR + 5, 18 * HOUR, 6));
    }

    #[test]
    fn a_startup_update_mid_hour_waits_for_the_full_interval() {
        assert!(!update_due(10 * HOUR + 37 * 60, 16 * HOUR, 6));
        assert!(update_due(10 * HOUR + 37 * 60, 17 * HOUR, 6));
    }

    #[test]
    fn subscribe_marks_only_available_episodes_as_seen() {
        let mut settings = Settings::default();

        settings.subscribe("dubquake-records", "Dubquake Records", &show_fixture());

        assert_eq!(
            settings.subscriptions,
            [Subscription {
                slug: "dubquake-records".into(),
                title: "Dubquake Records".into(),
            }]
        );
        assert_eq!(
            settings.seen,
            BTreeSet::from(["2315290".into(), "2241796".into()])
        );
    }

    #[test]
    fn unsubscribe_removes_only_that_show() {
        let mut settings = Settings::default();

        settings.subscribe("dubquake-records", "Dubquake Records", &[]);
        settings.subscribe("other", "Other", &[]);
        settings.unsubscribe("dubquake-records");

        assert_eq!(
            settings.subscriptions,
            [Subscription {
                slug: "other".into(),
                title: "Other".into(),
            }]
        );
    }

    #[test]
    fn auto_download_follows_the_mode_and_the_shows_flag() {
        let mut settings = Settings {
            download_folder: Some("/m".into()),
            auto_download_shows: BTreeSet::from(["flagged".into()]),
            ..Settings::default()
        };

        assert!(!settings.auto_downloads_show("flagged"));

        settings.auto_downloads = AutoDownloads::Selected;
        assert!(settings.auto_downloads_show("flagged"));
        assert!(!settings.auto_downloads_show("other"));

        settings.auto_downloads = AutoDownloads::All;
        assert!(settings.auto_downloads_show("flagged"));
        assert!(settings.auto_downloads_show("other"));
    }

    #[test]
    fn a_stored_folder_wins_over_the_default() {
        let mut settings = Settings {
            default_folder: Some("/music/Rinse M8".into()),
            ..Settings::default()
        };

        assert_eq!(settings.folder(), Some(Path::new("/music/Rinse M8")));

        settings.download_folder = Some("/m".into());

        assert_eq!(settings.folder(), Some(Path::new("/m")));

        settings.default_folder = None;

        assert_eq!(settings.folder(), Some(Path::new("/m")));

        settings.download_folder = None;

        assert_eq!(settings.folder(), None);
    }

    #[test]
    fn the_default_folder_is_never_stored() {
        let settings = Settings {
            default_folder: Some("/music/Rinse M8".into()),
            ..Settings::default()
        };
        let value = serde_json::to_value(&settings).unwrap();

        assert!(value.get("defaultFolder").is_none());
        assert_eq!(value["downloadFolder"], serde_json::Value::Null);
    }

    #[test]
    fn auto_download_uses_the_default_folder() {
        let settings = Settings {
            auto_downloads: AutoDownloads::All,
            default_folder: Some("/music/Rinse M8".into()),
            ..Settings::default()
        };

        assert!(settings.auto_downloads_show("any"));
    }

    #[test]
    fn auto_download_needs_a_download_folder() {
        let settings = Settings {
            auto_downloads: AutoDownloads::All,
            ..Settings::default()
        };

        assert!(!settings.auto_downloads_show("any"));
    }

    #[test]
    fn unsubscribing_and_subscribing_again_keeps_the_auto_download_flag() {
        let mut settings = Settings::default();

        settings.subscribe("dubquake-records", "Dubquake Records", &[]);
        settings
            .auto_download_shows
            .insert("dubquake-records".into());
        settings.unsubscribe("dubquake-records");
        settings.subscribe("dubquake-records", "Dubquake Records", &[]);

        assert!(settings.auto_download_shows.contains("dubquake-records"));
    }

    fn dubquake_settings() -> Settings {
        let mut settings = Settings::default();

        settings.subscribe("dubquake-records", "Dubquake Records", &[]);
        settings.subscribe("hessle-audio", "Hessle Audio", &[]);
        settings.auto_download_shows.insert("hessle-audio".into());

        settings
    }

    #[test]
    fn exported_subscriptions_parse_back_with_their_auto_download_flag() {
        let json = export(
            &dubquake_settings(),
            Sections {
                subscriptions: true,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(json.contains(r#""version": 1"#));
        assert_eq!(json.matches("autoDownload").count(), 1, "{json}");

        let shows = parse_export(&json).unwrap().subscriptions.unwrap();

        assert_eq!(
            shows
                .iter()
                .map(|s| (s.show.slug.as_str(), s.auto_download))
                .collect::<Vec<_>>(),
            [("dubquake-records", false), ("hessle-audio", true)]
        );
    }

    #[test]
    fn an_unticked_section_is_left_out_of_the_export() {
        let json = export(
            &dubquake_settings(),
            Sections {
                subscriptions: false,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(!json.contains("subscriptions"), "{json}");
        assert!(parse_export(&json).unwrap().subscriptions.is_none());
    }

    #[test]
    fn exported_favourites_and_settings_parse_back() {
        let loved = fixture().into_iter().take(2).collect::<Vec<_>>();
        let preferences = serde_json::json!({ "showOrder": "alphabetical", "appearance": null });
        let json = export(
            &dubquake_settings(),
            Sections {
                favourites: Some(loved.clone()),
                settings: preferences.as_object().cloned(),
                ..Default::default()
            },
        )
        .unwrap();

        assert!(!json.contains("subscriptions"), "{json}");

        let file = parse_export(&json).unwrap();

        assert_eq!(file.favourites.unwrap(), loved);
        assert_eq!(serde_json::Value::from(file.settings.unwrap()), preferences);
    }

    #[test]
    fn parsing_an_export_rejects_a_malformed_favourite() {
        assert!(parse_export(r#"{"version": 1, "favourites": [{"id": "a"}]}"#).is_err());
    }

    #[test]
    fn parsing_an_export_rejects_a_favourite_that_would_leave_the_download_folder() {
        let file = |id: &str, date: &str| {
            let favourite = Episode {
                id: id.into(),
                date: date.into(),
                ..episode("2318258")
            };

            serde_json::json!({"version": 1, "favourites": [favourite]}).to_string()
        };

        assert!(parse_export(&file("2318258", "2026-10-29")).is_ok());
        assert!(parse_export(&file("2318258", r"\..\..\AppData\x")).is_err());
        assert!(parse_export(&file(r"..\x", "2026-10-29")).is_err());
        assert!(parse_export(&file("", "2026-10-29")).is_err());
    }

    #[test]
    fn parsing_an_export_rejects_other_major_versions() {
        let error = parse_export(r#"{"version": 2, "subscriptions": []}"#).unwrap_err();

        assert!(error.contains('2'), "{error}");
        assert!(parse_export(r#"{"subscriptions": []}"#).is_err());
        assert!(parse_export("not json").is_err());
    }

    #[test]
    fn parsing_an_export_reads_files_of_older_versions() {
        let json = r#"{"version": 1, "exported": "2026-11-02", "subscriptions": [{"slug": "a", "title": "A", "image": "x"}]}"#;
        let shows = parse_export(json).unwrap().subscriptions.unwrap();

        assert_eq!(shows.len(), 1);
        assert_eq!(
            shows[0].show,
            Subscription {
                slug: "a".into(),
                title: "A".into(),
            }
        );
        assert!(!shows[0].auto_download);
    }

    #[test]
    fn importing_subscriptions_flags_shows_and_returns_the_ones_to_subscribe_to() {
        let mut settings = dubquake_settings();
        let file = parse_export(
            r#"{"version": 1, "subscriptions": [
                {"slug": "dubquake-records", "title": "Dubquake Records", "autoDownload": true},
                {"slug": "swing-ting", "title": "Swing Ting"},
                {"slug": "keysound", "title": "Keysound", "autoDownload": true}
            ]}"#,
        )
        .unwrap();

        let pending = settings.import_subscriptions(file.subscriptions.unwrap());

        assert_eq!(
            pending.iter().map(|s| s.slug.as_str()).collect::<Vec<_>>(),
            ["swing-ting", "keysound"]
        );
        assert_eq!(
            settings.auto_download_shows,
            BTreeSet::from([
                "dubquake-records".into(),
                "hessle-audio".into(),
                "keysound".into()
            ])
        );
        assert_eq!(settings.subscriptions.len(), 2);
    }

    #[test]
    fn subscribing_twice_keeps_one_subscription() {
        let mut settings = Settings::default();

        settings.subscribe("dubquake-records", "Dubquake Records", &[]);
        settings.subscribe("dubquake-records", "Dubquake Records", &[]);

        assert_eq!(settings.subscriptions.len(), 1);
    }

    fn dubquake() -> Vec<Subscription> {
        vec![Subscription {
            slug: "dubquake-records".into(),
            title: "Dubquake Records".into(),
        }]
    }

    #[test]
    fn new_episodes_returns_unseen_available_episodes_of_subscribed_shows() {
        let ids: Vec<_> = new_episodes(&dubquake(), &BTreeSet::new(), show_fixture())
            .into_iter()
            .map(|e| e.id)
            .collect();

        assert_eq!(ids, ["2315290", "2241796"]);
    }

    #[test]
    fn new_episodes_excludes_seen_unavailable_and_unsubscribed_episodes() {
        // 2315290 is seen, 2284193 and 2101661 have no mp3, 2319482 is another show's.
        let mut episodes = show_fixture();

        episodes.push(episode("2319482"));

        let seen = BTreeSet::from(["2315290".into()]);
        let ids: Vec<_> = new_episodes(&dubquake(), &seen, episodes)
            .into_iter()
            .map(|e| e.id)
            .collect();

        assert_eq!(ids, ["2241796"]);
    }

    #[test]
    fn previous_downloads_lists_cached_downloads_most_recently_downloaded_first() {
        // 2315290 aired later, but was downloaded first
        let downloaded = ["2315290".into(), "missing".into(), "2241796".into()];

        let ids: Vec<_> = previous_downloads(&downloaded, &show_fixture())
            .into_iter()
            .map(|e| e.id)
            .collect();

        assert_eq!(ids, ["2241796", "2315290"]);
    }

    #[test]
    fn downloading_again_makes_an_episode_the_latest_download() {
        let mut queue = DownloadQueue::default();

        queue.mark_downloaded("2315290".into());
        queue.mark_downloaded("2241796".into());
        queue.mark_downloaded("2315290".into());

        assert_eq!(queue.downloaded, ["2241796", "2315290"]);
    }

    #[test]
    fn a_downloaded_file_is_found_under_its_download_name() {
        let folder = std::env::temp_dir().join(format!("rinse-downloads-{}", std::process::id()));
        let episode = episode("2315290");

        std::fs::create_dir_all(&folder).unwrap();

        assert_eq!(downloaded_file(&folder, &episode, false, &[]), None);

        std::fs::write(folder.join(file_name(&episode)), []).unwrap();

        assert_eq!(
            downloaded_file(&folder, &episode, false, &[]),
            Some(folder.join(file_name(&episode)))
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_repeat_is_found_under_the_file_of_an_episode_with_its_mp3() {
        let folder = std::env::temp_dir().join(format!("rinse-repeat-{}", std::process::id()));
        let original = Episode {
            mp3: Some("https://replay.rinse.fm/swu/Pinch051126.mp3".into()),
            ..episode("2315290")
        };
        let repeat = Episode {
            id: "2319855".into(),
            date: "2026-11-07".into(),
            rebroadcast: true,
            ..original.clone()
        };
        let other = Episode {
            id: "2319856".into(),
            mp3: Some("https://replay.rinse.fm/swu/Other.mp3".into()),
            ..original.clone()
        };
        let cache = [original.clone(), repeat.clone(), other.clone()];

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file_name(&original)), []).unwrap();

        assert_eq!(
            downloaded_file(&folder, &repeat, false, &cache),
            Some(folder.join(file_name(&original)))
        );
        assert_eq!(downloaded_file(&folder, &other, false, &cache), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn episodes_of_one_show_on_one_day_are_separate_downloads() {
        let folder = std::env::temp_dir().join(format!("rinse-same-day-{}", std::process::id()));
        let downloaded = episode("2318258");
        let other = episode("2318260");

        assert_eq!(downloaded.show_title, other.show_title);
        assert_eq!(downloaded.date, other.date);

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file_name(&downloaded)), []).unwrap();

        assert_eq!(
            downloaded_file(&folder, &downloaded, false, &[]),
            Some(folder.join("Rinse France Guest Show - 2026-10-29 2318258.mp3"))
        );
        assert_eq!(downloaded_file(&folder, &other, false, &[]), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_old_download_takes_its_episodes_new_name_in_its_own_folder() {
        let folder = std::env::temp_dir().join(format!("rinse-rename-one-{}", std::process::id()));
        let show = folder.join("Dubquake Records");

        std::fs::create_dir_all(&show).unwrap();
        std::fs::write(folder.join("Dubquake Records - 2026-10-25.mp3"), []).unwrap();
        std::fs::write(show.join("Dubquake Records - 2026-10-25.mp3.part"), []).unwrap();
        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        assert!(folder
            .join("Dubquake Records - 2026-10-25 2315290.mp3")
            .is_file());
        assert!(show
            .join("Dubquake Records - 2026-10-25 2315290.mp3.part")
            .is_file());
        assert!(!folder.join("Dubquake Records - 2026-10-25.mp3").exists());
        assert!(!show.join("Dubquake Records - 2026-10-25.mp3.part").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_old_name_shared_by_several_episodes_goes_to_the_one_downloaded_first() {
        let folder =
            std::env::temp_dir().join(format!("rinse-rename-shared-{}", std::process::id()));
        let cache = [episode("2318258"), episode("2318260")];
        let old = folder.join("Rinse France Guest Show - 2026-10-29.mp3");

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&old, []).unwrap();
        rename_old_downloads(&folder, &cache, &["2315290".into()]);

        assert!(old.is_file());

        rename_old_downloads(
            &folder,
            &cache,
            &["2315290".into(), "2318260".into(), "2318258".into()],
        );

        assert!(!old.exists());
        assert!(folder
            .join("Rinse France Guest Show - 2026-10-29 2318260.mp3")
            .is_file());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_old_download_is_left_alone_when_its_new_name_is_taken() {
        let folder =
            std::env::temp_dir().join(format!("rinse-rename-taken-{}", std::process::id()));
        let old = folder.join("Dubquake Records - 2026-10-25.mp3");
        let new = folder.join("Dubquake Records - 2026-10-25 2315290.mp3");

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&old, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "new");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn old_downloads_below_the_show_folders_are_not_renamed() {
        let folder = std::env::temp_dir().join(format!("rinse-rename-deep-{}", std::process::id()));
        let deep = folder.join("Dubquake Records").join("older");
        let old = deep.join("Dubquake Records - 2026-10-25.mp3");

        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(&old, []).unwrap();
        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        assert!(old.is_file());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn renaming_old_downloads_leaves_other_files_and_a_second_run_changes_nothing() {
        let folder =
            std::env::temp_dir().join(format!("rinse-rename-twice-{}", std::process::id()));
        let names = [
            "Dubquake Records - 2026-10-25 2315290.mp3",
            "Dubquake Records - 2026-10-24.mp3",
            "Someone Else - 2026-10-25.mp3",
            "Dubquake Records - 2026-10-25.txt",
        ];
        let listing = || {
            let mut names: Vec<_> = std::fs::read_dir(&folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();

            names.sort();

            names
        };

        std::fs::create_dir_all(&folder).unwrap();

        for name in names {
            std::fs::write(folder.join(name), []).unwrap();
        }

        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        let mut expected: Vec<std::ffi::OsString> = names.iter().map(Into::into).collect();

        expected.sort();

        assert_eq!(listing(), expected);

        std::fs::write(folder.join("Dubquake Records - 2026-10-25.mp3.part"), []).unwrap();
        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        let once = listing();

        assert!(folder
            .join("Dubquake Records - 2026-10-25 2315290.mp3.part")
            .is_file());

        rename_old_downloads(&folder, &[episode("2315290")], &[]);

        assert_eq!(listing(), once);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[tokio::test]
    async fn a_file_already_in_the_folder_is_not_downloaded_again() {
        let folder = std::env::temp_dir().join(format!("rinse-existing-{}", std::process::id()));
        let episode = Episode {
            mp3: None,
            ..episode("2315290")
        };

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file_name(&episode)), b"mp3").unwrap();

        // Without an mp3 to fetch, only skipping the download succeeds
        assert_eq!(download(&episode, &folder, |_| {}).await, Ok(()));
        assert_eq!(
            std::fs::read(folder.join(file_name(&episode))).unwrap(),
            b"mp3"
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_missing_download_is_no_file() {
        let folder = std::env::temp_dir().join(format!("rinse-missing-{}", std::process::id()));
        let episode = episode("2315290");
        let mut settings = Settings::default();

        assert_eq!(settings.downloaded_file(&episode, &[]), None);

        settings.download_folder = Some(folder);

        assert_eq!(settings.downloaded_file(&episode, &[]), None);
    }

    #[test]
    fn a_show_folder_stays_inside_the_download_folder() {
        let folder = Path::new("downloads");
        let show = |title: &str| Episode {
            show_title: title.into(),
            ..episode("2315290")
        };

        assert_eq!(save_folder(folder, &show("A/B"), true), folder.join("AB"));
        assert_eq!(save_folder(folder, &show("A/B"), false), folder);
        assert_eq!(save_folder(folder, &show(".."), true), folder);
        assert_eq!(save_folder(folder, &show("Hi. "), true), folder.join("Hi"));
    }

    #[test]
    fn the_file_where_the_current_setting_saves_wins() {
        let folder = std::env::temp_dir().join(format!("rinse-both-{}", std::process::id()));
        let episode = episode("2315290");
        let flat = folder.join(file_name(&episode));
        let grouped = folder.join(show_folder(&episode)).join(file_name(&episode));

        std::fs::create_dir_all(grouped.parent().unwrap()).unwrap();
        std::fs::write(&flat, []).unwrap();
        std::fs::write(&grouped, []).unwrap();

        assert_eq!(downloaded_file(&folder, &episode, false, &[]), Some(flat));
        assert_eq!(downloaded_file(&folder, &episode, true, &[]), Some(grouped));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_downloaded_file_is_found_in_its_show_folder() {
        let folder = std::env::temp_dir().join(format!("rinse-show-folder-{}", std::process::id()));
        let show = folder.join("AB CDE");
        let episode = Episode {
            show_title: "A/B: C\\D*?\"<E>|".into(),
            ..episode("2315290")
        };

        std::fs::create_dir_all(&show).unwrap();

        assert_eq!(downloaded_file(&folder, &episode, false, &[]), None);

        std::fs::write(show.join("AB CDE - 2026-10-25 2315290.mp3"), []).unwrap();

        assert_eq!(
            downloaded_file(&folder, &episode, false, &[]),
            Some(show.join("AB CDE - 2026-10-25 2315290.mp3"))
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_show_fetch_keeps_the_schedule_mark() {
        let scheduled = Episode {
            scheduled: true,
            ..episode("2315290")
        };
        let merged = merge_episode(Some(scheduled), show_fixture().remove(0));

        assert!(merged.scheduled);
    }

    #[test]
    fn a_show_only_episode_stays_unmarked() {
        assert!(!merge_episode(None, show_fixture().remove(0)).scheduled);
    }

    #[test]
    fn cache_entries_without_the_mark_count_as_scheduled() {
        let mut value = serde_json::to_value(episode("2315290")).unwrap();

        value.as_object_mut().unwrap().remove("scheduled");

        let e: Episode = serde_json::from_value(value).unwrap();

        assert!(e.scheduled);
    }

    fn day(date: &str) -> NaiveDate {
        NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap()
    }

    /// 2315290 is from 2026-10-25.
    fn checked(found: Option<bool>) -> Episode {
        Episode {
            mp3_found: found,
            ..episode("2315290")
        }
    }

    #[test]
    fn an_episode_under_a_month_old_is_checked_on_every_update() {
        for found in [None, Some(true), Some(false)] {
            assert!(checked(found).check_due(day("2026-11-24")));
        }
    }

    #[test]
    fn an_episode_over_a_month_old_is_checked_only_until_a_check_succeeds() {
        assert!(checked(None).check_due(day("2026-11-25")));
        assert!(!checked(Some(true)).check_due(day("2026-11-25")));
        assert!(!checked(Some(false)).check_due(day("2026-11-25")));
    }

    #[test]
    fn an_episode_without_an_mp3_is_never_checked() {
        assert!(!episode("2319625").check_due(day("2026-10-31")));
    }

    #[test]
    fn only_a_404_makes_an_mp3_missing() {
        assert_eq!(check_result(StatusCode::OK), Some(true));
        assert_eq!(check_result(StatusCode::NOT_FOUND), Some(false));
        assert_eq!(check_result(StatusCode::FORBIDDEN), None);
        assert_eq!(check_result(StatusCode::INTERNAL_SERVER_ERROR), None);
        assert!(checked(None).available());
        assert!(checked(Some(true)).available());
        assert!(!checked(Some(false)).available());
        assert!(!episode("2319625").available());
    }

    #[test]
    fn a_fetch_keeps_the_check_result_of_an_unchanged_link() {
        let merged = merge_episode(Some(checked(Some(false))), episode("2315290"));

        assert_eq!(merged.mp3_found, Some(false));
    }

    #[test]
    fn a_changed_link_throws_away_the_check_result() {
        let fetched = Episode {
            mp3: Some("https://replay.rinse.fm/france/fixed.mp3".into()),
            ..episode("2315290")
        };
        let merged = merge_episode(Some(checked(Some(false))), fetched);

        assert_eq!(merged.mp3_found, None);
    }

    #[test]
    fn a_fetch_without_an_mp3_keeps_the_cached_link_and_check_result() {
        let fetched = Episode {
            mp3: None,
            ..episode("2315290")
        };
        let merged = merge_episode(Some(checked(Some(true))), fetched);

        assert_eq!(merged.mp3, episode("2315290").mp3);
        assert_eq!(merged.mp3_found, Some(true));
    }

    #[test]
    fn copies_in_one_update_merge_with_each_other() {
        let schedule = Episode {
            scheduled: true,
            ..episode("2315290")
        };
        let show = Episode {
            mp3: None,
            ..episode("2315290")
        };
        let merged = merge_episodes(vec![schedule, show], |_| None);

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].mp3, episode("2315290").mp3);
        assert!(merged[0].scheduled);
    }

    #[test]
    fn new_episodes_excludes_missing_mp3s() {
        let episodes = vec![checked(Some(false))];

        assert_eq!(new_episodes(&dubquake(), &BTreeSet::new(), episodes), []);
    }

    fn queued(id: &str, folder: &str) -> Download {
        Download {
            episode: episode(id),
            folder: folder.into(),
        }
    }

    fn ids<'a>(downloads: impl IntoIterator<Item = &'a Download>) -> Vec<&'a str> {
        downloads
            .into_iter()
            .map(|d| d.episode.id.as_str())
            .collect()
    }

    #[test]
    fn the_download_queue_runs_first_in_first_out_and_skips_duplicates() {
        let mut queue = DownloadQueue::default();

        assert!(queue.push(queued("2315290", "/a")));
        assert!(queue.push(queued("2319482", "/a")));
        assert!(!queue.push(queued("2315290", "/a")));
        assert_eq!(queue.next().unwrap().episode.id, "2315290");
        assert!(!queue.push(queued("2315290", "/a")));
        assert_eq!(queue.next(), None);

        queue.finish(true);

        assert_eq!(queue.next().unwrap().episode.id, "2319482");
    }

    #[test]
    fn only_a_successful_download_is_recorded_as_downloaded() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.next();
        queue.finish(true);
        queue.next();
        queue.finish(false);

        assert_eq!(queue.downloaded, ["2315290"]);
    }

    #[test]
    fn failed_downloads_are_kept_in_order_and_skipped() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.push(queued("2319625", "/a"));
        queue.next();
        queue.finish(false);

        assert_eq!(queue.next().unwrap().episode.id, "2319482");

        queue.finish(false);

        assert_eq!(queue.next().unwrap().episode.id, "2319625");

        queue.finish(true);

        assert_eq!(queue.next(), None);
        assert_eq!(ids(&queue.failures), ["2315290", "2319482"]);
    }

    #[test]
    fn cancelling_the_running_download_drops_it() {
        let mut queue = DownloadQueue::default();

        assert!(!queue.cancel());

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.next();
        queue.percent = Some(40);

        assert!(queue.cancel());
        assert_eq!(queue.current, None);
        assert_eq!(queue.percent, None);
        assert!(queue.failures.is_empty());
        assert!(queue.downloaded.is_empty());
        assert_eq!(queue.next().unwrap().episode.id, "2319482");
    }

    #[test]
    fn retrying_a_failure_puts_it_first_in_its_own_folder() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/b"));
        queue.push(queued("2319625", "/b"));
        queue.next();
        queue.finish(false);

        assert!(queue.retry("2315290"));
        assert!(!queue.retry("2315290"));
        assert!(queue.failures.is_empty());
        assert_eq!(ids(&queue.waiting), ["2315290", "2319482", "2319625"]);
        assert_eq!(queue.next().unwrap().folder, Path::new("/a"));
    }

    #[test]
    fn pushing_a_failed_episode_retries_it() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2319482", "/b"));
        queue.push(queued("2315290", "/a"));
        queue.next();
        queue.finish(false);

        assert!(queue.push(queued("2319482", "/c")));
        assert!(queue.failures.is_empty());
        assert_eq!(ids(&queue.waiting), ["2319482", "2315290"]);
        assert_eq!(queue.waiting[0].folder, Path::new("/b"));
    }

    #[test]
    fn retrying_all_failures_puts_them_first_oldest_first() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.push(queued("2319625", "/a"));
        queue.next();
        queue.finish(false);
        queue.next();
        queue.finish(false);

        assert!(queue.retry_all());
        assert!(!queue.retry_all());
        assert!(queue.failures.is_empty());
        assert_eq!(ids(&queue.waiting), ["2315290", "2319482", "2319625"]);
    }

    #[test]
    fn a_restored_queue_keeps_its_failures_without_starting_them() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.next();
        queue.finish(false);

        let saved = serde_json::to_value(&queue).unwrap();
        let mut queue = DownloadQueue::restore(serde_json::from_value(saved).unwrap());

        assert_eq!(queue.next(), None);
        assert_eq!(ids(&queue.failures), ["2315290"]);
    }

    #[test]
    fn a_queue_saved_with_a_single_failure_still_loads() {
        let download = serde_json::to_value(queued("2315290", "/a")).unwrap();
        let saved = serde_json::json!({
            "current": null,
            "percent": null,
            "waiting": [download],
            "failed": queued("2319482", "/a"),
            "downloaded": ["2319625"],
        });
        let queue = DownloadQueue::restore(serde_json::from_value(saved).unwrap());

        assert_eq!(ids(&queue.waiting), ["2315290"]);
        assert!(queue.failures.is_empty());
        assert_eq!(queue.downloaded, ["2319625"]);
    }

    #[test]
    fn removing_a_waiting_download_drops_only_that_one() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.push(queued("2319625", "/a"));
        queue.next();

        assert_eq!(queue.remove("2319482").unwrap().episode.id, "2319482");
        assert_eq!(queue.remove("2315290"), None);
        assert_eq!(queue.remove("9999999"), None);
        assert_eq!(queue.current.as_ref().unwrap().episode.id, "2315290");

        let waiting: Vec<_> = queue
            .waiting
            .iter()
            .map(|d| d.episode.id.as_str())
            .collect();

        assert_eq!(waiting, ["2319625"]);
    }

    #[test]
    fn removing_a_failure_drops_only_that_one() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.next();
        queue.finish(false);
        queue.next();
        queue.finish(false);

        assert_eq!(queue.remove("2315290").unwrap().episode.id, "2315290");
        assert_eq!(ids(&queue.failures), ["2319482"]);
    }

    #[test]
    fn moving_a_waiting_download_reorders_only_the_waiting_ones() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/a"));
        queue.push(queued("2319625", "/a"));
        queue.push(queued("2319238", "/a"));
        queue.next();

        assert!(queue.move_to("2319238", 0));
        assert!(!queue.move_to("2315290", 0));
        assert!(!queue.move_to("9999999", 0));
        assert!(!queue.move_to("2319482", 3));
        assert_eq!(queue.current.as_ref().unwrap().episode.id, "2315290");

        let waiting: Vec<_> = queue
            .waiting
            .iter()
            .map(|d| d.episode.id.as_str())
            .collect();

        assert_eq!(waiting, ["2319238", "2319482", "2319625"]);
    }

    #[test]
    fn a_restored_queue_starts_with_the_interrupted_download_in_its_own_folder() {
        let mut queue = DownloadQueue::default();

        queue.push(queued("2315290", "/a"));
        queue.push(queued("2319482", "/b"));
        queue.next();
        queue.percent = Some(40);

        let saved = serde_json::to_value(&queue).unwrap();
        let mut queue = DownloadQueue::restore(serde_json::from_value(saved).unwrap());

        assert_eq!(queue.current, None);
        assert_eq!(queue.percent, None);

        let first = queue.next().unwrap();

        assert_eq!(first.episode.id, "2315290");
        assert_eq!(first.folder, Path::new("/a"));

        queue.finish(true);

        assert_eq!(queue.next().unwrap().folder, Path::new("/b"));
    }

    #[test]
    fn a_resume_continues_only_on_206_from_the_requested_offset() {
        let partial = StatusCode::PARTIAL_CONTENT;

        assert!(resumes(partial, Some("bytes 1000-4999/5000"), 1000));
        assert!(!resumes(StatusCode::OK, Some("bytes 1000-4999/5000"), 1000));
        assert!(!resumes(StatusCode::OK, None, 1000));
        assert!(!resumes(partial, Some("bytes 0-4999/5000"), 1000));
        assert!(!resumes(partial, Some("bytes 10000-49999/50000"), 1000));
        assert!(!resumes(partial, None, 1000));
    }

    #[test]
    fn file_name_is_show_london_date_and_id() {
        assert_eq!(
            file_name(&episode("2315290")),
            "Dubquake Records - 2026-10-25 2315290.mp3"
        );
    }

    #[test]
    fn a_partial_download_is_the_file_name_with_part() {
        assert_eq!(
            part_path(&episode("2315290"), Path::new("downloads")),
            Path::new("downloads/Dubquake Records - 2026-10-25 2315290.mp3.part")
        );
    }

    #[test]
    fn file_name_strips_unsafe_characters() {
        let e = Episode {
            show_title: "A/B: C\\D*?\"<E>|".into(),
            ..episode("2315290")
        };

        assert_eq!(file_name(&e), "AB CDE - 2026-10-25 2315290.mp3");
    }
}
