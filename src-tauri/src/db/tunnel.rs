//! Tunnel SSH (port forward lokal) dengan russh. Listener di 127.0.0.1:port
//! acak; tiap koneksi masuk dibuka sebagai channel `direct-tcpip` ke host
//! database dilihat dari server SSH. Tunnel hidup selama sesi (drop = tutup).

use super::types::*;
use russh::client;
use russh::keys::{self, PrivateKeyWithHashAlg, PublicKey};
use std::sync::Arc;
use tokio::net::TcpListener;

struct Client {
    host: String,
    port: u16,
}

impl client::Handler for Client {
    type Error = russh::Error;

    /// Tolak bila kunci server berbeda dari `~/.ssh/known_hosts`; host baru diterima.
    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let pk = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => key.clone(),
            russh::keys::PublicKeyOrCertificate::Certificate(c) => PublicKey::from(c.public_key().clone()),
        };
        match keys::check_known_hosts(&self.host, self.port, &pk) {
            Err(keys::Error::KeyChanged { .. }) => Ok(false),
            _ => Ok(true),
        }
    }
}

pub struct SshTunnel {
    pub local_port: u16,
    task: tokio::task::JoinHandle<()>,
    handle: Arc<client::Handle<Client>>,
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        self.task.abort();
        let h = self.handle.clone();
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                let _ = h.disconnect(russh::Disconnect::ByApplication, "", "en").await;
            });
        }
    }
}

impl SshTunnel {
    pub fn is_alive(&self) -> bool {
        !self.task.is_finished() && !self.handle.is_closed()
    }
}

fn terr(msg: &str, detail: impl std::fmt::Display) -> DbError {
    DbError::new(DbErrorKind::Tunnel, msg).with_detail(detail.to_string()).at_step("tunnel")
}

async fn try_agent<R>(h: &mut client::Handle<Client>, user: &str, mut agent: keys::agent::client::AgentClient<R>) -> DbResult<bool>
where
    R: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let ids = agent.request_identities().await.map_err(|e| terr("The SSH agent could not list keys.", e))?;
    let rsa = h.best_supported_rsa_hash().await.ok().flatten().flatten();
    for id in ids {
        let key = id.public_key().into_owned();
        if let Ok(r) = h.authenticate_publickey_with(user, key, rsa, &mut agent).await {
            if r.success() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

async fn auth_agent(h: &mut client::Handle<Client>, user: &str) -> DbResult<bool> {
    #[cfg(unix)]
    {
        let agent = keys::agent::client::AgentClient::connect_env().await.map_err(|e| terr("No SSH agent is running.", e))?;
        try_agent(h, user, agent).await
    }
    #[cfg(windows)]
    {
        match keys::agent::client::AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await {
            Ok(a) => try_agent(h, user, a).await,
            Err(_) => {
                let a = keys::agent::client::AgentClient::connect_pageant().await.map_err(|e| terr("No SSH agent is running.", e))?;
                try_agent(h, user, a).await
            }
        }
    }
}

/// Buka tunnel ke `db_host:db_port` lewat `t`. `secret` = password SSH
/// (auth password) atau passphrase key.
pub async fn open(t: &Tunnel, secret: Option<String>, db_host: &str, db_port: u16) -> DbResult<SshTunnel> {
    let cfg = Arc::new(client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(std::time::Duration::from_secs(30)),
        ..Default::default()
    });
    let handler = Client { host: t.host.clone(), port: t.port };
    let fut = client::connect(cfg, (t.host.as_str(), t.port), handler);
    let mut h = tokio::time::timeout(std::time::Duration::from_secs(15), fut)
        .await
        .map_err(|_| terr("The SSH server did not answer in time.", "timeout"))?
        .map_err(|e| {
            let d = e.to_string();
            if d.contains("UnknownKey") || d.to_lowercase().contains("key") {
                terr("The SSH host key does not match known_hosts.", d)
            } else {
                terr("Could not reach the SSH server.", d)
            }
        })?;
    let ok = match t.auth.as_str() {
        "agent" => auth_agent(&mut h, &t.user).await?,
        "key" => {
            let path = t.key_path.clone().unwrap_or_default();
            let path = if let Some(rest) = path.strip_prefix("~/") {
                std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| std::path::PathBuf::from(h).join(rest)).unwrap_or_else(|| path.clone().into())
            } else {
                path.into()
            };
            let key = keys::load_secret_key(&path, secret.as_deref().filter(|s| !s.is_empty()))
                .map_err(|e| terr("The SSH key could not be loaded; check the path and passphrase.", e))?;
            let rsa = h.best_supported_rsa_hash().await.ok().flatten().flatten();
            h.authenticate_publickey(&t.user, PrivateKeyWithHashAlg::new(Arc::new(key), rsa))
                .await
                .map_err(|e| terr("SSH authentication failed.", e))?
                .success()
        }
        _ => h
            .authenticate_password(&t.user, secret.unwrap_or_default())
            .await
            .map_err(|e| terr("SSH authentication failed.", e))?
            .success(),
    };
    if !ok {
        return Err(DbError::new(DbErrorKind::Tunnel, "The SSH server rejected the user name, password or key.").at_step("tunnel"));
    }

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| terr("Could not open a local port for the tunnel.", e))?;
    let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let handle = Arc::new(h);
    let h2 = handle.clone();
    let host = db_host.to_string();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut sock, peer)) = listener.accept().await else { break };
            let h = h2.clone();
            let host = host.clone();
            tokio::spawn(async move {
                let ch = match h.channel_open_direct_tcpip(host, db_port as u32, peer.ip().to_string(), peer.port() as u32).await {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let mut stream = ch.into_stream();
                let _ = tokio::io::copy_bidirectional(&mut sock, &mut stream).await;
            });
        }
    });
    Ok(SshTunnel { local_port, task, handle })
}
