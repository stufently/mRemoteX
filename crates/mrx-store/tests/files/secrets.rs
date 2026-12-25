use super::*;

#[test]
fn secrets_are_read_as_they_were_written() {
    let values = ["", "hunter2", "Щука \"\\\u{1}", "x\u{1F600}y"];
    let secrets: Secrets = (1..)
        .map(secret_id)
        .zip(values.map(SecretString::from))
        .collect();
    let json = secrets_to_json(&secrets).unwrap();
    // It never grew, so there is no copy of it in freed memory.
    assert_eq!(json.len(), json.capacity());
    let read = secrets_from_json(&json).unwrap();
    assert!(read == secrets);
    let second = read.get(secret_id(2)).unwrap();
    assert_eq!(second.expose_secret(), "hunter2");
}

#[test]
fn strange_secrets_are_damaged() {
    let secret = |number, value: &str| json!({"id": uuid(number), "value": value});
    let read = |secrets: Value| {
        let file = json!({"version": 1, "secrets": secrets}).to_string();
        secrets_from_json(file.as_bytes()).map(|secrets| secrets.iter().count())
    };
    assert_eq!(
        read(json!([secret(1, "aHVudGVyMg=="), secret(2, "")])),
        Ok(2)
    );
    for secrets in [
        json!([secret(1, "aHVudGVyMg=="), secret(1, "")]),
        json!([secret(1, "hunter2!")]),
        json!([secret(1, "aHVudGVyMg")]),
        // Not UTF-8.
        json!([secret(1, "/w==")]),
    ] {
        assert_eq!(read(secrets), Err(FileError::Damaged(Place::Secrets)));
    }
}
