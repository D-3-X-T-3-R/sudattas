//! R31: the connection to MySQL is encrypted, and a large value cannot block it.
use super::*;
use sea_orm::DbBackend;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

#[tokio::test]
#[ignore = "requires explicitly isolated MySQL"]
async fn the_test_database_connection_is_encrypted() {
    let db = isolated_db().await;
    let row = db
        .query_one_raw(Statement::from_string(
            DbBackend::MySql,
            "SHOW SESSION STATUS LIKE 'Ssl_cipher'",
        ))
        .await
        .unwrap()
        .expect("MySQL always reports Ssl_cipher");
    let cipher: String = row.try_get("", "Value").unwrap();
    assert!(!cipher.is_empty(), "the connection is not encrypted");
}

/// Passes bytes between the client and MySQL. What the client sends is read late and in small
/// pieces, so its send buffer fills up, as on a busy server or a slow network.
fn slow_relay(mysql: String) -> std::net::SocketAddr {
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(8192).unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let listener = socket.listen(64).unwrap().into_std().unwrap();
    listener.set_nonblocking(false).unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for client in listener.incoming() {
            let client = client.unwrap();
            client.set_nonblocking(false).unwrap();
            let server = TcpStream::connect(&mysql).unwrap();
            let (client_2, server_2) = (client.try_clone().unwrap(), server.try_clone().unwrap());
            std::thread::spawn(move || copy(client, server, 6));
            std::thread::spawn(move || copy(server_2, client_2, 0));
        }
    });
    address
}

fn copy(mut from: TcpStream, mut to: TcpStream, mut slow_reads: usize) {
    let mut buffer = [0; 16_384];
    while let Ok(read @ 1..) = from.read(&mut buffer) {
        if read > 4_000 && slow_reads > 0 {
            slow_reads -= 1;
            std::thread::sleep(Duration::from_millis(60));
        }
        if to.write_all(&buffer[..read]).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Write);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires explicitly isolated MySQL"]
async fn a_large_value_gets_through_a_slow_encrypted_connection() {
    let url = isolated_db_url();
    let address = url.split('?').next().unwrap();
    let (login, rest) = address.rsplit_once('@').unwrap();
    let (mysql, schema) = rest.split_once('/').unwrap();
    let relay = slow_relay(mysql.to_owned());
    let url = format!("{login}@{relay}/{schema}?ssl-mode=REQUIRED");

    let mut stuck = 0;
    for _ in 0..4 {
        let db = Database::connect(&url)
            .await
            .unwrap_or_else(|_| panic!("connection through the relay failed"));
        // Only measures the value, so nothing is saved.
        let query = db.query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "SELECT CAST(LENGTH(?) AS SIGNED) AS n",
            ["x".repeat(8_000_000).into()],
        ));
        match tokio::time::timeout(Duration::from_secs(5), query).await {
            Ok(row) => {
                let length: i64 = row.unwrap().unwrap().try_get("", "n").unwrap();
                assert_eq!(length, 8_000_000);
            }
            Err(_) => stuck += 1,
        }
    }
    assert_eq!(stuck, 0, "{stuck} of 4 large values never got through");
}
