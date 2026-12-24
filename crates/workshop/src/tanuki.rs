//! Signing in with Optimistic Tanuki: the person signs in there, and it tells
//! this service only which account that was. The ways of OAuth 2 with PKCE.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use std::time::Duration;

use crate::Refused;

#[derive(Clone, Debug)]
pub struct Tanuki {
    /// Such as `https://optimistic-tanuki.com`, as it calls itself.
    pub issuer: String,
    pub client: String,
    /// Where it sends people back to. It has to know this address already.
    pub back: String,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct Keys {
    keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    #[serde(default)]
    kid: String,
    #[serde(default)]
    crv: String,
    #[serde(default)]
    x: String,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    sub: String,
    exp: i64,
}

/// What the challenge of this verifier is.
fn challenge(verifier: &str) -> String {
    BASE64.encode(crate::sha(verifier.as_bytes()))
}

fn unwell(e: impl std::fmt::Display) -> Refused {
    eprintln!("LOGIN SERVICE: {e}");
    Refused::away("The login service does not answer. Everything else still works.")
}

impl Tanuki {
    pub fn address(&self, state: &str, verifier: &str) -> String {
        let part = |(name, value): (&str, &str)| format!("{name}={}", crate::escape(value));
        let parts = [
            ("response_type", "code"),
            ("client_id", &self.client),
            ("redirect_uri", &self.back),
            ("code_challenge", &challenge(verifier)),
            ("code_challenge_method", "S256"),
            ("state", state),
        ];
        let parts = parts.map(part).join("&");
        format!("{}/api/oauth/authorize?{parts}", self.issuer)
    }

    /// Who came back with this code. Waits for the network.
    pub fn who(&self, code: &str, verifier: &str) -> Result<String, Refused> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .max_redirects(0)
            .build()
            .new_agent();
        let at = |path: &str| format!("{}/api/oauth/{path}", self.issuer);
        let ask = serde_json::json!({
            "grant_type": "authorization_code",
            "client_id": self.client,
            "redirect_uri": self.back,
            "code": code,
            "code_verifier": verifier,
        });
        let answer = agent.post(at("token")).send_json(ask).map_err(unwell)?;
        let tokens: Tokens = answer.into_body().read_json().map_err(unwell)?;
        let keys = agent.get(at("jwks.json")).call().map_err(unwell)?;
        let keys: Keys = keys.into_body().read_json().map_err(unwell)?;
        let who = self.check(&tokens.access_token, &keys, crate::store::now());
        // This service asks nothing more of the login service, so what would let
        // it do so is better gone.
        if let Some(token) = tokens.refresh_token {
            let ask = serde_json::json!({ "token": token, "client_id": self.client });
            if let Err(e) = agent.post(at("revoke")).send_json(ask) {
                eprintln!("LOGIN SERVICE: not revoked: {e}");
            }
        }
        who.ok_or_else(|| unwell("it sent a token that does not hold"))
    }

    /// Whom the token is about, if it is signed by the login service, for this
    /// one, and has not run out.
    fn check(&self, token: &str, keys: &Keys, now: i64) -> Option<String> {
        let (signed, signature) = token.rsplit_once('.')?;
        let (header, claims) = signed.split_once('.')?;
        let header: Header = serde_json::from_slice(&BASE64.decode(header).ok()?).ok()?;
        if header.alg != "EdDSA" {
            return None;
        }
        let key = (keys.keys.iter()).find(|k| k.kid == header.kid && k.crv == "Ed25519")?;
        let key: [u8; 32] = BASE64.decode(&key.x).ok()?.try_into().ok()?;
        let key = VerifyingKey::from_bytes(&key).ok()?;
        let signature = Signature::from_slice(&BASE64.decode(signature).ok()?).ok()?;
        key.verify_strict(signed.as_bytes(), &signature).ok()?;
        let claims: Claims = serde_json::from_slice(&BASE64.decode(claims).ok()?).ok()?;
        let holds = claims.iss == self.issuer && claims.aud == self.client && claims.exp > now;
        (holds && !claims.sub.is_empty()).then_some(claims.sub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn only_a_token_that_holds_says_who_somebody_is() {
        let tanuki = Tanuki {
            issuer: "https://login.test".into(),
            client: "jank-city".into(),
            back: "https://shop.test/api/auth/ot/callback".into(),
        };
        let key = SigningKey::from_bytes(&[7; 32]);
        let other = SigningKey::from_bytes(&[8; 32]);
        let keys = Keys {
            keys: vec![Key {
                kid: "k".into(),
                crv: "Ed25519".into(),
                x: BASE64.encode(key.verifying_key().as_bytes()),
            }],
        };
        let token = |alg: &str, iss: &str, aud: &str, exp: i64, by: &SigningKey| {
            let header = serde_json::json!({ "alg": alg, "kid": "k" }).to_string();
            let claims = serde_json::json!({ "iss": iss, "aud": aud, "sub": "me", "exp": exp });
            let signed = format!(
                "{}.{}",
                BASE64.encode(header),
                BASE64.encode(claims.to_string())
            );
            let signature = BASE64.encode(by.sign(signed.as_bytes()).to_bytes());
            format!("{signed}.{signature}")
        };
        let (iss, aud) = (tanuki.issuer.as_str(), tanuki.client.as_str());
        let check = |t: String| tanuki.check(&t, &keys, 100);
        assert_eq!(
            check(token("EdDSA", iss, aud, 101, &key)),
            Some("me".into())
        );
        for bad in [
            token("none", iss, aud, 101, &key),
            token("EdDSA", "https://else.test", aud, 101, &key),
            token("EdDSA", iss, "statocyst", 101, &key),
            token("EdDSA", iss, aud, 100, &key),
            token("EdDSA", iss, aud, 101, &other),
            "a.b.c".into(),
            String::new(),
        ] {
            assert_eq!(check(bad), None);
        }
    }

    #[test]
    fn the_challenge_is_the_one_in_the_standard() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let wanted = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(challenge(verifier), wanted);
    }
}
