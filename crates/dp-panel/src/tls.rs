use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Duration, Utc};
use dp_common::crypto::sha256_hex;
use instant_acme::{
    Account, AuthorizationStatus, ChallengeType, Identifier, LetsEncrypt, NewAccount, NewOrder,
    OrderStatus, RetryPolicy,
};
use rcgen::{CertificateParams, DnType, KeyPair, SanType};
use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Generate a self-signed TLS certificate for either an IP or a domain name.
/// Returns `(sha256_fingerprint_hex, expires_at)`.
pub fn generate_self_signed(
    subject: &str,
    cert_path: &Path,
    key_path: &Path,
) -> Result<(String, DateTime<Utc>)> {
    let mut params = CertificateParams::default();
    params
        .distinguished_name
        .push(DnType::CommonName, subject);

    if let Ok(ip) = subject.parse::<IpAddr>() {
        params.subject_alt_names = vec![SanType::IpAddress(ip)];
    } else {
        params.subject_alt_names = vec![SanType::DnsName(
            subject
                .try_into()
                .map_err(|e| anyhow!("invalid DNS name {subject}: {e}"))?,
        )];
    }

    let now = Utc::now();
    let expires = now + Duration::days(365);
    params.not_before = time::OffsetDateTime::from_unix_timestamp(now.timestamp())?;
    params.not_after = time::OffsetDateTime::from_unix_timestamp(expires.timestamp())?;

    let key_pair = KeyPair::generate().context("generate ECDSA keypair")?;
    let cert = params
        .self_signed(&key_pair)
        .context("sign self-signed cert")?;

    let fingerprint = sha256_hex(cert.der());
    write_cert_files(cert_path, key_path, &cert.pem(), &key_pair.serialize_pem())?;
    Ok((fingerprint, expires))
}

fn write_cert_files(
    cert_path: &Path,
    key_path: &Path,
    cert_pem: &str,
    key_pem: &str,
) -> Result<()> {
    if let Some(p) = cert_path.parent() {
        fs::create_dir_all(p).context("create tls dir")?;
    }
    fs::write(cert_path, cert_pem).context("write cert.pem")?;
    fs::write(key_path, key_pem).context("write key.pem")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(key_path, fs::Permissions::from_mode(0o600))
            .context("chmod 0600 key.pem")?;
    }
    Ok(())
}

/// Issue a Let's Encrypt certificate via HTTP-01 on port 80.
/// Supports both domain names and IP addresses (`shortlived` profile, INS-07).
/// Returns detailed error if port 80 is occupied or ACME fails (INS-11).
pub async fn issue_acme_http01(
    subject: &str,
    is_ip_shortlived: bool,
    cert_path: &Path,
    key_path: &Path,
    acme_dir_url: Option<&str>,
) -> Result<(String, DateTime<Utc>)> {
    let listener = TcpListener::bind("0.0.0.0:80")
        .await
        .map_err(|e| anyhow!("Cannot bind port 80 for ACME HTTP-01 challenge: {e}"))?;

    let tokens: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
    let tokens_srv = tokens.clone();

    let server_task = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let tmap = tokens_srv.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("");
                let prefix = "/.well-known/acme-challenge/";
                if let Some(tok) = path.strip_prefix(prefix) {
                    let key_auth = tmap.lock().ok().and_then(|m| m.get(tok).cloned());
                    if let Some(body) = key_auth {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(resp.as_bytes()).await;
                        return;
                    }
                }
                let _ = stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            });
        }
    });

    let res = run_acme_order(subject, is_ip_shortlived, cert_path, key_path, acme_dir_url, tokens).await;
    server_task.abort();
    res
}

async fn run_acme_order(
    subject: &str,
    is_ip_shortlived: bool,
    cert_path: &Path,
    key_path: &Path,
    acme_dir_url: Option<&str>,
    tokens: Arc<Mutex<HashMap<String, String>>>,
) -> Result<(String, DateTime<Utc>)> {
    let dir_url = acme_dir_url.unwrap_or(LetsEncrypt::Production.url()).to_string();
    let (account, _) = Account::builder()?
        .create(
            &NewAccount {
                contact: &[],
                terms_of_service_agreed: true,
                only_return_existing: false,
            },
            dir_url,
            None,
        )
        .await
        .context("create ACME account")?;

    let identifier = if is_ip_shortlived {
        let ip: IpAddr = subject
            .parse()
            .map_err(|_| anyhow!("invalid IP address for shortlived cert: {subject}"))?;
        Identifier::Ip(ip)
    } else {
        Identifier::Dns(subject.to_string())
    };
    let identifiers = [identifier];
    let mut new_order = NewOrder::new(&identifiers);
    if is_ip_shortlived {
        new_order = new_order.profile("shortlived");
    }

    let mut order = account
        .new_order(&new_order)
        .await
        .context("create ACME order")?;

    let mut authorizations = order.authorizations();
    while let Some(res) = authorizations.next().await {
        let mut authz = res.context("fetch authorization")?;
        if authz.status == AuthorizationStatus::Valid {
            continue;
        }
        let mut challenge = authz
            .challenge(ChallengeType::Http01)
            .ok_or_else(|| anyhow!("no HTTP-01 challenge offered by ACME server"))?;

        let key_auth = challenge.key_authorization();
        {
            let mut guard = tokens.lock().map_err(|_| anyhow!("token lock poisoned"))?;
            guard.insert(challenge.token.clone(), key_auth.as_str().to_string());
        }
        challenge
            .set_ready()
            .await
            .context("notify ACME challenge ready")?;
    }

    let status = order
        .poll_ready(&RetryPolicy::default())
        .await
        .context("poll ACME order")?;
    if status != OrderStatus::Ready && status != OrderStatus::Valid {
        return Err(anyhow!("ACME order did not become ready: {status:?}"));
    }

    let mut params = CertificateParams::default();
    params.distinguished_name = rcgen::DistinguishedName::new();
    if is_ip_shortlived {
        let ip: IpAddr = subject.parse()?;
        params.subject_alt_names = vec![SanType::IpAddress(ip)];
    } else {
        params.subject_alt_names = vec![SanType::DnsName(subject.try_into()?)];
    }
    let key_pair = KeyPair::generate().context("generate cert keypair")?;
    let csr = params.serialize_request(&key_pair).context("build CSR")?;

    if status == OrderStatus::Ready {
        order
            .finalize_csr(csr.der())
            .await
            .context("finalize ACME order")?;
    }

    let cert_pem = order
        .poll_certificate(&RetryPolicy::default())
        .await
        .context("download ACME cert")?;

    write_cert_files(cert_path, key_path, &cert_pem, &key_pair.serialize_pem())?;

    let expires = parse_cert_expiry(&cert_pem).unwrap_or_else(|| {
        if is_ip_shortlived {
            Utc::now() + Duration::days(6)
        } else {
            Utc::now() + Duration::days(90)
        }
    });
    let fp = sha256_hex(cert_pem.as_bytes());
    Ok((fp, expires))
}

pub fn parse_cert_expiry(cert_pem: &str) -> Option<DateTime<Utc>> {
    let (_, pem) = x509_parser::pem::parse_x509_pem(cert_pem.as_bytes()).ok()?;
    let (_, x509) = x509_parser::parse_x509_certificate(&pem.contents).ok()?;
    let ts = x509.validity().not_after.timestamp();
    DateTime::from_timestamp(ts, 0)
}
