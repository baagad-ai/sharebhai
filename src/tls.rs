//! A private certificate authority so phones can load the app over trusted HTTPS.
//!
//! One root CA per PC, limited by X.509 name constraints to private addresses.
//! Its key never leaves this PC: on Windows it is stored encrypted with DPAPI
//! (current user). A short-lived leaf certificate is issued at every start and
//! lives in memory only. No key material is ever logged or put in an error.

use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use base64::Engine;
use rcgen::{
    BasicConstraints, CertificateParams, CidrSubnet, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    NameConstraints, SanType,
};
use rustls::crypto::ring as ring_provider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

pub const KEY_FILE: &str = "ca-key.dpapi";
pub const CERT_FILE: &str = "ca.crt";
const CA_DAYS: i64 = 3650;
const LEAF_DAYS: i64 = 30;
/// Certificates start one hour in the past so a phone with a slow clock still accepts them.
const SKEW_SECS: i64 = 3600;

#[derive(Debug)]
pub struct TlsError(pub String);

impl std::fmt::Display for TlsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TlsError {}

fn err(what: &str, e: impl std::fmt::Display) -> TlsError {
    TlsError(format!("{what}: {e}"))
}

/// The name of this PC, for the CA name and the profile title.
pub fn pc_name() -> String {
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let clean: String = raw.chars().filter(|c| !c.is_control()).take(40).collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "PC".to_string()
    } else {
        clean.to_string()
    }
}

/// Where the CA lives on disk: the user's data folder, under sharebhai/tls.
pub fn default_dir() -> Option<PathBuf> {
    // SHAREBHAI_DATA_DIR keeps a test run's certificate apart from the real one.
    match std::env::var_os("SHAREBHAI_DATA_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d).join("tls")),
        _ => dirs::data_dir().map(|d| d.join("sharebhai").join("tls")),
    }
}

/// Private address ranges the CA may sign for: (network, prefix length).
const PERMITTED_V4: [([u8; 4], u8); 4] = [
    ([10, 0, 0, 0], 8),
    ([172, 16, 0, 0], 12),
    ([192, 168, 0, 0], 16),
    ([127, 0, 0, 0], 8),
];

pub fn ip_is_permitted(ip: Ipv4Addr) -> bool {
    let v = u32::from(ip);
    PERMITTED_V4.iter().any(|(net, prefix)| {
        let mask = u32::MAX << (32 - u32::from(*prefix));
        v & mask == u32::from_be_bytes(*net) & mask
    })
}

fn name_constraints() -> NameConstraints {
    let mut permitted: Vec<GeneralSubtree> = PERMITTED_V4
        .iter()
        .map(|(net, prefix)| GeneralSubtree::IpAddress(CidrSubnet::from_v4_prefix(*net, *prefix)))
        .collect();
    permitted.push(GeneralSubtree::DnsName("localhost".to_string()));
    permitted.push(GeneralSubtree::DnsName(".local".to_string()));
    NameConstraints {
        permitted_subtrees: permitted,
        excluded_subtrees: Vec::new(),
    }
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// A leaf certificate and its key, ready for rustls. Memory only.
struct Leaf {
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
}

pub struct Authority {
    cert_der: Vec<u8>,
    key: KeyPair,
    created_at_ms: u64,
}

impl Authority {
    /// A fresh ECDSA P-256 root CA, in memory.
    pub fn generate() -> Result<Authority, TlsError> {
        let key = KeyPair::generate().map_err(|e| err("could not make the CA key", e))?;
        let now = OffsetDateTime::now_utc();
        let mut p = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(
            DnType::CommonName,
            format!("sharebhai local CA ({})", pc_name()),
        );
        p.distinguished_name = dn;
        p.not_before = now - Duration::seconds(SKEW_SECS);
        p.not_after = now + Duration::days(CA_DAYS);
        // Constrained(0): this CA signs end certificates only, never other CAs.
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        p.name_constraints = Some(name_constraints());
        let cert = p
            .self_signed(&key)
            .map_err(|e| err("could not sign the CA", e))?;
        Ok(Authority {
            cert_der: cert.der().to_vec(),
            key,
            created_at_ms: (now.unix_timestamp().max(0) as u64) * 1000,
        })
    }

    fn from_parts(cert_der: Vec<u8>, key_der: &[u8]) -> Result<Authority, TlsError> {
        let key =
            KeyPair::try_from(key_der).map_err(|e| err("the stored CA key is unreadable", e))?;
        let (_, x509) = x509_parser::parse_x509_certificate(&cert_der)
            .map_err(|e| err("the stored CA certificate is unreadable", e))?;
        if x509.public_key().raw != rcgen::PublicKeyData::subject_public_key_info(&key).as_slice() {
            return Err(TlsError(
                "the stored CA certificate and key do not belong together".into(),
            ));
        }
        let created = x509.validity().not_before.timestamp() + SKEW_SECS;
        Ok(Authority {
            cert_der,
            key,
            created_at_ms: (created.max(0) as u64) * 1000,
        })
    }

    pub fn cert_der(&self) -> &[u8] {
        &self.cert_der
    }

    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    fn digest(&self) -> [u8; 32] {
        Sha256::digest(&self.cert_der).into()
    }

    /// First 8 bytes of the SHA-256 as `3F2A 91C0 7B44 E0D1`.
    pub fn fingerprint_short(&self) -> String {
        let d = self.digest();
        d[..8]
            .chunks(2)
            .map(hex_upper)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The full SHA-256 as 32 colon-separated uppercase hex bytes.
    pub fn fingerprint_sha256(&self) -> String {
        self.digest()
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":")
    }

    fn issuer(&self) -> Result<Issuer<'static, &KeyPair>, TlsError> {
        Issuer::from_ca_cert_der(&CertificateDer::from(self.cert_der.as_slice()), &self.key)
            .map_err(|e| err("could not use the CA to sign", e))
    }

    /// Sign a server certificate for these addresses, valid 30 days. Addresses
    /// outside the CA's private ranges are skipped: no client would accept them.
    pub fn issue_leaf(&self, ips: &[Ipv4Addr]) -> Result<CertifiedKey, TlsError> {
        let allowed: Vec<Ipv4Addr> = ips
            .iter()
            .copied()
            .filter(|i| ip_is_permitted(*i))
            .collect();
        let leaf = self.issue_leaf_unchecked(&allowed)?;
        certified(leaf)
    }

    /// No range check. Only the tests use this, to prove a client rejects a
    /// certificate the CA's name constraints do not allow.
    fn issue_leaf_unchecked(&self, ips: &[Ipv4Addr]) -> Result<Leaf, TlsError> {
        let leaf_key = KeyPair::generate().map_err(|e| err("could not make the server key", e))?;
        let now = OffsetDateTime::now_utc();
        let mut p = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "sharebhai");
        p.distinguished_name = dn;
        p.not_before = now - Duration::seconds(SKEW_SECS);
        p.not_after = now + Duration::days(LEAF_DAYS);
        p.is_ca = IsCa::ExplicitNoCa;
        p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let mut sans: Vec<SanType> = ips
            .iter()
            .map(|i| SanType::IpAddress(IpAddr::V4(*i)))
            .collect();
        sans.push(SanType::DnsName(
            "localhost".try_into().map_err(|e| err("bad name", e))?,
        ));
        p.subject_alt_names = sans;
        let cert = p
            .signed_by(&leaf_key, &self.issuer()?)
            .map_err(|e| err("could not sign the server certificate", e))?;
        Ok(Leaf {
            cert_der: cert.der().to_vec(),
            key_der: leaf_key.serialize_der(),
        })
    }

    /// An unsigned iOS configuration profile that installs this CA as a root.
    pub fn mobileconfig(&self, pc_name: &str) -> String {
        let d = self.digest();
        let short: String = hex_upper(&d[..8]).to_lowercase();
        let uuid = |salt: u8| {
            let mut h = Sha256::new();
            h.update(d);
            h.update([salt]);
            let mut b: [u8; 16] = h.finalize()[..16].try_into().unwrap_or([0; 16]);
            b[6] = (b[6] & 0x0F) | 0x40;
            b[8] = (b[8] & 0x3F) | 0x80;
            let x = hex_upper(&b);
            format!(
                "{}-{}-{}-{}-{}",
                &x[0..8],
                &x[8..12],
                &x[12..16],
                &x[16..20],
                &x[20..32]
            )
        };
        let title = xml_escape(&format!("sharebhai on {pc_name}"));
        let cert = base64::engine::general_purpose::STANDARD.encode(&self.cert_der);
        let ca_name = xml_escape(&format!("sharebhai local CA ({pc_name})"));
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>PayloadContent</key>
  <array>
    <dict>
      <key>PayloadCertificateFileName</key>
      <string>sharebhai-ca.crt</string>
      <key>PayloadContent</key>
      <data>{cert}</data>
      <key>PayloadDescription</key>
      <string>Adds the certificate authority {ca_name}.</string>
      <key>PayloadDisplayName</key>
      <string>{title}</string>
      <key>PayloadIdentifier</key>
      <string>local.sharebhai.ca.{short}.root</string>
      <key>PayloadType</key>
      <string>com.apple.security.root</string>
      <key>PayloadUUID</key>
      <string>{inner}</string>
      <key>PayloadVersion</key>
      <integer>1</integer>
    </dict>
  </array>
  <key>PayloadDescription</key>
  <string>Lets this device trust sharebhai on your PC over HTTPS.</string>
  <key>PayloadDisplayName</key>
  <string>{title}</string>
  <key>PayloadIdentifier</key>
  <string>local.sharebhai.ca.{short}</string>
  <key>PayloadRemovalDisallowed</key>
  <false/>
  <key>PayloadType</key>
  <string>Configuration</string>
  <key>PayloadUUID</key>
  <string>{outer}</string>
  <key>PayloadVersion</key>
  <integer>1</integer>
</dict>
</plist>
"#,
            inner = uuid(1),
            outer = uuid(2),
        )
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// ponytail: the ring provider has no post-quantum key exchange, so rustls marks
/// it deprecated. Fine for a LAN-only server. Upgrade trigger: if rustls drops it.
#[allow(deprecated)]
fn provider() -> rustls::crypto::CryptoProvider {
    ring_provider::default_provider()
}

fn certified(leaf: Leaf) -> Result<CertifiedKey, TlsError> {
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(leaf.key_der));
    let signer = ring_provider::sign::any_supported_type(&key)
        .map_err(|e| err("the server key is not usable", e))?;
    Ok(CertifiedKey::new(
        vec![CertificateDer::from(leaf.cert_der)],
        signer,
    ))
}

// ---- storage ----

#[cfg(windows)]
fn protect(plain: &[u8]) -> Result<Vec<u8>, TlsError> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::w;
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `input` points at `plain` for the whole call; `out` is filled by
    // the OS and freed with LocalFree after the bytes are copied out.
    unsafe {
        CryptProtectData(
            &input,
            w!("sharebhai CA key"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|e| err("Windows could not encrypt the CA key", e))?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut core::ffi::c_void)));
        Ok(bytes)
    }
}

#[cfg(windows)]
fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, TlsError> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as in `protect`.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|e| err("Windows could not decrypt the CA key", e))?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut core::ffi::c_void)));
        Ok(bytes)
    }
}

// Off Windows there is no user-bound key store, so refuse to persist rather
// than write a plaintext key. Upgrade trigger: a macOS/Linux port (Keychain,
// Secret Service).
#[cfg(not(windows))]
fn protect(_plain: &[u8]) -> Result<Vec<u8>, TlsError> {
    Err(TlsError(
        "Saving the CA key needs Windows DPAPI; nothing was written".into(),
    ))
}

#[cfg(not(windows))]
fn unprotect(_cipher: &[u8]) -> Result<Vec<u8>, TlsError> {
    Err(TlsError("Reading the CA key needs Windows DPAPI".into()))
}

/// Write the CA to `dir`. The new files are written next to the old ones and
/// then renamed over them, so the previous CA is replaced only once the new
/// one is fully stored.
pub fn save(dir: &Path, ca: &Authority) -> Result<(), TlsError> {
    // Encrypt first: if that fails, nothing touches the disk.
    let sealed = protect(&ca.key.serialize_der())?;
    std::fs::create_dir_all(dir).map_err(|e| err("could not create the CA folder", e))?;
    let key_new = dir.join(format!("{KEY_FILE}.new"));
    let cert_new = dir.join(format!("{CERT_FILE}.new"));
    std::fs::write(&key_new, sealed).map_err(|e| err("could not write the CA key", e))?;
    std::fs::write(&cert_new, &ca.cert_der)
        .map_err(|e| err("could not write the CA certificate", e))?;
    std::fs::rename(&key_new, dir.join(KEY_FILE))
        .map_err(|e| err("could not store the CA key", e))?;
    std::fs::rename(&cert_new, dir.join(CERT_FILE))
        .map_err(|e| err("could not store the CA certificate", e))?;
    Ok(())
}

/// `Ok(None)` when no CA is stored yet.
pub fn load(dir: &Path) -> Result<Option<Authority>, TlsError> {
    let (key_path, cert_path) = (dir.join(KEY_FILE), dir.join(CERT_FILE));
    if !key_path.exists() && !cert_path.exists() {
        return Ok(None);
    }
    let sealed = std::fs::read(&key_path).map_err(|e| err("could not read the CA key", e))?;
    let cert =
        std::fs::read(&cert_path).map_err(|e| err("could not read the CA certificate", e))?;
    let key_der = unprotect(&sealed)?;
    Authority::from_parts(cert, &key_der).map(Some)
}

// ---- live state ----

/// Hands rustls the current leaf; swapped when the CA is regenerated.
#[derive(Debug)]
struct LeafResolver(RwLock<Arc<CertifiedKey>>);

impl ResolvesServerCert for LeafResolver {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.0.read().unwrap_or_else(|e| e.into_inner()).clone())
    }
}

pub struct Tls {
    dir: Option<PathBuf>,
    ips: Vec<Ipv4Addr>,
    authority: RwLock<Arc<Authority>>,
    resolver: Arc<LeafResolver>,
    notice: Option<String>,
}

/// Move unreadable CA files out of the way instead of overwriting them, so a
/// passing error never destroys a CA that phones already trust. Returns where
/// they went.
fn set_aside(dir: &Path) -> Vec<PathBuf> {
    let stamp = OffsetDateTime::now_utc().unix_timestamp();
    let mut moved = Vec::new();
    for name in [KEY_FILE, CERT_FILE] {
        let from = dir.join(name);
        if from.exists() {
            let to = dir.join(format!("{name}.unusable-{stamp}"));
            if std::fs::rename(&from, &to).is_ok() {
                moved.push(to);
            }
        }
    }
    moved
}

impl Tls {
    /// Load the stored CA from `dir`, or make and store one. A stored CA that
    /// cannot be used (another Windows user, damaged files) is kept aside,
    /// never overwritten, and a new one is made with a visible notice.
    pub fn open(dir: PathBuf, lan: &[Ipv4Addr]) -> Result<Arc<Tls>, TlsError> {
        let (ca, notice) = match load(&dir) {
            Ok(Some(ca)) => (ca, None),
            Ok(None) => {
                let ca = Authority::generate()?;
                save(&dir, &ca)?;
                (ca, None)
            }
            Err(e) => {
                let moved = set_aside(&dir);
                if moved.is_empty() && (dir.join(KEY_FILE).exists() || dir.join(CERT_FILE).exists())
                {
                    // Could not move the old files: do not overwrite them.
                    return Err(TlsError(format!(
                        "The stored certificate could not be used ({e}) and could not be moved aside, so it was left untouched."
                    )));
                }
                tracing::warn!("the stored CA could not be used, made a new one: {e}");
                let ca = Authority::generate()?;
                save(&dir, &ca)?;
                let notice = format!(
                    "The stored certificate could not be used ({e}), so a new one was made. Phones you secured before must install it again. The old files were kept in {}.",
                    dir.display()
                );
                (ca, Some(notice))
            }
        };
        Tls::build(Some(dir), lan, ca, notice)
    }

    /// A CA that is never written to disk. For tests.
    pub fn in_memory(lan: &[Ipv4Addr]) -> Result<Arc<Tls>, TlsError> {
        Tls::build(None, lan, Authority::generate()?, None)
    }

    fn build(
        dir: Option<PathBuf>,
        lan: &[Ipv4Addr],
        ca: Authority,
        notice: Option<String>,
    ) -> Result<Arc<Tls>, TlsError> {
        let mut ips = vec![Ipv4Addr::LOCALHOST];
        ips.extend(lan.iter().copied().filter(|i| *i != Ipv4Addr::LOCALHOST));
        let leaf = ca.issue_leaf(&ips)?;
        Ok(Arc::new(Tls {
            dir,
            ips,
            authority: RwLock::new(Arc::new(ca)),
            resolver: Arc::new(LeafResolver(RwLock::new(Arc::new(leaf)))),
            notice,
        }))
    }

    /// Set when the stored CA had to be replaced at start; shown as a warning.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn authority(&self) -> Arc<Authority> {
        self.authority
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Make a new CA, store it, then switch the running server over to it.
    /// Every device has to trust the new CA again.
    pub fn regenerate(&self) -> Result<(), TlsError> {
        let ca = Authority::generate()?;
        let leaf = ca.issue_leaf(&self.ips)?;
        if let Some(dir) = &self.dir {
            save(dir, &ca)?;
        }
        *self.resolver.0.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(leaf);
        *self.authority.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(ca);
        Ok(())
    }

    /// The rustls server config. HTTP/1.1 only, so WebSockets upgrade normally.
    pub fn server_config(&self) -> Result<Arc<rustls::ServerConfig>, TlsError> {
        let mut cfg = rustls::ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| err("TLS setup failed", e))?
            .with_no_client_auth()
            .with_cert_resolver(self.resolver.clone());
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(cfg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::client::WebPkiServerVerifier;
    use rustls::client::danger::ServerCertVerifier;
    use rustls::pki_types::{ServerName, UnixTime};
    use x509_parser::extensions::{GeneralName, ParsedExtension};
    use x509_parser::prelude::*;

    fn lan() -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 1, 23)
    }

    fn verifier(ca: &Authority) -> Arc<WebPkiServerVerifier> {
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from(ca.cert_der().to_vec()))
            .unwrap();
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), Arc::new(provider()))
            .build()
            .unwrap()
    }

    fn check(ca: &Authority, leaf: &[u8], name: ServerName<'static>) -> bool {
        verifier(ca)
            .verify_server_cert(
                &CertificateDer::from(leaf.to_vec()),
                &[],
                &name,
                &[],
                UnixTime::now(),
            )
            .is_ok()
    }

    #[test]
    fn ca_has_the_agreed_shape() {
        let ca = Authority::generate().unwrap();
        let (_, c) = parse_x509_certificate(ca.cert_der()).unwrap();
        assert!(c.subject().to_string().contains("sharebhai local CA ("));
        let days =
            (c.validity().not_after.timestamp() - c.validity().not_before.timestamp()) / 86_400;
        assert!((3650..=3651).contains(&days));
        let bc = c.basic_constraints().unwrap().unwrap().value;
        assert!(bc.ca);
        let ku = c.key_usage().unwrap().unwrap().value;
        assert!(ku.key_cert_sign() && ku.crl_sign());
        assert!(!ku.digital_signature());
    }

    #[test]
    fn name_constraints_are_in_the_der() {
        let ca = Authority::generate().unwrap();
        let (_, c) = parse_x509_certificate(ca.cert_der()).unwrap();
        let ext = c
            .extensions()
            .iter()
            .find(|e| matches!(e.parsed_extension(), ParsedExtension::NameConstraints(_)))
            .expect("name constraints extension");
        // RFC 5280 4.2.1.10: conforming CAs MUST mark this extension critical.
        assert!(ext.critical, "name constraints must be critical");
        let ParsedExtension::NameConstraints(nc) = ext.parsed_extension() else {
            unreachable!()
        };
        let permitted = nc.permitted_subtrees.as_ref().unwrap();
        let mut ips = Vec::new();
        let mut dns = Vec::new();
        for s in permitted {
            match &s.base {
                GeneralName::IPAddress(b) => ips.push(b.to_vec()),
                GeneralName::DNSName(n) => dns.push(n.to_string()),
                other => panic!("unexpected subtree {other:?}"),
            }
        }
        let want = |a: [u8; 4], m: [u8; 4]| [a, m].concat();
        assert_eq!(
            ips,
            vec![
                want([10, 0, 0, 0], [255, 0, 0, 0]),
                want([172, 16, 0, 0], [255, 240, 0, 0]),
                want([192, 168, 0, 0], [255, 255, 0, 0]),
                want([127, 0, 0, 0], [255, 0, 0, 0]),
            ]
        );
        assert_eq!(dns, vec!["localhost", ".local"]);
        assert!(nc.excluded_subtrees.is_none());
    }

    #[test]
    fn leaf_has_the_lan_ip_and_localhost() {
        let ca = Authority::generate().unwrap();
        let leaf = ca
            .issue_leaf_unchecked(&[Ipv4Addr::LOCALHOST, lan()])
            .unwrap();
        let (_, c) = parse_x509_certificate(&leaf.cert_der).unwrap();
        let san = c.subject_alternative_name().unwrap().unwrap().value;
        let has_ip = |ip: Ipv4Addr| {
            san.general_names
                .iter()
                .any(|n| matches!(n, GeneralName::IPAddress(b) if *b == ip.octets()))
        };
        assert!(has_ip(lan()) && has_ip(Ipv4Addr::LOCALHOST));
        assert!(
            san.general_names
                .iter()
                .any(|n| matches!(n, GeneralName::DNSName("localhost")))
        );
        let days =
            (c.validity().not_after.timestamp() - c.validity().not_before.timestamp()) / 86_400;
        assert_eq!(days, 30);
        let eku = c.extended_key_usage().unwrap().unwrap().value;
        assert!(eku.server_auth);
        assert!(
            !c.basic_constraints()
                .ok()
                .flatten()
                .is_some_and(|b| b.value.ca)
        );
    }

    #[test]
    fn leaf_is_trusted_inside_the_constraints_and_refused_outside() {
        let ca = Authority::generate().unwrap();
        let ok = ca
            .issue_leaf_unchecked(&[Ipv4Addr::LOCALHOST, lan()])
            .unwrap();
        let ip = |i: Ipv4Addr| ServerName::IpAddress(IpAddr::V4(i).into());
        assert!(check(&ca, &ok.cert_der, ip(Ipv4Addr::LOCALHOST)));
        assert!(check(&ca, &ok.cert_der, ip(lan())));
        assert!(check(
            &ca,
            &ok.cert_der,
            ServerName::try_from("localhost").unwrap()
        ));
        // A public address is outside the name constraints.
        let public = Ipv4Addr::new(8, 8, 8, 8);
        let bad = ca.issue_leaf_unchecked(&[public]).unwrap();
        assert!(!check(&ca, &bad.cert_der, ip(public)));
        // And a different CA is not trusted at all.
        let other = Authority::generate().unwrap();
        assert!(!check(&other, &ok.cert_der, ip(lan())));
    }

    #[test]
    fn issue_leaf_skips_addresses_outside_the_ranges() {
        assert!(ip_is_permitted(Ipv4Addr::new(172, 31, 255, 1)));
        assert!(!ip_is_permitted(Ipv4Addr::new(172, 32, 0, 1)));
        assert!(!ip_is_permitted(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(ip_is_permitted(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn fingerprint_format() {
        let ca = Authority::generate().unwrap();
        let short = ca.fingerprint_short();
        let groups: Vec<&str> = short.split(' ').collect();
        assert_eq!(groups.len(), 4);
        assert!(groups.iter().all(|g| {
            g.len() == 4
                && g.bytes()
                    .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        }));
        let full = ca.fingerprint_sha256();
        assert_eq!(full.split(':').count(), 32);
        assert!(full.replace(':', "").starts_with(&short.replace(' ', "")));
    }

    #[test]
    fn mobileconfig_is_a_plist_with_the_cert() {
        let ca = Authority::generate().unwrap();
        let xml = ca.mobileconfig("DESK <1>");
        let doc = roxmltree::Document::parse_with_options(
            &xml,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .unwrap();
        let text = |tag: &str| -> Vec<String> {
            doc.descendants()
                .filter(|n| n.has_tag_name(tag))
                .map(|n| n.text().unwrap_or("").to_string())
                .collect()
        };
        let want = base64::engine::general_purpose::STANDARD.encode(ca.cert_der());
        assert_eq!(text("data"), vec![want]);
        assert!(text("string").contains(&"com.apple.security.root".to_string()));
        assert!(text("string").contains(&"sharebhai on DESK <1>".to_string()));
        // Stable: the same CA gives the same identifiers and UUIDs.
        assert_eq!(xml, ca.mobileconfig("DESK <1>"));
    }

    #[test]
    fn non_windows_refuses_to_persist() {
        if cfg!(windows) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sb-tls-{}", std::process::id()));
        assert!(save(&dir, &Authority::generate().unwrap()).is_err());
        assert!(!dir.exists(), "nothing may be written");
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trip_in_a_temp_dir() {
        let dir = std::env::temp_dir().join(format!("sb-tls-test-{}", rand::random::<u64>()));
        let ca = Authority::generate().unwrap();
        save(&dir, &ca).unwrap();
        // The key file is encrypted: it must not contain the PKCS#8 key bytes.
        let sealed = std::fs::read(dir.join(KEY_FILE)).unwrap();
        let plain = ca.key.serialize_der();
        assert!(
            !sealed
                .windows(plain.len().min(32))
                .any(|w| w == &plain[..w.len()])
        );
        let back = load(&dir).unwrap().unwrap();
        assert_eq!(back.cert_der(), ca.cert_der());
        assert_eq!(back.fingerprint_short(), ca.fingerprint_short());
        // The reloaded CA can still sign a leaf the CA certificate trusts.
        let leaf = back.issue_leaf_unchecked(&[Ipv4Addr::LOCALHOST]).unwrap();
        assert!(check(
            &ca,
            &leaf.cert_der,
            ServerName::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST).into())
        ));
        // Open + regenerate replace the stored CA.
        let tls = Tls::open(dir.clone(), &[]).unwrap();
        let before = tls.authority().fingerprint_short();
        assert_eq!(before, ca.fingerprint_short());
        tls.regenerate().unwrap();
        let after = load(&dir).unwrap().unwrap().fingerprint_short();
        assert_ne!(before, after);
        assert_eq!(after, tls.authority().fingerprint_short());
        assert!(!dir.join(format!("{KEY_FILE}.new")).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn unusable_ca_files_are_set_aside_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("sb-tls-aside-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        // Damaged files: not DPAPI data and not a certificate.
        std::fs::write(dir.join(KEY_FILE), b"damaged").unwrap();
        std::fs::write(dir.join(CERT_FILE), b"damaged").unwrap();
        let tls = Tls::open(dir.clone(), &[]).unwrap();
        // A new CA is in place and says so.
        assert!(load(&dir).unwrap().is_some());
        assert!(tls.notice().unwrap().contains("must install it again"));
        // The old files still exist, moved aside, with their bytes intact.
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".unusable-"))
            .collect();
        assert_eq!(kept.len(), 2, "both damaged files are kept: {kept:?}");
        for name in &kept {
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), b"damaged");
        }
        // A healthy start has no notice.
        let again = Tls::open(dir.clone(), &[]).unwrap();
        assert!(again.notice().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
