//! What the other tests learn from the log of the server. This needs no server of tests/fixture.

use std::fs::{File, OpenOptions};
use std::io::Write;

use tokio::net::{TcpListener, TcpStream};

use super::common::relay::Relay;

/// The system gives a port again after a while. An old login must not look like one of the
/// connection under test, and a login of that connection must not get lost.
#[tokio::test]
async fn an_earlier_connection_with_the_same_port_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sshd.log");
    // Whichever port the relay gets, somebody had it before.
    let mut old = String::new();
    for port in 1..=u16::MAX {
        old += &format!("Accepted password for mrx from 127.0.0.1 port {port} ssh2\n");
    }
    File::create(&path)
        .unwrap()
        .write_all(old.as_bytes())
        .unwrap();

    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = ("127.0.0.1".to_owned(), server.local_addr().unwrap().port());
    let relay = Relay::to(address, path.clone()).await;
    let _near = TcpStream::connect(("127.0.0.1", relay.port)).await.unwrap();
    let (_far, client) = server.accept().await.unwrap();
    let log = relay.log().await;
    assert_eq!(log.login_attempts(), [""; 0]);

    let own = format!(
        "Accepted password for mrx from 127.0.0.1 port {} ssh2",
        client.port()
    );
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{own}").unwrap();
    assert_eq!(log.login_attempts(), [own]);
}
