//! Time-based one-time passwords (RFC 6238) for two-factor login, built from first principles.
//! The algorithm is HMAC-SHA1 over a 30-second counter, truncated to 6 digits, which is what
//! Google Authenticator, Authy, 1Password and every other authenticator app implement.

use hmac::{Hmac, Mac};
use rand::RngCore;
use sha1::Sha1;

pub const STEP_SECONDS: u64 = 30;
pub const DIGITS: u32 = 6;

/// A fresh random 160-bit secret, base32 encoded (the form authenticator apps expect).
pub fn generate_secret() -> String {
    let mut bytes = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut bytes);
    base32::encode(base32::Alphabet::Rfc4648 { padding: false }, &bytes)
}

// ANCHOR: hotp
/// HOTP (RFC 4226): the code for one counter value.
pub fn hotp(secret: &[u8], counter: u64) -> u32 {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    // Dynamic truncation: the low 4 bits of the last byte choose where to read 4 bytes.
    let offset = (digest[19] & 0x0f) as usize;
    let word = u32::from_be_bytes([digest[offset] & 0x7f, digest[offset + 1], digest[offset + 2], digest[offset + 3]]);
    word % 10u32.pow(DIGITS)
}

/// TOTP (RFC 6238) = HOTP with the counter being "30-second steps since 1970".
pub fn totp_at(secret: &[u8], unix_time: u64) -> u32 {
    hotp(secret, unix_time / STEP_SECONDS)
}
// ANCHOR_END: hotp

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ANCHOR: verify
/// Check a user-typed code. Accepts the previous, current and next step (clock drift), and
/// returns the matching step so the caller can refuse to accept the same step twice.
pub fn verify(secret_b32: &str, code: &str, unix_time: u64) -> Option<u64> {
    let secret = base32::decode(base32::Alphabet::Rfc4648 { padding: false }, secret_b32)?;
    let code = code.trim();
    if code.len() != DIGITS as usize || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let step_now = unix_time / STEP_SECONDS;
    (step_now.saturating_sub(1)..=step_now + 1).find(|&step| {
        let expected = format!("{:0width$}", hotp(&secret, step), width = DIGITS as usize);
        constant_time_eq(expected.as_bytes(), code.as_bytes())
    })
}
// ANCHOR_END: verify

/// The `otpauth://` link an authenticator app reads from a QR code.
pub fn otpauth_uri(issuer: &str, account: &str, secret_b32: &str) -> String {
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}",
        pct(issuer), pct(account), secret_b32, pct(issuer), DIGITS, STEP_SECONDS
    )
}

fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 appendix B: the SHA-1 secret is the ASCII string "12345678901234567890".
    const RFC_SECRET: &[u8] = b"12345678901234567890";

    // ANCHOR: rfc_test
    #[test]
    fn matches_the_rfc_6238_test_vectors() {
        // The RFC lists 8-digit codes; the last 6 digits of each are the 6-digit code.
        for (time, code) in [(59, 287082), (1111111109, 81804), (1111111111, 50471), (1234567890, 5924), (2000000000, 279037), (20000000000, 353130)] {
            assert_eq!(totp_at(RFC_SECRET, time), code, "at t={time}");
        }
    }
    // ANCHOR_END: rfc_test

    #[test]
    fn verify_accepts_neighbouring_steps_but_not_far_ones() {
        let secret = base32::encode(base32::Alphabet::Rfc4648 { padding: false }, RFC_SECRET);
        let t = 1_111_111_109u64;
        let code = format!("{:06}", totp_at(RFC_SECRET, t));
        assert_eq!(verify(&secret, &code, t), Some(t / 30));
        assert_eq!(verify(&secret, &code, t + 30), Some(t / 30)); // one step late
        assert_eq!(verify(&secret, &code, t + 90), None); // three steps late
        assert_eq!(verify(&secret, "12345", t), None); // wrong length
        assert_eq!(verify(&secret, "abcdef", t), None); // not digits
    }

    #[test]
    fn uri_is_percent_encoded() {
        let uri = otpauth_uri("Walnut", "a+b@x.org", "ABC");
        assert!(uri.starts_with("otpauth://totp/Walnut:a%2Bb%40x.org?secret=ABC"), "{uri}");
    }
}
