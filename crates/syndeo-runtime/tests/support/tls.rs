//! Certificates for the native clients' tests: a test CA, the runtime's
//! identity it issued for 127.0.0.1, a second identity it issued (for a
//! relay a test puts between client and runtime), and a CA that issued
//! nothing here. Each is valid from yesterday for 30 days: Apple's TLS policy
//! refuses server certificates valid for longer than it allows, which rcgen's
//! defaults are.

use super::Identity;
use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use std::time::{SystemTime, UNIX_EPOCH};

/// The calendar date `days` after 1970-01-01 (proleptic Gregorian).
pub fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

fn validity(params: &mut CertificateParams) {
    let today = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86_400) as i64;
    let (y, m, d) = civil(today - 1);
    params.not_before = date_time_ymd(y, m, d);
    let (y, m, d) = civil(today + 30);
    params.not_after = date_time_ymd(y, m, d);
}

fn ca(name: &str) -> (CertificateParams, KeyPair, String) {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    params.distinguished_name.push(DnType::CommonName, name);
    validity(&mut params);
    let key = KeyPair::generate().unwrap();
    let pem = params.self_signed(&key).unwrap().pem();
    (params, key, pem)
}

/// What [`issue`] makes.
pub struct Issued {
    /// The runtime's certificate and key, and the CA that issued them.
    pub identity: Identity,
    /// Another certificate and key for 127.0.0.1 from the same CA (PEM).
    pub second_cert: String,
    pub second_key: String,
    /// A CA that issued neither (PEM).
    pub other_ca: String,
}

/// A CA named `name`, two server identities for 127.0.0.1 it issued, and
/// another CA.
pub fn issue(name: &str) -> Issued {
    let (params, key, ca_pem) = ca(name);
    let issuer = Issuer::new(params, key);
    let leaf = || {
        let mut leaf = CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap();
        leaf.distinguished_name
            .push(DnType::CommonName, "127.0.0.1");
        leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        validity(&mut leaf);
        let leaf_key = KeyPair::generate().unwrap();
        let cert = leaf.signed_by(&leaf_key, &issuer).unwrap();
        (cert.pem(), leaf_key.serialize_pem())
    };
    let (cert_pem, key_pem) = leaf();
    let (second_cert, second_key) = leaf();
    let (_, _, other_ca) = ca("Some other CA");
    Issued {
        identity: Identity {
            cert_pem,
            key_pem,
            ca_pem,
        },
        second_cert,
        second_key,
        other_ca,
    }
}
