mod bluesky;
mod keychain;
mod lastfm;
mod rinse;

// For the `seed_last_aired` example
pub use rinse::{fetch_show, fetch_show_directory, last_aired};

use chrono::Timelike;
use futures_util::StreamExt;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_notification::{Action, ActionPerformed, ActionType, NotificationExt};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_store::StoreExt;

/// Serialises settings read-modify-writes between commands and the poller.
static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

/// Whether the player is playing, so a rebuilt tray menu offers the right toggle.
static PLAYING: AtomicBool = AtomicBool::new(false);

/// The tray menu's play/pause item, relabelled as playback starts and stops.
static TOGGLE_ITEM: Mutex<Option<MenuItem<tauri::Wry>>> = Mutex::new(None);

/// The show slug, episode id and time of the last opened share link, until the frontend takes them. A link that launches the app arrives before the frontend listens.
static OPENED_LINK: Mutex<Option<(String, String, Option<u64>)>> = Mutex::new(None);

/// Stops the pending Last.fm connect.
static LASTFM_CANCEL: Mutex<Option<tokio::sync::oneshot::Sender<()>>> = Mutex::new(None);

/// Whether a love has failed for lack of Last.fm Pro since launch.
static LOVE_NEEDS_PRO: AtomicBool = AtomicBool::new(false);

/// Whether a similar-artists lookup has failed for lack of Last.fm Pro since launch, so no more are sent.
static SIMILAR_NEEDS_PRO: AtomicBool = AtomicBool::new(false);

/// The download queue and the signals that wake its worker and stop its running download.
struct Downloads {
    queue: Mutex<rinse::DownloadQueue>,
    wake: tokio::sync::Notify,
    cancel: tokio::sync::mpsc::UnboundedSender<()>,
}

/// Merges a fresh schedule fetch into the episode cache and returns the whole cache.
/// A failed fetch still returns the cache, so history survives being offline.
#[tauri::command]
async fn get_episodes(app: tauri::AppHandle) -> Result<Vec<rinse::Episode>, String> {
    let fetched = rinse::fetch_schedule().await.unwrap_or_else(|e| {
        eprintln!("schedule fetch failed: {e}");
        Vec::new()
    });

    merge(&app, fetched)
}

/// The show's details as its last refresh left them, or none if it was never refreshed.
#[tauri::command]
async fn get_show_record(
    app: tauri::AppHandle,
    slug: String,
) -> Result<Option<rinse::ShowDetails>, String> {
    let store = app.store("shows.json").map_err(|e| e.to_string())?;

    let details: Option<rinse::ShowDetails> = store
        .get(&slug)
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| e.to_string())?;

    // A record holding only a last aired date was never refreshed
    Ok(details.filter(|d| *d != rinse::ShowDetails::default()))
}

/// Each show's last aired date, the later of the bundled seed's and its show record's, keyed by show slug.
#[tauri::command]
async fn get_last_aired(app: tauri::AppHandle) -> Result<BTreeMap<String, String>, String> {
    let store = app.store("shows.json").map_err(|e| e.to_string())?;

    Ok(rinse::merge_last_aired(
        rinse::last_aired_seed(),
        store.entries(),
    ))
}

/// Merges the show's recent episodes into the episode cache, records its details and returns the record's details with the whole cache.
#[tauri::command]
async fn refresh_show(app: tauri::AppHandle, slug: String) -> Result<rinse::ShowPage, String> {
    let fetched = rinse::fetch_show(&slug).await?;
    let episodes = merge(&app, fetched.episodes)?;

    let store = app.store("shows.json").map_err(|e| e.to_string())?;
    let record = rinse::update_show_record(store.get(&slug), &fetched.details);

    store.set(slug, record.clone());
    store.save().map_err(|e| e.to_string())?;

    Ok(rinse::ShowPage {
        episodes,
        details: serde_json::from_value(record).map_err(|e| e.to_string())?,
    })
}

/// Merges `episodes` into the cache with `rinse::merge_episodes`, records each show's last aired date and returns the whole cache.
fn merge(
    app: &tauri::AppHandle,
    episodes: Vec<rinse::Episode>,
) -> Result<Vec<rinse::Episode>, String> {
    let cache = app.store("episodes.json").map_err(|e| e.to_string())?;
    let merged = rinse::merge_episodes(episodes, |id| {
        cache.get(id).and_then(|v| serde_json::from_value(v).ok())
    });

    let shows = app.store("shows.json").map_err(|e| e.to_string())?;

    for (slug, date) in rinse::last_aired(&merged) {
        shows.set(slug, rinse::record_last_aired(shows.get(slug), date));
    }

    // The episodes go first, so a failed show record save never loses them
    let cache = save_episodes(app, merged)?;

    shows.save().map_err(|e| e.to_string())?;

    Ok(cache)
}

/// Writes `episodes` to the cache as they are and returns the whole cache.
fn save_episodes(
    app: &tauri::AppHandle,
    episodes: Vec<rinse::Episode>,
) -> Result<Vec<rinse::Episode>, String> {
    // ponytail: unbounded cache keyed by id, prune by age if it grows large
    let cache = app.store("episodes.json").map_err(|e| e.to_string())?;

    for episode in episodes {
        let value = serde_json::to_value(&episode).map_err(|e| e.to_string())?;
        cache.set(episode.id, value);
    }

    cache.save().map_err(|e| e.to_string())?;

    load_episodes(app)
}

/// The whole episode cache. Entries that no longer parse are skipped.
fn load_episodes(app: &tauri::AppHandle) -> Result<Vec<rinse::Episode>, String> {
    Ok(app
        .store("episodes.json")
        .map_err(|e| e.to_string())?
        .values()
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

/// Checks each episode's mp3 a few at a time, records the results in the cache and returns the whole cache.
async fn check_mp3s(
    app: &tauri::AppHandle,
    episodes: Vec<rinse::Episode>,
) -> Result<Vec<rinse::Episode>, String> {
    let checked = futures_util::stream::iter(episodes)
        .map(|episode| async move {
            rinse::Episode {
                mp3_found: rinse::check_mp3(&episode).await,
                ..episode
            }
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await;

    // Recorded on the cached copy, so a fetch merged in during the checks stays, and dropped if the link changed meanwhile
    let cache = app.store("episodes.json").map_err(|e| e.to_string())?;
    let current = checked
        .into_iter()
        .filter_map(|checked| {
            let cached: rinse::Episode = serde_json::from_value(cache.get(&checked.id)?).ok()?;

            (cached.mp3 == checked.mp3).then_some(rinse::Episode {
                mp3_found: checked.mp3_found,
                ..cached
            })
        })
        .collect();

    save_episodes(app, current)
}

/// Checks the cached episode's mp3 again after a download or playback of it failed, or a share link found it missing,
/// sends the whole cache to the views and returns it. Without a cached copy, nothing is checked and the cache is empty.
#[tauri::command]
async fn recheck_mp3(app: tauri::AppHandle, id: String) -> Result<Vec<rinse::Episode>, String> {
    let cached = app
        .store("episodes.json")
        .map_err(|e| e.to_string())?
        .get(&id)
        .and_then(|v| serde_json::from_value(v).ok());

    let Some(episode) = cached else {
        return Ok(Vec::new());
    };

    let cache = check_mp3s(&app, vec![episode]).await?;

    app.emit("episodes-updated", &cache)
        .map_err(|e| e.to_string())?;

    Ok(cache)
}

/// Adds the episode to the download queue with the folder the current settings save it to, unless it's already in it.
/// An episode whose file is already in the download folder is recorded as downloaded instead.
#[tauri::command]
fn download(app: tauri::AppHandle, episode: rinse::Episode) -> Result<(), String> {
    let settings = load_settings(&app, serde_json::Map::new())?;

    if settings
        .downloaded_file(&episode, &load_episodes(&app)?)
        .is_some()
    {
        update_downloads(&app, |queue| queue.mark_downloaded(episode.id));

        return Ok(());
    }

    let folder = settings.folder().ok_or("no download folder set")?;
    let folder = rinse::save_folder(folder, &episode, settings.group_by_show);

    if update_downloads(&app, |queue| {
        queue.push(rinse::Download { episode, folder })
    }) {
        app.state::<Downloads>().wake.notify_one();
    }

    Ok(())
}

/// Queues the episode of a notification's Download button, unless it's already downloaded; the window stays as it was.
fn download_notified(app: &tauri::AppHandle, action: &ActionPerformed) {
    let Some(episode) = action
        .notification()
        .and_then(|n| n.extra().get("episode"))
        .and_then(|v| serde_json::from_value::<rinse::Episode>(v.clone()).ok())
    else {
        return;
    };

    let downloaded = app
        .state::<Downloads>()
        .queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .downloaded
        .contains(&episode.id);

    if downloaded {
        return;
    }

    if let Err(e) = download(app.clone(), episode) {
        eprintln!("queueing the notified episode failed: {e}");
    }
}

/// The queue as it is now, for a page that missed the events, e.g. the one the restored queue sends at launch.
#[tauri::command]
fn get_download_queue(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let downloads = app.state::<Downloads>();
    let queue = downloads.queue.lock().unwrap_or_else(|e| e.into_inner());

    serde_json::to_value(&*queue).map_err(|e| e.to_string())
}

/// A Previous Downloads row.
#[derive(serde::Serialize)]
struct PreviousDownload {
    #[serde(flatten)]
    episode: rinse::Episode,
    /// The mp3 in the current download folder, if it's there.
    file: Option<PathBuf>,
}

/// Every episode recorded as downloaded or marked, newest first, as far as the episode cache has it.
#[tauri::command]
async fn get_previous_downloads(app: tauri::AppHandle) -> Result<Vec<PreviousDownload>, String> {
    let settings = load_settings(&app, serde_json::Map::new())?;
    let downloaded = app
        .state::<Downloads>()
        .queue
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .downloaded
        .clone();
    let cache = load_episodes(&app)?;

    Ok(rinse::previous_downloads(&downloaded, &cache)
        .into_iter()
        .map(|episode| PreviousDownload {
            file: settings.downloaded_file(&episode, &cache),
            episode,
        })
        .collect())
}

/// The download-folder file of each of `episodes` that has one, by episode id.
#[tauri::command]
async fn get_downloaded_files(
    app: tauri::AppHandle,
    episodes: Vec<rinse::Episode>,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let settings = load_settings(&app, serde_json::Map::new())?;
    let cache = load_episodes(&app)?;

    Ok(episodes
        .into_iter()
        .filter_map(|episode| {
            Some((
                episode.id.clone(),
                settings.downloaded_file(&episode, &cache)?,
            ))
        })
        .collect())
}

/// The episode's download, for the player, which may then read that one file through the asset protocol.
#[tauri::command]
async fn local_file(
    app: tauri::AppHandle,
    episode: rinse::Episode,
) -> Result<Option<PathBuf>, String> {
    let settings = load_settings(&app, serde_json::Map::new())?;
    let Some(file) = settings.downloaded_file(&episode, &load_episodes(&app)?) else {
        return Ok(None);
    };

    app.asset_protocol_scope()
        .allow_file(&file)
        .map_err(|e| e.to_string())?;

    Ok(Some(file))
}

/// Drops a waiting or failed download along with its partial file; a missing one is no error.
#[tauri::command]
async fn remove_download(app: tauri::AppHandle, id: String) {
    if let Some(download) = update_downloads(&app, |queue| queue.remove(&id)) {
        delete_part(&download).await;
    }
}

/// Deletes the download's partial file, if it has one.
async fn delete_part(download: &rinse::Download) {
    let part = rinse::part_path(&download.episode, &download.folder);

    match tokio::fs::remove_file(&part).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            eprintln!("deleting {} failed: {e}", part.display());
        }
        _ => {}
    }
}

/// Moves the failed download to the front of the waiting ones, to resume from its partial file.
#[tauri::command]
fn retry_download(app: tauri::AppHandle, id: String) {
    if update_downloads(&app, |queue| queue.retry(&id)) {
        app.state::<Downloads>().wake.notify_one();
    }
}

/// Moves every failed download to the front of the waiting ones, oldest failure first.
#[tauri::command]
fn retry_all_downloads(app: tauri::AppHandle) {
    if update_downloads(&app, |queue| queue.retry_all()) {
        app.state::<Downloads>().wake.notify_one();
    }
}

#[tauri::command]
fn move_download(app: tauri::AppHandle, id: String, index: usize) {
    update_downloads(&app, |queue| queue.move_to(&id, index));
}

/// Drops the running download; the worker then deletes its partial file and starts the next one.
#[tauri::command]
fn cancel_download(app: tauri::AppHandle) {
    update_downloads(&app, |queue| {
        if queue.cancel() {
            let _ = app.state::<Downloads>().cancel.send(());
        }
    });
}

/// Drops the episode from the downloaded record, leaving any file in the download folder as it is.
/// Saves once more itself, since `update_downloads` only logs a failed save and the page should report it.
#[tauri::command]
fn unmark_downloaded(app: tauri::AppHandle, id: String) -> Result<(), String> {
    update_downloads(&app, |queue| {
        queue.downloaded.retain(|d| *d != id);

        save_downloads(&app, queue)
    })
}

/// Empties the downloaded record, leaving the files in the download folder as they are.
#[tauri::command]
fn clear_downloaded(app: tauri::AppHandle) -> Result<(), String> {
    update_downloads(&app, |queue| {
        queue.downloaded.clear();

        save_downloads(&app, queue)
    })
}

/// Applies `change` to the download queue, saves it and sends it to the frontend.
fn update_downloads<T>(
    app: &tauri::AppHandle,
    change: impl FnOnce(&mut rinse::DownloadQueue) -> T,
) -> T {
    let downloads = app.state::<Downloads>();
    let mut queue = downloads.queue.lock().unwrap_or_else(|e| e.into_inner());
    let result = change(&mut queue);

    if let Err(e) = save_downloads(app, &queue) {
        eprintln!("saving the download queue failed: {e}");
    }

    if let Err(e) = app.emit("download-queue", &*queue) {
        eprintln!("download queue event failed: {e}");
    }

    result
}

/// Writes the whole queue, so a quit at any point keeps it as it was.
fn save_downloads(app: &tauri::AppHandle, queue: &rinse::DownloadQueue) -> Result<(), String> {
    let store = app.store("downloads.json").map_err(|e| e.to_string())?;

    store.set(
        "queue",
        serde_json::to_value(queue).map_err(|e| e.to_string())?,
    );

    store.save().map_err(|e| e.to_string())
}

/// The queue saved by the previous run, ready to start again; an unreadable one starts empty.
fn load_downloads(app: &tauri::AppHandle) -> rinse::DownloadQueue {
    let saved = app
        .store("downloads.json")
        .map_err(|e| e.to_string())
        .and_then(|store| {
            store
                .get("queue")
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| e.to_string())
        })
        .unwrap_or_else(|e| {
            eprintln!("loading the download queue failed: {e}");
            None
        })
        .unwrap_or_default();

    rinse::DownloadQueue::restore(saved)
}

/// Works through the download queue one episode at a time, for as long as the app runs.
async fn download_worker(
    app: tauri::AppHandle,
    mut cancelled: tokio::sync::mpsc::UnboundedReceiver<()>,
) {
    loop {
        // A cancel sent before this lock was for a download that had already ended, so it mustn't stop this one
        let Some(download) = update_downloads(&app, |queue| {
            while cancelled.try_recv().is_ok() {}

            queue.next()
        }) else {
            app.state::<Downloads>().wake.notified().await;
            continue;
        };

        let transfer = rinse::download(&download.episode, &download.folder, |percent| {
            update_downloads(&app, |queue| queue.percent = Some(percent));
        });

        let finished = tokio::select! {
            result = transfer => Some(result),
            Some(()) = cancelled.recv() => None,
        };

        // The cancel already dropped it from the queue; the transfer is dropped too, so its file is closed
        let Some(result) = finished else {
            delete_part(&download).await;
            continue;
        };

        update_downloads(&app, |queue| queue.finish(result.is_ok()));

        if let Err(e) = &result {
            eprintln!("downloading {} failed: {e}", download.episode.id);

            if let Err(e) = recheck_mp3(app.clone(), download.episode.id).await {
                eprintln!("rechecking the mp3 failed: {e}");
            }
        }
    }
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> Result<rinse::Settings, String> {
    load_settings(&app, serde_json::Map::new())
}

/// Saves only the fields in `patch`, so the frontend's copy can't overwrite subscriptions or seen ids.
#[tauri::command]
fn set_settings(
    app: tauri::AppHandle,
    patch: serde_json::Map<String, serde_json::Value>,
) -> Result<(), String> {
    let _lock = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let settings = load_settings(&app, patch)?;

    save_settings(&app, &settings)?;

    sync_tray(&app, settings.keep_running)
}

/// The Last.fm row, which a build without an API key leaves out.
#[derive(serde::Serialize)]
struct Lastfm {
    /// The connected account's name, if any.
    user: Option<String>,
}

#[tauri::command]
fn get_lastfm() -> Result<Option<Lastfm>, String> {
    if lastfm::credentials().is_none() {
        return Ok(None);
    }

    Ok(Some(Lastfm {
        user: load_lastfm_session()?.map(|s| s.name),
    }))
}

/// Opens Last.fm's approval page and, once the user approves, stores the session and returns the account's name.
/// Returns none if the connect is cancelled, which includes another connect starting.
#[tauri::command]
async fn connect_lastfm(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let (cancel, cancelled) = tokio::sync::oneshot::channel();

    // Dropping the previous attempt's sender cancels it; a finished attempt's sender is left behind, and firing it does nothing
    *LASTFM_CANCEL.lock().unwrap_or_else(|e| e.into_inner()) = Some(cancel);

    let connected = lastfm::connect(
        |url| {
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(|e| e.to_string())
        },
        cancelled,
    )
    .await?;
    let Some(session) = connected else {
        return Ok(None);
    };

    keychain::save(LASTFM_ACCOUNT, &session)?;

    // Only logged, since the user is connected by now
    if let Err(e) = drop_old_lastfm_session(&app) {
        eprintln!("removing the old Last.fm session from its store file failed: {e}");
    }

    Ok(Some(session.name))
}

/// Stops a pending `connect_lastfm`, if any.
#[tauri::command]
fn cancel_lastfm_connect() {
    if let Some(cancel) = LASTFM_CANCEL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        let _ = cancel.send(());
    }
}

#[tauri::command]
fn disconnect_lastfm(app: tauri::AppHandle) -> Result<(), String> {
    keychain::delete(LASTFM_ACCOUNT)?;

    drop_old_lastfm_session(&app)
}

/// The connected Bluesky account's handle, if any. The app password stays in the keychain.
#[tauri::command]
fn get_bluesky() -> Result<Option<String>, String> {
    Ok(keychain::load::<bluesky::Account>(BLUESKY_ACCOUNT)?.map(|a| a.handle))
}

/// Checks the details with Bluesky and, if they're right, stores them and returns the account's handle.
#[tauri::command]
async fn connect_bluesky(handle: String, password: String) -> Result<String, String> {
    let account = bluesky::connect(&handle, &password).await?;

    keychain::save(BLUESKY_ACCOUNT, &account)?;

    Ok(account.handle)
}

#[tauri::command]
fn disconnect_bluesky() -> Result<(), String> {
    keychain::delete(BLUESKY_ACCOUNT)
}

/// Shows `episode` as "Scrobbling now" while connected.
#[tauri::command]
async fn now_playing(app: tauri::AppHandle, episode: rinse::Episode) -> Result<(), String> {
    let Some(session) = load_lastfm_session()? else {
        return Ok(());
    };

    let result = lastfm::now_playing(&session, &lastfm::track(&episode)).await;

    lastfm_outcome(&app, "now playing", result)
}

/// Scrobbles `episode`, which started playing at `started` in Unix seconds, while connected. Like `now_playing`, a failed one isn't retried.
#[tauri::command]
async fn scrobble(
    app: tauri::AppHandle,
    episode: rinse::Episode,
    started: u64,
) -> Result<(), String> {
    let Some(session) = load_lastfm_session()? else {
        return Ok(());
    };

    let result = lastfm::scrobble(&session, &lastfm::track(&episode), started).await;

    lastfm_outcome(&app, "scrobble", result)
}

/// Loves `episode` on Last.fm and posts it to Bluesky with a card to `share_link`, each while connected. The frontend
/// builds the link, since its cache resolves a rebroadcast's original. Unloving has no Last.fm call, so it's never
/// sent, and posts nothing.
#[tauri::command]
async fn love(
    app: tauri::AppHandle,
    episode: rinse::Episode,
    share_link: String,
) -> Result<(), String> {
    let (lastfm, bluesky) = tokio::join!(
        love_on_lastfm(&app, &episode),
        post_to_bluesky(&app, &episode, &share_link)
    );

    lastfm.and(bluesky)
}

async fn love_on_lastfm(app: &tauri::AppHandle, episode: &rinse::Episode) -> Result<(), String> {
    let Some(session) = load_lastfm_session()? else {
        return Ok(());
    };

    let result = lastfm::love(&session, &lastfm::track(episode)).await;

    // The frontend shows the error in the banner, once per launch, since every later love fails the same way
    if result == Err(lastfm::Failure::ProRequired) && !LOVE_NEEDS_PRO.swap(true, Ordering::Relaxed)
    {
        return Err("Loving on Last.fm needs Last.fm Pro on the account that owns this build’s API key. The episode is still loved in the app.".into());
    }

    lastfm_outcome(app, "love", result)
}

/// Posts `episode` while connected. Like Last.fm, a rejected login drops the account and tells the Settings row, and
/// other failures are only logged and not retried.
async fn post_to_bluesky(
    app: &tauri::AppHandle,
    episode: &rinse::Episode,
    share_link: &str,
) -> Result<(), String> {
    let Some(account) = keychain::load::<bluesky::Account>(BLUESKY_ACCOUNT)? else {
        return Ok(());
    };

    // The card's picture is the episode's artwork, from the image cache. Without it the card is just text.
    let thumb = match (
        image_cache(app),
        episode.image.as_ref().or(episode.show_image.as_ref()),
    ) {
        (Ok(cache), Some(url)) => match url
            .parse::<reqwest::Url>()
            .ok()
            .and_then(|u| u.path_segments()?.next_back().map(str::to_owned))
        {
            Some(name) => rinse::cached_image(&name, &cache)
                .await
                .inspect_err(|e| eprintln!("Bluesky card image failed: {e}"))
                .ok(),
            None => None,
        },
        _ => None,
    };

    match bluesky::love(&account, episode, share_link, thumb).await {
        Ok(()) => Ok(()),
        Err(bluesky::Failure::InvalidLogin(_)) => {
            disconnect_bluesky()?;

            app.emit("bluesky-disconnected", ())
                .map_err(|e| e.to_string())
        }
        Err(bluesky::Failure::Other(e)) => {
            eprintln!("Bluesky post failed: {e}");

            Ok(())
        }
    }
}

/// The shows recommended for fans of `artist`, usually a show title, best first. None while disconnected or when the lookup fails.
#[tauri::command]
async fn get_recommended_shows(
    app: tauri::AppHandle,
    artist: String,
) -> Result<Vec<rinse::DirectoryShow>, String> {
    let Some(similar) = similar_artists(&app, &artist).await? else {
        return Ok(Vec::new());
    };

    let shows: Vec<rinse::DirectoryShow> = get_show_directory(app.clone())?.unwrap_or_default();
    let episodes = load_episodes(&app)?;

    Ok(lastfm::recommend(&artist, &similar, &shows, &episodes))
}

/// The artists Last.fm finds similar to `artist`, cached for 30 days, unknown artists included.
/// None while disconnected or when the lookup fails, which is only logged. After one needs Last.fm Pro, only the cache answers.
async fn similar_artists(
    app: &tauri::AppHandle,
    artist: &str,
) -> Result<Option<Vec<lastfm::Similar>>, String> {
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Cached {
        fetched_at: u64,
        artists: Vec<lastfm::Similar>,
    }

    if load_lastfm_session()?.is_none() {
        return Ok(None);
    }

    let store = app.store("similar.json").map_err(|e| e.to_string())?;
    let key = artist.to_lowercase();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let cached: Option<Cached> = store.get(&key).and_then(|v| serde_json::from_value(v).ok());

    if let Some(cached) = cached.filter(|c| now.saturating_sub(c.fetched_at) < 30 * 24 * 60 * 60) {
        return Ok(Some(cached.artists));
    }

    if SIMILAR_NEEDS_PRO.load(Ordering::Relaxed) {
        return Ok(None);
    }

    let artists = match lastfm::similar(artist).await {
        Ok(artists) => artists,
        Err(e) => {
            if e == lastfm::Failure::ProRequired {
                SIMILAR_NEEDS_PRO.store(true, Ordering::Relaxed);
            }

            eprintln!("Last.fm similar artists for {artist} failed: {e:?}");

            return Ok(None);
        }
    };
    let cached = Cached {
        fetched_at: now,
        artists,
    };

    store.set(
        key,
        serde_json::to_value(&cached).map_err(|e| e.to_string())?,
    );
    store.save().map_err(|e| e.to_string())?;

    Ok(Some(cached.artists))
}

/// Drops a session Last.fm rejects and tells the Settings row. Other failures are only logged, so being offline doesn't show an error.
fn lastfm_outcome(
    app: &tauri::AppHandle,
    what: &str,
    result: Result<(), lastfm::Failure>,
) -> Result<(), String> {
    match result {
        Ok(()) => Ok(()),
        Err(lastfm::Failure::InvalidSession) => {
            disconnect_lastfm(app.clone())?;

            app.emit("lastfm-disconnected", ())
                .map_err(|e| e.to_string())
        }
        Err(e) => {
            eprintln!("Last.fm {what} failed: {e:?}");

            Ok(())
        }
    }
}

/// The Last.fm session's keychain entry.
const LASTFM_ACCOUNT: &str = "lastfm";

/// The Bluesky account's keychain entry, with its app password.
const BLUESKY_ACCOUNT: &str = "bluesky";

/// The connected Last.fm session, kept in the keychain so its key never reaches the webview.
fn load_lastfm_session() -> Result<Option<lastfm::Session>, String> {
    keychain::load(LASTFM_ACCOUNT)
}

/// Moves the Last.fm session that older versions kept in a store file into the keychain. If the keychain write fails,
/// the session stays in the file and the move is tried again on the next launch, so the user isn't disconnected.
fn move_lastfm_session(app: &tauri::AppHandle) -> Result<(), String> {
    let Some(old) = app
        .store("lastfm.json")
        .map_err(|e| e.to_string())?
        .get("session")
    else {
        return Ok(());
    };
    let session: lastfm::Session = serde_json::from_value(old).map_err(|e| e.to_string())?;

    keychain::save(LASTFM_ACCOUNT, &session)?;

    drop_old_lastfm_session(app)
}

/// Removes an older version's session from the store file, so a later move can't bring it back over a newer one.
fn drop_old_lastfm_session(app: &tauri::AppHandle) -> Result<(), String> {
    let store = app.store("lastfm.json").map_err(|e| e.to_string())?;

    if store.delete("session") {
        store.save().map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn migrate_store_files(app: &tauri::AppHandle) {
    match app.path().app_data_dir() {
        Ok(data) => rinse::migrate_store_files(&data),
        Err(e) => eprintln!("finding the data folder to migrate failed: {e}"),
    }
}

/// Gives downloads in the download folder that still have the old name their episode's new one, if there's a folder.
fn rename_old_downloads(app: &tauri::AppHandle, downloaded: &[String]) {
    let settings = match load_settings(app, serde_json::Map::new()) {
        Ok(settings) => settings,
        Err(e) => return eprintln!("loading the settings to rename old downloads failed: {e}"),
    };

    let Some(folder) = settings.folder() else {
        return;
    };

    match load_episodes(app) {
        Ok(cache) => rinse::rename_old_downloads(folder, &cache, downloaded),
        Err(e) => eprintln!("loading the episodes to rename old downloads failed: {e}"),
    }
}

fn image_cache(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|dir| rinse::image_cache_dir(&dir))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_image_cache_size(app: tauri::AppHandle) -> Result<u64, String> {
    Ok(rinse::image_cache_size(&image_cache(&app)?))
}

#[tauri::command]
fn clear_image_cache(app: tauri::AppHandle) -> Result<(), String> {
    rinse::clear_image_cache(&image_cache(&app)?)
}

/// The custom themes, read at launch and whenever Settings opens.
#[tauri::command]
fn get_custom_themes(app: tauri::AppHandle) -> Result<rinse::CustomThemes, String> {
    rinse::read_custom_themes(&app.path().app_config_dir().map_err(|e| e.to_string())?)
}

/// The page loads a picked custom theme's stylesheet through the asset protocol, so the whole themes folder is
/// readable, fonts and images included. Granted at setup, since app.html links the stylesheet before the app starts.
fn allow_custom_themes(app: &tauri::AppHandle) -> Result<(), String> {
    let config = app.path().app_config_dir().map_err(|e| e.to_string())?;

    app.asset_protocol_scope()
        .allow_directory(rinse::themes_dir(&config), true)
        .map_err(|e| e.to_string())
}

/// The custom themes folder. Created if needed, so Settings can reveal it.
#[tauri::command]
fn get_themes_dir(app: tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = rinse::themes_dir(&app.path().app_config_dir().map_err(|e| e.to_string())?);

    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    Ok(dir)
}

/// Adds the menu bar or tray icon, whose presence makes closing the window hide it, or removes it again.
fn sync_tray(app: &tauri::AppHandle, enable: bool) -> Result<(), String> {
    if !enable {
        app.remove_tray_by_id("main");
        *TOGGLE_ITEM.lock().unwrap_or_else(|e| e.into_inner()) = None;

        return Ok(());
    }

    if app.tray_by_id("main").is_some() {
        return Ok(());
    }

    let toggle = MenuItem::with_id(
        app,
        "toggle",
        toggle_label(PLAYING.load(Ordering::Relaxed)),
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let menu = MenuBuilder::new(app)
        .item(&toggle)
        .separator()
        .text("show", "Show Window")
        .text("settings", "Settings")
        .text("quit", "Quit")
        .build()
        .map_err(|e| e.to_string())?;

    // macOS tints the black M8 to suit the menu bar, which Windows and Linux can't, so they get the app icon
    let icon = if cfg!(target_os = "macos") {
        tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))
            .map_err(|e| e.to_string())?
    } else {
        app.default_window_icon().ok_or("no app icon")?.clone()
    };

    // macOS opens the menu on left-click, Windows and Linux show the window and keep the menu on right-click
    TrayIconBuilder::with_id("main")
        .icon_templated(icon)
        .tooltip("Rinse M8")
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => {
                if let Err(e) = app.emit("toggle-playback", ()) {
                    eprintln!("toggling playback failed: {e}");
                }
            }
            "show" => show_window(app),
            "settings" => {
                show_window(app);

                if let Err(e) = app.emit("open-settings", ()) {
                    eprintln!("opening the settings failed: {e}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if !cfg!(target_os = "macos") {
                    show_window(tray.app_handle());
                }
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;

    *TOGGLE_ITEM.lock().unwrap_or_else(|e| e.into_inner()) = Some(toggle);

    Ok(())
}

/// The text-style variation selector keeps macOS from drawing the symbols as emoji.
fn toggle_label(playing: bool) -> &'static str {
    if playing {
        "\u{23F8}\u{FE0E} Pause"
    } else {
        "\u{25B6}\u{FE0E} Play"
    }
}

/// Relabels the tray's play/pause item as playback starts and stops.
#[tauri::command]
fn set_tray_playing(playing: bool) -> Result<(), String> {
    PLAYING.store(playing, Ordering::Relaxed);

    if let Some(item) = &*TOGGLE_ITEM.lock().unwrap_or_else(|e| e.into_inner()) {
        item.set_text(toggle_label(playing))
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// The show slug and episode id of a share link, `m8://shows/<showSlug>/<episodeId>` (or the older `rinse-m8://`), both URL-decoded. The slug
/// ends up in a Rinse API URL, so it must be a plain slug: lowercase letters and digits in any script, `-` and `.`, but
/// not `.` or `..` alone. The id is only compared with episode ids, so it just mustn't be empty.
fn share_link(url: &tauri::Url) -> Option<(String, String)> {
    if url.host_str() != Some("shows") {
        return None;
    }

    let mut segments = url.path_segments()?;
    let mut decoded = || {
        percent_encoding::percent_decode_str(segments.next()?)
            .decode_utf8()
            .ok()
            .map(|s| s.into_owned())
    };
    let slug = decoded()?;
    let id = decoded()?;

    let plain = !matches!(&*slug, "" | "." | "..")
        && slug
            .chars()
            .all(|c| (c.is_alphanumeric() && !c.is_uppercase()) || c == '-' || c == '.');

    (plain && !id.is_empty() && segments.next().is_none()).then_some((slug, id))
}

/// The time a share link starts at, `?t=<seconds>`, when it's a whole number of seconds.
fn share_time(url: &tauri::Url) -> Option<u64> {
    url.query_pairs()
        .find(|(key, _)| key == "t")
        .and_then(|(_, value)| value.parse().ok())
}

/// Keeps the first valid share link for the frontend to take, and tells it one is waiting. Other links do nothing.
fn open_share_link(app: &tauri::AppHandle, urls: &[tauri::Url]) {
    let Some(((slug, id), time)) = urls
        .iter()
        .find_map(|url| Some((share_link(url)?, share_time(url))))
    else {
        return;
    };

    *OPENED_LINK.lock().unwrap() = Some((slug, id, time));
    show_window(app);

    if let Err(e) = app.emit("open-link", ()) {
        eprintln!("playing the linked episode failed: {e}");
    }
}

/// Hands the frontend the show slug, episode id and time of the last opened share link, once.
#[tauri::command]
fn take_opened_link() -> Option<(String, String, Option<u64>)> {
    OPENED_LINK.lock().unwrap().take()
}

/// Brings the hidden or minimised window back to the front.
fn show_window(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    // Only a hidden window took the Dock icon along, and a needless show makes macOS ignore a hide in the next second
    #[cfg(target_os = "macos")]
    if !window.is_visible().unwrap_or(false) {
        if let Err(e) = app.set_dock_visibility(true) {
            eprintln!("showing the Dock icon failed: {e}");
        }
    }

    if let Err(e) = window
        .unminimize()
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus())
    {
        eprintln!("showing the window failed: {e}");
    }
}

/// Follows the show, fetching it first so its already available episodes are marked as seen
/// and pushed to the subscribed table.
#[tauri::command]
async fn subscribe(
    app: tauri::AppHandle,
    slug: String,
    title: String,
) -> Result<rinse::Settings, String> {
    let episodes = rinse::fetch_show(&slug).await?.episodes;
    let cache = merge(&app, episodes.clone())?;
    let settings = update_settings(&app, |s| s.subscribe(&slug, &title, &episodes))?;

    app.emit("episodes-updated", cache)
        .map_err(|e| e.to_string())?;

    Ok(settings)
}

#[tauri::command]
fn unsubscribe(app: tauri::AppHandle, slug: String) -> Result<rinse::Settings, String> {
    update_settings(&app, |s| s.unsubscribe(&slug))
}

/// Enables or disables auto-download for the show. Episodes already seen stay seen, so only later ones download.
#[tauri::command]
fn set_auto_download(
    app: tauri::AppHandle,
    slug: String,
    enabled: bool,
) -> Result<rinse::Settings, String> {
    update_settings(&app, |s| {
        if enabled {
            s.auto_download_shows.insert(slug);
        } else {
            s.auto_download_shows.remove(&slug);
        }
    })
}

/// Writes the ticked sections to an export file at `path`.
#[tauri::command]
fn export_file(
    app: tauri::AppHandle,
    path: PathBuf,
    sections: rinse::Sections,
) -> Result<(), String> {
    let settings = load_settings(&app, serde_json::Map::new())?;

    std::fs::write(path, rinse::export(&settings, sections)?).map_err(|e| e.to_string())
}

/// The export file at `path`, for the Import dialog to list its sections.
#[tauri::command]
fn read_export(path: PathBuf) -> Result<rinse::Export, String> {
    rinse::parse_export(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
}

/// Merges an export file's favourites into the episode cache and returns the whole cache. The loves are the views'.
#[tauri::command]
fn import_favourites(
    app: tauri::AppHandle,
    episodes: Vec<rinse::Episode>,
) -> Result<Vec<rinse::Episode>, String> {
    merge(&app, episodes)
}

/// Flags an export file's shows for auto-download, then subscribes to the ones that aren't subscribed yet, one at a
/// time, stopping at the first that fails. The ones before it stay subscribed, so importing again picks up where it
/// stopped.
#[tauri::command]
async fn import_subscriptions(
    app: tauri::AppHandle,
    subscriptions: Vec<rinse::ExportedSubscription>,
) -> Result<rinse::Settings, String> {
    let mut pending = Vec::new();
    let mut settings = update_settings(&app, |s| {
        pending = s.import_subscriptions(subscriptions);
    })?;

    for show in pending {
        settings = subscribe(app.clone(), show.slug, show.title.clone())
            .await
            .map_err(|e| format!("importing {} failed: {e}", show.title))?;
    }

    Ok(settings)
}

/// The stored settings with `patch`'s fields on top. A malformed field fails here, before anything is saved.
fn load_settings(
    app: &tauri::AppHandle,
    patch: serde_json::Map<String, serde_json::Value>,
) -> Result<rinse::Settings, String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    let mut fields: serde_json::Map<_, _> = store.entries().into_iter().collect();

    // Before the patch, so choosing a folder can't turn an old ticked box without one into downloads
    rinse::migrate(&mut fields);
    fields.extend(patch);

    let mut settings: rinse::Settings =
        serde_json::from_value(fields.into()).map_err(|e| e.to_string())?;

    settings.default_folder = default_folder(app);

    Ok(settings)
}

/// `Rinse M8` in the OS music folder, or None where there's no music folder, e.g. on Linux without XDG user dirs.
fn default_folder(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .audio_dir()
        .ok()
        .map(|music| music.join("Rinse M8"))
}

/// The folder downloads go to when none is chosen, for Settings to show.
#[tauri::command]
fn get_default_folder(app: tauri::AppHandle) -> Option<PathBuf> {
    default_folder(&app)
}

/// Writes one store key per settings field.
fn save_settings(app: &tauri::AppHandle, settings: &rinse::Settings) -> Result<(), String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;

    if let serde_json::Value::Object(fields) =
        serde_json::to_value(settings).map_err(|e| e.to_string())?
    {
        for (key, value) in fields {
            store.set(key, value);
        }
    }

    store.save().map_err(|e| e.to_string())
}

/// Applies `change` to the stored settings, saves them and returns the result.
fn update_settings(
    app: &tauri::AppHandle,
    change: impl FnOnce(&mut rinse::Settings),
) -> Result<rinse::Settings, String> {
    let _lock = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load_settings(app, serde_json::Map::new())?;

    change(&mut settings);
    save_settings(app, &settings)?;

    Ok(settings)
}

/// Updates the episodes at startup and then on the first full hour the stored interval has passed since the last update,
/// for as long as the app runs. The interval is read every hour, so a change applies from the next full hour.
async fn poll(app: tauri::AppHandle) {
    let mut last = chrono::Utc::now().timestamp();

    loop {
        if let Err(e) = update_episodes(&app).await {
            eprintln!("episode update failed: {e}");
        }

        loop {
            // Local, so a half-hour time zone also updates on its full hours.
            // ponytail: the sleep doesn't count time the computer is asleep, so after a wake an update can land off the hour
            let now = chrono::Local::now();
            let into_hour = u64::from(now.minute() * 60 + now.second());

            tokio::time::sleep(Duration::from_secs(60 * 60 - into_hour)).await;

            let now = chrono::Utc::now().timestamp();
            let interval = load_settings(&app, serde_json::Map::new())
                .map_or(rinse::Settings::default().update_interval, |s| {
                    s.update_interval
                });

            if rinse::update_due(last, now, interval) {
                last = now;
                break;
            }
        }
    }
}

/// Fetches the schedule and every subscribed show, checks the mp3s that are due, pushes the whole cache to the views,
/// notifies once per new available episode and queues those for download when auto-download is on and a folder is set.
async fn update_episodes(app: &tauri::AppHandle) -> Result<(), String> {
    let subscriptions = load_settings(app, serde_json::Map::new())?.subscriptions;
    let schedule = rinse::fetch_schedule().await.unwrap_or_else(|e| {
        eprintln!("schedule fetch failed: {e}");
        Vec::new()
    });
    let mut fetched = Vec::new();

    for subscription in &subscriptions {
        match rinse::fetch_show(&subscription.slug).await {
            Ok(show) => fetched.extend(show.episodes),
            Err(e) => eprintln!("fetching {} failed: {e}", subscription.slug),
        }
    }

    let today = chrono::Utc::now()
        .with_timezone(&chrono_tz::Europe::London)
        .date_naive();
    let due = merge(app, schedule.into_iter().chain(fetched.clone()).collect())?
        .into_iter()
        .filter(|e| e.check_due(today))
        .collect();
    let cache = check_mp3s(app, due).await?;

    // Only the show fetches look for new episodes, since the schedule repeats some of them. Taken from the cache for
    // their check results, so a missing episode stays unseen and notifies once Rinse fixes it.
    let ids: BTreeSet<_> = fetched.into_iter().map(|e| e.id).collect();
    let fetched: Vec<_> = cache
        .iter()
        .filter(|e| ids.contains(&e.id))
        .cloned()
        .collect();
    let mut unseen = Vec::new();

    // Seen is saved before notifying, so a crash can drop a notification but never repeat one.
    let settings = update_settings(app, |settings| {
        unseen = rinse::new_episodes(&settings.subscriptions, &settings.seen, fetched);
        settings.seen.extend(unseen.iter().map(|e| e.id.clone()));
    })?;

    // ponytail: the startup update can emit before the webview listens, which then fetches the schedule itself
    app.emit("episodes-updated", cache)
        .map_err(|e| e.to_string())?;

    if unseen.is_empty() {
        return Ok(());
    }

    for episode in &unseen {
        let title = format!(
            "New: {} – {}",
            episode.show_title,
            episode.date.replace('-', "/")
        );

        let show = rinse::Subscription {
            slug: episode.show_slug.clone(),
            title: episode.show_title.clone(),
        };

        // The show rides along so a click can open it, the episode so its Download button can queue it
        let mut notification = app
            .notification()
            .builder()
            .title(title)
            .extra("show", show);

        // An auto-download already queues the episode, so the button would have nothing left to do
        if settings.folder().is_some() && !settings.auto_downloads_show(&episode.show_slug) {
            notification = notification
                .action_type_id("new-episode")
                .extra("episode", episode);
        }

        if let Err(e) = notification.show() {
            eprintln!("notification failed: {e}");
        }
    }

    // ponytail: queued auto-downloads survive restarts, but a failed one isn't retried, since the episode is already seen
    for episode in unseen {
        if settings.auto_downloads_show(&episode.show_slug) {
            if let Err(e) = download(app.clone(), episode) {
                eprintln!("queueing an auto-download failed: {e}");
            }
        }
    }

    Ok(())
}

/// The cached show directory, or none until the first refresh finishes.
#[tauri::command]
fn get_show_directory(app: tauri::AppHandle) -> Result<Option<Vec<rinse::DirectoryShow>>, String> {
    let store = app.store("directory.json").map_err(|e| e.to_string())?;

    store
        .get("shows")
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| e.to_string())
}

/// Refreshes the show directory when it's missing or more than a week old, checking at startup and then hourly,
/// so a failed refresh keeps the old directory and is retried an hour later.
async fn poll_show_directory(app: tauri::AppHandle) {
    let mut interval = tokio::time::interval(Duration::from_secs(60 * 60));

    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        interval.tick().await;

        if let Err(e) = refresh_stale_show_directory(&app).await {
            eprintln!("show directory refresh failed: {e}");
        }
    }
}

async fn refresh_stale_show_directory(app: &tauri::AppHandle) -> Result<(), String> {
    let store = app.store("directory.json").map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let fetched_at = store.get("fetchedAt").and_then(|v| v.as_u64());

    if store.has("shows") && fetched_at.is_some_and(|t| now.saturating_sub(t) < 7 * 24 * 60 * 60) {
        return Ok(());
    }

    let shows = rinse::fetch_show_directory().await?;

    store.set(
        "shows",
        serde_json::to_value(&shows).map_err(|e| e.to_string())?,
    );
    store.set("fetchedAt", now);
    store.save().map_err(|e| e.to_string())?;

    app.emit("show-directory", shows).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    // Ahead of the other plugins, as its docs require. A second launch exits and hands its link to this instance's deep-link handler
    #[cfg(any(windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        show_window(app);
    }));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_deep_link::init())
        .register_asynchronous_uri_scheme_protocol("image", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let name = request.uri().path().trim_start_matches('/').to_owned();
            let style = rinse::ImageStyle::from_query(request.uri().query());

            tauri::async_runtime::spawn(async move {
                let image = match image_cache(&app) {
                    Ok(dir) => rinse::styled_image(&name, style, &dir).await,
                    Err(e) => Err(e),
                };

                responder.respond(image.map_or_else(
                    |e| {
                        eprintln!("image {name} failed: {e}");

                        let mut response = tauri::http::Response::new(Vec::new());
                        *response.status_mut() = tauri::http::StatusCode::BAD_GATEWAY;
                        response
                    },
                    tauri::http::Response::new,
                ));
            });
        })
        .setup(|app| {
            // Before any store loads, so installs from before the identifier change keep their data
            migrate_store_files(app.handle());

            // After the store files are migrated, since an older identifier's lastfm.json may hold the session
            if let Err(e) = move_lastfm_session(app.handle()) {
                eprintln!("moving the Last.fm session into the keychain failed: {e}");
            }

            let queue = load_downloads(app.handle());

            rename_old_downloads(app.handle(), &queue.downloaded);

            if let Err(e) = allow_custom_themes(app.handle()) {
                eprintln!("allowing the custom themes folder failed: {e}");
            }

            let (cancel, cancelled) = tokio::sync::mpsc::unbounded_channel();

            app.manage(Downloads {
                queue: Mutex::new(queue),
                wake: tokio::sync::Notify::new(),
                cancel,
            });

            // The id matches the title, since macOS reports a button by its title
            app.notification()
                .register_action_types(vec![ActionType::builder("new-episode")
                    .actions(vec![Action::builder("Download", "Download").build()])
                    .build()])?;

            // Registered before polling starts, since notifications shown without a handler report no click
            let handle = app.handle().clone();
            app.notification().on_action(move |action| {
                if action.action_id() == "Download" {
                    download_notified(&handle, action);
                    return;
                }

                if action.action_id() != "tap" {
                    return;
                }

                show_window(&handle);

                if let Some(show) = action.notification().and_then(|n| n.extra().get("show")) {
                    if let Err(e) = handle.emit("open-show", show) {
                        eprintln!("opening the notified show failed: {e}");
                    }
                }
            })?;

            // A link that launched the app comes from get_current on Windows and Linux, and as an event on macOS
            let handle = app.handle().clone();
            app.deep_link()
                .on_open_url(move |event| open_share_link(&handle, &event.urls()));

            // Installers register the scheme, but dev builds and AppImages aren't installed
            #[cfg(any(windows, target_os = "linux"))]
            if let Err(e) = app.deep_link().register_all() {
                eprintln!("registering the link scheme failed: {e}");
            }

            if let Ok(Some(urls)) = app.deep_link().get_current() {
                open_share_link(app.handle(), &urls);
            }

            if let Ok(root) = app.path().app_cache_dir() {
                tauri::async_runtime::spawn_blocking(move || {
                    rinse::remove_stale_image_caches(&root)
                });
            }

            tauri::async_runtime::spawn(poll(app.handle().clone()));
            tauri::async_runtime::spawn(poll_show_directory(app.handle().clone()));
            tauri::async_runtime::spawn(download_worker(app.handle().clone(), cancelled));

            if let Err(e) = load_settings(app.handle(), serde_json::Map::new())
                .and_then(|settings| sync_tray(app.handle(), settings.keep_running))
            {
                eprintln!("adding the menu bar icon failed: {e}");
            }

            Ok(())
        })
        // While the icon is there, closing only hides the window, so the poller and downloads carry on
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.app_handle().tray_by_id("main").is_some() {
                    api.prevent_close();

                    if let Err(e) = window.hide() {
                        eprintln!("hiding the window failed: {e}");
                    }

                    // Without the Dock icon the app lives only in the menu bar, and drops out of Cmd+Tab too
                    #[cfg(target_os = "macos")]
                    if let Err(e) = window.app_handle().set_dock_visibility(false) {
                        eprintln!("hiding the Dock icon failed: {e}");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_episodes,
            refresh_show,
            get_show_record,
            get_last_aired,
            download,
            get_download_queue,
            get_previous_downloads,
            get_downloaded_files,
            local_file,
            remove_download,
            retry_download,
            retry_all_downloads,
            move_download,
            cancel_download,
            unmark_downloaded,
            clear_downloaded,
            recheck_mp3,
            get_settings,
            get_default_folder,
            set_settings,
            get_lastfm,
            connect_lastfm,
            cancel_lastfm_connect,
            disconnect_lastfm,
            get_bluesky,
            connect_bluesky,
            disconnect_bluesky,
            now_playing,
            scrobble,
            love,
            get_image_cache_size,
            get_custom_themes,
            get_themes_dir,
            clear_image_cache,
            set_tray_playing,
            subscribe,
            unsubscribe,
            set_auto_download,
            export_file,
            read_export,
            import_favourites,
            import_subscriptions,
            get_show_directory,
            get_recommended_shows,
            take_opened_link
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            // Clicking the Dock icon brings a hidden window back
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_window(_app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(link: &str) -> Option<(String, String)> {
        share_link(&tauri::Url::parse(link).unwrap())
    }

    fn slug(link_: &str) -> Option<String> {
        link(link_).map(|(slug, _)| slug)
    }

    #[test]
    fn a_share_link_names_its_show_and_episode() {
        for scheme in ["m8", "rinse-m8"] {
            assert_eq!(
                link(&format!("{scheme}://shows/hessle-audio/123")),
                Some(("hessle-audio".into(), "123".into()))
            );
        }
    }

    // As the share page forwards shareLink from episodes.ts, with the episode id URL-encoded
    #[test]
    fn a_share_link_decodes_its_episode_id() {
        assert_eq!(
            link("rinse-m8://shows/hessle-audio/a%20b%2Fc")
                .map(|(_, id)| id)
                .as_deref(),
            Some("a b/c")
        );
    }

    #[test]
    fn a_share_link_without_an_episode_id_names_nothing() {
        assert_eq!(link("rinse-m8://shows/hessle-audio/"), None);
        assert_eq!(link("rinse-m8://shows/hessle-audio"), None);
    }

    // Real slugs from Rinse, URL-encoded as shareLink in episodes.ts encodes them before the share page forwards them
    #[test]
    fn a_share_link_names_a_show_with_accents_dots_or_another_script() {
        assert_eq!(
            slug("rinse-m8://shows/chlo%C3%A9-caillet/1").as_deref(),
            Some("chloé-caillet")
        );
        assert_eq!(
            slug("rinse-m8://shows/lysiane-n./1").as_deref(),
            Some("lysiane-n.")
        );
        assert_eq!(
            slug("rinse-m8://shows/%DA%AD%D9%84%D9%8A%D8%AB%D8%B1-glitter-%D9%A5%D9%A5/1")
                .as_deref(),
            Some("ڭليثر-glitter-٥٥")
        );
    }

    // As the share page forwards shareLink from episodes.ts, with the episode id URL-encoded
    #[test]
    fn a_copied_share_link_names_its_show() {
        assert_eq!(
            slug("rinse-m8://shows/hessle-audio/a%20b%2Fc").as_deref(),
            Some("hessle-audio")
        );
    }

    #[test]
    fn a_share_link_with_another_host_or_no_slug_names_no_show() {
        assert_eq!(slug("rinse-m8://episodes/hessle-audio/123"), None);
        assert_eq!(slug("rinse-m8://shows/"), None);
        assert_eq!(slug("rinse-m8://shows//123"), None);
        assert_eq!(slug("rinse-m8://shows"), None);
    }

    #[test]
    fn a_dot_dot_segment_resolves_before_it_reaches_the_slug() {
        assert_eq!(slug("rinse-m8://shows/../x/1").as_deref(), Some("x"));
        assert_eq!(slug("rinse-m8://shows/%2E%2E/x/1").as_deref(), Some("x"));
    }

    fn time(link: &str) -> Option<u64> {
        share_time(&tauri::Url::parse(link).unwrap())
    }

    #[test]
    fn a_share_link_with_a_whole_number_of_seconds_names_its_time() {
        assert_eq!(time("m8://shows/hessle-audio/123?t=90"), Some(90));
    }

    #[test]
    fn a_share_link_without_a_whole_number_of_seconds_names_no_time() {
        assert_eq!(time("m8://shows/hessle-audio/123?t=abc"), None);
        assert_eq!(time("m8://shows/hessle-audio/123?t=-1"), None);
        assert_eq!(time("m8://shows/hessle-audio/123"), None);
    }

    #[test]
    fn a_share_link_with_a_time_names_its_show_and_episode() {
        assert_eq!(
            link("m8://shows/hessle-audio/123?t=90"),
            Some(("hessle-audio".into(), "123".into()))
        );
    }

    #[test]
    fn a_share_link_with_a_path_in_its_slug_names_no_show() {
        assert_eq!(slug("rinse-m8://shows/a%2Fb/1"), None);
        assert_eq!(slug("rinse-m8://shows/%2E%2E/1"), None);
        assert_eq!(slug("rinse-m8://shows/a/b/1"), None);
        assert_eq!(slug("rinse-m8://shows/Hessle/1"), None);
        assert_eq!(slug("rinse-m8://shows/a%3Fb/1"), None);
        assert_eq!(slug("rinse-m8://shows/%C3/1"), None);
    }
}
