//! RFC 6238 one-time codes (SHA-1, 30 s, 6 digits): what authenticator apps speak.
use base64::Engine;
use qrcode::{render::svg, QrCode};
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};

const STEP: i64 = 30;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// 20 random bytes in base32, the form authenticator apps take.
///
/// # Panics
/// When the OS has no random source.
#[must_use]
pub fn new_secret() -> String {
    let mut bytes = [0u8; 20];
    SystemRandom::new()
        .fill(&mut bytes)
        .expect("system random source");
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0);
    for b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32[(buf >> bits & 31) as usize] as char);
        }
        buf &= (1 << bits) - 1;
    }
    out
}

/// The time step `code` belongs to, allowing one step of clock drift either way.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // base32 digits < 32; `buf >> bits` keeps 8 bits
pub fn verify(secret: &str, code: &str, unix: i64) -> Option<i64> {
    let (mut key, mut buf, mut bits) = (Vec::new(), 0u32, 0);
    for c in secret.bytes() {
        let v = BASE32.iter().position(|&a| a == c)? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            key.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &key);
    let now = unix / STEP;
    (now - 1..=now + 1).find(|&step| {
        let mac = hmac::sign(&key, &step.to_be_bytes());
        let h = mac.as_ref();
        let i = (h[19] & 0xf) as usize;
        let n = u32::from_be_bytes([h[i] & 0x7f, h[i + 1], h[i + 2], h[i + 3]]) % 1_000_000;
        format!("{n:06}") == code
    })
}

/// The `otpauth://` link as a QR code, an SVG data URL ready for `<img src>`.
///
/// # Panics
/// Never: the link is far below the QR size limit.
#[must_use]
pub fn qr(email: &str, secret: &str) -> String {
    let label: String = form_urlencoded::byte_serialize(email.as_bytes()).collect();
    let uri = format!("otpauth://totp/Tatu:{label}?secret={secret}&issuer=Tatu");
    let svg = QrCode::new(uri)
        .expect("otpauth link fits a QR code")
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#2b2620"))
        .build();
    format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    )
}
