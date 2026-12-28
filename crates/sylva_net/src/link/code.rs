//! The join code and the keys that come out of it. The code is new each time a world is opened
//! and is the only secret: whoever has it can reach the host and prove that they may come in.
use argon2::{Algorithm, Argon2, Params, Version};
use iroh::SecretKey;

/// Letters and digits that cannot be taken for one another: no 0, O, 1, I or L.
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// Characters of a code: 31 to the power of 8 is about 40 bits.
const LENGTH: usize = 8;
/// Argon2 is slow on purpose, so that nobody can try all codes against what they overheard.
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
/// Keeps these keys apart from any other use of the same code.
const DOMAIN: &[u8] = b"sylva join code 1";
/// The identity of a game on the home network. It is no secret: who comes by address is trusted,
/// as with a cable between two computers.
const HOME: &str = "sylva home network 1";

/// What both sides work out from one code.
pub(super) struct Keys {
    /// The host's identity, so that a guest knows which one to call and that it is the right one.
    pub host: SecretKey,
    /// What a guest proves to know.
    pub proof: [u8; 32],
    /// What signs the question and the answer on the local network.
    pub lan: [u8; 32],
}

/// The keys of a game reached by its address.
pub(super) fn home() -> Keys {
    let hash = |what: &str| *blake3::derive_key(what, HOME.as_bytes()).first_chunk::<32>().unwrap();
    Keys { host: SecretKey::from_bytes(&hash("host")), proof: hash("proof"), lan: hash("lan") }
}

/// Takes a good part of a second. Never on a frame.
pub(super) fn keys(code: &str) -> Keys {
    let params = Params::new(MEMORY_KIB, PASSES, 1, Some(96)).expect("fixed numbers");
    let mut out = [0u8; 96];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(code.as_bytes(), DOMAIN, &mut out)
        .expect("fixed sizes");
    let part = |i: usize| *out[i * 32..].first_chunk::<32>().unwrap();
    Keys { host: SecretKey::from_bytes(&part(0)), proof: part(1), lan: part(2) }
}

/// A new code, without the dash.
pub(super) fn fresh() -> String {
    let fair = 256 / ALPHABET.len() * ALPHABET.len();
    let mut code = String::new();
    while code.len() < LENGTH {
        for byte in SecretKey::generate().to_bytes() {
            if code.len() < LENGTH && (byte as usize) < fair {
                code.push(ALPHABET[byte as usize % ALPHABET.len()] as char);
            }
        }
    }
    code
}

/// `ABCD-EFGH`
pub(super) fn shown(code: &str) -> String {
    format!("{}-{}", &code[..LENGTH / 2], &code[LENGTH / 2..])
}

/// What was typed, without regard to case, spaces or the dash. None when it cannot be a code.
pub(super) fn typed(text: &str) -> Option<String> {
    let code: String = text.chars().filter(|c| !c.is_whitespace() && *c != '-').map(|c| c.to_ascii_uppercase()).collect();
    (code.len() == LENGTH && code.bytes().all(|b| ALPHABET.contains(&b))).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_read_as_it_is_typed() {
        for _ in 0..50 {
            let code = fresh();
            assert_eq!(typed(&shown(&code)), Some(code.clone()));
            assert_eq!(typed(&format!("  {} ", shown(&code).to_lowercase())), Some(code));
        }
        assert_eq!(typed("abcd efgh").as_deref(), Some("ABCDEFGH"));
        for wrong in ["", "ABCD-EFG", "ABCD-EFGHJ", "ABCD-EFG0", "ABCD-EFGL"] {
            assert_eq!(typed(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_same_code_gives_the_same_keys_and_no_other_does() {
        let (a, b, c) = (keys("ABCDEFGH"), keys("ABCDEFGH"), keys("ABCDEFGJ"));
        assert_eq!((a.host.public(), a.proof, a.lan), (b.host.public(), b.proof, b.lan));
        assert!(a.host.public() != c.host.public() && a.proof != c.proof && a.lan != c.lan);
        assert!(a.proof != a.lan && a.host.to_bytes() != a.proof);
    }
}
