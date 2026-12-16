use std::{
    io::{self, Write},
    net::SocketAddr,
    path::Path,
    sync::Arc,
    time::Duration,
};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
};

pub fn init(root: &Path) -> Result<(), String> {
    if !root.is_absolute() || !root.is_dir() {
        return Err("select a private existing server directory".into());
    }
    let pair = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])
        .map_err(|_| "certificate creation failed")?;
    let mut key = std::fs::File::create_new(root.join("team-key.local"))
        .map_err(|_| "server key exists or is inaccessible")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        key.set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(|_| "cannot restrict server key")?;
    }
    key.write_all(pair.signing_key.serialize_pem().as_bytes())
        .and_then(|_| key.sync_all())
        .map_err(|_| "cannot write server key")?;
    std::fs::File::create_new(root.join("team.pem"))
        .and_then(|mut file| file.write_all(pair.cert.pem().as_bytes()))
        .map_err(|_| "cannot create team.pem")?;
    Ok(())
}
pub struct Listener {
    tcp: TcpListener,
    tls: TlsAcceptor,
}
impl Listener {
    pub fn new(tcp: TcpListener, root: &Path) -> Result<Self, String> {
        let cert = CertificateDer::from_pem_file(root.join("team.pem"))
            .map_err(|_| "missing certificate")?;
        let key = PrivateKeyDer::from_pem_file(root.join("team-key.local"))
            .map_err(|_| "missing server key")?;
        // The loopback client and server use the same ring backend. This
        // local pilot has no post-quantum negotiation or remote listener.
        #[allow(deprecated)]
        let config = ServerConfig::builder_with_provider(Arc::new(
            tokio_rustls::rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|_| "TLS versions unavailable")?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .map_err(|_| "check server certificate and key")?;
        Ok(Self {
            tcp,
            tls: TlsAcceptor::from(Arc::new(config)),
        })
    }
}
impl axum::serve::Listener for Listener {
    type Io = tokio_rustls::server::TlsStream<TcpStream>;
    type Addr = SocketAddr;
    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.tcp.local_addr()
    }
    async fn accept(&mut self) -> (Self::Io, SocketAddr) {
        loop {
            let Ok((stream, addr)) = self.tcp.accept().await else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            if let Ok(Ok(stream)) =
                tokio::time::timeout(Duration::from_secs(3), self.tls.accept(stream)).await
            {
                return (stream, addr);
            }
        }
    }
}

// The two enrolled-client tests exercise the production loopback address.
// Parallel test processes can briefly own that port. Wait for a successful
// bind, never probe an existing listener or change where the client connects.
#[cfg(test)]
async fn bind_test_port() -> io::Result<TcpListener> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match TcpListener::bind("127.0.0.1:39147").await {
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                result => return result,
            }
        }
    })
    .await
    .map_err(|_| io::Error::from(io::ErrorKind::AddrInUse))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn enrolled_client_over_tls() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&root).unwrap();
        init(&root).unwrap();
        let secret = uuid::Uuid::new_v4().to_string();
        let row = crate::auth::enroll("lab", "dev-1", &secret).unwrap();
        let device = row.device.clone();
        let desk = engine::Desk::at(root.clone(), || 1234).await.unwrap();
        for (action, args) in [
            ("init", serde_json::json!({"template":"existing"})),
            ("grant", serde_json::json!({"id":"dev-1","role":"worker"})),
        ] {
            desk.call(contracts::Request {
                workspace: "lab".into(),
                action: action.into(),
                args: serde_json::from_value(args).unwrap(),
            })
            .await
            .unwrap();
        }
        let tcp = bind_test_port()
            .await
            .expect("test requires free team port");
        let server = Listener::new(tcp, &root).unwrap();
        let app = crate::service::router(desk, vec![row]).unwrap();
        let handle = tokio::spawn(async move { axum::serve(server, app).await.unwrap() });
        let cert = std::fs::read(root.join("team.pem")).unwrap();
        let args = engine::Args::from([("operation".into(), "tasks".into())]);
        let response = engine::team_client::call(&device, &secret, &args, &cert)
            .await
            .unwrap();
        assert_eq!(response, serde_json::json!([]));
        handle.abort();
        let _ = handle.await;
        let _ = std::fs::remove_dir_all(root);
    }
    #[tokio::test]
    async fn trusted_certificate_only() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&root).unwrap();
        init(&root).unwrap();
        assert!(init(&root).is_err());
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("https://{}/v1/health", tcp.local_addr().unwrap());
        let server = Listener::new(tcp, &root).unwrap();
        let router =
            axum::Router::new().route("/v1/health", axum::routing::get(|| async { "healthy" }));
        let handle = tokio::spawn(async move { axum::serve(server, router).await.unwrap() });
        let client = reqwest::Client::builder()
            .no_proxy()
            .tls_built_in_root_certs(false);
        assert!(client.build().unwrap().get(&url).send().await.is_err());
        let cert =
            reqwest::Certificate::from_pem(&std::fs::read(root.join("team.pem")).unwrap()).unwrap();
        let client = reqwest::Client::builder()
            .no_proxy()
            .tls_built_in_root_certs(false)
            .add_root_certificate(cert)
            .build()
            .unwrap();
        assert_eq!(
            client.get(&url).send().await.unwrap().text().await.unwrap(),
            "healthy"
        );
        handle.abort();
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, windows))]
mod windows_enrollment;
