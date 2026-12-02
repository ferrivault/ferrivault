//! KDBX 3.1 and KDBX 4.0 / 4.1 binary reader and KDBX 4.0 writer.
//!
//! Supports:
//! - KDFs: Argon2d, Argon2id, and AES-KDF
//! - Outer ciphers: AES-256-CBC and ChaCha20
//! - Inner protected-value stream ciphers: ChaCha20 (KDBX4) and Salsa20 (KDBX3)
//! - Compression: None and GZip
//! - Keyfiles: XML v1/v2, raw 32-byte binary, 64-char hex, or arbitrary file SHA-256

use std::collections::HashMap;
use std::io::{Read, Write};

use aes::cipher::{
    block_padding::Pkcs7, BlockDecryptMut, BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256, Sha512};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use crate::error::AppError;
use crate::keepass::stream_cipher::{ChaCha20, InnerStreamCipher, Salsa20};
use crate::keepass::xml::{KeePassBinary, KeePassDatabase};

type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;
type HmacSha256 = Hmac<Sha256>;

const KDBX_MAGIC_1: [u8; 4] = [0x03, 0xD9, 0xA2, 0x9A];
const KDBX_MAGIC_2: [u8; 4] = [0x67, 0xFB, 0x4B, 0xB5];

const CIPHER_AES256_CBC: [u8; 16] = [
    0x31, 0xC1, 0xF2, 0xE6, 0xBF, 0x71, 0x43, 0x50, 0xBE, 0x58, 0x05, 0x21, 0x6A, 0xFC, 0x5A, 0xFF,
];
const CIPHER_CHACHA20: [u8; 16] = [
    0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A,
];

const KDF_AES: [u8; 16] = [
    0xC9, 0xD9, 0xF3, 0x9A, 0x62, 0x8A, 0x44, 0x60, 0xBF, 0x74, 0x0D, 0x08, 0xC1, 0x8A, 0x4F, 0xEA,
];
const KDF_ARGON2D: [u8; 16] = [
    0xEF, 0x63, 0x6D, 0xDF, 0x8C, 0x29, 0x44, 0x4B, 0x91, 0xF7, 0xA9, 0xA4, 0x03, 0xE3, 0x0A, 0x0C,
];
const KDF_ARGON2ID: [u8; 16] = [
    0x9E, 0x29, 0x8B, 0x19, 0x56, 0xDB, 0x47, 0x73, 0xB2, 0x3D, 0xFC, 0x3E, 0xC6, 0xF0, 0xA1, 0xE6,
];

const SALSA20_FIXED_IV: [u8; 8] = [0xE8, 0x30, 0x09, 0x4B, 0x97, 0x20, 0x5D, 0x2A];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OuterCipher {
    Aes256Cbc,
    ChaCha20,
}

#[derive(Debug, Clone)]
enum VariantValue {
    UInt32(u32),
    UInt64(u64),
    Bytes(Vec<u8>),
    Other,
}

/// Parses a KeePass keyfile (XML v1/v2, raw 32 bytes, 64-char hex, or arbitrary file SHA-256).
pub fn parse_keyfile(bytes: &[u8]) -> Result<Zeroizing<[u8; 32]>, AppError> {
    if bytes.len() == 32 {
        let mut out = Zeroizing::new([0u8; 32]);
        out.copy_from_slice(bytes);
        return Ok(out);
    }

    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim();
        if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            if let Some(decoded) = decode_hex_32(trimmed) {
                return Ok(decoded);
            }
        }

        if trimmed.contains("<KeyFile") {
            if let Some(data_start) = trimmed.find("<Data") {
                if let Some(gt) = trimmed[data_start..].find('>') {
                    let after_gt = &trimmed[data_start + gt + 1..];
                    if let Some(end) = after_gt.find("</Data>") {
                        let inner = after_gt[..end].trim();
                        let compact: String =
                            inner.chars().filter(|c| !c.is_whitespace()).collect();
                        if compact.len() == 64 && compact.bytes().all(|b| b.is_ascii_hexdigit()) {
                            if let Some(decoded) = decode_hex_32(&compact) {
                                return Ok(decoded);
                            }
                        }
                        if let Ok(raw_b64) = B64.decode(&compact) {
                            if raw_b64.len() == 32 {
                                let mut out = Zeroizing::new([0u8; 32]);
                                out.copy_from_slice(&raw_b64);
                                return Ok(out);
                            }
                        }
                    }
                }
            }
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(&hasher.finalize());
    Ok(out)
}

fn decode_hex_32(hex: &str) -> Option<Zeroizing<[u8; 32]>> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = Zeroizing::new([0u8; 32]);
    for (i, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

fn build_composite_key(
    password: Option<&str>,
    keyfile_hash: Option<&[u8; 32]>,
) -> Zeroizing<[u8; 32]> {
    let mut hasher = Sha256::new();
    if let Some(pw) = password {
        let mut pw_hash = Sha256::new();
        pw_hash.update(pw.as_bytes());
        hasher.update(pw_hash.finalize());
    }
    if let Some(kf) = keyfile_hash {
        hasher.update(kf);
    }
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(&hasher.finalize());
    out
}

fn aes_kdf_transform(
    composite_key: &[u8; 32],
    seed: &[u8],
    rounds: u64,
) -> Result<Zeroizing<[u8; 32]>, AppError> {
    if seed.len() != 32 {
        return Err(AppError::Crypto("Invalid AES-KDF seed length".into()));
    }
    let cipher = aes::Aes256::new_from_slice(seed)
        .map_err(|e| AppError::Crypto(format!("AES-KDF init failed: {e}")))?;

    let mut left = [0u8; 16];
    let mut right = [0u8; 16];
    left.copy_from_slice(&composite_key[0..16]);
    right.copy_from_slice(&composite_key[16..32]);

    for _ in 0..rounds {
        cipher.encrypt_block((&mut left).into());
        cipher.encrypt_block((&mut right).into());
    }

    let mut combined = Zeroizing::new([0u8; 32]);
    combined[0..16].copy_from_slice(&left);
    combined[16..32].copy_from_slice(&right);
    left.zeroize();
    right.zeroize();

    let mut hasher = Sha256::new();
    hasher.update(*combined);
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(&hasher.finalize());
    Ok(out)
}

fn argon2_kdf_transform(
    composite_key: &[u8; 32],
    alg: Algorithm,
    salt: &[u8],
    memory_bytes: u64,
    iterations: u64,
    parallelism: u32,
) -> Result<Zeroizing<[u8; 32]>, AppError> {
    let mem_kib = u32::try_from(memory_bytes / 1024)
        .map_err(|_| AppError::Crypto("Argon2 memory parameter out of range".into()))?;
    let iter_u32 = u32::try_from(iterations)
        .map_err(|_| AppError::Crypto("Argon2 iterations parameter out of range".into()))?;

    let params = Params::new(mem_kib, iter_u32, parallelism, Some(32))
        .map_err(|e| AppError::Crypto(format!("Invalid Argon2 KDF parameters: {e}")))?;
    let argon2 = Argon2::new(alg, Version::V0x13, params);

    let mut out = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(composite_key, salt, &mut *out)
        .map_err(|e| AppError::Crypto(format!("Argon2 KDF failed: {e}")))?;
    Ok(out)
}

fn parse_variant_dict(bytes: &[u8]) -> Result<HashMap<String, VariantValue>, AppError> {
    if bytes.len() < 3 {
        return Err(AppError::Crypto("Truncated VariantDictionary".into()));
    }
    let mut pos = 2; // Skip u16 version
    let mut map = HashMap::new();

    while pos < bytes.len() {
        let val_type = bytes[pos];
        pos += 1;
        if val_type == 0 {
            break;
        }
        if pos + 4 > bytes.len() {
            return Err(AppError::Crypto("Truncated VariantDictionary key".into()));
        }
        let name_len =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        pos += 4;
        if pos + name_len + 4 > bytes.len() {
            return Err(AppError::Crypto("Truncated VariantDictionary entry".into()));
        }
        let name = String::from_utf8(bytes[pos..pos + name_len].to_vec())
            .map_err(|e| AppError::Crypto(format!("Invalid VariantDictionary key UTF-8: {e}")))?;
        pos += name_len;

        let val_len =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        pos += 4;
        if pos + val_len > bytes.len() {
            return Err(AppError::Crypto("Truncated VariantDictionary value".into()));
        }
        let val_slice = &bytes[pos..pos + val_len];
        pos += val_len;

        let parsed = match (val_type, val_slice.len()) {
            (0x04, 4) => VariantValue::UInt32(u32::from_le_bytes([
                val_slice[0],
                val_slice[1],
                val_slice[2],
                val_slice[3],
            ])),
            (0x05, 8) => VariantValue::UInt64(u64::from_le_bytes([
                val_slice[0],
                val_slice[1],
                val_slice[2],
                val_slice[3],
                val_slice[4],
                val_slice[5],
                val_slice[6],
                val_slice[7],
            ])),
            (0x42, _) => VariantValue::Bytes(val_slice.to_vec()),
            _ => VariantValue::Other,
        };
        map.insert(name, parsed);
    }

    Ok(map)
}

fn serialize_variant_dict_argon2id(
    salt: &[u8; 32],
    parallelism: u32,
    memory_bytes: u64,
    iterations: u64,
) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0x0100u16.to_le_bytes());

    let write_entry = |buf: &mut Vec<u8>, ty: u8, key: &str, val: &[u8]| {
        buf.push(ty);
        buf.extend_from_slice(&(key.len() as u32).to_le_bytes());
        buf.extend_from_slice(key.as_bytes());
        buf.extend_from_slice(&(val.len() as u32).to_le_bytes());
        buf.extend_from_slice(val);
    };

    write_entry(&mut buf, 0x42, "$UUID", &KDF_ARGON2ID);
    write_entry(&mut buf, 0x42, "S", salt);
    write_entry(&mut buf, 0x04, "P", &parallelism.to_le_bytes());
    write_entry(&mut buf, 0x05, "M", &memory_bytes.to_le_bytes());
    write_entry(&mut buf, 0x05, "I", &iterations.to_le_bytes());
    write_entry(&mut buf, 0x04, "V", &0x13u32.to_le_bytes());
    buf.push(0); // End of VariantDictionary
    buf
}

fn derive_block_hmac_key(index: u64, hmac_key_64: &[u8; 64]) -> Zeroizing<[u8; 64]> {
    let mut hasher = Sha512::new();
    hasher.update(index.to_le_bytes());
    hasher.update(hmac_key_64);
    let mut out = Zeroizing::new([0u8; 64]);
    out.copy_from_slice(&hasher.finalize());
    out
}

fn decrypt_outer_payload(
    cipher_type: OuterCipher,
    master_key: &[u8; 32],
    iv: &[u8],
    encrypted: &[u8],
) -> Result<Vec<u8>, AppError> {
    match cipher_type {
        OuterCipher::Aes256Cbc => {
            if iv.len() != 16 {
                return Err(AppError::Crypto("Invalid AES-CBC IV length".into()));
            }
            let decryptor = Aes256CbcDec::new_from_slices(master_key, iv)
                .map_err(|e| AppError::Crypto(format!("AES-CBC init failed: {e}")))?;
            let mut buf = encrypted.to_vec();
            let decrypted = decryptor
                .decrypt_padded_mut::<Pkcs7>(&mut buf)
                .map_err(|_| {
                    AppError::InvalidCredentials(
                        "Invalid KeePass master password or keyfile".into(),
                    )
                })?;
            Ok(decrypted.to_vec())
        }
        OuterCipher::ChaCha20 => {
            if iv.len() != 12 {
                return Err(AppError::Crypto("Invalid ChaCha20 IV length".into()));
            }
            let mut nonce = [0u8; 12];
            nonce.copy_from_slice(iv);
            let mut buf = encrypted.to_vec();
            ChaCha20::new(master_key, &nonce).apply_keystream(&mut buf);
            Ok(buf)
        }
    }
}

fn encrypt_outer_payload_aes_cbc(
    master_key: &[u8; 32],
    iv: &[u8; 16],
    plaintext: &[u8],
) -> Result<Vec<u8>, AppError> {
    let encryptor = Aes256CbcEnc::new_from_slices(master_key, iv)
        .map_err(|e| AppError::Crypto(format!("AES-CBC init failed: {e}")))?;
    let mut buf = vec![0u8; plaintext.len() + 16];
    buf[..plaintext.len()].copy_from_slice(plaintext);
    let encrypted = encryptor
        .encrypt_padded_mut::<Pkcs7>(&mut buf, plaintext.len())
        .map_err(|e| AppError::Crypto(format!("AES-CBC padding error: {e}")))?;
    Ok(encrypted.to_vec())
}

fn make_inner_cipher(stream_id: u32, raw_key: &[u8]) -> Result<InnerStreamCipher, AppError> {
    match stream_id {
        0 => Ok(InnerStreamCipher::None),
        2 => {
            // Salsa20/20 (KDBX3 uses ID 2 for Salsa20; KDBX4 uses ID 1 for Salsa20 or ID 2? Wait:
            // Standard KeePass spec: InnerRandomStreamID: 0=None, 1=ArcFourVariant(unsupported), 2=Salsa20, 3=ChaCha20!)
            let mut hasher = Sha256::new();
            hasher.update(raw_key);
            let mut key = Zeroizing::new([0u8; 32]);
            key.copy_from_slice(&hasher.finalize());
            Ok(InnerStreamCipher::Salsa20(Salsa20::new(
                &key,
                &SALSA20_FIXED_IV,
            )))
        }
        3 => {
            let mut hasher = Sha512::new();
            hasher.update(raw_key);
            let digest = hasher.finalize();
            let mut key = Zeroizing::new([0u8; 32]);
            key.copy_from_slice(&digest[0..32]);
            let mut nonce = [0u8; 12];
            nonce.copy_from_slice(&digest[32..44]);
            Ok(InnerStreamCipher::ChaCha20(ChaCha20::new(&key, &nonce)))
        }
        other => Err(AppError::Crypto(format!(
            "Unsupported KeePass inner stream cipher ID: {other}"
        ))),
    }
}

/// Parses and decrypts a KDBX 3.1 or KDBX 4.x byte slice into a [`KeePassDatabase`].
pub fn decode_kdbx(
    data: &[u8],
    password: &str,
    keyfile_bytes: Option<&[u8]>,
) -> Result<KeePassDatabase, AppError> {
    if data.len() < 12 {
        return Err(AppError::Validation(
            "File is too small to be a valid KDBX database".into(),
        ));
    }
    if data[0..4] != KDBX_MAGIC_1 || data[4..8] != KDBX_MAGIC_2 {
        return Err(AppError::Validation(
            "Not a valid KeePass (.kdbx) file".into(),
        ));
    }

    let _minor = u16::from_le_bytes([data[8], data[9]]);
    let major = u16::from_le_bytes([data[10], data[11]]);

    let keyfile_hash = match keyfile_bytes {
        Some(bytes) => Some(parse_keyfile(bytes)?),
        None => None,
    };

    match major {
        4 => decode_kdbx4(data, password, keyfile_hash.as_deref()),
        3 => decode_kdbx3(data, password, keyfile_hash.as_deref()),
        other => Err(AppError::Crypto(format!(
            "Unsupported KDBX format version: {other}"
        ))),
    }
}

fn decode_kdbx4(
    data: &[u8],
    password: &str,
    keyfile_hash: Option<&[u8; 32]>,
) -> Result<KeePassDatabase, AppError> {
    let mut pos = 12;
    let mut cipher_id = [0u8; 16];
    let mut compression = 0u32;
    let mut master_seed = Vec::new();
    let mut iv = Vec::new();
    let mut kdf_params_raw = Vec::new();

    loop {
        if pos >= data.len() {
            return Err(AppError::Crypto("Truncated KDBX4 header".into()));
        }
        let field_id = data[pos];
        pos += 1;
        if pos + 4 > data.len() {
            return Err(AppError::Crypto("Truncated KDBX4 header length".into()));
        }
        let field_len =
            u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if pos + field_len > data.len() {
            return Err(AppError::Crypto("Truncated KDBX4 header field".into()));
        }
        let field_data = &data[pos..pos + field_len];
        pos += field_len;

        match field_id {
            0 => break,
            2 if field_len == 16 => cipher_id.copy_from_slice(field_data),
            3 if field_len == 4 => {
                compression = u32::from_le_bytes([
                    field_data[0],
                    field_data[1],
                    field_data[2],
                    field_data[3],
                ]);
            }
            4 => master_seed = field_data.to_vec(),
            7 => iv = field_data.to_vec(),
            11 => kdf_params_raw = field_data.to_vec(),
            _ => {}
        }
    }

    let header_end = pos;
    let header_bytes = &data[..header_end];

    if pos + 64 > data.len() {
        return Err(AppError::Crypto("Missing KDBX4 header checksums".into()));
    }
    let expected_header_sha = &data[pos..pos + 32];
    pos += 32;
    let expected_header_hmac = &data[pos..pos + 32];
    pos += 32;

    let mut sha = Sha256::new();
    sha.update(header_bytes);
    let actual_header_sha = sha.finalize();
    if actual_header_sha
        .as_slice()
        .ct_eq(expected_header_sha)
        .unwrap_u8()
        != 1
    {
        return Err(AppError::Crypto(
            "KDBX4 header SHA-256 mismatch (corrupted file)".into(),
        ));
    }

    let outer_cipher = if cipher_id == CIPHER_AES256_CBC {
        OuterCipher::Aes256Cbc
    } else if cipher_id == CIPHER_CHACHA20 {
        OuterCipher::ChaCha20
    } else {
        return Err(AppError::Crypto("Unsupported KDBX4 outer cipher".into()));
    };

    let kdf_dict = parse_variant_dict(&kdf_params_raw)?;

    // Try primary composite key (password + optional keyfile). If password is empty and keyfile
    // is present, also try keyfile-only if the first attempt fails HMAC verification.
    let mut key_candidates = vec![build_composite_key(Some(password), keyfile_hash)];
    if password.is_empty() && keyfile_hash.is_some() {
        key_candidates.push(build_composite_key(None, keyfile_hash));
    }

    type MatchedKdbx4Keys = (Zeroizing<[u8; 32]>, Zeroizing<[u8; 64]>);
    let mut matched_keys: Option<MatchedKdbx4Keys> = None;
    for composite in key_candidates {
        let transformed = apply_kdbx4_kdf(&composite, &kdf_dict)?;

        let mut master_hasher = Sha256::new();
        master_hasher.update(&master_seed);
        master_hasher.update(*transformed);
        let mut master_key = Zeroizing::new([0u8; 32]);
        master_key.copy_from_slice(&master_hasher.finalize());

        let mut hmac_hasher = Sha512::new();
        hmac_hasher.update(&master_seed);
        hmac_hasher.update(*transformed);
        hmac_hasher.update([0x01u8]);
        let mut hmac_key_64 = Zeroizing::new([0u8; 64]);
        hmac_key_64.copy_from_slice(&hmac_hasher.finalize());

        let hdr_hmac_key = derive_block_hmac_key(u64::MAX, &hmac_key_64);
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&*hdr_hmac_key)
            .map_err(|e| AppError::Crypto(format!("HMAC init error: {e}")))?;
        mac.update(header_bytes);
        let actual_hmac = mac.finalize().into_bytes();

        if actual_hmac
            .as_slice()
            .ct_eq(expected_header_hmac)
            .unwrap_u8()
            == 1
        {
            matched_keys = Some((master_key, hmac_key_64));
            break;
        }
    }

    let (master_key, hmac_key_64) = matched_keys.ok_or_else(|| {
        AppError::InvalidCredentials("Invalid KeePass master password or keyfile".into())
    })?;

    // Read HMAC-authenticated block stream.
    let mut encrypted_payload = Vec::new();
    let mut block_index: u64 = 0;
    loop {
        if pos + 36 > data.len() {
            return Err(AppError::Crypto("Truncated KDBX4 HMAC block".into()));
        }
        let block_hmac = &data[pos..pos + 32];
        pos += 32;
        let len_bytes = &data[pos..pos + 4];
        let block_len =
            u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]) as usize;
        pos += 4;
        if pos + block_len > data.len() {
            return Err(AppError::Crypto("Truncated KDBX4 block payload".into()));
        }
        let block_data = &data[pos..pos + block_len];
        pos += block_len;

        let block_key = derive_block_hmac_key(block_index, &hmac_key_64);
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&*block_key)
            .map_err(|e| AppError::Crypto(format!("HMAC init error: {e}")))?;
        mac.update(&block_index.to_le_bytes());
        mac.update(len_bytes);
        mac.update(block_data);
        let actual_block_hmac = mac.finalize().into_bytes();
        if actual_block_hmac.as_slice().ct_eq(block_hmac).unwrap_u8() != 1 {
            return Err(AppError::Crypto(
                "KDBX4 data block HMAC verification failed".into(),
            ));
        }

        if block_len == 0 {
            break;
        }
        encrypted_payload.extend_from_slice(block_data);
        block_index = block_index.wrapping_add(1);
    }

    let decrypted = decrypt_outer_payload(outer_cipher, &master_key, &iv, &encrypted_payload)?;
    let decompressed = match compression {
        0 => decrypted,
        1 => {
            let mut decoder = GzDecoder::new(&decrypted[..]);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|e| AppError::Crypto(format!("KDBX4 GZip decompression failed: {e}")))?;
            out
        }
        other => {
            return Err(AppError::Crypto(format!(
                "Unsupported KDBX4 compression flag: {other}"
            )))
        }
    };

    // Parse KDBX4 Inner Header.
    let mut inner_pos = 0;
    let mut inner_stream_id = 0u32;
    let mut inner_stream_key = Zeroizing::new(Vec::new());
    let mut inner_binaries = Vec::new();
    let mut binary_idx = 0usize;

    loop {
        if inner_pos + 5 > decompressed.len() {
            return Err(AppError::Crypto("Truncated KDBX4 inner header".into()));
        }
        let id = decompressed[inner_pos];
        inner_pos += 1;
        let len = u32::from_le_bytes([
            decompressed[inner_pos],
            decompressed[inner_pos + 1],
            decompressed[inner_pos + 2],
            decompressed[inner_pos + 3],
        ]) as usize;
        inner_pos += 4;
        if inner_pos + len > decompressed.len() {
            return Err(AppError::Crypto(
                "Truncated KDBX4 inner header field".into(),
            ));
        }
        let val = &decompressed[inner_pos..inner_pos + len];
        inner_pos += len;

        match id {
            0 => break,
            1 if len == 4 => {
                inner_stream_id = u32::from_le_bytes([val[0], val[1], val[2], val[3]]);
            }
            2 => *inner_stream_key = val.to_vec(),
            3 if !val.is_empty() => {
                inner_binaries.push(KeePassBinary {
                    id: binary_idx.to_string(),
                    compressed: false,
                    data: val[1..].to_vec(),
                });
                binary_idx += 1;
            }
            _ => {}
        }
    }

    let mut inner_cipher = make_inner_cipher(inner_stream_id, &inner_stream_key)?;
    let xml_bytes = &decompressed[inner_pos..];
    KeePassDatabase::from_xml_bytes(xml_bytes, &mut inner_cipher, inner_binaries)
}

fn apply_kdbx4_kdf(
    composite_key: &[u8; 32],
    kdf_dict: &HashMap<String, VariantValue>,
) -> Result<Zeroizing<[u8; 32]>, AppError> {
    let Some(VariantValue::Bytes(uuid_bytes)) = kdf_dict.get("$UUID") else {
        return Err(AppError::Crypto("Missing KDF UUID in KDBX4 header".into()));
    };

    if uuid_bytes.as_slice() == KDF_ARGON2D || uuid_bytes.as_slice() == KDF_ARGON2ID {
        let alg = if uuid_bytes.as_slice() == KDF_ARGON2D {
            Algorithm::Argon2d
        } else {
            Algorithm::Argon2id
        };
        let Some(VariantValue::Bytes(salt)) = kdf_dict.get("S") else {
            return Err(AppError::Crypto("Missing Argon2 salt".into()));
        };
        let Some(VariantValue::UInt64(memory)) = kdf_dict.get("M") else {
            return Err(AppError::Crypto("Missing Argon2 memory".into()));
        };
        let Some(VariantValue::UInt64(iterations)) = kdf_dict.get("I") else {
            return Err(AppError::Crypto("Missing Argon2 iterations".into()));
        };
        let Some(VariantValue::UInt32(parallelism)) = kdf_dict.get("P") else {
            return Err(AppError::Crypto("Missing Argon2 parallelism".into()));
        };
        argon2_kdf_transform(composite_key, alg, salt, *memory, *iterations, *parallelism)
    } else if uuid_bytes.as_slice() == KDF_AES {
        let Some(VariantValue::Bytes(seed)) = kdf_dict.get("S") else {
            return Err(AppError::Crypto("Missing AES-KDF seed".into()));
        };
        let Some(VariantValue::UInt64(rounds)) = kdf_dict.get("R") else {
            return Err(AppError::Crypto("Missing AES-KDF rounds".into()));
        };
        aes_kdf_transform(composite_key, seed, *rounds)
    } else {
        Err(AppError::Crypto("Unsupported KDBX4 KDF algorithm".into()))
    }
}

fn decode_kdbx3(
    data: &[u8],
    password: &str,
    keyfile_hash: Option<&[u8; 32]>,
) -> Result<KeePassDatabase, AppError> {
    let mut pos = 12;
    let mut cipher_id = [0u8; 16];
    let mut compression = 0u32;
    let mut master_seed = Vec::new();
    let mut transform_seed = Vec::new();
    let mut transform_rounds = 0u64;
    let mut iv = Vec::new();
    let mut protected_stream_key = Zeroizing::new(Vec::new());
    let mut stream_start_bytes = Vec::new();
    let mut inner_stream_id = 0u32;

    loop {
        if pos + 3 > data.len() {
            return Err(AppError::Crypto("Truncated KDBX3 header".into()));
        }
        let field_id = data[pos];
        pos += 1;
        let field_len = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2;
        if pos + field_len > data.len() {
            return Err(AppError::Crypto("Truncated KDBX3 header field".into()));
        }
        let field_data = &data[pos..pos + field_len];
        pos += field_len;

        match field_id {
            0 => break,
            2 if field_len == 16 => cipher_id.copy_from_slice(field_data),
            3 if field_len == 4 => {
                compression = u32::from_le_bytes([
                    field_data[0],
                    field_data[1],
                    field_data[2],
                    field_data[3],
                ]);
            }
            4 => master_seed = field_data.to_vec(),
            5 => transform_seed = field_data.to_vec(),
            6 if field_len == 8 => {
                transform_rounds = u64::from_le_bytes([
                    field_data[0],
                    field_data[1],
                    field_data[2],
                    field_data[3],
                    field_data[4],
                    field_data[5],
                    field_data[6],
                    field_data[7],
                ]);
            }
            7 => iv = field_data.to_vec(),
            8 => *protected_stream_key = field_data.to_vec(),
            9 => stream_start_bytes = field_data.to_vec(),
            10 if field_len == 4 => {
                inner_stream_id = u32::from_le_bytes([
                    field_data[0],
                    field_data[1],
                    field_data[2],
                    field_data[3],
                ]);
            }
            _ => {}
        }
    }

    let outer_cipher = if cipher_id == CIPHER_AES256_CBC {
        OuterCipher::Aes256Cbc
    } else if cipher_id == CIPHER_CHACHA20 {
        OuterCipher::ChaCha20
    } else {
        return Err(AppError::Crypto("Unsupported KDBX3 outer cipher".into()));
    };

    let mut key_candidates = vec![build_composite_key(Some(password), keyfile_hash)];
    if password.is_empty() && keyfile_hash.is_some() {
        key_candidates.push(build_composite_key(None, keyfile_hash));
    }

    let mut decrypted_payload = None;
    for composite in key_candidates {
        let transformed = aes_kdf_transform(&composite, &transform_seed, transform_rounds)?;
        let mut master_hasher = Sha256::new();
        master_hasher.update(&master_seed);
        master_hasher.update(*transformed);
        let mut master_key = Zeroizing::new([0u8; 32]);
        master_key.copy_from_slice(&master_hasher.finalize());

        if let Ok(decrypted) = decrypt_outer_payload(outer_cipher, &master_key, &iv, &data[pos..]) {
            if decrypted.len() >= 32 && decrypted[..32].ct_eq(&stream_start_bytes).unwrap_u8() == 1
            {
                decrypted_payload = Some(decrypted);
                break;
            }
        }
    }

    let decrypted = decrypted_payload.ok_or_else(|| {
        AppError::InvalidCredentials("Invalid KeePass master password or keyfile".into())
    })?;

    // Parse KDBX3 hashed-block stream after the 32-byte stream_start_bytes.
    let mut bpos = 32;
    let mut xml_compressed = Vec::new();
    while bpos + 40 <= decrypted.len() {
        bpos += 4; // block index
        let expected_hash = &decrypted[bpos..bpos + 32];
        bpos += 32;
        let block_len = u32::from_le_bytes([
            decrypted[bpos],
            decrypted[bpos + 1],
            decrypted[bpos + 2],
            decrypted[bpos + 3],
        ]) as usize;
        bpos += 4;
        if block_len == 0 {
            break;
        }
        if bpos + block_len > decrypted.len() {
            return Err(AppError::Crypto("Truncated KDBX3 hashed block".into()));
        }
        let block = &decrypted[bpos..bpos + block_len];
        bpos += block_len;

        let mut sha = Sha256::new();
        sha.update(block);
        if sha.finalize().as_slice().ct_eq(expected_hash).unwrap_u8() != 1 {
            return Err(AppError::Crypto("KDBX3 block hash mismatch".into()));
        }
        xml_compressed.extend_from_slice(block);
    }

    let xml_bytes = match compression {
        0 => xml_compressed,
        1 => {
            let mut decoder = GzDecoder::new(&xml_compressed[..]);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|e| AppError::Crypto(format!("KDBX3 GZip decompression failed: {e}")))?;
            out
        }
        other => {
            return Err(AppError::Crypto(format!(
                "Unsupported KDBX3 compression flag: {other}"
            )))
        }
    };

    let mut inner_cipher = make_inner_cipher(inner_stream_id, &protected_stream_key)?;
    KeePassDatabase::from_xml_bytes(&xml_bytes, &mut inner_cipher, Vec::new())
}

/// Encodes a [`KeePassDatabase`] into a KDBX 4.0 binary payload (Argon2id + AES-256-CBC + GZip + ChaCha20 inner stream).
pub fn encode_kdbx4(
    db: &KeePassDatabase,
    password: &str,
    keyfile_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, AppError> {
    let mut rng = rand::thread_rng();

    let mut master_seed = [0u8; 32];
    let mut kdf_salt = [0u8; 32];
    let mut iv = [0u8; 16];
    let mut inner_stream_key = Zeroizing::new([0u8; 64]);
    rng.fill_bytes(&mut master_seed);
    rng.fill_bytes(&mut kdf_salt);
    rng.fill_bytes(&mut iv);
    rng.fill_bytes(&mut *inner_stream_key);

    let keyfile_hash = match keyfile_bytes {
        Some(bytes) => Some(parse_keyfile(bytes)?),
        None => None,
    };
    let composite = build_composite_key(Some(password), keyfile_hash.as_deref());

    let parallelism: u32 = 2;
    let memory_bytes: u64 = 64 * 1024 * 1024;
    let iterations: u64 = 2;
    let transformed = argon2_kdf_transform(
        &composite,
        Algorithm::Argon2id,
        &kdf_salt,
        memory_bytes,
        iterations,
        parallelism,
    )?;

    let mut master_hasher = Sha256::new();
    master_hasher.update(master_seed);
    master_hasher.update(*transformed);
    let mut master_key = Zeroizing::new([0u8; 32]);
    master_key.copy_from_slice(&master_hasher.finalize());

    let mut hmac_hasher = Sha512::new();
    hmac_hasher.update(master_seed);
    hmac_hasher.update(*transformed);
    hmac_hasher.update([0x01u8]);
    let mut hmac_key_64 = Zeroizing::new([0u8; 64]);
    hmac_key_64.copy_from_slice(&hmac_hasher.finalize());

    let kdf_dict_bytes =
        serialize_variant_dict_argon2id(&kdf_salt, parallelism, memory_bytes, iterations);

    let mut out = Vec::new();
    out.extend_from_slice(&KDBX_MAGIC_1);
    out.extend_from_slice(&KDBX_MAGIC_2);
    out.extend_from_slice(&0u16.to_le_bytes()); // minor = 0
    out.extend_from_slice(&4u16.to_le_bytes()); // major = 4

    let write_hdr_field = |buf: &mut Vec<u8>, id: u8, val: &[u8]| {
        buf.push(id);
        buf.extend_from_slice(&(val.len() as u32).to_le_bytes());
        buf.extend_from_slice(val);
    };

    write_hdr_field(&mut out, 2, &CIPHER_AES256_CBC);
    write_hdr_field(&mut out, 3, &1u32.to_le_bytes()); // GZip
    write_hdr_field(&mut out, 4, &master_seed);
    write_hdr_field(&mut out, 7, &iv);
    write_hdr_field(&mut out, 11, &kdf_dict_bytes);
    write_hdr_field(&mut out, 0, &[]); // EndOfHeader

    let mut sha = Sha256::new();
    sha.update(&out);
    let header_sha = sha.finalize();

    let hdr_hmac_key = derive_block_hmac_key(u64::MAX, &hmac_key_64);
    let mut hdr_mac = <HmacSha256 as Mac>::new_from_slice(&*hdr_hmac_key)
        .map_err(|e| AppError::Crypto(format!("HMAC init error: {e}")))?;
    hdr_mac.update(&out);
    let header_hmac = hdr_mac.finalize().into_bytes();

    out.extend_from_slice(&header_sha);
    out.extend_from_slice(&header_hmac);

    // Build inner header + XML.
    let mut inner_cipher = make_inner_cipher(3, &*inner_stream_key)?;
    let xml_bytes = db.to_xml_bytes(&mut inner_cipher)?;

    let mut inner_plain = Vec::new();
    inner_plain.push(1); // InnerRandomStreamID
    inner_plain.extend_from_slice(&4u32.to_le_bytes());
    inner_plain.extend_from_slice(&3u32.to_le_bytes()); // ChaCha20
    inner_plain.push(2); // InnerRandomStreamKey
    inner_plain.extend_from_slice(&(inner_stream_key.len() as u32).to_le_bytes());
    inner_plain.extend_from_slice(&*inner_stream_key);
    inner_plain.push(0); // EndOfHeader
    inner_plain.extend_from_slice(&0u32.to_le_bytes());
    inner_plain.extend_from_slice(&xml_bytes);

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&inner_plain)
        .map_err(|e| AppError::Internal(format!("GZip compression error: {e}")))?;
    let compressed = encoder
        .finish()
        .map_err(|e| AppError::Internal(format!("GZip finish error: {e}")))?;

    let encrypted = encrypt_outer_payload_aes_cbc(&master_key, &iv, &compressed)?;

    // Write single data block + terminating empty block in HMAC stream.
    let block_index: u64 = 0;
    let block_len_bytes = (encrypted.len() as u32).to_le_bytes();
    let block_key = derive_block_hmac_key(block_index, &hmac_key_64);
    let mut block_mac = <HmacSha256 as Mac>::new_from_slice(&*block_key)
        .map_err(|e| AppError::Crypto(format!("HMAC init error: {e}")))?;
    block_mac.update(&block_index.to_le_bytes());
    block_mac.update(&block_len_bytes);
    block_mac.update(&encrypted);
    out.extend_from_slice(&block_mac.finalize().into_bytes());
    out.extend_from_slice(&block_len_bytes);
    out.extend_from_slice(&encrypted);

    // Terminating zero-length HMAC block.
    let end_index: u64 = 1;
    let end_len_bytes = 0u32.to_le_bytes();
    let end_key = derive_block_hmac_key(end_index, &hmac_key_64);
    let mut end_mac = <HmacSha256 as Mac>::new_from_slice(&*end_key)
        .map_err(|e| AppError::Crypto(format!("HMAC init error: {e}")))?;
    end_mac.update(&end_index.to_le_bytes());
    end_mac.update(&end_len_bytes);
    out.extend_from_slice(&end_mac.finalize().into_bytes());
    out.extend_from_slice(&end_len_bytes);

    Ok(out)
}
