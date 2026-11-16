//! Software P-256 passkey. The private key stays in the vault. Registration
//! with a site is a later system-extension step; this module only creates
//! and signs.

use p256::SecretKey;
use p256::ecdsa::Signature;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use rand::RngCore;

use crate::{Error, Result};

/// Material written into the vault. Private bytes are PKCS#8 DER.
pub(crate) struct Material {
    pub rp_id: String,
    pub user_name: String,
    pub user_handle: Vec<u8>,
    pub credential_id: Vec<u8>,
    pub public_cose: Vec<u8>,
    pub private_pkcs8: Vec<u8>,
}

pub(crate) fn generate(rp_id: &str, user_name: &str) -> Result<Material> {
    check_rp(rp_id)?;
    check_label("user name", user_name)?;
    let secret = SecretKey::random(&mut rand::rngs::OsRng);
    let public = secret.public_key().to_encoded_point(false);
    let x = public
        .x()
        .ok_or_else(|| Error::Bad("public key".to_owned()))?;
    let y = public
        .y()
        .ok_or_else(|| Error::Bad("public key".to_owned()))?;
    let private_pkcs8 = secret
        .to_pkcs8_der()
        .map_err(|error| Error::Bad(error.to_string()))?
        .as_bytes()
        .to_vec();
    Ok(Material {
        rp_id: rp_id.to_owned(),
        user_name: user_name.to_owned(),
        user_handle: random_bytes(32),
        credential_id: random_bytes(16),
        public_cose: cose_p256(x, y),
        private_pkcs8,
    })
}

pub(crate) fn sign(private_pkcs8: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    let secret =
        SecretKey::from_pkcs8_der(private_pkcs8).map_err(|error| Error::Bad(error.to_string()))?;
    let key = p256::ecdsa::SigningKey::from(secret);
    let signature: Signature = key.sign(message);
    let der = signature.to_der().as_bytes().to_vec();
    let verifying = p256::ecdsa::VerifyingKey::from(&key);
    verifying
        .verify(message, &signature)
        .map_err(|_| Error::Bad("signature did not verify".to_owned()))?;
    Ok(der)
}

fn check_rp(rp_id: &str) -> Result<()> {
    let ok = !rp_id.is_empty()
        && rp_id.len() <= 253
        && !rp_id.contains("://")
        && !rp_id.contains('/')
        && !rp_id.contains(' ')
        && (rp_id == "localhost" || rp_id.contains('.'));
    if ok {
        Ok(())
    } else {
        Err(Error::Bad("relying party id must be a domain".to_owned()))
    }
}

fn check_label(what: &str, value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 128 {
        Err(Error::Bad(format!("{what} is empty or too long")))
    } else {
        Ok(())
    }
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut bytes = vec![0_u8; len];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes
}

/// COSE_Key EC2 for P-256, canonical integer key order.
fn cose_p256(x: &[u8], y: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(77);
    out.push(0xA5);
    out.extend_from_slice(&[0x01, 0x02]);
    out.extend_from_slice(&[0x03, 0x26]);
    out.extend_from_slice(&[0x20, 0x01]);
    out.extend_from_slice(&[0x21, 0x58, 0x20]);
    out.extend_from_slice(x);
    out.extend_from_slice(&[0x22, 0x58, 0x20]);
    out.extend_from_slice(y);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cose_key_is_a_five_entry_map() {
        let material = generate("chatgpt.com", "ada@example.com").unwrap();
        assert_eq!(material.public_cose[0], 0xA5);
        assert_eq!(material.public_cose.len(), 77);
        assert!(sign(&material.private_pkcs8, b"challenge").is_ok());
    }

    #[test]
    fn rejects_a_url_as_relying_party() {
        assert!(generate("https://chatgpt.com", "ada").is_err());
    }
}
