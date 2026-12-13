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
    trust: Option<SshHost>,
}

impl From<russh::Error> for DbError {
    fn from(error: russh::Error) -> Self {
        terr("Could not reach the SSH server.", error)
    }
}

impl client::Handler for Client {
    type Error = DbError;

    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> DbResult<bool> {
        let pk = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => key.clone(),
            russh::keys::PublicKeyOrCertificate::Certificate(c) => PublicKey::from(c.public_key().clone()),
        };
        let home = std::env::home_dir().ok_or_else(|| terr("Cannot find the SSH known_hosts file.", "No home directory"))?;
        self.verify(&pk, &home.join(".ssh").join("known_hosts"))?;
        Ok(true)
    }
}

impl Client {
    fn known_keys(&self, path: &std::path::Path, key: &PublicKey) -> DbResult<Vec<PublicKey>> {
        // russh mengenali hash OpenSSH tetapi melewatkan marker dan pemisah tab.
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(terr("Could not read SSH known_hosts.", e)),
        };
        let endpoint = if self.port == 22 { self.host.clone() } else { format!("[{}]:{}", self.host, self.port) };
        let mut keys = Vec::new();
        let mut hashed = false;
        for line in text.lines() {
            let Some(hosts) = line.split_whitespace().next() else { continue };
            if hosts.starts_with("|1|") {
                hashed = true;
            } else if hosts == "@revoked" || hosts.split(',').any(|h| h.eq_ignore_ascii_case(&endpoint)) {
                let entry = line.parse::<keys::ssh_key::known_hosts::Entry>()
                    .map_err(|e| terr("Could not verify the SSH host in known_hosts.", e))?;
                if hosts == "@revoked" {
                    if entry.public_key().key_data() == key.key_data() {
                        return Err(terr("The SSH host key was revoked.", &endpoint));
                    }
                } else {
                    keys.push(entry.public_key().clone());
                }
            }
        }
        if hashed {
            let matches = keys::known_hosts::known_host_keys_path(&self.host, self.port, path)
                .map_err(|e| terr("Could not verify the SSH host in known_hosts.", e))?;
            keys.extend(matches.into_iter().map(|(_, key)| key));
        }
        Ok(keys)
    }

    fn verify(&self, key: &PublicKey, path: &std::path::Path) -> DbResult<()> {
        // Host juga ditulis sebagai satu kolom di known_hosts.
        if self.host.is_empty() || !self.host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:%".contains(&b)) {
            return Err(terr("Check the SSH host name.", "Invalid host"));
        }
        // Periksa ulang saat persetujuan dikirim, termasuk bila ada koneksi bersamaan.
        static HOSTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = HOSTS.lock().unwrap_or_else(|e| e.into_inner());
        let known = self.known_keys(path, key)?;
        let fingerprint = key.fingerprint(keys::HashAlg::Sha256).to_string();
        if let Some(trust) = &self.trust {
            if trust.host != self.host || trust.port != self.port || trust.fingerprint != fingerprint {
                return Err(terr("The SSH host or fingerprint changed after confirmation.", fingerprint));
            }
        }
        if known.iter().any(|saved| saved.key_data() == key.key_data()) {
            return Ok(());
        }
        if !known.is_empty() {
            return Err(terr("The SSH host key does not match known_hosts.", fingerprint));
        }
        if self.trust.is_none() {
            let mut error = terr("Verify the SSH host fingerprint before connecting.", &fingerprint);
            error.ssh_host = Some(Box::new(SshHost { host: self.host.clone(), port: self.port, fingerprint }));
            return Err(error);
        }
        keys::known_hosts::learn_known_hosts_path(&self.host, self.port, key, path)
            .map_err(|e| terr("Could not save the SSH host to known_hosts.", e))?;
        if !keys::check_known_hosts_path(&self.host, self.port, key, path)
            .map_err(|e| terr("Could not verify the saved SSH host.", e))? {
            return Err(terr("Could not verify the saved SSH host.", fingerprint));
        }
        Ok(())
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
pub async fn open(t: &Tunnel, secret: Option<String>, db_host: &str, db_port: u16, trust: Option<SshHost>) -> DbResult<SshTunnel> {
    let cfg = Arc::new(client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(std::time::Duration::from_secs(30)),
        ..Default::default()
    });
    let handler = Client { host: t.host.clone(), port: t.port, trust };
    let fut = client::connect(cfg, (t.host.as_str(), t.port), handler);
    let mut h = tokio::time::timeout(std::time::Duration::from_secs(15), fut)
        .await
        .map_err(|_| terr("The SSH server did not answer in time.", "timeout"))??;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Client {
        Client { host: "bastion.example.test".into(), port: 2222, trust: None }
    }

    fn key() -> PublicKey {
        keys::parse_public_key_base64("AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ").unwrap()
    }

    #[test]
    fn simpan_host_hanya_setelah_fingerprint_disetujui() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known_hosts");
        let mut client = host();
        let prompt = client.verify(&key(), &path).unwrap_err().ssh_host.unwrap();
        assert!(prompt.fingerprint.starts_with("SHA256:"));
        assert!(!path.exists());
        client.trust = Some(*prompt);
        client.verify(&key(), &path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("[bastion.example.test]:2222 ssh-ed25519 "));
        host().verify(&key(), &path).unwrap();
        client.verify(&key(), &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), saved);
        let other = keys::parse_public_key_base64("AAAAC3NzaC1lZDI1NTE5AAAAIA6rWI3G1sz07DnfFlrouTcysQlj2P+jpNSOEWD9OJ3X").unwrap();
        assert!(host().verify(&other, &path).unwrap_err().ssh_host.is_none());
    }

    #[test]
    fn kunci_dicabut_mengalahkan_kunci_yang_pernah_disimpan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known_hosts");
        let line = format!("[bastion.example.test]:2222\t{}", key().to_openssh().unwrap());
        std::fs::write(&path, &line).unwrap();
        host().verify(&key(), &path).unwrap();
        std::fs::write(&path, format!("{line}\n@revoked {line}\n")).unwrap();
        let error = host().verify(&key(), &path).unwrap_err();
        assert!(error.message.contains("revoked"));
        assert!(error.ssh_host.is_none());
    }

    #[test]
    fn persetujuan_terikat_pada_host_port_dan_kunci() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known_hosts");
        let mut client = host();
        let prompt = client.verify(&key(), &path).unwrap_err().ssh_host.unwrap();
        client.trust = Some(*prompt);
        client.port = 22;
        assert!(client.verify(&key(), &path).is_err());
        client.port = 2222;
        client.host = "other.example.test".into();
        assert!(client.verify(&key(), &path).is_err());
        client.host = host().host;
        client.trust.as_mut().unwrap().fingerprint.clear();
        assert!(client.verify(&key(), &path).is_err());
        assert!(!path.exists());
        std::fs::write(&path, "[bastion.example.test]:2222 ssh-ed25519 invalid!\n").unwrap();
        assert!(host().verify(&key(), &path).unwrap_err().ssh_host.is_none());
    }
}
