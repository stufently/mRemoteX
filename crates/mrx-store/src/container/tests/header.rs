use super::*;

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
