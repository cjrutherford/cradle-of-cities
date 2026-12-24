//! The key that an Android app is signed with. Phones take a new version of an app only
//! if the same key signed it, so whoever loses the key cannot update their game.
//!
//! It is made here, and kept by the creator in a file. It never goes anywhere else.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::rand_core::OsRng;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::{RsaPrivateKey, pkcs1v15};
use sha2::Sha256;

/// Every Android phone takes this size.
const BITS: usize = 2048;

pub struct Key {
    private: RsaPrivateKey,
    /// Says whose key it is, in the form that phones expect.
    pub(crate) certificate: Vec<u8>,
}

impl Key {
    /// Takes a moment. `owner` is shown to whoever looks closely at the app.
    pub fn new(owner: &str) -> Result<Self, String> {
        let private = RsaPrivateKey::new(&mut OsRng, BITS).map_err(|e| e.to_string())?;
        let certificate = certificate(&private, owner)?;
        Ok(Self {
            private,
            certificate,
        })
    }

    /// Reads a file that `write` made, or any with an RSA key and its certificate as
    /// PEM, such as `openssl pkcs12 -nodes` makes from a key store.
    pub fn read(text: &str) -> Result<Self, String> {
        let bad = "This is not a key. It needs a private RSA key and its certificate, as PEM.";
        let pem = |what: &str| {
            let (begin, end) = (
                format!("-----BEGIN {what}-----"),
                format!("-----END {what}-----"),
            );
            let from = text.find(&begin)?;
            let to = from + text[from..].find(&end)? + end.len();
            Some(&text[from..to])
        };
        let private = pem("PRIVATE KEY").ok_or(bad)?;
        let private = RsaPrivateKey::from_pkcs8_pem(private).map_err(|_| bad)?;
        let certificate = pem("CERTIFICATE").ok_or(bad)?.lines();
        let certificate: String = certificate.filter(|l| !l.starts_with("--")).collect();
        let certificate = BASE64_STANDARD.decode(certificate).map_err(|_| bad)?;
        let key = Self {
            private,
            certificate,
        };
        // A certificate of another key would only fail on somebody's phone.
        let ours = key.public()?;
        match key.certificate.windows(ours.len()).any(|w| w == ours) {
            true => Ok(key),
            false => Err("The certificate in this file is for another key.".into()),
        }
    }

    pub fn write(&self) -> Result<String, String> {
        let private = self.private.to_pkcs8_pem(LineEnding::LF);
        let private = private.map_err(|e| e.to_string())?;
        let certificate = BASE64_STANDARD.encode(&self.certificate);
        let mut text = private.to_string() + "-----BEGIN CERTIFICATE-----\n";
        for line in certificate.as_bytes().chunks(64) {
            text.extend(line.iter().map(|b| char::from(*b)));
            text.push('\n');
        }
        Ok(text + "-----END CERTIFICATE-----\n")
    }

    pub(crate) fn public(&self) -> Result<Vec<u8>, String> {
        let public = self.private.to_public_key().to_public_key_der();
        Ok(public.map_err(|e| e.to_string())?.into_vec())
    }

    pub(crate) fn sign(&self, what: &[u8]) -> Result<Vec<u8>, String> {
        sign(&self.private, what)
    }
}

fn sign(private: &RsaPrivateKey, what: &[u8]) -> Result<Vec<u8>, String> {
    let signer: SigningKey<Sha256> = SigningKey::new(private.clone());
    let signed: Result<pkcs1v15::Signature, _> = signer.try_sign(what);
    Ok(signed.map_err(|e| e.to_string())?.to_vec())
}

/// One value in the notation of certificates: its kind, its length, itself.
fn der(kind: u8, inside: &[&[u8]]) -> Vec<u8> {
    let inside = inside.concat();
    let long = inside.len();
    let mut all = vec![kind];
    match long {
        0..0x80 => all.push(long as u8),
        0x80..0x100 => all.extend([0x81, long as u8]),
        _ => all.extend([0x82, (long >> 8) as u8, long as u8]),
    }
    all.extend(inside);
    all
}

const LIST: u8 = 0x30;

/// Signed by itself, as is usual for apps.
fn certificate(private: &RsaPrivateKey, owner: &str) -> Result<Vec<u8>, String> {
    // sha256WithRSAEncryption, 1.2.840.113549.1.1.11.
    let how = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
    let how = der(LIST, &[&der(0x06, &[&how]), &der(0x05, &[])]);
    let owner = der(0x0c, &[owner.as_bytes()]);
    // commonName, 2.5.4.3.
    let owner = der(LIST, &[&der(0x06, &[&[0x55, 0x04, 0x03]]), &owner]);
    let owner = der(LIST, &[&der(0x31, &[&owner])]);
    // No clock is asked, since phones do not look at these. Stores want many years.
    let from = der(0x17, &[b"250101000000Z"]);
    let to = der(0x18, &[b"20750101000000Z"]);
    let public = private.to_public_key().to_public_key_der();
    let public = public.map_err(|e| e.to_string())?;
    let says = der(
        LIST,
        &[
            &der(0xa0, &[&der(0x02, &[&[2]])]),
            &der(0x02, &[&[1]]),
            &how,
            &owner,
            &der(LIST, &[&from, &to]),
            &owner,
            public.as_bytes(),
        ],
    );
    let signature = sign(private, &says)?;
    Ok(der(LIST, &[&says, &how, &der(0x03, &[&[0], &signature])]))
}
