//! A Bluesky account, signed in with an app password. Only accounts on `bsky.social` are supported.

use crate::rinse::{Episode, HTTP};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A connected account. The app password is kept rather than tokens, so the connection never runs out.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub handle: String,
    pub password: String,
}

/// A signed-in session: the account's repo and the token that writes to it.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub did: String,
    pub handle: String,
    pub access_jwt: String,
}

/// Why a call failed.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Bluesky rejects the login, for example because the app password was revoked.
    InvalidLogin(String),
    Other(String),
}

/// The session in a `com.atproto.server.createSession` reply, or the error's message.
pub fn parse_session(reply: &str) -> Result<Session, String> {
    // Error first, like Last.fm's replies, so an error reply can't match the session
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Reply {
        Error { message: String },
        Session(Session),
    }

    match serde_json::from_str(reply) {
        Ok(Reply::Session(session)) => Ok(session),
        Ok(Reply::Error { message }) => Err(message),
        Err(e) => Err(e.to_string()),
    }
}

async fn create_session(identifier: &str, password: &str) -> Result<Session, Failure> {
    let response = HTTP
        .post("https://bsky.social/xrpc/com.atproto.server.createSession")
        .json(&json!({ "identifier": identifier, "password": password }))
        .send()
        .await
        .map_err(|e| Failure::Other(e.to_string()))?;
    let status = response.status();
    let reply = response
        .text()
        .await
        .map_err(|e| Failure::Other(e.to_string()))?;

    parse_session(&reply).map_err(|message| {
        if status == StatusCode::UNAUTHORIZED {
            Failure::InvalidLogin(message)
        } else {
            Failure::Other(message)
        }
    })
}

/// Signs in to check `handle` and `password`, and returns the account under the handle Bluesky knows it by.
pub async fn connect(handle: &str, password: &str) -> Result<Account, String> {
    // Users often paste the handle as shown in the app, with its @
    let identifier = handle.trim().trim_start_matches('@');
    let session = create_session(identifier, password)
        .await
        .map_err(|(Failure::InvalidLogin(e) | Failure::Other(e))| e)?;

    Ok(Account {
        handle: session.handle,
        password: password.to_owned(),
    })
}

/// The `app.bsky.feed.post` record for loving `episode`: a heart, its track title as on Last.fm, and its station as a
/// tag, with a link card to `share_link`. A card rather than a link in the text, so the only facet is the tag's.
pub fn post(episode: &Episode, share_link: &str, created_at: &str) -> Value {
    let title = crate::lastfm::track(episode).track;
    let tag: String = episode.station.split_whitespace().collect();
    let mut text = format!("♥ {title}");
    let mut record = json!({
        "$type": "app.bsky.feed.post",
        "createdAt": created_at,
        "embed": {
            "$type": "app.bsky.embed.external",
            "external": { "uri": share_link, "title": title, "description": "" },
        },
    });

    // Bluesky only links a hashtag through a facet, whose range counts UTF-8 bytes. The tag is last, so it runs to the end
    if !tag.is_empty() {
        let start = text.len() + 1;

        text = format!("{text} #{tag}");
        record["facets"] = json!([{
            "index": { "byteStart": start, "byteEnd": text.len() },
            "features": [{ "$type": "app.bsky.richtext.facet#tag", "tag": tag }],
        }]);
    }

    record["text"] = text.into();

    record
}

/// The most a blob may weigh for a card's thumbnail, which Bluesky caps at 1 MB.
const THUMB_MAX_BYTES: usize = 1_000_000;

/// Uploads `image` as a card thumbnail and returns its blob reference, or `None` when it's too big, isn't an image
/// or fails to upload: a card without a picture beats no post.
async fn upload_thumb(session: &Session, image: Vec<u8>) -> Option<Value> {
    let mime = image::guess_format(&image).ok()?.to_mime_type();

    if image.len() > THUMB_MAX_BYTES {
        return None;
    }

    let reply: Value = HTTP
        .post("https://bsky.social/xrpc/com.atproto.repo.uploadBlob")
        .bearer_auth(&session.access_jwt)
        .header("Content-Type", mime)
        .body(image)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .inspect_err(|e| eprintln!("Bluesky thumbnail upload failed: {e}"))
        .ok()?
        .json()
        .await
        .ok()?;

    reply.get("blob").cloned()
}

/// Posts `episode` to the account, with a card to `share_link` and, when given, `thumb`'s image on it. Signs in on every
/// love, since the app password is all that's kept.
pub async fn love(
    account: &Account,
    episode: &Episode,
    share_link: &str,
    thumb: Option<Vec<u8>>,
) -> Result<(), Failure> {
    let session = create_session(&account.handle, &account.password).await?;
    let created_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut record = post(episode, share_link, &created_at);

    if let Some(image) = thumb {
        if let Some(blob) = upload_thumb(&session, image).await {
            record["embed"]["external"]["thumb"] = blob;
        }
    }

    HTTP.post("https://bsky.social/xrpc/com.atproto.repo.createRecord")
        .bearer_auth(&session.access_jwt)
        .json(&json!({
            "repo": session.did,
            "collection": "app.bsky.feed.post",
            "record": record,
        }))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| Failure::Other(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_created_session_gives_the_handle() {
        let reply = r#"{"did":"did:plc:abc","handle":"hutch.bsky.social","accessJwt":"a","refreshJwt":"r","active":true}"#;

        assert_eq!(
            parse_session(reply).map(|s| s.handle),
            Ok("hutch.bsky.social".to_owned())
        );
    }

    #[test]
    fn wrong_details_give_the_error_message() {
        let reply =
            r#"{"error":"AuthenticationRequired","message":"Invalid identifier or password"}"#;

        assert_eq!(
            parse_session(reply).map(|s| s.handle),
            Err("Invalid identifier or password".to_owned())
        );
    }

    fn episode() -> Episode {
        Episode {
            id: "2319563".into(),
            slug: Some("hodge-30-10-2026-2200".into()),
            title: "Ignored".into(),
            show_id: "1".into(),
            show_slug: "hodge".into(),
            show_title: "Hodge".into(),
            display_title: Some("w/  Batu".into()),
            station: "Rinse FM".into(),
            date: "2026-10-30".into(),
            time: "22:00".into(),
            length: 120,
            rebroadcast: false,
            genres: Vec::new(),
            mp3: None,
            scheduled: true,
            mp3_found: None,
            image: None,
            show_image: None,
        }
    }

    const SHARE_LINK: &str = "https://rinse-m8.idleberg.com/733d686f646765";

    #[test]
    fn a_post_has_a_heart_the_track_title_and_a_station_tag_with_a_card_to_the_share_link() {
        let record = post(&episode(), SHARE_LINK, "2026-12-13T10:00:00.000Z");
        let text = record["text"].as_str().unwrap();
        let facet = &record["facets"][0];
        let start = facet["index"]["byteStart"].as_u64().unwrap() as usize;
        let end = facet["index"]["byteEnd"].as_u64().unwrap() as usize;

        assert_eq!(record["$type"], "app.bsky.feed.post");
        assert_eq!(text, "♥ Hodge w/ Batu - 30 October 2026 #RinseFM");
        assert_eq!(record["createdAt"], "2026-12-13T10:00:00.000Z");
        assert_eq!(&text.as_bytes()[start..end], b"#RinseFM");
        assert_eq!(facet["features"][0]["$type"], "app.bsky.richtext.facet#tag");
        assert_eq!(facet["features"][0]["tag"], "RinseFM");
        assert_eq!(record["embed"]["$type"], "app.bsky.embed.external");
        assert_eq!(record["embed"]["external"]["uri"], SHARE_LINK);
        assert_eq!(
            record["embed"]["external"]["title"],
            "Hodge w/ Batu - 30 October 2026"
        );
    }

    #[test]
    fn an_episode_without_a_station_has_no_tag() {
        let record = post(
            &Episode {
                station: String::new(),
                ..episode()
            },
            SHARE_LINK,
            "2026-12-13T10:00:00.000Z",
        );

        assert_eq!(record["text"], "♥ Hodge w/ Batu - 30 October 2026");
        assert!(record.get("facets").is_none());
    }
}
