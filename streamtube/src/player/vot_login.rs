use base64::{Engine as _, engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}};
use sha2::{Digest, Sha256};

const CLIENT_ID: &str = "1666fbe22f3749c581002a4f97b2592d";
const CALLBACK: &str = "https://oauth.yandex.ru/verification_code";
const TOKEN_KEY: &str = "vot_yandex_dpapi";
const VOICES_KEY: &str = "vot_lively_voices";
const BAD_CALLBACK: &str = "Copy the full address of the Yandex confirmation page";
const CANNOT_SAVE: &str = "Could not save your Yandex sign-in";

pub(super) struct Login {
    verifier: String,
    state: String,
}

impl Login {
    pub(super) fn start() -> (Self, url::Url) {
        let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let state = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = url::Url::parse("https://oauth.yandex.ru/authorize").expect("Yandex OAuth URL");
        url.query_pairs_mut().extend_pairs([
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", CALLBACK),
            ("force_confirm", "1"),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        (Self { verifier, state }, url)
    }

    pub(super) fn code(&self, address: &str) -> Result<String, &'static str> {
        let url = url::Url::parse(address.trim()).map_err(|_| BAD_CALLBACK)?;
        if url.scheme() != "https" || url.host_str() != Some("oauth.yandex.ru")
            || url.port().is_some() || !url.username().is_empty() || url.password().is_some()
            || url.path() != "/verification_code"
        {
            return Err(BAD_CALLBACK);
        }
        let query = url.query_pairs().collect::<std::collections::HashMap<_, _>>();
        if query.get("state").map(|v| v.as_ref()) != Some(self.state.as_str()) {
            return Err("This address belongs to a different Yandex sign-in attempt");
        }
        query.get("code").filter(|c| !c.is_empty()).map(|c| c.to_string()).ok_or(BAD_CALLBACK)
    }

    pub(super) fn exchange(self, code: String) -> Result<String, &'static str> {
        let form = url::form_urlencoded::Serializer::new(String::new()).extend_pairs([
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("client_id", CLIENT_ID),
            ("redirect_uri", CALLBACK),
            ("code_verifier", self.verifier.as_str()),
        ]).finish();
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .http_status_as_error(false)
            .build().new_agent();
        let mut response = agent.post("https://oauth.yandex.ru/token")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(form).map_err(|_| "Yandex sign-in request failed")?;
        if !response.status().is_success() {
            return Err("Yandex did not confirm sign-in. Start again.");
        }
        #[derive(serde::Deserialize)]
        struct OAuthResponse { access_token: String }
        response.body_mut().with_config().limit(64 * 1024).read_json::<OAuthResponse>().ok()
            .map(|r| r.access_token)
            .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or("Yandex did not return an access token")
    }
}

pub(super) fn signed_in() -> bool {
    crate::store::kv_get(TOKEN_KEY).is_some_and(|s| !s.is_empty())
}

pub(super) fn voices() -> bool {
    signed_in() && crate::store::kv_get(VOICES_KEY).as_deref() == Some("on")
}

pub(super) fn set_voices(enabled: bool) {
    crate::store::kv_set(VOICES_KEY, if enabled { "on" } else { "" });
}

pub(super) fn sign_out() {
    set_voices(false);
    crate::store::kv_set(TOKEN_KEY, "");
}

pub(super) fn save(token: String) -> Result<(), &'static str> {
    let encrypted = STANDARD.encode(protect(token.into_bytes(), true).ok_or(CANNOT_SAVE)?);
    crate::store::kv_set(TOKEN_KEY, &encrypted);
    (crate::store::kv_get(TOKEN_KEY).as_deref() == Some(encrypted.as_str())).then_some(()).ok_or(CANNOT_SAVE)
}

pub(super) fn voice_token() -> Result<Option<Vec<u8>>, &'static str> {
    if !voices() {
        return Ok(None);
    }
    let token = crate::store::kv_get(TOKEN_KEY)
        .and_then(|v| STANDARD.decode(v).ok())
        .and_then(|v| protect(v, false))
        .filter(|v| !v.is_empty())
        .ok_or("Sign in to Yandex again")?;
    Ok(Some(token))
}

#[cfg(windows)]
fn protect(mut bytes: Vec<u8>, encrypt: bool) -> Option<Vec<u8>> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    };
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len().try_into().ok()?, pbData: bytes.as_mut_ptr() };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI provides the output buffer, which must be released with LocalFree.
    unsafe {
        if encrypt {
            CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        }.ok()?;
        if output.pbData.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Some(result)
    }
}

#[cfg(not(windows))]
fn protect(_: Vec<u8>, _: bool) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_requires_yandex_and_matching_state() {
        let (login, _) = Login::start();
        let address = format!("{CALLBACK}?code=test-code&state={}", login.state);
        assert_eq!(login.code(&address), Ok("test-code".into()));
        assert!(login.code(&address.replace("oauth.yandex.ru", "example.com")).is_err());
        assert!(login.code(&address.replace(&login.state, "unrelated-state")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn credential_round_trips_through_dpapi() {
        let dummy = b"test credential only".to_vec();
        let encrypted = protect(dummy.clone(), true).unwrap();
        assert_ne!(encrypted, dummy);
        assert_eq!(protect(encrypted, false), Some(dummy));
    }
}
