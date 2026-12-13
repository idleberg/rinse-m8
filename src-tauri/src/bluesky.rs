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

/// The `app.bsky.feed.post` record for loving `episode`: its track title, as on Last.fm, with a link card to its
/// rinse.fm page. A card rather than a link in the text, so there are no facet byte offsets to compute.
pub fn post(episode: &Episode, created_at: &str) -> Value {
    let title = crate::lastfm::track(episode).track;

    // The same rule as the frontend's `webPage`
    let uri = match &episode.slug {
        Some(slug) => format!("https://www.rinse.fm/episodes/{slug}"),
        None => format!("https://www.rinse.fm/shows/{}", episode.show_slug),
    };

    json!({
        "$type": "app.bsky.feed.post",
        "text": title,
        "createdAt": created_at,
        "embed": {
            "$type": "app.bsky.embed.external",
            "external": { "uri": uri, "title": title, "description": "" },
        },
    })
}

/// Posts `episode` to the account. Signs in on every love, since the app password is all that's kept.
pub async fn love(account: &Account, episode: &Episode) -> Result<(), Failure> {
    let session = create_session(&account.handle, &account.password).await?;
    let created_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

    HTTP.post("https://bsky.social/xrpc/com.atproto.repo.createRecord")
        .bearer_auth(&session.access_jwt)
        .json(&json!({
            "repo": session.did,
            "collection": "app.bsky.feed.post",
            "record": post(episode, &created_at),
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

    fn episode(slug: Option<&str>) -> Episode {
        Episode {
            id: "2319563".into(),
            slug: slug.map(Into::into),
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

    #[test]
    fn a_post_has_the_track_title_and_a_card_to_the_episode() {
        let record = post(
            &episode(Some("hodge-30-10-2026-2200")),
            "2026-12-13T10:00:00.000Z",
        );

        assert_eq!(record["$type"], "app.bsky.feed.post");
        assert_eq!(record["text"], "Hodge w/ Batu - 30 October 2026");
        assert_eq!(record["createdAt"], "2026-12-13T10:00:00.000Z");
        assert_eq!(record["embed"]["$type"], "app.bsky.embed.external");
        assert_eq!(
            record["embed"]["external"]["uri"],
            "https://www.rinse.fm/episodes/hodge-30-10-2026-2200"
        );
    }

    #[test]
    fn an_episode_without_a_slug_links_to_its_show() {
        let record = post(&episode(None), "2026-12-13T10:00:00.000Z");

        assert_eq!(
            record["embed"]["external"]["uri"],
            "https://www.rinse.fm/shows/hodge"
        );
    }
}
