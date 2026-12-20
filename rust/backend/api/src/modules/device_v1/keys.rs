use aws_lc_rs::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use base64::prelude::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const PROOF_DOMAIN: &str = "easyquran-device-v1";
pub const RAW_SIGNATURE_BYTES: usize = 64;
pub const RANDOM_BYTES: usize = 32;
pub const POINT_BYTES: usize = 65;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PublicJwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

#[derive(Clone, Debug)]
pub struct ParsedKey {
    pub jwk_text: String,
    pub thumbprint: String,
    pub point: [u8; POINT_BYTES],
}

pub fn decode_exact(text: &str, len: usize) -> Option<Vec<u8>> {
    let bytes = BASE64_URL_SAFE_NO_PAD.decode(text).ok()?;
    if bytes.len() != len || BASE64_URL_SAFE_NO_PAD.encode(&bytes) != text {
        return None;
    }
    Some(bytes)
}

fn canonical_jwk(x: &str, y: &str) -> String {
    // why: RFC 7638 thumbprint requires fixed member order and no whitespace.
    format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#)
}

pub fn thumbprint_of_canonical(canonical: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(canonical.as_bytes()))
}

pub fn parse_public_key(jwk: &PublicJwk) -> Option<ParsedKey> {
    if jwk.kty != "EC" || jwk.crv != "P-256" {
        return None;
    }
    let x = decode_exact(&jwk.x, 32)?;
    let y = decode_exact(&jwk.y, 32)?;
    let canonical = canonical_jwk(&jwk.x, &jwk.y);
    let mut point = [0_u8; POINT_BYTES];
    point[0] = 0x04;
    point[1..33].copy_from_slice(&x);
    point[33..].copy_from_slice(&y);
    Some(ParsedKey {
        thumbprint: thumbprint_of_canonical(&canonical),
        jwk_text: canonical,
        point,
    })
}

pub fn proof_message(nonce: &str, device_id: &str, user_id: i32) -> Vec<u8> {
    format!("{PROOF_DOMAIN}\n{nonce}\n{device_id}\n{user_id}").into_bytes()
}

pub fn verify_raw(point: &[u8; POINT_BYTES], message: &[u8], raw_signature: &[u8]) -> bool {
    if raw_signature.len() != RAW_SIGNATURE_BYTES {
        return false;
    }
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point.as_slice())
        .verify(message, raw_signature)
        .is_ok()
}

pub fn random_b64() -> String {
    let mut bytes = [0_u8; RANDOM_BYTES];
    rand::rng().fill(&mut bytes);
    BASE64_URL_SAFE_NO_PAD.encode(bytes)
}

pub fn valid_hint(text: &str) -> bool {
    decode_exact(text, 32).is_some()
}

pub fn der_to_raw(der: &[u8]) -> Option<[u8; RAW_SIGNATURE_BYTES]> {
    if *der.first()? != 0x30 {
        return None;
    }
    let (body_len, rest) = der_length(&der[1..])?;
    if rest.len() != body_len {
        return None;
    }
    let (r, rest) = der_integer(rest)?;
    let (s, rest) = der_integer(rest)?;
    if !rest.is_empty() {
        return None;
    }
    let mut out = [0_u8; RAW_SIGNATURE_BYTES];
    left_pad(&mut out[..32], r)?;
    left_pad(&mut out[32..], s)?;
    Some(out)
}

fn der_length(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let first = *bytes.first()?;
    if first < 0x80 {
        return Some((usize::from(first), &bytes[1..]));
    }
    if first != 0x81 {
        return None;
    }
    let len = usize::from(*bytes.get(1)?);
    if len < 0x80 {
        return None;
    }
    Some((len, &bytes[2..]))
}

fn der_integer(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    if *bytes.first()? != 0x02 {
        return None;
    }
    let (len, rest) = der_length(&bytes[1..])?;
    if len == 0 || rest.len() < len {
        return None;
    }
    let (value, tail) = rest.split_at(len);
    if value[0] & 0x80 != 0 {
        return None;
    }
    let value = match value {
        [0, next, ..] if next & 0x80 != 0 => &value[1..],
        [0, ..] if value.len() > 1 => return None,
        _ => value,
    };
    Some((value, tail))
}

fn left_pad(dst: &mut [u8], value: &[u8]) -> Option<()> {
    if value.len() > dst.len() {
        return None;
    }
    let at = dst.len() - value.len();
    dst[at..].copy_from_slice(value);
    Some(())
}
