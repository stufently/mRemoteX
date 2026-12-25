use super::*;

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
