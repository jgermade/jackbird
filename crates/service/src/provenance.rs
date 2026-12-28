//! Whether a release is this repository's own: its `SHA256SUMS`, signed by the release workflow
//! (GitHub's build provenance, kept beside it as `SHA256SUMS.sigstore.json`) and checked offline,
//! by the installed binary, against Sigstore's roots built into it. The helper (helper.rs) checks
//! it as root before it installs anything: a file changed in a release, or a release made by
//! anything but the workflow on `main`, is refused. As lan-c0d3r's `release.rs` does it.

use sha2::{Digest, Sha256};
use sigstore_verify::trust_root::{SIGSTORE_PRODUCTION_TRUSTED_ROOT, TrustedRoot};
use sigstore_verify::types::{Bundle, Sha256Hash, SignatureContent};
use sigstore_verify::{VerificationPolicy, verify};

/// Who may sign: a workflow, and the repository it is in, by GitHub's own numbers (a name can
/// change hands).
struct Signer {
    workflow: &'static str,
    repository: &'static str,
    owner: &'static str,
}

const RELEASES: Signer = Signer {
    workflow: "https://github.com/jgermade/jackbird/.github/workflows/release.yml@refs/heads/main",
    repository: "1319292687",
    owner: "2305833",
};
const ISSUER: &str = "https://token.actions.githubusercontent.com";
const MAIN: &str = "refs/heads/main";

fn hash(bytes: &[u8]) -> Sha256Hash {
    Sha256Hash::new(Sha256::digest(bytes).into())
}

/// The bundle signs this digest, as `signer`, run by hand on `main` on GitHub's own machines.
fn authenticate(digest: Sha256Hash, bundle: &Bundle, signer: &Signer) -> Result<(), String> {
    let root = TrustedRoot::from_json(SIGSTORE_PRODUCTION_TRUSTED_ROOT).map_err(|error| error.to_string())?;
    let policy = VerificationPolicy::new(signer.workflow, ISSUER);
    let result = verify(digest, bundle, &policy, &root).map_err(|error| error.to_string())?;
    let claims = &result
        .certificate()
        .ok_or("a signature without its certificate")?
        .ci_claims;
    if claims.source_repository_identifier.as_deref() != Some(signer.repository)
        || claims.source_repository_owner_identifier.as_deref() != Some(signer.owner)
        || claims.source_repository_ref.as_deref() != Some(MAIN)
        || claims.runner_environment.as_deref() != Some("github-hosted")
        || claims.build_trigger.as_deref() != Some("workflow_dispatch")
    {
        return Err("signed by something other than the release workflow".into());
    }
    let SignatureContent::DsseEnvelope(envelope) = &bundle.content else {
        return Err("not a build's provenance".into());
    };
    let statement: serde_json::Value =
        serde_json::from_slice(envelope.payload.as_bytes()).map_err(|error| error.to_string())?;
    if envelope.payload_type != "application/vnd.in-toto+json"
        || statement["_type"] != "https://in-toto.io/Statement/v1"
        || statement["predicateType"] != "https://slsa.dev/provenance/v1"
    {
        return Err("not a build's provenance".into());
    }
    Ok(())
}

/// The one digest the sums give for a name: none, two or a malformed one are refused.
pub fn only_digest(sums: &str, name: &str) -> Result<String, String> {
    let mut found = sums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, file)| *file == name);
    let (sum, _) = found.next().ok_or_else(|| format!("SHA256SUMS does not list {name}"))?;
    if found.next().is_some()
        || sum.len() != 64
        || !sum
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!("SHA256SUMS does not list {name} once, well"));
    }
    Ok(sum.to_owned())
}

/// The workflow runs on `main`, so its signature says nothing of the version: a line for `VERSION`
/// (the digest of the version and a line's end) does, and an older release cannot pass for it.
fn check_version(sums: &str, version: &str) -> Result<(), String> {
    if only_digest(sums, "VERSION")? == hash(format!("{version}\n").as_bytes()).to_hex() {
        Ok(())
    } else {
        Err(format!("SHA256SUMS is another version's, not {version}'s"))
    }
}

/// The sums are `version`'s, signed by the release workflow.
pub fn check_manifest(sums: &str, bundle: &str, version: &str) -> Result<(), String> {
    let bundle = Bundle::from_json(bundle).map_err(|error| error.to_string())?;
    authenticate(hash(sums.as_bytes()), &bundle, &RELEASES)
        .map_err(|error| format!("the release's signature is not good: {error}"))?;
    check_version(sums, version)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A public attestation by a sister repository's release workflow (lan-c0d3r v0.0.8).
    const SISTERS: &str = include_str!("../tests/fixtures/lan-c0d3r-v0.0.8.sigstore.json");
    const SISTER: Signer = Signer {
        workflow: "https://github.com/jgermade/lan-c0d3r/.github/workflows/release.yml@refs/heads/main",
        repository: "1499819999",
        owner: "2305833",
    };

    #[test]
    fn a_real_signature_holds_for_its_digest_and_its_signer_alone() {
        let bundle = Bundle::from_json(SISTERS).unwrap();
        let digest =
            || Sha256Hash::from_hex("59f341cd4563ef079ba81d4142fb3731661593aa8be4d82c18ad85f7ed19f10e").unwrap();
        authenticate(digest(), &bundle, &SISTER).unwrap();
        assert!(authenticate(Sha256Hash::from_hex(&"00".repeat(32)).unwrap(), &bundle, &SISTER).is_err());
        assert!(authenticate(digest(), &bundle, &RELEASES).is_err());
        let another = Signer {
            repository: "1",
            ..SISTER
        };
        assert!(authenticate(digest(), &bundle, &another).is_err());
        assert!(check_manifest("", SISTERS, "0.0.8").is_err());
        assert!(check_manifest("", "{}", "0.0.8").is_err());
    }

    #[test]
    fn a_name_is_listed_once_and_the_version_is_the_one_asked() {
        let sum = hash(b"1.2.3\n").to_hex();
        let sums = format!("{sum}  VERSION\n");
        check_version(&sums, "1.2.3").unwrap();
        assert!(check_version(&sums, "1.2.4").is_err());
        assert!(check_version(&sums.repeat(2), "1.2.3").is_err());
        assert!(check_version("", "1.2.3").is_err());
        assert!(only_digest("abc  file\n", "file").is_err());
        assert!(only_digest(&format!("{sum}  file2\n"), "file").is_err());
    }
}
