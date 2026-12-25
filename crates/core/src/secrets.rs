//! Recognises keys and tokens in copied text, so that they are not written down. Only shapes that are
//! known to be secrets count; guessing by randomness would lose too much that is worth keeping.

/// How a token begins, and how many letters, digits, `-` or `_` must follow.
const STARTS: &[(&str, usize)] = &[
    ("sk-ant-", 20),
    ("sk-proj-", 20),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("github_pat_", 30),
    ("glpat-", 16),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("xoxa-", 20),
    ("xapp-", 20),
    ("AIza", 30),
    ("hf_", 30),
    ("npm_", 30),
    ("sk_live_", 16),
    ("rk_live_", 16),
    ("whsec_", 20),
];

pub fn secret(text: &str) -> bool {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY") {
        return true;
    }
    text.split_whitespace().any(|w| address(w) || w.split(|c: char| !(word(c) || c == '.')).any(token))
}
fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}
fn token(t: &str) -> bool {
    let known = STARTS.iter().any(|(s, n)| t.strip_prefix(s).is_some_and(|r| r.chars().take_while(|c| word(*c)).count() >= *n));
    // Older keys of OpenAI, which have nothing but letters and digits after the start.
    let plain = t.strip_prefix("sk-").is_some_and(|r| r.len() >= 32 && r.bytes().all(|b| b.is_ascii_alphanumeric()));
    let amazon = t.len() == 20 && (t.starts_with("AKIA") || t.starts_with("ASIA")) && t.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    // The key somebody streams to Twitch with.
    let stream = t.strip_prefix("live_").and_then(|r| r.split_once('_')).is_some_and(|(a, b)| a.len() >= 6 && a.bytes().all(|b| b.is_ascii_digit()) && b.len() >= 20);
    known || plain || amazon || stream || parts(t)
}
/// Three parts with dots between them: signed web tokens, and what bots of Discord sign in with.
fn parts(t: &str) -> bool {
    let p: Vec<&str> = t.split('.').collect();
    let [a, b, c] = p[..] else { return false };
    if !p.iter().all(|p| p.chars().all(word)) {
        return false;
    }
    let web = a.starts_with("eyJ") && b.starts_with("eyJ") && c.len() >= 16;
    let bot = a.starts_with(['M', 'N', 'O']) && (23..=30).contains(&a.len()) && (6..=7).contains(&b.len()) && (27..=45).contains(&c.len());
    web || bot
}
/// Addresses that open something by themselves: with a password in them, or a webhook.
fn address(w: &str) -> bool {
    let Some((_, rest)) = w.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let password = host.rsplit_once('@').and_then(|(who, _)| who.split_once(':')).is_some_and(|(_, p)| !p.is_empty());
    password || rest.contains("discord.com/api/webhooks/") || rest.contains("discordapp.com/api/webhooks/") || rest.starts_with("hooks.slack.com/services/")
}

#[cfg(test)]
mod tests {
    use super::*;
    // Put together here, so that nobody who looks for leaked keys finds one in this file.
    fn made(start: &str, n: usize) -> String {
        format!("{start}{}", "a1B2c3D4".repeat(20).chars().take(n).collect::<String>())
    }
    #[test]
    fn keys_are_found() {
        for (s, n) in STARTS {
            assert!(secret(&made(s, *n)), "{s}");
        }
        let all = [
            made("sk-", 48),
            format!("API_KEY=\"{}\"", made("sk-ant-api03-", 40)),
            format!("Authorization: Bearer {}", made("ghp_", 36)),
            format!("some notes\nTOKEN={}\nmore", made("glpat-", 20)),
            format!("AKIA{}", "ABCD1234".repeat(2)),
            made("live_123456789_", 30),
            format!("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.{}", made("", 43)),
            format!("{}.{}.{}", made("MT", 24), "GabcDe", made("", 38)),
            "postgres://neko:hunter2@db.example:5432/chat".into(),
            format!("https://discord.com/api/webhooks/123/{}", made("", 60)),
            format!("-----BEGIN OPENSSH {} KEY-----\nabc", "PRIVATE"),
        ];
        for t in all {
            assert!(secret(&t), "{t}");
        }
    }
    #[test]
    fn everything_else_is_kept() {
        let all = [
            "",
            "hello there",
            "https://github.com/x/y?tab=readme#a",
            "https://example.com:8080/a@b:c",
            "ssh://git@github.com/x/y.git",
            "mail me at a@b.example",
            "sk-",
            "sk-learn-is-a-library-for-machine-learning-in-python",
            "ghp_short",
            "live_view_of_the_harbour",
            "com.example.application",
            "Microsoft.Windows.Common-Controls",
            "0cc175b9c0f1b6a831c399e269772661",
            "-----BEGIN CERTIFICATE-----",
            "123e4567-e89b-12d3-a456-426614174000",
            "#ff8800",
        ];
        for t in all {
            assert!(!secret(t), "{t}");
        }
    }
}
