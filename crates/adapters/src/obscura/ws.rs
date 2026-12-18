//! Minimal RFC 6455 client for one private loopback CDP connection.
//! Text messages only. No extensions, no subprotocols, no TLS.
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
};

type Result<T> = std::result::Result<T, String>;
/// One screencast frame is far below this. Larger messages end the connection.
pub(crate) const MAX_MESSAGE: usize = 24 * 1024 * 1024;
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(TABLE[(n >> shift) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "random source unavailable")?;
    Ok(bytes)
}

pub(crate) struct Reader {
    half: OwnedReadHalf,
    partial: Option<Vec<u8>>,
}
pub(crate) struct Writer {
    half: OwnedWriteHalf,
}
pub(crate) enum Incoming {
    Text(String),
    Ping(Vec<u8>),
    Closed,
}

/// Connect, authenticate with the bearer token and upgrade. The token is sent
/// only in the request header of this loopback connection.
pub(crate) async fn connect(port: u16, path: &str, token: &str) -> Result<(Reader, Writer)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|_| "engine connection refused")?;
    stream.set_nodelay(true).ok();
    let key = base64(&random::<16>()?);
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: Bearer {token}\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|_| "engine handshake write")?;
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 8192 {
            return Err("engine handshake too large".into());
        }
        // A refusal can arrive as a reset once the status line was sent.
        match stream.read(&mut byte).await {
            Ok(1) => head.push(byte[0]),
            _ if head.starts_with(b"HTTP/1.1 ") && head.contains(&b'\n') => break,
            _ => return Err("engine refused the connection".into()),
        }
    }
    let head = String::from_utf8(head).map_err(|_| "engine handshake encoding")?;
    let status = head.lines().next().unwrap_or_default();
    if !status.starts_with("HTTP/1.1 101") {
        return Err(match status.split(' ').nth(1) {
            Some("401") => "engine refused the controller token".into(),
            Some("503") => "engine controller slot busy".into(),
            _ => "engine refused the upgrade".to_string(),
        });
    }
    let expected = base64(
        digest::digest(
            &digest::SHA1_FOR_LEGACY_USE_ONLY,
            format!("{key}{GUID}").as_bytes(),
        )
        .as_ref(),
    );
    let accepted = head.lines().any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            name.eq_ignore_ascii_case("sec-websocket-accept") && value.trim() == expected
        })
    });
    if !accepted {
        return Err("engine handshake not acknowledged".into());
    }
    let (read, write) = stream.into_split();
    Ok((
        Reader {
            half: read,
            partial: None,
        },
        Writer { half: write },
    ))
}

impl Writer {
    async fn frame(&mut self, opcode: u8, payload: &[u8]) -> Result<()> {
        let mask = random::<4>()?;
        let mut out = Vec::with_capacity(payload.len() + 14);
        out.push(0x80 | opcode);
        match payload.len() {
            n if n < 126 => out.push(0x80 | n as u8),
            n if n <= 0xffff => {
                out.push(0x80 | 126);
                out.extend((n as u16).to_be_bytes());
            }
            n => {
                out.push(0x80 | 127);
                out.extend((n as u64).to_be_bytes());
            }
        }
        out.extend(mask);
        out.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.half
            .write_all(&out)
            .await
            .map_err(|_| "engine connection lost".into())
    }
    pub(crate) async fn text(&mut self, text: &str) -> Result<()> {
        self.frame(1, text.as_bytes()).await
    }
    pub(crate) async fn pong(&mut self, payload: &[u8]) -> Result<()> {
        self.frame(10, &payload[..payload.len().min(125)]).await
    }
    pub(crate) async fn close(&mut self) {
        let _ = self.frame(8, &1000u16.to_be_bytes()).await;
        let _ = self.half.shutdown().await;
    }
}

impl Reader {
    /// Next complete message. Fragments are joined. Binary data is refused.
    pub(crate) async fn next(&mut self) -> Result<Incoming> {
        loop {
            let mut head = [0u8; 2];
            if self.half.read_exact(&mut head).await.is_err() {
                return Ok(Incoming::Closed);
            }
            let (fin, opcode) = (head[0] & 0x80 != 0, head[0] & 0x0f);
            if head[0] & 0x70 != 0 || head[1] & 0x80 != 0 {
                return Err("engine sent an invalid frame".into());
            }
            let mut len = u64::from(head[1] & 0x7f);
            if len == 126 {
                let mut b = [0u8; 2];
                self.read(&mut b).await?;
                len = u64::from(u16::from_be_bytes(b));
            } else if len == 127 {
                let mut b = [0u8; 8];
                self.read(&mut b).await?;
                len = u64::from_be_bytes(b);
            }
            let held = self.partial.as_ref().map_or(0, Vec::len);
            if len as usize > MAX_MESSAGE.saturating_sub(held) {
                return Err("engine message too large".into());
            }
            let mut payload = vec![0u8; len as usize];
            self.read(&mut payload).await?;
            match opcode {
                8 => return Ok(Incoming::Closed),
                9 if fin && payload.len() <= 125 => return Ok(Incoming::Ping(payload)),
                10 if fin => continue,
                1 if self.partial.is_none() => self.partial = Some(payload),
                0 if self.partial.is_some() => {
                    self.partial.as_mut().unwrap().extend(payload);
                }
                _ => return Err("engine sent an unsupported frame".into()),
            }
            if fin {
                return String::from_utf8(self.partial.take().unwrap_or_default())
                    .map(Incoming::Text)
                    .map_err(|_| "engine message encoding".into());
            }
        }
    }
    async fn read(&mut self, buf: &mut [u8]) -> Result<()> {
        self.half
            .read_exact(buf)
            .await
            .map(|_| ())
            .map_err(|_| "engine connection lost".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn base64_matches_reference_vectors() {
        for (raw, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(raw.as_bytes()), encoded);
        }
    }

    /// Fake server. Proves framing only, never engine behaviour.
    #[tokio::test]
    async fn masks_requests_joins_fragments_and_refuses_a_bad_token() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    s.read_exact(&mut b).await.unwrap();
                    head.push(b[0]);
                }
                let head = String::from_utf8(head).unwrap();
                if !head.contains("Authorization: Bearer good") {
                    s.write_all(b"HTTP/1.1 401 Unauthorized\r\n\r\n")
                        .await
                        .unwrap();
                    continue;
                }
                let key = head
                    .lines()
                    .find_map(|l| l.strip_prefix("Sec-WebSocket-Key: "))
                    .unwrap();
                let accept = base64(
                    digest::digest(
                        &digest::SHA1_FOR_LEGACY_USE_ONLY,
                        format!("{key}{GUID}").as_bytes(),
                    )
                    .as_ref(),
                );
                s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").as_bytes()).await.unwrap();
                let mut h = [0u8; 2];
                s.read_exact(&mut h).await.unwrap();
                assert_eq!(h[0], 0x81);
                assert_eq!(h[1] & 0x80, 0x80, "client frames are masked");
                let n = (h[1] & 0x7f) as usize;
                let mut mask = [0u8; 4];
                s.read_exact(&mut mask).await.unwrap();
                let mut body = vec![0u8; n];
                s.read_exact(&mut body).await.unwrap();
                for (i, b) in body.iter_mut().enumerate() {
                    *b ^= mask[i % 4];
                }
                assert_eq!(body, "hé".as_bytes());
                s.write_all(&[0x01, 2, b'a', b'b', 0x89, 1, b'p', 0x80, 1, b'c', 0x88, 0])
                    .await
                    .unwrap();
            }
        });
        assert_eq!(
            connect(port, "/devtools/browser", "bad")
                .await
                .err()
                .unwrap(),
            "engine refused the controller token"
        );
        let (mut r, mut w) = connect(port, "/devtools/browser", "good").await.unwrap();
        w.text("hé").await.unwrap();
        // A ping between fragments is surfaced without losing the partial text.
        assert!(matches!(r.next().await.unwrap(), Incoming::Ping(p) if p == b"p"));
        assert!(matches!(r.next().await.unwrap(), Incoming::Text(t) if t == "abc"));
        assert!(matches!(r.next().await.unwrap(), Incoming::Closed));
        w.pong(b"p").await.ok();
        w.close().await;
        server.await.unwrap();
    }
}
