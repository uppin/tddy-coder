//! Session tokens signed by the **minting daemon's own Ed25519 key**, verifiable by any daemon
//! that can resolve that key — with no secret shared between them.
//!
//! Token format: `v2.<base64url(json payload)>.<base64url(ed25519 signature)>`, the signature
//! covering the ASCII bytes `v2.<base64url(json payload)>`. The payload carries the GitHub
//! identity, `iat`/`exp`, and a **`kid`** naming the key that signed it. A verifier reads `kid`
//! first, resolves the public key it names, and only then checks the signature — which is what
//! lets a fleet authenticate each other's tokens without every daemon holding one secret.
//!
//! This crate owns the format; it does not own **key material or key distribution**. It takes an
//! `ed25519_dalek::SigningKey` and hands back a `VerifyingKey`-shaped question, because it sits
//! *below* the daemon's identity boundary in the crate graph: the crate that generates, persists
//! and publishes the keypair (`tddy-daemon-auth`) depends on this one, so a type from there cannot
//! appear in these signatures. What it offers that crate instead is [`SessionTokenAuthority`] —
//! "is this token genuine, whoever signed it" — which the OAuth service of `tddy-github` verifies
//! through without knowing how a peer's key is found.
//!
//! See `packages/tddy-github/docs/session-token.md` for the format in full.

mod authority;
mod claims;
mod error;
mod key;
mod signer;
mod verifier;

pub use authority::SessionTokenAuthority;
pub use claims::{
    GitHubUser, SessionClaims, TokenKind, TokenPrincipal, AGENT_TOKEN_TTL, REFRESH_TOKEN_TTL,
    SESSION_TOKEN_TTL, TOKEN_VERSION,
};
pub use error::SessionTokenError;
pub use key::{spki_der, KeyId};
pub use signer::SessionTokenSigner;
pub use verifier::SessionTokenVerifier;

/// The public-key types this crate's signer and verifier are written in, so a dependent can name
/// them without depending on `ed25519-dalek` itself.
pub use ed25519_dalek::{SigningKey as Ed25519SigningKey, VerifyingKey as Ed25519VerifyingKey};

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    const THE_LOGIN: &str = "operator";

    #[test]
    fn a_token_verifies_under_the_public_half_of_the_key_that_signed_it() {
        // Given a daemon's signer
        let signer = a_signer_for(the_first_key());

        // When it mints an access token and that token is verified under its public key
        let token = signer.mint_access(&an_operator());
        let claims = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now());

        // Then the claims come back naming the operator and the key that signed them
        assert_eq!(
            claims.map(|claims| (claims.login, claims.kid)),
            Ok((
                THE_LOGIN.to_string(),
                KeyId::of(&the_first_key().verifying_key())
            ))
        );
    }

    #[test]
    fn verify_rejects_a_token_carrying_another_keys_signature() {
        // Given one daemon's token and another daemon's signature over its own token
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let forgery = a_signer_for(the_second_key()).mint_access(&an_operator());

        // When the second signature is spliced onto the first token's payload
        //
        // Both segments are canonical base64url the encoder itself produced, so this rejection is
        // the signature check and nothing else — unlike editing a character of the encoding, which
        // a decoder may refuse before any key is consulted.
        let spliced = format!(
            "{}.{}",
            payload_segment(&token),
            signature_segment(&forgery)
        );

        // Then it is refused as an invalid signature
        assert_eq!(
            SessionTokenVerifier::verify(&spliced, &the_first_key().verifying_key(), now())
                .map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn verify_rejects_a_v1_token_as_an_unsupported_version() {
        // Given a token in the HMAC format this one replaces
        let v1 = a_v1_token();

        // When a v2 verifier is given it
        let refusal = SessionTokenVerifier::verify(&v1, &the_first_key().verifying_key(), now());

        // Then it says so by version, not by signature — a rollout must be diagnosable
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnsupportedVersion)
        );
    }

    #[test]
    fn verify_rejects_a_token_that_names_a_key_other_than_the_one_supplied() {
        // Given a token one daemon signed
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());

        // When it is verified against a different daemon's public key
        let refusal =
            SessionTokenVerifier::verify(&token, &the_second_key().verifying_key(), now());

        // Then it is refused — a caller that resolved the wrong key is told so, not handed claims
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn verify_rejects_a_token_whose_expiry_has_passed() {
        // Given a token minted an hour before it is presented, with a five-minute life
        let issued_at = now() - Duration::from_secs(3600);
        let token = a_signer_for(the_first_key()).mint_kind_with_issued_at(
            &an_operator(),
            TokenKind::Access,
            issued_at,
            SESSION_TOKEN_TTL,
        );

        // When it is verified
        let refusal = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now());

        // Then it is expired
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Expired));
    }

    #[test]
    fn the_key_id_of_a_token_is_readable_without_verifying_it() {
        // Given a token whose signature has been replaced with another key's
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let forgery = a_signer_for(the_second_key()).mint_access(&an_operator());
        let spliced = format!(
            "{}.{}",
            payload_segment(&token),
            signature_segment(&forgery)
        );

        // When its key id is read
        let named = SessionTokenVerifier::key_id_of(&spliced);

        // Then the id is still legible — it is what tells a verifier which key to fetch, and the
        // token is trusted only once that key verifies it
        assert_eq!(named, Ok(KeyId::of(&the_first_key().verifying_key())));
    }

    #[test]
    fn a_key_id_identifies_one_key_and_distinguishes_it_from_another() {
        // Given two daemons' public keys
        let first = the_first_key().verifying_key();
        let second = the_second_key().verifying_key();

        // Then each key's id is stable across derivations, and no two keys share one
        let (first_again, first_id, second_id) =
            (KeyId::of(&first), KeyId::of(&first), KeyId::of(&second));
        assert_eq!(
            (first_again == first_id, first_id == second_id),
            (true, false)
        );
    }

    #[test]
    fn a_payload_without_a_kind_is_refused_as_malformed() {
        // Given a correctly signed `v2` token whose payload carries no `kind` — which no `v2`
        // signer ever writes
        let key = the_first_key();
        let payload = serde_json::json!({
            "kid": KeyId::of(&key.verifying_key()),
            "id": 1,
            "login": "operator",
            "avatar_url": "",
            "name": "operator",
            "iat": 0,
            "exp": u64::MAX,
        });
        let signing_input = format!("v2.{}", URL_SAFE_NO_PAD.encode(payload.to_string()));
        let signature = key.sign(signing_input.as_bytes());
        let token = format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        );

        // When it is verified under the key that signed it
        let refusal = SessionTokenVerifier::verify(&token, &key.verifying_key(), now());

        // Then it is refused for its shape rather than read as an access token
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Malformed));
    }

    #[test]
    fn a_well_formed_token_of_an_unknown_version_is_an_unsupported_version() {
        // Given a genuine token relabelled as a future format
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let relabelled = token.replacen("v2.", "v3.", 1);

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&relabelled, &the_first_key().verifying_key(), now());

        // Then the version, not the signature, is what refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnsupportedVersion)
        );
    }

    #[test]
    fn a_token_is_valid_through_its_expiry_second_and_expired_the_second_after() {
        // Given a token issued at a fixed instant for five minutes
        let issued_at = UNIX_EPOCH + Duration::from_secs(1_000);
        let token = a_signer_for(the_first_key()).mint_kind_with_issued_at(
            &an_operator(),
            TokenKind::Access,
            issued_at,
            SESSION_TOKEN_TTL,
        );
        let key = the_first_key().verifying_key();
        let exp = issued_at + SESSION_TOKEN_TTL;

        // When it is verified at its expiry second, and one second later
        let at_exp = SessionTokenVerifier::verify(&token, &key, exp).map(|_| ());
        let after =
            SessionTokenVerifier::verify(&token, &key, exp + Duration::from_secs(1)).map(|_| ());

        // Then `exp` is the last second it is accepted
        assert_eq!((at_exp, after), (Ok(()), Err(SessionTokenError::Expired)));
    }

    #[test]
    fn a_refresh_token_is_distinguishable_from_an_access_token() {
        // Given one signer minting both credentials for one operator
        let signer = a_signer_for(the_first_key());

        // When each is verified
        let access = the_kind_of(&signer.mint_access(&an_operator()));
        let refresh = the_kind_of(&signer.mint_refresh(&an_operator()));

        // Then the two roles stay separate: an access token cannot mint, a refresh token cannot
        // authenticate an RPC, and the kind is what enforces it
        assert_eq!((access, refresh), (TokenKind::Access, TokenKind::Refresh));
    }

    #[test]
    fn a_malformed_token_is_refused_as_malformed() {
        // Given something that is not a token at all
        let refusal =
            SessionTokenVerifier::verify("not-a-token", &the_first_key().verifying_key(), now());

        // Then it is refused for its shape, before any key is consulted
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Malformed));
    }

    #[test]
    fn verify_rejects_a_token_with_a_tampered_signature() {
        // Given a valid token whose signature has had one bit flipped
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let tampered = with_tampered_signature(&token);

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&tampered, &the_first_key().verifying_key(), now());

        // Then the signature check is what refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn a_minted_token_carries_the_identity_and_lifetime_it_was_minted_with() {
        // Given a signer and the operator it mints for
        let signer = a_signer_for(the_first_key());

        // When a token with a five-minute life is minted and verified
        let token = signer.mint_with_issued_at(&an_operator(), now(), Duration::from_secs(300));
        let claims = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now())
            .expect("a freshly minted token verifies");

        // Then the operator comes back intact, valid for exactly the requested window
        assert_eq!(
            (
                claims.user().login,
                claims.user().id,
                claims.exp - claims.iat
            ),
            (THE_LOGIN.to_string(), an_operator().id, 300)
        );
    }

    #[test]
    fn an_access_token_lives_five_minutes_and_a_refresh_token_seven_days() {
        // Given one signer minting both credentials
        let signer = a_signer_for(the_first_key());

        // When each is minted and verified
        let lifetime = |token: &str| {
            let claims = SessionTokenVerifier::verify(
                token,
                &the_first_key().verifying_key(),
                SystemTime::now(),
            )
            .expect("a freshly minted token verifies");
            claims.exp - claims.iat
        };

        // Then the access token is short-lived and the refresh token outlives it by a week
        assert_eq!(
            (
                lifetime(&signer.mint_access(&an_operator())),
                lifetime(&signer.mint_refresh(&an_operator()))
            ),
            (5 * 60, 7 * 24 * 60 * 60)
        );
    }

    #[test]
    fn a_key_id_read_off_the_wire_must_be_exactly_the_shape_a_key_produces() {
        // Given a genuine key id, and two strings that only resemble one
        let genuine = KeyId::of(&the_first_key().verifying_key());
        let too_short = &genuine.as_str()[..10];
        let not_base64url = "!!!!!!!!!!!!!!!!!!!!!!";

        // When each is parsed
        let parsed = [genuine.as_str(), too_short, not_base64url].map(KeyId::parse);

        // Then only the genuine one is an id — a looser parse would let one key be named two ways
        assert_eq!(
            parsed,
            [
                Ok(genuine.clone()),
                Err(SessionTokenError::Malformed),
                Err(SessionTokenError::Malformed)
            ]
        );
    }

    #[test]
    fn an_agent_token_carries_the_agent_principal_and_a_user_token_carries_none() {
        // Given one signer minting a user's access token and an agent's token under that user
        let signer = a_signer_for(the_first_key());
        let user = signer.mint_access(&an_operator());
        let agent = signer.mint_agent(&an_operator(), Duration::from_secs(600), "s-agent");

        // When each is verified
        let principal_of = |token: &str| {
            SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
                .expect("a freshly minted token verifies")
                .principal
        };

        // Then only the agent's says so; both still name the user and authenticate an RPC
        assert_eq!(
            (principal_of(&user), principal_of(&agent)),
            (None, Some(TokenPrincipal::Agent))
        );
        assert_eq!(the_kind_of(&agent), TokenKind::Access);
    }

    #[test]
    fn an_agent_token_names_the_session_it_was_minted_for_and_a_user_token_names_none() {
        // Given
        let signer = a_signer_for(the_first_key());
        let user = signer.mint_access(&an_operator());
        let agent = signer.mint_agent(&an_operator(), Duration::from_secs(600), "s-agent");

        // When
        let session_of = |token: &str| {
            SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
                .expect("a freshly minted token verifies")
                .session_id
        };

        // Then
        assert_eq!(
            (session_of(&user), session_of(&agent)),
            (None, Some("s-agent".to_string()))
        );
    }

    #[test]
    fn a_token_minted_before_principals_existed_reads_as_a_user_token() {
        // Given a genuinely signed payload in the shape every signer wrote before this claim existed
        let key = the_first_key();
        let payload = format!(
            r#"{{"kid":"{}","id":1,"login":"operator","avatar_url":"","name":"operator","iat":0,"exp":9999999999,"kind":"access"}}"#,
            KeyId::of(&key.verifying_key())
        );
        let token = signed(&key, &payload);

        // When it is verified
        let claims = SessionTokenVerifier::verify(&token, &key.verifying_key(), now());

        // Then it is accepted as the user token it always was
        assert_eq!(
            claims.map(|claims| (claims.login, claims.principal)),
            Ok((THE_LOGIN.to_string(), None))
        );
    }

    #[test]
    fn a_user_token_rewritten_to_claim_the_agent_principal_is_refused() {
        // Given a user's genuine token whose payload is rewritten to claim the agent principal
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let mut claims: serde_json::Value = serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(payload_segment(&token).trim_start_matches("v2."))
                .expect("a minted payload is base64url"),
        )
        .expect("a minted payload is JSON");
        claims["principal"] = serde_json::json!("agent");
        let rewritten = format!(
            "v2.{}.{}",
            URL_SAFE_NO_PAD.encode(claims.to_string()),
            signature_segment(&token)
        );

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&rewritten, &the_first_key().verifying_key(), now());

        // Then the signature, which covers the principal, refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    /// `payload` signed by `key` in the `v2` shape, exactly as a signer lays a token out.
    fn signed(key: &SigningKey, payload: &str) -> String {
        let signing_input = format!("v2.{}", URL_SAFE_NO_PAD.encode(payload));
        let signature = key.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }

    /// Flip one bit of the *decoded* signature and re-encode it.
    ///
    /// Tampering with a base64url character instead is not a signature change at all when the
    /// character is the last one: a 64-byte signature leaves four must-be-zero bits there, so most
    /// substitutions yield a non-canonical encoding that fails to *decode* — `Malformed`, not
    /// `InvalidSignature` — depending on what the untampered signature happened to end in. Working
    /// on the bytes makes the tampering the only thing that differs, on every run.
    fn with_tampered_signature(token: &str) -> String {
        let mut signature = URL_SAFE_NO_PAD
            .decode(signature_segment(token))
            .expect("a minted token's signature is base64url");
        signature[0] ^= 0x01;
        format!(
            "{}.{}",
            payload_segment(token),
            URL_SAFE_NO_PAD.encode(signature)
        )
    }

    fn the_kind_of(token: &str) -> TokenKind {
        SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
            .expect("a freshly minted token verifies")
            .kind
    }

    /// A token in the retired `v1` shape — `v1.<payload>.<32-byte HMAC tag>` — as a browser that
    /// signed in before the cutover still holds one.
    fn a_v1_token() -> String {
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"id":1,"login":"operator","avatar_url":"","name":"operator","iat":0,"exp":9999999999,"kind":"access"}"#,
        );
        let tag = URL_SAFE_NO_PAD.encode([0x5au8; 32]);
        format!("v1.{payload}.{tag}")
    }

    /// The payload half of a token — `v2.<payload>` — which is what the signature covers.
    fn payload_segment(token: &str) -> String {
        token
            .rsplit_once('.')
            .expect("a token has three segments")
            .0
            .to_string()
    }

    fn signature_segment(token: &str) -> String {
        token
            .rsplit_once('.')
            .expect("a token has three segments")
            .1
            .to_string()
    }

    fn a_signer_for(key: SigningKey) -> SessionTokenSigner {
        SessionTokenSigner::new(key)
    }

    /// Fixed key material, so a failure names a behaviour rather than a seed.
    fn the_first_key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn the_second_key() -> SigningKey {
        SigningKey::from_bytes(&[9u8; 32])
    }

    fn an_operator() -> GitHubUser {
        GitHubUser {
            id: 1,
            login: THE_LOGIN.to_string(),
            avatar_url: String::new(),
            name: THE_LOGIN.to_string(),
        }
    }

    /// The clock tokens are verified against. The real one, because `mint_access` and
    /// `mint_refresh` stamp the real one — a fixed instant would drift past their expiry.
    fn now() -> SystemTime {
        SystemTime::now()
    }
}
