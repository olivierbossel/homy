//! Takes secrets and personal details out of text before it is kept.

use regex::{Captures, Regex};
use std::sync::LazyLock;

struct Rule {
    find: Regex,
    with: &'static str,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    [
        // The path and query of addresses: they carry tokens, ids and file names.
        (
            r"(?i)\b((?:https?|wss?|imaps?|smtps?|postgres(?:ql)?|s3|sftp|smb|webdavs?)://)(?:[^\s/@]+@)?([^\s/?#)\]\x22'>]+)[^\s)\]\x22'>]*",
            "$1$2/…",
        ),
        // Homy's own tokens, and the usual ones of other services.
        (r"\b(?:hs|hk|hdav|hoa|hor|hoc|hcl)_[A-Za-z0-9_\-]{8,}", "[token]"),
        (r"\b(?:sk|pk|rk|ghp|gho|xox[a-z]|ya29)[-_.][A-Za-z0-9_\-.]{12,}", "[token]"),
        (r"\beyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+(?:\.[A-Za-z0-9_\-]*)?", "[token]"),
        (r"\b\d{6,12}:[A-Za-z0-9_\-]{30,}", "[token]"),
        (r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=\-]{8,}", "$1 [secret]"),
        (
            r#"(?i)\b(password|passwd|pwd|secret|token|api[_-]?key|authorization|client_secret|refresh_token|access_token|code_verifier)(["']?\s*[:=]\s*)["']?[^\s"',;&}]+"#,
            "$1$2[secret]",
        ),
        (r"(?i)\b[A-Z0-9._%+\-]+@[A-Z0-9.\-]+\.[A-Z]{2,}\b", "[email]"),
        // IBANs, spaced or not.
        (r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b", "[iban]"),
    ]
    .into_iter()
    .map(|(find, with)| Rule {
        find: Regex::new(find).expect("a valid pattern"),
        with,
    })
    .collect()
});

/// `text` without secrets, addresses' paths, emails and IBANs, cut after `max` characters.
pub fn redact(text: &str, max: usize) -> String {
    // Cut first, with room for what the rules take out: a huge text costs no more than a long one.
    let mut out: String = text.chars().take(max * 2).filter(|c| *c != '\0').collect();
    for r in RULES.iter() {
        if r.find.is_match(&out) {
            out = r
                .find
                .replace_all(&out, |c: &Captures<'_>| {
                    let mut s = String::new();
                    c.expand(r.with, &mut s);
                    s
                })
                .into_owned();
        }
    }
    if out.chars().count() > max {
        out = out.chars().take(max).collect::<String>() + "…";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn takes_secrets_out() {
        let r = |s: &str| redact(s, 500);
        assert_eq!(
            r("GET https://api.telegram.org/bot123456:AAAA/getMe failed"),
            "GET https://api.telegram.org/… failed"
        );
        assert_eq!(r("postgres://homy:pw@db:5433/homy"), "postgres://db:5433/…");
        assert_eq!(r("mail from ana.k+x@example.co.uk"), "mail from [email]");
        assert_eq!(r("iban CH93 0076 2011 6238 5295 7 ok"), "iban [iban] ok");
        assert_eq!(r("DE89370400440532013000"), "[iban]");
        assert!(!r("password=hunter22 x").contains("hunter22"));
        assert!(!r(r#"{"refresh_token":"abcdef"}"#).contains("abcdef"));
        assert!(!r("Authorization: Bearer abc.def.ghi-jkl").contains("def"));
        assert!(!r("hk_0123456789abcdef").contains("0123"));
    }

    #[test]
    fn leaves_the_rest() {
        for s in [
            "connection refused (os error 61)",
            "crates/homy-core/src/files.rs:403",
            "job 0197a6f0-52c1-7000-8000-000000000000 failed",
            "relation \"log_events\" does not exist",
            "expected token at line 3",
        ] {
            assert_eq!(redact(s, 500), s);
        }
        assert_eq!(redact("abcdef", 3), "abc…");
    }
}
