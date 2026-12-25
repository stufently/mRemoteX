use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use secrecy::SecretString;
use sha2::{Digest, Sha256};

use super::*;

const PASSWORD: &str = "пароль hunter2";
const PLAIN: &[u8] = b"{\"version\":1}";

fn password(text: &str) -> SecretString {
    SecretString::from(text)
}

fn vault() -> (Vec<u8>, DataKey) {
    let key = DataKey::random().unwrap();
    let slot = wrap_with_password(&key, &password(PASSWORD), Kdf::MIN).unwrap();
    (seal(Content::Vault, &slot, &key, PLAIN).unwrap(), key)
}

fn open(file: &[u8], key: &DataKey) -> Result<Zeroizing<Vec<u8>>, FileError> {
    read_header(file)?.expect(Content::Vault)?.open(key)
}

fn unlock(file: &[u8], text: &str) -> Result<DataKey, UnlockError> {
    let sealed = read_header(file).expect("a valid header");
    unwrap_with_password(sealed.slot(), &password(text))
}

fn is_damaged<T>(result: Result<T, FileError>) -> bool {
    matches!(result, Err(FileError::Damaged(_)))
}

/// As somebody would do who changes the file on purpose.
fn with_new_sum(mut file: Vec<u8>) -> Vec<u8> {
    file.truncate(file.len() - SUM);
    let sum = Sha256::digest(&file);
    file.extend_from_slice(&sum);
    file
}

/// A file with a valid sum and any header.
fn with_header(json: &str) -> Vec<u8> {
    let mut file = SIGNATURE.to_vec();
    file.extend(VERSION.to_le_bytes());
    file.extend(u32::try_from(json.len()).unwrap().to_le_bytes());
    file.extend(json.as_bytes());
    file.extend([0; NONCE + TAG + SUM]);
    with_new_sum(file)
}

fn argon2id(m_kib: u32, t: u32, p: u32) -> String {
    let (salt, nonce) = ("AAAAAAAAAAAAAAAAAAAAAA==", "AAAAAAAAAAAAAAAA");
    let wrapped = "A".repeat(64);
    format!(
        r#"{{"content":"vault","key":{{"argon2id":{{"m_kib":{m_kib},"t":{t},"p":{p},"salt":"{salt}","nonce":"{nonce}","wrapped":"{wrapped}"}}}}}}"#
    )
}

#[test]
fn vault_opens_only_with_its_password() {
    let (file, _) = vault();
    let key = unlock(&file, PASSWORD).expect("the right password");
    assert_eq!(*open(&file, &key).unwrap(), PLAIN);
    for wrong in ["", "пароль hunter3", "Пароль hunter2", "пароль hunter2 "] {
        assert_eq!(unlock(&file, wrong).err(), Some(UnlockError::WrongPassword));
    }
}

#[test]
fn every_changed_byte_is_noticed() {
    let (file, key) = vault();
    assert!(open(&with_new_sum(file.clone()), &key).is_ok());
    for at in 0..file.len() {
        // One bit can leave valid JSON, all bits cannot.
        for bits in [0x01, 0xff] {
            let mut changed = file.clone();
            changed[at] ^= bits;
            assert!(open(&changed, &key).is_err(), "byte {at}");
            if at < file.len() - SUM {
                assert!(
                    open(&with_new_sum(changed), &key).is_err(),
                    "byte {at}, new sum"
                );
            }
        }
    }
}

#[test]
fn a_changed_slot_does_not_give_the_key() {
    let (file, _) = vault();
    let slot = read_header(&file).unwrap().slot().clone();
    let changes: [fn(&mut KeySlot); 6] = [
        |slot| {
            if let KeySlot::Argon2id { kdf, .. } = slot {
                kdf.m_kib += 8
            }
        },
        |slot| {
            if let KeySlot::Argon2id { kdf, .. } = slot {
                kdf.t += 1
            }
        },
        |slot| {
            if let KeySlot::Argon2id { kdf, .. } = slot {
                kdf.p += 1
            }
        },
        |slot| {
            if let KeySlot::Argon2id { salt, .. } = slot {
                salt[0] ^= 1
            }
        },
        |slot| {
            if let KeySlot::Argon2id { nonce, .. } = slot {
                nonce[0] ^= 1
            }
        },
        |slot| {
            if let KeySlot::Argon2id { wrapped, .. } = slot {
                wrapped[0] ^= 1
            }
        },
    ];
    for change in changes {
        let mut changed = slot.clone();
        change(&mut changed);
        let result = unwrap_with_password(&changed, &password(PASSWORD));
        assert_eq!(result.err(), Some(UnlockError::WrongPassword));
    }
    let dpapi = KeySlot::Dpapi { blob: vec![1] };
    let result = unwrap_with_password(&dpapi, &password(PASSWORD));
    assert_eq!(result.err(), Some(UnlockError::WrongPassword));
}

#[test]
fn cut_file_is_damaged() {
    let (file, key) = vault();
    for len in 0..file.len() {
        assert!(is_damaged(open(&file[..len], &key)), "{len} bytes");
        if len >= SUM {
            let cut = with_new_sum(file[..len].to_vec());
            // A very short one has a part of the sum where the version was.
            assert!(open(&cut, &key).is_err(), "{len} bytes, new sum");
        }
    }
}

#[test]
fn newer_version_is_named_before_anything_else() {
    let mut file = SIGNATURE.to_vec();
    file.extend(2_u32.to_le_bytes());
    file.extend(b"nobody knows what is here");
    assert_eq!(
        read_header(&file).err(),
        Some(FileError::Newer { version: 2 })
    );

    file[8] = 0;
    let damaged = FileError::Damaged(Place::Version);
    assert_eq!(read_header(&file).err(), Some(damaged));
}

#[test]
fn foreign_kdf_numbers_do_not_take_memory() {
    let Kdf { m_kib, t, p } = Kdf::MIN;
    let allowed = [(m_kib, t, p), (1 << 20, 16, 4)];
    for (m_kib, t, p) in allowed {
        assert!(read_header(&with_header(&argon2id(m_kib, t, p))).is_ok());
    }
    let refused = [
        (u32::MAX, t, p),
        ((1 << 20) + 1, t, p),
        (m_kib - 1, t, p),
        (m_kib, 0, p),
        (m_kib, 17, p),
        (m_kib, u32::MAX, p),
        (m_kib, t, 0),
        (m_kib, t, 5),
    ];
    for (m_kib, t, p) in refused {
        let file = with_header(&argon2id(m_kib, t, p));
        let kdf = Kdf { m_kib, t, p };
        let slot = KeySlot::Argon2id {
            kdf,
            salt: [0; 16],
            nonce: [0; NONCE],
            wrapped: [0; 48],
        };
        let key = DataKey::random().unwrap();

        let start = Instant::now();
        let damaged = FileError::Damaged(Place::Header);
        assert_eq!(read_header(&file).err(), Some(damaged), "{kdf:?}");
        let result = unwrap_with_password(&slot, &password(PASSWORD));
        assert_eq!(result.err(), Some(UnlockError::NoMemory));
        assert!(start.elapsed() < Duration::from_millis(100), "{kdf:?}");

        // Nor does the program write what it would not read.
        let wrapped = wrap_with_password(&key, &password(PASSWORD), kdf);
        assert_eq!(wrapped.err(), Some(SealError::BadSlot));
        let sealed = seal(Content::Vault, &slot, &key, PLAIN);
        assert_eq!(sealed.err(), Some(SealError::BadSlot));
    }
}

#[test]
fn a_strange_header_is_damaged() {
    let good = argon2id(19_456, 1, 1);
    let strange = [
        "",
        "{}",
        r#"{"content":"vault"}"#,
        r#"{"content":"other","key":{"dpapi":"AAAA"}}"#,
        r#"{"content":"vault","key":{"dpapi":"not base64!"}}"#,
        r#"{"content":"vault","key":{"dpapi":"AAAA"},"more":1}"#,
        &good.replace("\"t\"", "\"more\":1,\"t\""),
        &good.replace("AAAA==", "=="),
        &format!("{good} x"),
    ];
    for json in strange {
        let damaged = FileError::Damaged(Place::Header);
        assert_eq!(
            read_header(&with_header(json)).err(),
            Some(damaged),
            "{json}"
        );
    }
    // The length of the header leads out of the file.
    let mut file = with_header(&good);
    file[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(is_damaged(read_header(&with_new_sum(file))));
}

#[test]
fn a_header_has_a_limit() {
    let key = DataKey::random().unwrap();
    let slot = |len| KeySlot::Dpapi { blob: vec![0; len] };
    let sealed = seal(Content::Secrets, &slot(49_000), &key, PLAIN).unwrap();
    assert!(read_header(&sealed).is_ok());
    let sealed = seal(Content::Secrets, &slot(50_000), &key, PLAIN);
    assert_eq!(sealed.err(), Some(SealError::BadSlot));

    let blob = "A".repeat(MAX_HEADER);
    let long = format!(r#"{{"content":"secrets","key":{{"dpapi":"{blob}"}}}}"#);
    assert!(is_damaged(read_header(&with_header(&long))));
}

#[test]
fn secrets_file_is_not_a_vault() {
    let key = DataKey::random().unwrap();
    let slot = KeySlot::Dpapi {
        blob: b"from Windows".to_vec(),
    };
    let file = seal(Content::Secrets, &slot, &key, PLAIN).unwrap();
    assert!(is_damaged(open(&file, &key)));

    let sealed = read_header(&file).unwrap();
    assert!(*sealed.slot() == slot);
    let sealed = sealed.expect(Content::Secrets).unwrap();
    assert_eq!(*sealed.open(&key).unwrap(), PLAIN);
}

#[test]
fn two_seals_differ() {
    let password = password(PASSWORD);
    let key = DataKey::random().unwrap();
    let wrap = || match wrap_with_password(&key, &password, Kdf::MIN) {
        Ok(KeySlot::Argon2id { salt, nonce, .. }) => (salt, nonce),
        _ => panic!("another slot"),
    };
    let (one, two) = (wrap(), wrap());
    assert_ne!(one.0, two.0);
    assert_ne!(one.1, two.1);

    let slot = KeySlot::Dpapi { blob: vec![1] };
    let seal = || seal(Content::Vault, &slot, &key, PLAIN).unwrap();
    let nonce = |file: &[u8]| read_header(file).unwrap().nonce;
    assert_ne!(nonce(&seal()), nonce(&seal()));
    assert_ne!(key.expose(), DataKey::random().unwrap().expose());
}

#[test]
fn new_files_get_the_default_numbers() {
    let key = DataKey::random().unwrap();
    let slot = wrap_with_password(&key, &password(PASSWORD), Kdf::DEFAULT).unwrap();
    let file = seal(Content::Vault, &slot, &key, PLAIN).unwrap();
    let written = Kdf {
        m_kib: 131_072,
        t: 3,
        p: 1,
    };
    let sealed = read_header(&file).unwrap();
    assert!(matches!(sealed.slot(), KeySlot::Argon2id { kdf, .. } if *kdf == written));
    let key = unlock(&file, PASSWORD).expect("the right password");
    assert_eq!(*open(&file, &key).unwrap(), PLAIN);
}

#[test]
fn the_buffer_never_grows_and_never_exceeds_the_limit() {
    let (file, key) = vault();
    assert_eq!(file.len(), file.capacity());
    let around = file.len() - PLAIN.len();
    let slot = read_header(&file).unwrap().slot().clone();
    let plain = vec![0; MAX_FILE - around + 1];
    let sealed = seal(Content::Vault, &slot, &key, &plain);
    assert_eq!(sealed.err(), Some(SealError::TooLarge));

    let mut long = file;
    long.resize(MAX_FILE + 1, 0);
    let damaged = FileError::Damaged(Place::Size);
    assert_eq!(read_header(&long).err(), Some(damaged));
}

/// Made once by this program. If it does not open any more, the format has changed, and
/// so have the files of the users.
#[test]
fn version_1_vector_still_opens() {
    const VECTOR: &str = "TVJYU1RPUkUBAAAAzAAAAHsiY29udGVudCI6InZhdWx0Iiwia2V5Ijp7ImFyZ29uMmlkIjp7Im1fa2liIjoxOTQ1NiwidCI6MSwicCI6MSwic2FsdCI6IjROSGU1eWxIS2o2UlFWS3RXc0tsclE9PSIsIm5vbmNlIjoiVWJPRW5zNTNMMVlaSmtoeSIsIndyYXBwZWQiOiJERnY4RkpDOWZQc0owMmdtT0FmWEJuLzRiN0Z6M2dXaHg2QUE1czJHaWZBaEd6NDNqSGdGUmx0am5JSTBuMDE1In19faIP4hrdgJ0zn8mEaTn44WJSAcpCU40TiR5ALTLQgT7w+UfBnXDbzfwA0xQzv3vMOtWn++IP14AeTbG+R5X2eKGTAspqpZMnDKs=";
    let file = STANDARD.decode(VECTOR).unwrap();
    let key = unlock(&file, PASSWORD).expect("the password of the vector");
    assert_eq!(*open(&file, &key).unwrap(), PLAIN);
}

#[test]
fn errors_have_no_keys_and_no_text() {
    let (file, _) = vault();
    let other = DataKey::random().unwrap();
    let error = open(&file, &other).unwrap_err();
    assert_eq!(format!("{error}"), "the file is damaged: content");
    assert_eq!(format!("{error:?}"), "Damaged(Content)");
    assert!(DataKey::from_bytes(&[0; 31]).is_none());
    assert!(DataKey::from_bytes(&[0; 33]).is_none());
}
