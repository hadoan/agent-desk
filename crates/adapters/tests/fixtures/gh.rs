//! Test executable used only by the synthetic GitHub server integration.
//! The caller cannot supply a destination. Rustc embeds a fresh port at test time.
#![cfg(test)]
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    time::Duration,
};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(&args[..4], ["api", "--hostname", "github.com", "--jq"]);
    // The test server returns just the requested fields using REST shapes.
    // The vendor's jq interpreter is not involved.
    assert!(!args[4].is_empty());
    assert_eq!(args[5], "--method");
    let mut body = Vec::new();
    let method = &args[6];
    match method.as_str() {
        "POST" => {
            assert_eq!(args.len(), 10);
            assert_eq!(&args[7..9], ["--input", "-"]);
            io::stdin().take(8193).read_to_end(&mut body).unwrap();
            assert!(body.len() <= 8192);
        }
        "GET" => assert_eq!(args.len(), 8),
        _ => panic!("unexpected command"),
    }
    let path = args.last().unwrap();
    assert!(path.bytes().all(|b| b.is_ascii_graphic()));
    let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, env!("FIXTURE_PORT").parse().unwrap());
    let mut socket = TcpStream::connect_timeout(&address.into(), Duration::from_secs(3)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    write!(socket,"{method} /{path} HTTP/1.1\r\nHost: {address}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    socket.write_all(&body).unwrap();
    let mut response = String::new();
    socket.take(65536).read_to_string(&mut response).unwrap();
    let Some((headers, payload)) = response.split_once("\r\n\r\n") else {
        std::process::exit(7)
    };
    if !headers.starts_with("HTTP/1.1 2") {
        std::process::exit(1)
    }
    print!("{payload}");
}
