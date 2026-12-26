//! The check of the host key, without a server.

mod slow_disk;

use russh::keys::Certificate;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::*;
use crate::test_store::new_store;

// Made by ssh-keygen with throwaway keys.
const HOST_CERTIFICATE: &str = "ssh-ed25519-cert-v01@openssh.com AAAAIHNzaC1lZDI1NTE5LWNlcnQtdjAxQG9wZW5zc2guY29tAAAAIMirXcRI8XbeuNYFJNlRV4dfxjVRmDyMPgIXVxuZ2bM8AAAAIL0wwbp4pyG8ufoceWIKWRyex8+9MQr8kmthbtfX2kzVAAAAAAAAAAAAAAACAAAABHRlc3QAAAAKAAAABndlYi0wMQAAAAAAAAAA//////////8AAAAAAAAAAAAAAAAAAAAzAAAAC3NzaC1lZDI1NTE5AAAAIKZwvgRVb8tR/V0+fwP3mwA7a06eLjKsIjHXIo6lF49DAAAAUwAAAAtzc2gtZWQyNTUxOQAAAEDg7W9w9DxyQ9f28Rf8ki1kOuBtInHx1TLdp7C8zOQMr9YrB9tN/YvCHbAwUkUOGrz+hRUqZbDWxkjgKQ+efFoA host.pub";

struct TrustAll;

impl HostKeyPrompt for TrustAll {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        let _ = answer.send(true);
        receiver
    }
}

fn connector(port: u16, keys: &Arc<HostKeyStore>) -> Connector {
    Connector {
        host: HostId::new("web-01", port),
        keys: keys.clone(),
        prompt: Arc::new(TrustAll),
        timeouts: Timeouts {
            save: Duration::from_millis(200),
            ..Timeouts::default()
        },
        keepalive: None,
        deadline: Deadline::none(),
        end: CancellationToken::new(),
    }
}

/// While the user thinks, somebody else than russh waits for the end of the connection.
#[tokio::test]
async fn what_comes_during_a_question_is_kept() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let near = TcpStream::connect(listener.local_addr().unwrap());
    let (near, far) = tokio::join!(near, listener.accept());
    let mut far = far.unwrap().0;
    let mut stream = EndingStream::new(near.unwrap(), &CancellationToken::new());
    let incoming = stream.incoming();

    far.write_all(b"first ").await.unwrap();
    let pause = Duration::from_millis(200);
    assert!(timeout(pause, incoming.ended()).await.is_err());
    far.write_all(b"second ").await.unwrap();
    assert!(timeout(pause, incoming.ended()).await.is_err());
    let mut start = [0; 3];
    let read = timeout(pause * 10, stream.read_exact(&mut start)).await;
    read.expect("what came is there").unwrap();
    far.write_all(b"third").await.unwrap();
    drop(far);
    incoming.ended().await;
    let mut rest = String::new();
    stream.read_to_string(&mut rest).await.unwrap();
    assert_eq!((&start, &*rest), (b"fir", "st second third"));
}

#[tokio::test]
async fn host_certificate_is_refused_without_a_question() {
    let refusal = Refusal::default();
    let (file, keys) = new_store();
    let mut check = ServerCheck {
        connector: connector(22, &keys),
        refusal: refusal.clone(),
    };
    let certificate = Certificate::from_openssh(HOST_CERTIFICATE).unwrap();
    let accepted = check.check_server_key(&certificate.into()).await.unwrap();
    assert!(!accepted);
    assert!(matches!(refusal.take(), Some(SshError::HostKeyRejected)));
    assert_eq!(file.saves(), 0, "nothing is trusted");
}
