//! A Bluesky account, signed in with an app password. Only accounts on `bsky.social` are supported.

use serde::{Deserialize, Serialize};

/// A connected account. The app password is kept rather than tokens, so the connection never runs out.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub handle: String,
    pub password: String,
}

/// The handle in a `com.atproto.server.createSession` reply, or the error's message.
pub fn parse_session(reply: &str) -> Result<String, String> {
    // Error first, like Last.fm's replies, so an error reply can't match the session
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Reply {
        Error { message: String },
        Session { handle: String },
    }

    match serde_json::from_str(reply) {
        Ok(Reply::Session { handle }) => Ok(handle),
        Ok(Reply::Error { message }) => Err(message),
        Err(e) => Err(e.to_string()),
    }
}

/// Signs in to check `handle` and `password`, and returns the account under the handle Bluesky knows it by.
pub async fn connect(handle: &str, password: &str) -> Result<Account, String> {
    // Users often paste the handle as shown in the app, with its @
    let identifier = handle.trim().trim_start_matches('@');
    let reply = crate::rinse::HTTP
        .post("https://bsky.social/xrpc/com.atproto.server.createSession")
        .json(&serde_json::json!({ "identifier": identifier, "password": password }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    Ok(Account {
        handle: parse_session(&reply)?,
        password: password.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_created_session_gives_the_handle() {
        let reply = r#"{"did":"did:plc:abc","handle":"hutch.bsky.social","accessJwt":"a","refreshJwt":"r","active":true}"#;

        assert_eq!(parse_session(reply), Ok("hutch.bsky.social".to_owned()));
    }

    #[test]
    fn wrong_details_give_the_error_message() {
        let reply =
            r#"{"error":"AuthenticationRequired","message":"Invalid identifier or password"}"#;

        assert_eq!(
            parse_session(reply),
            Err("Invalid identifier or password".to_owned())
        );
    }
}
