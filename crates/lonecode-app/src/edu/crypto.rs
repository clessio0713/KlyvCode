//! Crittografia di Education, solo con la libreria standard e lo SHA-256 già presente
//! in LoneCode (`lonecode-audit`):
//! - numeri casuali del sistema operativo (`BCryptGenRandom` su Windows, `/dev/urandom` altrove);
//! - HMAC-SHA-256 e PBKDF2-HMAC-SHA-256 per le password (sale individuale, 210.000 iterazioni,
//!   come raccomandato da OWASP per PBKDF2-SHA256);
//! - confronto a tempo costante.
//!
//! Le password non vengono mai salvate né scritte nei log: solo sale + impronta.

use lonecode_audit::sha256;

pub const PBKDF2_ITER: u32 = 210_000;

/// `n` byte casuali dal sistema operativo.
pub fn random_bytes(n: usize) -> Result<Vec<u8>, String> {
    let mut v = vec![0u8; n];
    os_random(&mut v)?;
    Ok(v)
}

#[cfg(windows)]
fn os_random(buf: &mut [u8]) -> Result<(), String> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(alg: *mut core::ffi::c_void, buf: *mut u8, len: u32, flags: u32) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    let st = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if st == 0 {
        Ok(())
    } else {
        Err(format!(
            "generatore casuale di Windows non disponibile ({st})"
        ))
    }
}

#[cfg(not(windows))]
fn os_random(buf: &mut [u8]) -> Result<(), String> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(buf))
        .map_err(|e| format!("generatore casuale non disponibile: {e}"))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Testo casuale esadecimale (`n` byte → 2n caratteri).
pub fn random_hex(n: usize) -> Result<String, String> {
    random_bytes(n).map(|b| hex(&b))
}

/// Codice leggibile (senza lettere che si confondono: 0/O, 1/l/I), a gruppi di 4.
pub fn readable_code(groups: usize) -> Result<String, String> {
    const A: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let limit = 256 - 256 % A.len();
    let mut chars = Vec::new();
    while chars.len() < groups * 4 {
        for x in random_bytes(groups * 8)? {
            // rifiuta i valori che renderebbero l'alfabeto non uniforme
            if usize::from(x) < limit && chars.len() < groups * 4 {
                chars.push(A[usize::from(x) % A.len()] as char);
            }
        }
    }
    Ok(chars
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha256(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Vec::with_capacity(64 + msg.len());
    let mut opad = Vec::with_capacity(96);
    for b in k {
        ipad.push(b ^ 0x36);
        opad.push(b ^ 0x5c);
    }
    ipad.extend_from_slice(msg);
    let inner = sha256(&ipad);
    opad.extend_from_slice(&inner);
    sha256(&opad)
}

/// PBKDF2-HMAC-SHA-256 con 32 byte di risultato.
pub fn pbkdf2(password: &[u8], salt: &[u8], iter: u32) -> [u8; 32] {
    let mut msg = salt.to_vec();
    msg.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password, &msg);
    let mut t = u;
    for _ in 1..iter {
        u = hmac_sha256(password, &u);
        for (a, b) in t.iter_mut().zip(u.iter()) {
            *a ^= b;
        }
    }
    t
}

/// Confronto che non rivela quanti caratteri coincidono.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Impronta di una password: (sale esadecimale, impronta esadecimale).
pub fn hash_password(pw: &str, iter: u32) -> Result<(String, String), String> {
    let salt = random_bytes(16)?;
    Ok((hex(&salt), hex(&pbkdf2(pw.as_bytes(), &salt, iter))))
}

pub fn verify_password(pw: &str, salt_hex: &str, hash_hex: &str, iter: u32) -> bool {
    match (unhex(salt_hex), unhex(hash_hex)) {
        (Some(s), Some(h)) => ct_eq(&pbkdf2(pw.as_bytes(), &s, iter), &h),
        _ => false,
    }
}

/// Impronta di un token di sessione (i token si salvano solo così sul server).
pub fn token_hash(token: &str) -> String {
    hex(&sha256(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_and_pbkdf2_match_the_standard_vectors() {
        // RFC 4231, caso 2
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // vettori noti di PBKDF2-HMAC-SHA256 (RFC 7914 §11)
        assert_eq!(
            hex(&pbkdf2(b"passwd", b"salt", 1)),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
        assert_eq!(
            hex(&pbkdf2(b"password", b"salt", 4096)),
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
        );
    }

    #[test]
    fn passwords_are_salted_and_verified_without_storing_them() {
        let (s1, h1) = hash_password("Segreta-123", 1000).unwrap();
        let (s2, h2) = hash_password("Segreta-123", 1000).unwrap();
        assert_ne!(s1, s2, "sale individuale");
        assert_ne!(h1, h2, "stessa password, impronte diverse");
        assert!(!h1.contains("Segreta"));
        assert!(verify_password("Segreta-123", &s1, &h1, 1000));
        assert!(!verify_password("segreta-123", &s1, &h1, 1000));
        assert!(!verify_password("Segreta-123", &s1, &h1, 999));
        let c = readable_code(3).unwrap();
        assert_eq!(c.len(), 14);
        assert!(!c.contains('O') && !c.contains('0') && !c.contains('I'));
        assert_ne!(random_hex(16).unwrap(), random_hex(16).unwrap());
    }
}
