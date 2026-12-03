//! Sensitive-information detection over OCR output, so the editor can offer
//! "redact these" boxes. Runs entirely locally.
//!
//! How it works: each OCR line is joined into one string (words separated by a single
//! space) with the byte range of every word remembered. Detectors run over that string,
//! so a value the OCR engine split into several words ("4111 1111 1111 1111", a key
//! broken after a hyphen, `label:` + value) is still one match. Each match is mapped back
//! to the words it touches; when it starts or ends inside a word (`pwd=hunter2`) the
//! word's rectangle is cut proportionally to character position, rounded outward so the
//! box never under-covers the secret.
//!
//! Precision over recall: every detector has a validator beyond its pattern (checksum,
//! known prefix plus length and entropy, valid ranges, a label in front). A tool that
//! boxes half the screen gets switched off.
//!
//! OCR confusions: only checksum-validated kinds tolerate them, because the checksum
//! rejects the extra candidates the tolerance lets in. Card numbers accept O/o as 0,
//! I/l as 1, S as 5 and B as 8 (at most a quarter of any group and two in total, and
//! the first character must be a real digit). IBANs accept O/I for 0/1 in the check
//! digits and, in the account part, retry at most two O/I letters as digits. Everything
//! else (keys, emails, phone numbers, IP addresses, SSNs) must match exactly as read.

use crate::geom::Rect;
use crate::ocr::{OcrResult, OcrWord};
use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Email,
    Phone,
    CreditCard,
    Iban,
    ApiKey,
    PrivateKey,
    Jwt,
    Password,
    IpAddress,
    GovernmentId,
    /// Only URLs carrying credentials or tokens.
    Url,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Email => "Email address",
            Kind::Phone => "Phone number",
            Kind::CreditCard => "Card number",
            Kind::Iban => "IBAN",
            Kind::ApiKey => "API key",
            Kind::PrivateKey => "Private key",
            Kind::Jwt => "Access token",
            Kind::Password => "Password",
            Kind::IpAddress => "IP address",
            Kind::GovernmentId => "ID number",
            Kind::Url => "Link with secret",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    /// One rectangle per line the finding touches (a finding can wrap), covering exactly the words involved.
    pub rects: Vec<Rect>,
    /// Safe to show in the UI: masked, e.g. "sk-…a9F2" or "j•••@example.com". Never the full secret.
    pub preview: String,
    /// 0.0..=1.0. Checksum-validated matches (Luhn, IBAN mod-97) are high; loose patterns lower.
    pub confidence: f32,
}

/// Finds sensitive information in recognised text. Output is ordered top-to-bottom,
/// then left-to-right, and no two findings share a word.
pub fn scan(ocr: &OcrResult) -> Vec<Finding> {
    let lines: Vec<Line> = ocr.lines.iter().map(|l| Line::new(&l.words)).collect();
    let mut out = Cands::default();
    for (li, line) in lines.iter().enumerate() {
        detect_line(li, line, &mut out);
    }
    detect_pem(&lines, &mut out);
    resolve(ocr, &lines, out.0)
}

// Specificity, used to decide which detector wins when two match the same words.
// A credential URL outranks the token or email inside it because its box covers both.
const PRIO_PEM: u8 = 100;
const PRIO_URL: u8 = 95;
const PRIO_JWT: u8 = 90;
const PRIO_KEY: u8 = 85;
const PRIO_CHECKSUM: u8 = 80;
const PRIO_GOV_LABEL: u8 = 75;
const PRIO_GOV: u8 = 70;
const PRIO_EMAIL: u8 = 60;
const PRIO_PASSWORD: u8 = 55;
const PRIO_KEY_LABEL: u8 = 50;
const PRIO_IP: u8 = 40;
const PRIO_PHONE: u8 = 35;

const DOT: char = '•';

struct Line {
    text: String,
    /// Byte range of each word in `text`.
    words: Vec<(usize, usize)>,
    digits: usize,
}

impl Line {
    fn new(words: &[OcrWord]) -> Self {
        let mut text = String::with_capacity(words.iter().map(|w| w.text.len() + 1).sum());
        let mut ranges = Vec::with_capacity(words.len());
        for (i, w) in words.iter().enumerate() {
            if i > 0 {
                text.push(' ');
            }
            let s = text.len();
            text.push_str(&w.text);
            ranges.push((s, text.len()));
        }
        let digits = text.bytes().filter(u8::is_ascii_digit).count();
        Line {
            text,
            words: ranges,
            digits,
        }
    }
}

struct Cand {
    kind: Kind,
    prio: u8,
    conf: f32,
    preview: String,
    /// (line, byte start, byte end) in the joined line text.
    segs: Vec<(usize, usize, usize)>,
}

impl Cand {
    fn span_len(&self) -> usize {
        self.segs.iter().map(|s| s.2 - s.1).sum()
    }
}

#[derive(Default)]
struct Cands(Vec<Cand>);

impl Cands {
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        kind: Kind,
        prio: u8,
        conf: f32,
        preview: String,
        li: usize,
        s: usize,
        e: usize,
    ) {
        if e > s {
            self.0.push(Cand {
                kind,
                prio,
                conf,
                preview,
                segs: vec![(li, s, e)],
            });
        }
    }
}

struct Pats {
    email: Regex,
    url: Regex,
    jwt: Regex,
    pem_begin: Regex,
    pem_end: Regex,
    aws: Regex,
    github: Regex,
    sk: Regex,
    stripe: Regex,
    slack: Regex,
    google: Regex,
    discord: Regex,
    other_keys: Regex,
    bearer: Regex,
    labeled: Regex,
    password: Regex,
    ipv4: Regex,
    ipv6: Regex,
    ssn: Regex,
    gov_label: Regex,
    nino: Regex,
    phone_intl: Regex,
    phone_nanp: Regex,
    phone_mobile: Regex,
    phone_label: Regex,
}

fn pats() -> &'static Pats {
    static P: OnceLock<Pats> = OnceLock::new();
    P.get_or_init(|| {
        let r = |s: &str| Regex::new(s).expect("redact pattern");
        Pats {
            email: r(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?)*\.[A-Za-z]{2,24}"),
            url: r(r#"(?i)\b[a-z][a-z0-9+.-]{1,15}://[^\s<>"'`]+"#),
            // OCR often splits a token after a dot, so one space is allowed there.
            jwt: r(r"\beyJ[A-Za-z0-9_-]{6,}\.\s?eyJ[A-Za-z0-9_-]{6,}\.(?:\s?[A-Za-z0-9_-]{8,})?"),
            pem_begin: r(r"-{2,}\s*BEGIN\s+(?:[A-Z0-9]+\s+){0,3}PRIVATE\s+KEY(?:\s+BLOCK)?\s*-{2,}"),
            pem_end: r(r"-{2,}\s*END\s+(?:[A-Z0-9]+\s+){0,3}PRIVATE\s+KEY(?:\s+BLOCK)?\s*-{2,}"),
            aws: r(r"\b(?:AKIA|ASIA|ABIA|ACCA)[A-Z0-9]{16}\b"),
            github: r(r"\b(?:(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60,})\b"),
            // A hyphen followed by one space is a key the OCR engine broke across words.
            sk: r(r"\bsk-\s?(?:[A-Za-z0-9_]|-\s?)+"),
            stripe: r(r"\b(?:(?:sk|rk)_(?:live|test)|pk_live)_[A-Za-z0-9]{16,}"),
            slack: r(r"\b(?:xox[abposr]|xapp)-(?:[A-Za-z0-9]|-\s?)+"),
            google: r(r"\bAIza[0-9A-Za-z_-]{35}"),
            discord: r(r"[A-Za-z0-9_-]{23,28}\.[A-Za-z0-9_-]{6,7}\.[A-Za-z0-9_-]{27,40}"),
            other_keys: r(r"\b(?:SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}|npm_[A-Za-z0-9]{36}|glpat-[A-Za-z0-9_-]{20}|hf_[A-Za-z]{34})"),
            bearer: r(r"\b[Bb]earer\s+([A-Za-z0-9._~+/-]{20,}=*)"),
            labeled: r(r#"(?i)(?:api[_-]?key|apikey|secret|token|access[_-]?key|private[_-]?key|authorization|credentials?)[A-Za-z0-9_-]*["']?\s*[:=]\s*["']?(?:(?:bearer|basic|token)\s+)?([A-Za-z0-9+/=_.~-]{16,})"#),
            password: r(r#"(?i)(?:password|passwd|passphrase|passcode|pwd|wachtwoord|kennwort)[A-Za-z0-9_-]*["']?\s*[:=]\s*["']?([^\s"']+)"#),
            ipv4: r(r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b"),
            ipv6: r(r"[0-9A-Fa-f:]{3,39}"),
            ssn: r(r"\d{3}-\d{2}-\d{4}"),
            gov_label: r(r"(?i)\b(ssn|social\s+security(?:\s+(?:number|no\.?|nr\.?))?|bsn|burgerservicenummer|sofinummer)\b\s*[:#.]?\s*(\d(?:[\s.-]?\d){7,8})"),
            nino: r(r"\b[A-CEGHJ-PR-TW-Z][A-CEGHJ-NPR-TW-Z] ?\d{2} ?\d{2} ?\d{2} ?[A-D]\b"),
            phone_intl: r(r"\+\d[\d\s().-]{6,20}\d"),
            phone_nanp: r(r"(?:\(\d{3}\)\s?|\d{3}[-.\s])\d{3}[-.]\d{4}"),
            phone_mobile: r(r"06(?:[\s-]?\d){8}|07\d{3}\s?\d{6}"),
            phone_label: r(r"(?i)\b(?:phone|telephone|tel|mobile|mob|cell|fax|telefoon|whatsapp)\b\.?(?:\s*(?:number|no\.?|nr\.?|#))?\s*[:.]?\s*(\+?[\d(][\d\s().-]{6,18}\d)"),
        }
    })
}

fn detect_line(li: usize, line: &Line, out: &mut Cands) {
    let t = line.text.as_str();
    if t.is_empty() {
        return;
    }
    let p = pats();
    // Cheap byte checks first so most lines never reach a regex.
    let lower = t.to_ascii_lowercase();
    if t.contains("://") {
        detect_url(li, t, p, out);
    }
    if t.contains("eyJ") {
        detect_jwt(li, t, p, out);
    }
    detect_prefixed_keys(li, t, p, out);
    if t.contains('@') {
        detect_email(li, t, p, out);
    }
    if contains_any(&lower, &["pass", "pwd", "wachtwoord", "kennwort"]) {
        detect_password(li, t, p, out);
    }
    if contains_any(
        &lower,
        &["key", "secret", "token", "authorization", "credential"],
    ) {
        detect_labeled_secret(li, t, p, out);
    }
    if line.digits >= 4 && t.contains('.') {
        detect_ipv4(li, t, p, out);
    }
    if t.contains("::") || t.bytes().filter(|&b| b == b':').count() >= 5 {
        detect_ipv6(li, t, p, out);
    }
    if line.digits >= 6 {
        detect_gov(li, t, &lower, p, out);
    }
    if line.digits >= 8 {
        detect_phone(li, t, &lower, p, out);
        let ch = chunks(t);
        detect_cards(li, t, &ch, out);
        detect_iban(li, t, &ch, out);
    }
}

fn contains_any(hay: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| hay.contains(n))
}

// ---------------------------------------------------------------------------------------
// Email

fn detect_email(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    for m in p.email.find_iter(t) {
        if m.end() < b.len() && (b[m.end()].is_ascii_alphanumeric() || b[m.end()] == b'@') {
            continue;
        }
        let s = m.as_str();
        let Some(at) = s.find('@') else { continue };
        let (local, domain) = (&s[..at], &s[at + 1..]);
        if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
            continue;
        }
        // SSH remotes like git@github.com are addresses of a server, not a person.
        if local.eq_ignore_ascii_case("git") {
            continue;
        }
        // `scheme://user:pass@host` is a URL authority; the URL detector owns it.
        let token_start = t[..m.start()]
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8());
        if t[token_start..m.start()].contains("://") {
            continue;
        }
        let tld = domain.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if !is_tld(&tld) {
            continue;
        }
        let first = local.chars().next().unwrap_or(DOT);
        let preview = format!("{first}{DOT}{DOT}{DOT}@{domain}");
        out.push(
            Kind::Email,
            PRIO_EMAIL,
            0.9,
            preview,
            li,
            m.start(),
            m.end(),
        );
    }
}

#[rustfmt::skip]
const GENERIC_TLDS: &[&str] = &[
    "com", "net", "org", "edu", "gov", "mil", "int", "info", "biz", "name", "pro", "xyz", "online",
    "site", "tech", "store", "shop", "blog", "cloud", "email", "live", "news", "world", "life",
    "today", "digital", "agency", "company", "group", "studio", "design", "media", "network",
    "systems", "solutions", "services", "software", "global", "club", "page", "link", "space",
    "website", "fun", "art", "mobi", "asia", "tel", "jobs", "travel", "museum", "aero", "coop",
    "app", "dev", "icu", "top", "vip", "work", "team", "mail", "inc", "llc", "ltd", "gmbh", "codes",
    "tools", "zone", "one", "earth", "amsterdam", "nyc", "london", "berlin", "paris", "tokyo",
    "health", "law", "legal", "bank", "finance", "money", "games", "school", "academy",
    "university", "careers", "consulting", "partners", "photography", "events", "social",
];

/// Every ISO 3166 country-code TLD, two letters each.
const CC_TLDS: &str = "ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh bi bj bm bn bo br bs bt bw by bz ca cc cd cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de dj dk dm do dz ec ee eg er es et eu fi fj fk fm fo fr ga gd ge gf gg gh gi gl gm gn gp gq gr gs gt gu gw gy hk hm hn hr ht hu id ie il im in io iq ir is it je jm jo jp ke kg kh ki km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mp mq mr ms mt mu mv mw mx my mz na nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr ps pt pw py qa re ro rs ru rw sa sb sc sd se sg sh si sk sl sm sn so sr ss st su sv sx sy sz tc td tf tg th tj tk tl tm tn to tr tt tv tw tz ua ug uk us uy uz va vc ve vg vi vn vu wf ws ye yt za zm zw";

fn is_tld(tld: &str) -> bool {
    if tld.len() == 2 {
        CC_TLDS.split(' ').any(|c| c == tld)
    } else {
        GENERIC_TLDS.contains(&tld)
    }
}

// ---------------------------------------------------------------------------------------
// URLs with credentials

#[rustfmt::skip]
const URL_SECRET_PARAMS: &[&str] = &[
    "token", "access_token", "refresh_token", "id_token", "auth", "auth_token", "api_key", "apikey",
    "api-key", "api_token", "apitoken", "key", "secret", "client_secret", "password", "pwd", "pass",
    "passwd", "sig", "signature", "x-amz-signature", "x-amz-security-token", "x-amz-credential",
    "code", "session", "sessionid", "session_id", "sid", "jwt", "private_token", "access_key",
    "secret_key",
];

fn detect_url(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    for m in p.url.find_iter(t) {
        let mut url = m.as_str();
        url = url.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '\'', '"', '>']);
        let Some(sep) = url.find("://") else { continue };
        let scheme = &url[..sep];
        let rest = &url[sep + 3..];
        let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..auth_end];
        let (userinfo, host) = match authority.rfind('@') {
            Some(at) => (Some(&authority[..at]), &authority[at + 1..]),
            None => (None, authority),
        };
        let mut hit = None;
        if let Some((_, pass)) = userinfo.and_then(|u| u.split_once(':')) {
            if !pass.is_empty() && !is_placeholder(pass) && !host.is_empty() {
                hit = Some((0.9, format!("{scheme}://{DOT}{DOT}{DOT}@{host}")));
            }
        }
        if hit.is_none() {
            let tail = &rest[auth_end..];
            if let Some(q) = tail.find(['?', '#']) {
                for kv in tail[q + 1..].split(['&', ';', '#']) {
                    let Some((k, v)) = kv.split_once('=') else {
                        continue;
                    };
                    let k = k.to_ascii_lowercase();
                    if !URL_SECRET_PARAMS.contains(&k.as_str()) {
                        continue;
                    }
                    let ok = match k.as_str() {
                        "password" | "pwd" | "pass" | "passwd" => {
                            v.chars().count() >= 4 && !is_placeholder(v)
                        }
                        _ => looks_random(v, 12, 3.0),
                    };
                    if ok {
                        hit = Some((0.85, format!("{scheme}://{host}/…?{k}={DOT}{DOT}{DOT}")));
                        break;
                    }
                }
            }
        }
        if let Some((conf, preview)) = hit {
            out.push(
                Kind::Url,
                PRIO_URL,
                conf,
                preview,
                li,
                m.start(),
                m.start() + url.len(),
            );
        }
    }
}

fn is_placeholder(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    matches!(
        l.as_str(),
        "password" | "pass" | "pwd" | "secret" | "passwd" | "token" | "pw"
    ) || v.starts_with(['<', '{', '[', '$', '%'])
        || v.chars()
            .all(|c| matches!(c, '*' | 'x' | 'X' | '•' | '●' | '·' | '∙' | '◦'))
}

// ---------------------------------------------------------------------------------------
// JWT

fn detect_jwt(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    for m in p.jwt.find_iter(t) {
        let tok: String = m.as_str().chars().filter(|c| *c != ' ').collect();
        let mut parts = tok.split('.');
        let (Some(h), Some(pl)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Some(hd), Some(pd)) = (b64_decode(h), b64_decode(pl)) else {
            continue;
        };
        if hd.first() != Some(&b'{') || pd.first() != Some(&b'{') {
            continue;
        }
        let header = String::from_utf8_lossy(&hd);
        let conf = if header.contains("\"alg\"") || header.contains("\"typ\"") {
            0.97
        } else {
            0.85
        };
        let end = trim_end_ws(t, m.start(), m.end());
        out.push(
            Kind::Jwt,
            PRIO_JWT,
            conf,
            key_preview("eyJ", &tok),
            li,
            m.start(),
            end,
        );
    }
}

// ---------------------------------------------------------------------------------------
// PEM private keys (the only detector that spans lines)

fn detect_pem(lines: &[Line], out: &mut Cands) {
    let p = pats();
    for (i, line) in lines.iter().enumerate() {
        if !line.text.contains("PRIVATE") {
            continue;
        }
        let Some(m) = p.pem_begin.find(&line.text) else {
            continue;
        };
        let kind_word = m
            .as_str()
            .trim_matches(|c: char| c == '-' || c.is_whitespace())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let mut segs = Vec::new();
        if let Some(e) = p.pem_end.find_at(&line.text, m.end()) {
            segs.push((i, m.start(), e.end()));
        } else {
            segs.push((i, m.start(), line.text.len()));
            for (j, next) in lines.iter().enumerate().skip(i + 1).take(200) {
                if let Some(e) = p.pem_end.find(&next.text) {
                    segs.push((j, 0, e.end()));
                    break;
                }
                if !pem_body_like(&next.text) {
                    break;
                }
                segs.push((j, 0, next.text.len()));
            }
        }
        out.0.push(Cand {
            kind: Kind::PrivateKey,
            prio: PRIO_PEM,
            conf: 0.99,
            preview: kind_word,
            segs,
        });
    }
}

fn pem_body_like(t: &str) -> bool {
    if t.starts_with("Proc-Type:") || t.starts_with("DEK-Info:") || t.starts_with("Comment:") {
        return true;
    }
    let b64 = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
    if t.is_empty() || !t.chars().all(|c| b64(c) || c == ' ') {
        return false;
    }
    // Plain words are base64 characters too; body lines are long unbroken runs.
    let longest = t.split(' ').map(str::len).max().unwrap_or(0);
    longest >= 16 || (t.ends_with('=') && !t.contains(' '))
}

// ---------------------------------------------------------------------------------------
// API keys with a known prefix

fn detect_prefixed_keys(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    if contains_any(t, &["AKIA", "ASIA", "ABIA", "ACCA"]) {
        for m in p.aws.find_iter(t) {
            let body = &m.as_str()[4..];
            let base32 = body
                .bytes()
                .all(|c| c.is_ascii_uppercase() || (b'2'..=b'7').contains(&c));
            if entropy(body) < 2.5 {
                continue;
            }
            let conf = if base32 { 0.95 } else { 0.8 };
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                conf,
                key_preview(&m.as_str()[..4], body),
                li,
                m.start(),
                m.end(),
            );
        }
    }
    if t.contains("gh") || t.contains("github_pat_") {
        for m in p.github.find_iter(t) {
            let s = m.as_str();
            let prefix = if s.starts_with("github_pat_") {
                "github_pat_"
            } else {
                &s[..4]
            };
            if entropy(&s[prefix.len()..]) < 3.5 {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                0.95,
                key_preview(prefix, s),
                li,
                m.start(),
                m.end(),
            );
        }
    }
    if t.contains("sk-") {
        for m in p.sk.find_iter(t) {
            let end = trim_end_ws_dash(t, m.start(), m.end());
            let key: String = t[m.start()..end].chars().filter(|c| *c != ' ').collect();
            if let Some((conf, prefix)) = validate_sk(&key) {
                out.push(
                    Kind::ApiKey,
                    PRIO_KEY,
                    conf,
                    key_preview(prefix, &key),
                    li,
                    m.start(),
                    end,
                );
            }
        }
    }
    if t.contains("_live_") || t.contains("_test_") {
        for m in p.stripe.find_iter(t) {
            let s = m.as_str();
            let prefix_len = s.match_indices('_').nth(1).map(|(i, _)| i + 1).unwrap_or(3);
            if entropy(&s[prefix_len..]) < 3.0 {
                continue;
            }
            let conf = if s.contains("_live_") { 0.95 } else { 0.85 };
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                conf,
                key_preview(&s[..prefix_len], s),
                li,
                m.start(),
                m.end(),
            );
        }
    }
    if t.contains("xox") || t.contains("xapp-") {
        for m in p.slack.find_iter(t) {
            let end = trim_end_ws_dash(t, m.start(), m.end());
            let key: String = t[m.start()..end].chars().filter(|c| *c != ' ').collect();
            let dash = key.find('-').unwrap_or(0) + 1;
            let body = &key[dash..];
            if body.len() < 20 || body.bytes().filter(u8::is_ascii_digit).count() < 8 {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                0.95,
                key_preview(&key[..dash], &key),
                li,
                m.start(),
                end,
            );
        }
    }
    if t.contains("AIza") {
        for m in p.google.find_iter(t) {
            if m.end() < b.len() && is_token_byte(b[m.end()]) {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                0.9,
                key_preview("AIza", m.as_str()),
                li,
                m.start(),
                m.end(),
            );
        }
    }
    if contains_any(t, &["SG.", "npm_", "glpat-", "hf_"]) {
        for m in p.other_keys.find_iter(t) {
            if m.end() < b.len() && is_token_byte(b[m.end()]) {
                continue;
            }
            let s = m.as_str();
            let prefix_len = s.find(['.', '_', '-']).map(|i| i + 1).unwrap_or(0);
            if entropy(&s[prefix_len..]) < 3.5 {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                0.9,
                key_preview(&s[..prefix_len], s),
                li,
                m.start(),
                m.end(),
            );
        }
    }
    if t.len() >= 59 && t.bytes().filter(|&c| c == b'.').count() >= 2 {
        for m in p.discord.find_iter(t) {
            let (s, e) = (m.start(), m.end());
            let tok = |c: u8| is_token_byte(c) || c == b'.';
            if (s > 0 && tok(b[s - 1])) || (e < b.len() && tok(b[e])) {
                continue;
            }
            // The first segment of a Discord token is the bot's numeric user id in base64.
            let first = m.as_str().split('.').next().unwrap_or("");
            let Some(id) = b64_decode(first) else {
                continue;
            };
            if !(17..=20).contains(&id.len()) || !id.iter().all(u8::is_ascii_digit) {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY,
                0.9,
                key_preview("", m.as_str()),
                li,
                s,
                e,
            );
        }
    }
    if t.contains("earer") {
        for c in p.bearer.captures_iter(t) {
            let Some(v) = c.get(1) else { continue };
            if !looks_random(v.as_str(), 20, 3.5) {
                continue;
            }
            out.push(
                Kind::ApiKey,
                PRIO_KEY_LABEL,
                0.8,
                key_preview("", v.as_str()),
                li,
                v.start(),
                v.end(),
            );
        }
    }
}

/// OpenAI and Anthropic keys. Returns confidence and the public prefix to show.
fn validate_sk(key: &str) -> Option<(f32, &'static str)> {
    const PREFIXES: &[&str] = &[
        "sk-ant-",
        "sk-proj-",
        "sk-svcacct-",
        "sk-admin-",
        "sk-None-",
    ];
    let prefix = PREFIXES
        .iter()
        .copied()
        .find(|p| key.starts_with(p))
        .unwrap_or("sk-");
    let body: String = key[prefix.len()..]
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let min = if prefix == "sk-ant-" { 40 } else { 32 };
    if body.len() < min {
        return None;
    }
    let upper = body.bytes().any(|c| c.is_ascii_uppercase());
    let lower = body.bytes().any(|c| c.is_ascii_lowercase());
    let digit = body.bytes().any(|c| c.is_ascii_digit());
    if !(upper && lower && digit) || entropy(&body) < 4.0 {
        return None;
    }
    // "T3BlbkFJ" is base64 for "OpenAI" and sits in the middle of every legacy key.
    let conf = if prefix != "sk-" || body.contains("T3BlbkFJ") {
        0.95
    } else {
        0.85
    };
    Some((conf, prefix))
}

fn is_token_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

// ---------------------------------------------------------------------------------------
// label: value pairs

fn detect_labeled_secret(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    for c in p.labeled.captures_iter(t) {
        let Some(v) = c.get(1) else { continue };
        let (s, e) = trim_value(t, v.start(), v.end());
        let val = &t[s..e];
        let hex = val.bytes().all(|b| b.is_ascii_hexdigit());
        let ok = if hex {
            val.len() >= 24 && looks_random(val, 24, 3.0)
        } else {
            looks_random(val, 16, 3.5) && !mostly_words(val)
        };
        if !ok {
            continue;
        }
        out.push(
            Kind::ApiKey,
            PRIO_KEY_LABEL,
            0.75,
            key_preview("", val),
            li,
            s,
            e,
        );
    }
}

/// Identifiers and references such as `postgres-credentials-v2` or
/// `process.env.API_KEY_2`: separators splitting the value into mostly letter-only words.
/// Generated secrets rarely contain more than one separator and never read as words.
fn mostly_words(v: &str) -> bool {
    let parts: Vec<&str> = v
        .split(['-', '.', '_', '/'])
        .filter(|p| !p.is_empty())
        .collect();
    // Words are lowercase, UPPERCASE or Capitalised; random base64 mixes case mid-run.
    let word_like = |p: &str| {
        let b = p.as_bytes();
        p.len() >= 2
            && b.iter().all(u8::is_ascii_alphabetic)
            && (b[1..].iter().all(u8::is_ascii_lowercase) || b.iter().all(u8::is_ascii_uppercase))
    };
    let wordy = parts.iter().filter(|p| word_like(p)).count();
    parts.len() >= 2 && wordy * 2 >= parts.len()
}

#[rustfmt::skip]
const PASSWORD_STOPWORDS: &[&str] = &[
    "required", "optional", "string", "str", "none", "null", "nil", "undefined", "true", "false",
    "hidden", "must", "should", "enter", "your", "the", "minimum", "changed", "reset", "updated",
    "show", "hide", "forgot", "protected", "strength", "strong", "weak", "medium", "incorrect",
    "invalid", "expired", "characters", "example", "placeholder", "text", "bool", "boolean", "int",
    "number", "char", "bytes", "type", "value", "field", "input", "set", "not", "length", "policy",
    "manager", "please", "here",
];

fn detect_password(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    for c in p.password.captures_iter(t) {
        let Some(v) = c.get(1) else { continue };
        let (s, e) = trim_value(t, v.start(), v.end());
        let val = &t[s..e];
        if !plausible_password(val) {
            continue;
        }
        // "Password: Never expires" is a status sentence; a letters-only word followed by
        // more words is prose, while a lone word at the end ("pwd: correcthorse") is kept.
        if val.chars().all(char::is_alphabetic) && !t[e..].trim().is_empty() {
            continue;
        }
        let preview = DOT.to_string().repeat(6);
        out.push(Kind::Password, PRIO_PASSWORD, 0.7, preview, li, s, e);
    }
}

fn plausible_password(v: &str) -> bool {
    if v.chars().count() < 4 || is_placeholder(v) {
        return false;
    }
    // Comparisons (`==`, `=>`), calls and references are code, not a literal password.
    if v.starts_with(['=', '>', '(', '!']) || v.contains('(') {
        return false;
    }
    let l = v.to_ascii_lowercase();
    if PASSWORD_STOPWORDS.contains(&l.as_str()) {
        return false;
    }
    let code_refs = [
        "process.env",
        "os.environ",
        "env.",
        "self.",
        "this.",
        "config.",
        "settings.",
    ];
    !code_refs.iter().any(|r| l.starts_with(r))
}

/// Strips quotes and trailing punctuation that belong to the surrounding syntax.
fn trim_value(t: &str, mut s: usize, mut e: usize) -> (usize, usize) {
    let b = t.as_bytes();
    while s < e && matches!(b[s], b'"' | b'\'' | b'`') {
        s += 1;
    }
    while e > s
        && matches!(
            b[e - 1],
            b',' | b';' | b')' | b']' | b'}' | b'.' | b'"' | b'\'' | b'`'
        )
    {
        e -= 1;
    }
    (s, e)
}

// ---------------------------------------------------------------------------------------
// IP addresses

fn detect_ipv4(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    for m in p.ipv4.find_iter(t) {
        let (s, e) = (m.start(), m.end());
        // Part of a longer dotted number: build strings like 10.0.26300.0, 1.2.3.4.5.
        if (s > 0 && matches!(b[s - 1], b'.' | b'-'))
            || (e + 1 < b.len() && b[e] == b'.' && b[e + 1].is_ascii_digit())
        {
            continue;
        }
        let mut oct = [0u32; 4];
        let mut ok = true;
        for (i, part) in m.as_str().split('.').enumerate() {
            if part.len() > 1 && part.starts_with('0') {
                ok = false;
            }
            oct[i] = part.parse().unwrap_or(999);
            if oct[i] > 255 {
                ok = false;
            }
        }
        if !ok || oct.iter().all(|&o| o <= 9) || matches!(oct[0], 0 | 127) || oct[0] >= 224 {
            continue;
        }
        if previous_words_have(
            t,
            s,
            &[
                "version", "ver", "v", "build", "release", "firmware", "driver",
            ],
        ) {
            continue;
        }
        let private = oct[0] == 10
            || (oct[0] == 172 && (16..=31).contains(&oct[1]))
            || (oct[0] == 192 && oct[1] == 168)
            || (oct[0] == 100 && (64..=127).contains(&oct[1]));
        let conf = if private { 0.6 } else { 0.75 };
        let preview = format!("{}.{DOT}.{DOT}.{DOT}", oct[0]);
        out.push(Kind::IpAddress, PRIO_IP, conf, preview, li, s, e);
    }
}

fn detect_ipv6(li: usize, t: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    for m in p.ipv6.find_iter(t) {
        let (s, e) = (m.start(), m.end());
        if (s > 0 && b[s - 1].is_ascii_alphanumeric())
            || (e < b.len() && b[e].is_ascii_alphanumeric())
        {
            continue;
        }
        let txt = m.as_str();
        let Ok(addr) = txt.parse::<std::net::Ipv6Addr>() else {
            continue;
        };
        let groups = txt.split(':').filter(|g| !g.is_empty()).count();
        if groups < 4 || addr.is_loopback() || addr.is_unspecified() {
            continue;
        }
        let first = txt.split(':').next().unwrap_or("");
        let preview = format!("{first}:{DOT}{DOT}{DOT}");
        out.push(Kind::IpAddress, PRIO_IP, 0.7, preview, li, s, e);
    }
}

/// Whether one of the two words before byte `s` is in `words` (case-insensitive,
/// punctuation ignored). Whole words, so "Server" does not count as "ver".
fn previous_words_have(t: &str, s: usize, words: &[&str]) -> bool {
    t[..s].split_whitespace().rev().take(2).any(|w| {
        let w = w
            .trim_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        words.contains(&w.as_str())
    })
}

// ---------------------------------------------------------------------------------------
// Government identifiers

fn detect_gov(li: usize, t: &str, lower: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    if contains_any(lower, &["ssn", "bsn", "social", "sofi", "burgerservice"]) {
        for c in p.gov_label.captures_iter(t) {
            let (Some(label), Some(v)) = (c.get(1), c.get(2)) else {
                continue;
            };
            if v.end() < b.len() && b[v.end()].is_ascii_digit() {
                continue;
            }
            let d: Vec<u8> = v
                .as_str()
                .bytes()
                .filter(u8::is_ascii_digit)
                .map(|c| c - b'0')
                .collect();
            let l = label.as_str().to_ascii_lowercase();
            let dutch = l.starts_with("bsn") || l.starts_with("burger") || l.starts_with("sofi");
            let ok = if dutch {
                elfproef(&d)
            } else {
                d.len() == 9 && ssn_valid(&d)
            };
            if ok {
                let last: String = d[d.len() - 2..]
                    .iter()
                    .map(|x| (x + b'0') as char)
                    .collect();
                let preview = format!("{}{last}", DOT.to_string().repeat(7));
                out.push(
                    Kind::GovernmentId,
                    PRIO_GOV_LABEL,
                    0.9,
                    preview,
                    li,
                    v.start(),
                    v.end(),
                );
            }
        }
    }
    if t.contains('-') && line_digits(t) >= 9 {
        for m in p.ssn.find_iter(t) {
            let (s, e) = (m.start(), m.end());
            if (s > 0 && (b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'-'))
                || (e < b.len() && (b[e].is_ascii_alphanumeric() || b[e] == b'-'))
            {
                continue;
            }
            let d: Vec<u8> = m
                .as_str()
                .bytes()
                .filter(u8::is_ascii_digit)
                .map(|c| c - b'0')
                .collect();
            if !ssn_valid(&d) || preceded_by_reference(t, s) {
                continue;
            }
            let preview = format!("{DOT}{DOT}{DOT}-{DOT}{DOT}-{}", &m.as_str()[7..]);
            out.push(Kind::GovernmentId, PRIO_GOV, 0.75, preview, li, s, e);
        }
    }
    for m in p.nino.find_iter(t) {
        let s = m.as_str();
        if matches!(&s[..2], "BG" | "GB" | "NK" | "KN" | "TN" | "NT" | "ZZ") {
            continue;
        }
        let preview = format!(
            "{} {DOT}{DOT}{DOT}{DOT}{DOT}{DOT} {}",
            &s[..2],
            &s[s.len() - 1..]
        );
        out.push(
            Kind::GovernmentId,
            PRIO_GOV,
            0.7,
            preview,
            li,
            m.start(),
            m.end(),
        );
    }
}

fn line_digits(t: &str) -> usize {
    t.bytes().filter(u8::is_ascii_digit).count()
}

/// US social security number issuance rules, plus numbers published as examples.
fn ssn_valid(d: &[u8]) -> bool {
    if d.len() != 9 {
        return false;
    }
    let area = d[0] as u32 * 100 + d[1] as u32 * 10 + d[2] as u32;
    let group = d[3] * 10 + d[4];
    let serial = d[5..].iter().fold(0u32, |a, &x| a * 10 + x as u32);
    let s: String = d.iter().map(|x| (x + b'0') as char).collect();
    area != 0
        && area != 666
        && area < 900
        && group != 0
        && serial != 0
        && !matches!(s.as_str(), "123456789" | "078051120" | "219099999")
}

/// Dutch BSN "elfproef": weights 9..2 and -1, sum divisible by 11.
fn elfproef(d: &[u8]) -> bool {
    let d: Vec<u8> = if d.len() == 8 {
        std::iter::once(0).chain(d.iter().copied()).collect()
    } else {
        d.to_vec()
    };
    if d.len() != 9 || d.iter().all(|&x| x == 0) {
        return false;
    }
    let sum: i32 = d[..8]
        .iter()
        .enumerate()
        .map(|(i, &x)| x as i32 * (9 - i as i32))
        .sum::<i32>()
        - d[8] as i32;
    sum % 11 == 0
}

// ---------------------------------------------------------------------------------------
// Phone numbers (conservative: '+' form, a phone label, NANP with separators, NL/UK mobiles)

#[rustfmt::skip]
const REFERENCE_WORDS: &[&str] = &[
    "order", "invoice", "ref", "reference", "ticket", "case", "id", "no", "nr", "account",
    "tracking", "po", "serial", "sku", "item", "part", "build", "version", "#",
];

fn detect_phone(li: usize, t: &str, lower: &str, p: &Pats, out: &mut Cands) {
    let b = t.as_bytes();
    if t.contains('+') {
        for m in p.phone_intl.find_iter(t) {
            let s = m.start();
            if s > 0 && b[s - 1].is_ascii_alphanumeric() {
                continue;
            }
            if let Some(e) = phone_end(t, s, m.end()) {
                out.push(
                    Kind::Phone,
                    PRIO_PHONE,
                    0.8,
                    phone_preview(&t[s..e]),
                    li,
                    s,
                    e,
                );
            }
        }
    }
    if contains_any(lower, &["phone", "tel", "mob", "cell", "fax", "whatsapp"]) {
        for c in p.phone_label.captures_iter(t) {
            let Some(v) = c.get(1) else { continue };
            if let Some(e) = phone_end(t, v.start(), v.end()) {
                out.push(
                    Kind::Phone,
                    PRIO_PHONE,
                    0.85,
                    phone_preview(&t[v.start()..e]),
                    li,
                    v.start(),
                    e,
                );
            }
        }
    }
    let boundary_ok = |s: usize, e: usize| {
        !(s > 0
            && (b[s - 1].is_ascii_alphanumeric()
                || matches!(b[s - 1], b'-' | b'.' | b'#' | b'+' | b'/')))
            && !(e < b.len() && (b[e].is_ascii_alphanumeric() || matches!(b[e], b'-' | b'/')))
    };
    for m in p.phone_nanp.find_iter(t) {
        let (s, e) = (m.start(), m.end());
        if !boundary_ok(s, e) || preceded_by_reference(t, s) {
            continue;
        }
        let d: Vec<u8> = m
            .as_str()
            .bytes()
            .filter(u8::is_ascii_digit)
            .map(|c| c - b'0')
            .collect();
        // Area code and exchange never start with 0 or 1; N11 codes are service numbers.
        if d[0] < 2 || d[3] < 2 || (d[1] == 1 && d[2] == 1) {
            continue;
        }
        let conf = if m.as_str().starts_with('(') {
            0.75
        } else {
            0.6
        };
        out.push(
            Kind::Phone,
            PRIO_PHONE,
            conf,
            phone_preview(m.as_str()),
            li,
            s,
            e,
        );
    }
    if t.contains("06") || t.contains("07") {
        for m in p.phone_mobile.find_iter(t) {
            let (s, e) = (m.start(), m.end());
            if !boundary_ok(s, e) || preceded_by_reference(t, s) {
                continue;
            }
            out.push(
                Kind::Phone,
                PRIO_PHONE,
                0.6,
                phone_preview(m.as_str()),
                li,
                s,
                e,
            );
        }
    }
}

/// Validates a phone candidate starting at `s` and returns where it really ends: a greedy
/// match can run into a following number, so trailing digit groups past 15 digits are dropped.
fn phone_end(t: &str, s: usize, e: usize) -> Option<usize> {
    let b = t.as_bytes();
    let mut count = 0;
    let mut best = None;
    for i in s..e {
        if b[i].is_ascii_digit() {
            count += 1;
            if i + 1 == e || !b[i + 1].is_ascii_digit() {
                if count <= 15 {
                    best = Some((i + 1, count));
                } else {
                    break;
                }
            }
        }
    }
    let (end, digits) = best?;
    if digits < 8 || (end == e && e < b.len() && b[e].is_ascii_alphanumeric()) {
        return None;
    }
    let txt = &t[s..end];
    if txt.contains("--")
        || txt.contains("..")
        || txt.matches('(').count() != txt.matches(')').count()
    {
        return None;
    }
    let digits_only = txt.trim_start_matches('+');
    if txt.starts_with('+') && digits_only.starts_with('0') {
        return None;
    }
    // "+12.345.678" is a quantity with thousands separators, not a phone number.
    let seps: Vec<char> = digits_only
        .chars()
        .filter(|c| !c.is_ascii_digit())
        .collect();
    if !seps.is_empty()
        && seps.iter().all(|&c| c == '.')
        && digits_only.split('.').skip(1).all(|g| g.len() == 3)
    {
        return None;
    }
    Some(end)
}

fn preceded_by_reference(t: &str, s: usize) -> bool {
    let before = t[..s].trim_end();
    if before.ends_with('#') {
        return true;
    }
    let word = before
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '#')
        .to_ascii_lowercase();
    REFERENCE_WORDS.contains(&word.as_str())
}

fn phone_preview(p: &str) -> String {
    let digits: Vec<char> = p.chars().filter(char::is_ascii_digit).collect();
    let last: String = digits[digits.len().saturating_sub(2)..].iter().collect();
    let cc = if let Some(rest) = p.strip_prefix('+') {
        let g: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if g.len() <= 3 {
            format!("+{g} ")
        } else {
            "+".to_string()
        }
    } else {
        String::new()
    };
    format!("{cc}{DOT}{DOT}{DOT}{DOT} {last}")
}

// ---------------------------------------------------------------------------------------
// Card numbers and IBANs, matched over runs of ASCII alphanumeric chunks

/// Byte ranges of maximal ASCII-alphanumeric runs.
fn chunks(t: &str) -> Vec<(usize, usize)> {
    let b = t.as_bytes();
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphanumeric() {
            let s = i;
            while i < b.len() && b[i].is_ascii_alphanumeric() {
                i += 1;
            }
            v.push((s, i));
        } else {
            i += 1;
        }
    }
    v
}

/// A digit as read, or a letter OCR commonly reads in place of one. Second value: substituted.
fn ocr_digit(c: u8) -> Option<(u8, bool)> {
    match c {
        b'0'..=b'9' => Some((c - b'0', false)),
        b'O' | b'o' => Some((0, true)),
        b'I' | b'l' => Some((1, true)),
        b'S' => Some((5, true)),
        b'B' => Some((8, true)),
        _ => None,
    }
}

struct Group {
    start: usize,
    end: usize,
    digits: Vec<u8>,
    subs: usize,
    first_real: bool,
}

fn card_group(t: &str, s: usize, e: usize) -> Option<Group> {
    let mut digits = Vec::with_capacity(e - s);
    let mut subs = 0;
    for &c in &t.as_bytes()[s..e] {
        let (d, sub) = ocr_digit(c)?;
        digits.push(d);
        subs += sub as usize;
    }
    if subs == digits.len() || subs * 4 > digits.len().max(4) {
        return None;
    }
    let first_real = t.as_bytes()[s].is_ascii_digit();
    Some(Group {
        start: s,
        end: e,
        digits,
        subs,
        first_real,
    })
}

fn detect_cards(li: usize, t: &str, ch: &[(usize, usize)], out: &mut Cands) {
    let mut k = 0;
    while k < ch.len() {
        let mut run: Vec<Group> = Vec::new();
        let mut m = k;
        while m < ch.len() {
            let Some(g) = card_group(t, ch[m].0, ch[m].1) else {
                break;
            };
            run.push(g);
            m += 1;
            if m < ch.len() {
                let gap = &t[ch[m - 1].1..ch[m].0];
                if gap == " " || gap == "-" {
                    continue;
                }
            }
            break;
        }
        if run.is_empty() {
            k += 1;
            continue;
        }
        k = m;
        let mut s = 0;
        while s < run.len() {
            if !run[s].first_real {
                s += 1;
                continue;
            }
            let mut digits: Vec<u8> = Vec::new();
            let mut lens: Vec<usize> = Vec::new();
            let mut subs = 0;
            let mut best = None;
            for (e, g) in run.iter().enumerate().skip(s) {
                digits.extend_from_slice(&g.digits);
                lens.push(g.digits.len());
                subs += g.subs;
                if digits.len() > 19 {
                    break;
                }
                if digits.len() >= 13
                    && subs <= 2
                    && card_grouping_ok(&lens)
                    && card_prefix_ok(&digits)
                    && luhn(&digits)
                {
                    best = Some((e, subs, digits.clone()));
                }
            }
            if let Some((e, subs, d)) = best {
                let last4: String = d[d.len() - 4..]
                    .iter()
                    .map(|x| (x + b'0') as char)
                    .collect();
                let conf = if subs == 0 { 0.95 } else { 0.85 };
                let preview = format!("{DOT}{DOT}{DOT}{DOT} {last4}");
                out.push(
                    Kind::CreditCard,
                    PRIO_CHECKSUM,
                    conf,
                    preview,
                    li,
                    run[s].start,
                    run[e].end,
                );
                s = e + 1;
            } else {
                s += 1;
            }
        }
    }
}

fn card_grouping_ok(lens: &[usize]) -> bool {
    match lens {
        [_] => true,
        [4, 6, 5] | [4, 6, 4] => true,
        [init @ .., last] => init.iter().all(|&l| l == 4) && (1..=4).contains(last),
        [] => false,
    }
}

/// Issuer prefixes and the lengths each issuer uses.
fn card_prefix_ok(d: &[u8]) -> bool {
    let n = d.len();
    let p2 = d[0] as u32 * 10 + d[1] as u32;
    let p4 = d[..4].iter().fold(0u32, |a, &x| a * 10 + x as u32);
    let p3 = p4 / 10;
    match d[0] {
        4 => matches!(n, 13 | 16 | 19),
        2 => (2221..=2720).contains(&p4) && n == 16,
        3 => match p2 {
            34 | 37 => n == 15,
            35 => (3528..=3589).contains(&p4) && (16..=19).contains(&n),
            36 | 38 | 39 => (14..=19).contains(&n),
            30 => (300..=305).contains(&p3) && (14..=19).contains(&n),
            _ => false,
        },
        5 => match p2 {
            51..=55 => n == 16,
            50 | 56..=59 => (13..=19).contains(&n),
            _ => false,
        },
        6 => (13..=19).contains(&n),
        _ => false,
    }
}

fn luhn(d: &[u8]) -> bool {
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            let x = x as u32;
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 {
                    y - 9
                } else {
                    y
                }
            } else {
                x
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn iban_len(cc: &str) -> Option<usize> {
    const T: &str = "AD24 AE23 AL28 AT20 AZ28 BA20 BE16 BG22 BH22 BR29 CH21 CR22 CY28 CZ24 DE22 DK18 DO28 EE20 EG29 ES24 FI18 FO18 FR27 GB22 GE22 GI23 GL18 GR27 GT28 HR21 HU28 IE22 IL23 IQ23 IS26 IT27 JO30 KW30 KZ20 LB28 LC32 LI21 LT20 LU20 LV21 MC27 MD24 ME22 MK19 MR27 MT31 MU30 NL18 NO15 PK24 PL28 PS29 PT25 QA29 RO24 RS22 SA24 SC31 SE24 SI19 SK24 SM27 ST25 SV28 TL23 TN24 TR26 UA29 VA22 VG24 XK20";
    T.split(' ')
        .find(|e| &e[..2] == cc)
        .and_then(|e| e[2..].parse().ok())
}

fn detect_iban(li: usize, t: &str, ch: &[(usize, usize)], out: &mut Cands) {
    let b = t.as_bytes();
    for k in 0..ch.len() {
        let (s, e) = ch[k];
        // Real IBANs are printed in capitals, either whole or in groups of four.
        if e - s < 4 || !b[s].is_ascii_uppercase() || !b[s + 1].is_ascii_uppercase() {
            continue;
        }
        let Some(len) = iban_len(&t[s..s + 2]) else {
            continue;
        };
        let mut acc = String::new();
        let mut m = k;
        let mut end;
        loop {
            acc.push_str(&t[ch[m].0..ch[m].1]);
            end = ch[m].1;
            if acc.len() >= len || m + 1 >= ch.len() || &t[ch[m].1..ch[m + 1].0] != " " {
                break;
            }
            m += 1;
        }
        if acc.len() != len {
            continue;
        }
        if let Some(conf) = validate_iban(&acc) {
            let preview = format!("{} {DOT}{DOT}{DOT}{DOT} {}", &acc[..4], &acc[len - 4..]);
            out.push(Kind::Iban, PRIO_CHECKSUM, conf, preview, li, s, end);
        }
    }
}

fn validate_iban(raw: &str) -> Option<f32> {
    let mut c: Vec<u8> = raw.bytes().map(|x| x.to_ascii_uppercase()).collect();
    let mut subs = 0;
    for x in &mut c[2..4] {
        match *x {
            b'O' => {
                *x = b'0';
                subs += 1;
            }
            b'I' => {
                *x = b'1';
                subs += 1;
            }
            b'0'..=b'9' => {}
            _ => return None,
        }
    }
    if mod97(&c) == 1 {
        return Some(if subs == 0 { 0.99 } else { 0.85 });
    }
    let amb: Vec<usize> = (4..c.len())
        .filter(|&i| matches!(c[i], b'O' | b'I'))
        .collect();
    if amb.is_empty() || amb.len() > 2 {
        return None;
    }
    for mask in 1..(1u32 << amb.len()) {
        let mut v = c.clone();
        for (bit, &i) in amb.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                v[i] = if v[i] == b'O' { b'0' } else { b'1' };
            }
        }
        if mod97(&v) == 1 {
            return Some(0.8);
        }
    }
    None
}

fn mod97(c: &[u8]) -> u32 {
    let mut r = 0u32;
    for &x in c[4..].iter().chain(&c[..4]) {
        r = match x {
            b'0'..=b'9' => (r * 10 + (x - b'0') as u32) % 97,
            b'A'..=b'Z' => (r * 100 + (x - b'A' + 10) as u32) % 97,
            _ => return 0,
        };
    }
    r
}

// ---------------------------------------------------------------------------------------
// Shared helpers

fn trim_end_ws(t: &str, s: usize, mut e: usize) -> usize {
    let b = t.as_bytes();
    while e > s && b[e - 1].is_ascii_whitespace() {
        e -= 1;
    }
    e
}

fn trim_end_ws_dash(t: &str, s: usize, mut e: usize) -> usize {
    let b = t.as_bytes();
    while e > s && (b[e - 1].is_ascii_whitespace() || b[e - 1] == b'-') {
        e -= 1;
    }
    e
}

/// Shannon entropy in bits per character.
fn entropy(s: &str) -> f32 {
    let mut counts = [0u32; 256];
    for c in s.bytes() {
        counts[c as usize] += 1;
    }
    let n = s.len() as f32;
    if n == 0.0 {
        return 0.0;
    }
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f32 / n;
            -p * p.log2()
        })
        .sum()
}

/// Mixed letters and digits with enough entropy for its length; short strings cannot
/// reach high entropy, so the bar scales down with length.
fn looks_random(s: &str, min_len: usize, min_entropy: f32) -> bool {
    if s.len() < min_len {
        return false;
    }
    let digit = s.bytes().any(|b| b.is_ascii_digit());
    let alpha = s.bytes().any(|b| b.is_ascii_alphabetic());
    digit && alpha && entropy(s) >= min_entropy.min((s.len() as f32).log2() * 0.85)
}

/// Base64 (standard or URL alphabet, padding optional). Trailing partial bits are dropped.
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return None,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// The public prefix, an ellipsis, and at most the last four characters; fewer for
/// short secrets so the preview never gives most of the value away.
fn key_preview(prefix: &str, secret: &str) -> String {
    let chars: Vec<char> = secret.chars().filter(|c| *c != ' ').collect();
    let keep = match chars.len() {
        n if n >= 16 => 4,
        n if n >= 10 => 2,
        _ => 0,
    };
    let tail: String = chars[chars.len() - keep..].iter().collect();
    format!("{prefix}…{tail}")
}

/// Cuts a word's rectangle to the characters `bs..be` (byte offsets in the word), assuming
/// even character widths and rounding outward so the secret stays covered.
fn sub_rect(w: &OcrWord, bs: usize, be: usize) -> Rect {
    if bs == 0 && be >= w.text.len() {
        return w.rect;
    }
    let n = w.text.chars().count().max(1) as i64;
    let c0 = w.text[..bs].chars().count() as i64;
    let c1 = w.text[..be].chars().count() as i64;
    let r = w.rect;
    let width = r.w.max(0) as i64;
    let x0 = r.x + (width * c0 / n) as i32;
    let x1 = r.x + ((width * c1 + n - 1) / n) as i32;
    Rect::from_ltrb(x0, r.y, x1.max(x0 + 1), r.bottom())
}

fn resolve(ocr: &OcrResult, lines: &[Line], mut cands: Vec<Cand>) -> Vec<Finding> {
    cands.sort_by(|a, b| {
        b.prio
            .cmp(&a.prio)
            .then(b.conf.total_cmp(&a.conf))
            .then(b.span_len().cmp(&a.span_len()))
            .then(a.segs[0].0.cmp(&b.segs[0].0))
            .then(a.segs[0].1.cmp(&b.segs[0].1))
    });
    let mut claimed: Vec<Vec<bool>> = lines.iter().map(|l| vec![false; l.words.len()]).collect();
    let mut findings = Vec::new();
    'cand: for c in cands {
        let mut hits = Vec::new();
        for &(li, s, e) in &c.segs {
            for (wi, &(ws, we)) in lines[li].words.iter().enumerate() {
                if ws < e && we > s {
                    if claimed[li][wi] {
                        continue 'cand;
                    }
                    hits.push((li, wi));
                }
            }
        }
        if hits.is_empty() {
            continue;
        }
        for &(li, wi) in &hits {
            claimed[li][wi] = true;
        }
        let mut rects: Vec<(usize, Rect)> = Vec::new();
        let mut matched = String::new();
        for &(li, s, e) in &c.segs {
            matched.push_str(lines[li].text[s..e].trim());
            let mut r = Rect::default();
            for (wi, &(ws, we)) in lines[li].words.iter().enumerate() {
                if ws < e && we > s {
                    r = r.union(&sub_rect(
                        &ocr.lines[li].words[wi],
                        s.max(ws) - ws,
                        e.min(we) - ws,
                    ));
                }
            }
            match rects.last_mut() {
                Some((l, last)) if *l == li => *last = last.union(&r),
                _ => rects.push((li, r)),
            }
        }
        // Last line of defence for the "never the full secret" promise.
        let mut preview = c.preview;
        if matched.chars().count() >= 4 && preview.contains(&matched) {
            preview = DOT.to_string().repeat(6);
        }
        // Words on one OCR line jitter by a pixel or two, so order by the line's top edge
        // (and line index) rather than each finding's own rectangle.
        let first_line = rects[0].0;
        let key = (ocr.lines[first_line].rect().y, first_line, rects[0].1.x);
        findings.push((
            key,
            Finding {
                kind: c.kind,
                rects: rects.into_iter().map(|(_, r)| r).collect(),
                preview,
                confidence: c.conf.clamp(0.0, 1.0),
            },
        ));
    }
    findings.sort_by(|(ka, a), (kb, b)| ka.cmp(kb).then((a.kind as u8).cmp(&(b.kind as u8))));
    findings.into_iter().map(|(_, f)| f).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::OcrLine;

    /// One OCR line per string; every character is 10 px wide, words split on spaces.
    fn ocr(lines: &[&str]) -> OcrResult {
        let lines = lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let mut x = 0;
                let words = l
                    .split(' ')
                    .filter(|w| !w.is_empty())
                    .map(|w| {
                        let n = w.chars().count() as i32;
                        let word = OcrWord {
                            text: w.to_string(),
                            rect: Rect::new(x, i as i32 * 30, n * 10, 20),
                        };
                        x += n * 10 + 10;
                        word
                    })
                    .collect();
                OcrLine { words }
            })
            .collect();
        OcrResult {
            lines,
            language: "en-US".into(),
        }
    }

    fn kinds(text: &str) -> Vec<Kind> {
        scan(&ocr(&[text])).into_iter().map(|f| f.kind).collect()
    }

    fn has(text: &str, k: Kind) -> bool {
        kinds(text).contains(&k)
    }

    fn assert_none(texts: &[&str]) {
        for t in texts {
            let f = scan(&ocr(&[t]));
            assert!(f.is_empty(), "expected nothing in {t:?}, got {f:?}");
        }
    }

    /// Deterministic pseudo-random string; real keys are random, so test keys must be too.
    fn rnd(n: usize, seed: u64, alphabet: &str) -> String {
        let a: Vec<char> = alphabet.chars().collect();
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                a[(x % a.len() as u64) as usize]
            })
            .collect()
    }

    const ALNUM: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

    fn b64url(data: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for c in data.chunks(3) {
            let n = c
                .iter()
                .enumerate()
                .fold(0u32, |a, (i, &b)| a | (b as u32) << (16 - 8 * i));
            for i in 0..=c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        out
    }

    const JWT: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";

    #[test]
    fn labels_are_sentence_case() {
        assert_eq!(Kind::CreditCard.label(), "Card number");
        assert_eq!(Kind::ApiKey.label(), "API key");
        assert_eq!(Kind::IpAddress.label(), "IP address");
    }

    #[test]
    fn email() {
        let f = scan(&ocr(&["Contact: jane.doe@example.com for access"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Email);
        assert_eq!(f[0].preview, "j•••@example.com");
        assert_eq!(f[0].rects, vec![Rect::new(90, 0, 200, 20)]);
        assert!(has("mail lars@bedrijf.nl today", Kind::Email));
        assert_none(&[
            "logo@2x.png",
            "icon@3x.jpeg loaded",
            "follow @lawyerx on social",
            "git@github.com:owner/repo.git",
            "root@localhost",
            "npm i @types/node",
        ]);
    }

    #[test]
    fn phone() {
        assert!(has("Call +31 6 1234 5678 now", Kind::Phone));
        assert!(has("+1 (415) 555-2671", Kind::Phone));
        assert!(has("(415) 555-2671", Kind::Phone));
        assert!(has("Tel: 020 123 4567", Kind::Phone));
        assert!(has("bel 06-12345678", Kind::Phone));
        let f = scan(&ocr(&["+44 20 7946 0958"]));
        assert_eq!(f[0].preview, "+44 •••• 58");
        assert_none(&[
            "2023-2024 season",
            "12-15-2023",
            "Order #415-555-2671",
            "Invoice 415-555-2671",
            "10:00 - 12:00",
            "up +1.5% today",
            "version 1.2.3",
            "+12.345.678 users",
            "build 10.0.26300.0",
            "id 123-456-7890",
            "2024-05-01 14:30:00",
        ]);
    }

    #[test]
    fn card_numbers() {
        assert!(has("Card 4111-1111-1111-1111 exp 12/27", Kind::CreditCard));
        assert!(has("4111111111111111", Kind::CreditCard));
        assert!(has("Amex 3782 822463 10005", Kind::CreditCard));
        assert!(has("MC 5555 5555 5555 4444", Kind::CreditCard));
        // OCR read the final 1 as a lowercase L.
        let f = scan(&ocr(&["4111 1111 1111 111l"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::CreditCard);
        assert!(f[0].confidence < 0.9);
        assert_none(&[
            "4111 1111 1111 1112",
            "5555 5555 5555 4445",
            "4929 1234 5678 9010",
            "1234 5678 9012 3456",
            "Order 1000 2000 3000 4000",
            "20231005 143000",
            "0000 0000 0000 0000",
            "IIII OOOO SSSS BBBB",
        ]);
    }

    #[test]
    fn card_split_into_four_words_boxes_their_union() {
        let words = [("4111", 100), ("1111", 160), ("1111", 222), ("1111", 290)];
        let line = OcrLine {
            words: words
                .iter()
                .enumerate()
                .map(|(i, &(t, x))| OcrWord {
                    text: t.into(),
                    rect: Rect::new(x, 50 + i as i32, 48, 18),
                })
                .collect(),
        };
        let union = line
            .words
            .iter()
            .fold(Rect::default(), |a, w| a.union(&w.rect));
        let mut doc = OcrResult::default();
        doc.lines.push(OcrLine {
            words: vec![OcrWord {
                text: "Visa".into(),
                rect: Rect::new(0, 50, 60, 18),
            }],
        });
        doc.lines[0].words.extend(line.words.clone());
        let f = scan(&doc);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::CreditCard);
        assert_eq!(f[0].rects, vec![union]);
        assert_eq!(f[0].preview, "•••• 1111");
        assert!(f[0].confidence >= 0.9);
    }

    #[test]
    fn iban() {
        let f = scan(&ocr(&["IBAN: NL91 ABNA 0417 1643 00"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Iban);
        assert_eq!(f[0].preview, "NL91 •••• 4300");
        assert!(f[0].confidence > 0.95);
        assert!(has("GB82WEST12345698765432", Kind::Iban));
        assert!(has("DE89 3704 0044 0532 0130 00", Kind::Iban));
        // Check digits read as letters.
        assert!(has("NL9I ABNA 0417 1643 00", Kind::Iban));
        assert_none(&[
            "NL91 ABNA 0417 1643 01",
            "NL91 ABNA 0417 1643",
            "DE12 3456 7890",
            "IN 2023 WE SHIPPED 1200 UNITS",
        ]);
    }

    #[test]
    fn api_keys() {
        let aws = format!("AKIA{}", rnd(16, 1, "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"));
        let ghp = format!("ghp_{}", rnd(36, 2, ALNUM));
        let pat = format!("github_pat_{}_{}", rnd(22, 3, ALNUM), rnd(59, 4, ALNUM));
        let openai = format!("sk-proj-{}", rnd(64, 5, ALNUM));
        let legacy = format!("sk-{}T3BlbkFJ{}", rnd(20, 6, ALNUM), rnd(20, 7, ALNUM));
        let anthropic = format!("sk-ant-api03-{}-{}AA", rnd(60, 8, ALNUM), rnd(20, 9, ALNUM));
        let stripe = format!("sk_live_{}", rnd(24, 10, ALNUM));
        let rk = format!("rk_live_{}", rnd(24, 11, ALNUM));
        let pk = format!("pk_live_{}", rnd(24, 12, ALNUM));
        let slack = format!("xoxb-123456789012-1234567890123-{}", rnd(24, 13, ALNUM));
        let google = format!("AIza{}", rnd(35, 14, ALNUM));
        let discord = format!(
            "{}.{}.{}",
            b64url(b"123456789012345678"),
            rnd(6, 15, ALNUM),
            rnd(27, 16, ALNUM)
        );
        for key in [
            &aws, &ghp, &pat, &openai, &legacy, &anthropic, &stripe, &rk, &pk, &slack, &google,
            &discord,
        ] {
            let f = scan(&ocr(&[&format!("export KEY {key} done")]));
            assert_eq!(f.len(), 1, "{key}: {f:?}");
            assert_eq!(f[0].kind, Kind::ApiKey, "{key}");
            assert!(f[0].confidence >= 0.85, "{key}");
        }
        let bearer = rnd(40, 17, ALNUM);
        assert_eq!(
            kinds(&format!("Authorization: Bearer {bearer}")),
            vec![Kind::ApiKey]
        );
        let hex = rnd(40, 18, "0123456789abcdef");
        assert_eq!(kinds(&format!("api_key = \"{hex}\"")), vec![Kind::ApiKey]);
        assert_eq!(
            kinds(&format!("SECRET: {}", rnd(32, 19, ALNUM))),
            vec![Kind::ApiKey]
        );
    }

    #[test]
    fn api_key_broken_at_hyphen_is_one_finding() {
        let a = rnd(30, 20, ALNUM);
        let b = rnd(30, 21, ALNUM);
        let doc = ocr(&[&format!("key sk-proj-{a}- {b} end")]);
        let f = scan(&doc);
        assert_eq!(f.len(), 1);
        let union = doc.lines[0].words[1]
            .rect
            .union(&doc.lines[0].words[2].rect);
        assert_eq!(f[0].rects, vec![union]);
        assert!(f[0].preview.starts_with("sk-proj-…"));
    }

    #[test]
    fn api_key_false_positives() {
        assert_none(&[
            "import sk-learn as sk",
            "task-runner sk-is-not-a-key-at-all-just-words-here ok",
            "ghp_short",
            "commit 3f2a9c1e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a39 merged",
            "id 123e4567-e89b-12d3-a456-426614174000",
            "AKIAWORD is not a key",
            "token: 4096",
            "max_tokens: 1000000000000000",
            "secret_santa: participants-list-final",
            "secretName: postgres-credentials-v2",
            "credentialsId: aws-prod-deploy-2024",
            "api_key: process.env.OPENAI_API_KEY_2",
            "tokenizer: cl100k_base",
            "the bearer of this letter is welcome",
            "pk_test_abcdefghijklmnop1234",
        ]);
    }

    #[test]
    fn jwt_and_bearer_overlap_keeps_jwt() {
        let f = scan(&ocr(&[&format!("Authorization: Bearer {JWT}")]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Jwt);
        assert!(f[0].confidence > 0.95);
        assert!(f[0].preview.starts_with("eyJ…"));
        assert_none(&[
            "eyJ is how JSON starts",
            "foo.bar.baz",
            "eyJhbGciOi.notjwt.at all",
        ]);
    }

    #[test]
    fn private_key_block_spans_lines() {
        let body = rnd(
            64,
            30,
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        );
        let doc = ocr(&[
            "config:",
            "-----BEGIN RSA PRIVATE KEY-----",
            &body,
            &body,
            "AB12==",
            "-----END RSA PRIVATE KEY-----",
            "Next paragraph here",
        ]);
        let f = scan(&doc);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::PrivateKey);
        assert_eq!(f[0].rects.len(), 5);
        assert_eq!(f[0].rects[0].y, 30);
        assert_eq!(f[0].rects[4].y, 150);
        assert_eq!(f[0].preview, "BEGIN RSA PRIVATE KEY");
        assert!(has("-----BEGIN OPENSSH PRIVATE KEY-----", Kind::PrivateKey));
        assert_none(&["-----BEGIN PUBLIC KEY-----", "-----BEGIN CERTIFICATE-----"]);
    }

    #[test]
    fn password_boxes_value_not_label() {
        let doc = ocr(&["Password: hunter2!"]);
        let f = scan(&doc);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Password);
        assert_eq!(f[0].rects, vec![doc.lines[0].words[1].rect]);
        assert!(!f[0].preview.contains("hunter"));
        // Label and value in one word: only the value part is boxed.
        let doc = ocr(&["DB_PASSWORD=Tr0ub4dor&3"]);
        let f = scan(&doc);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].rects, vec![Rect::new(120, 0, 110, 20)]);
        assert!(has("pwd: correcthorse", Kind::Password));
        assert!(has(r#""password": "s3cr3t-value","#, Kind::Password));
        assert_none(&[
            "Password: ••••••••",
            "Password: ********",
            "Forgot password?",
            "password: string;",
            "Password: Required",
            "if password == other",
            "password = os.environ['PW']",
            "password=None",
            "Password: <password>",
            "Password: Last changed 3 days ago",
            "Password: Never expires",
        ]);
    }

    #[test]
    fn ip_addresses() {
        let f = scan(&ocr(&["Server 203.0.113.7 is up"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::IpAddress);
        assert_eq!(f[0].preview, "203.•.•.•");
        assert!(has("gateway 192.168.1.24:8080", Kind::IpAddress));
        assert!(has("addr 2001:db8:85a3::8a2e:370:7334", Kind::IpAddress));
        assert_none(&[
            "version 1.2.3",
            "Windows 10.0.26300.0",
            "Release 4.2.10.1",
            "1.2.3.4.5",
            "999.1.1.1",
            "01.02.2023",
            "1.0.0.1",
            "127.0.0.1",
            "mask 255.255.255.0",
            "at 12:30:45",
            "mac aa:bb:cc:dd:ee:ff",
            "std::vector::push_back",
        ]);
    }

    #[test]
    fn government_ids() {
        let f = scan(&ocr(&["SSN: 536-22-8417"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::GovernmentId);
        assert_eq!(f[0].preview, "•••••••17");
        assert!(has("Customer 536-22-8417 on file", Kind::GovernmentId));
        assert!(has("BSN: 111222333", Kind::GovernmentId));
        assert!(has("NI number AB 12 34 56 C", Kind::GovernmentId));
        assert_none(&[
            "000-12-3456",
            "666-12-3456",
            "912-12-3456",
            "123-45-6789",
            "536-00-8417",
            "BSN: 111222334",
            "2023-10-12",
            "part 536-22-8417-01",
            "Order 536-22-8417",
            "Part no. 536-22-8417",
            "ref 536-22-8417",
        ]);
    }

    #[test]
    fn urls_with_credentials() {
        let f = scan(&ocr(&[
            "DATABASE_URL=postgres://admin:s3cretPw@db.internal:5432/app",
        ]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Url);
        assert_eq!(f[0].preview, "postgres://•••@db.internal:5432");
        assert!(has(
            "https://api.example.com/v1?access_token=Zx81kLm29QpW7rTy4u",
            Kind::Url
        ));
        assert!(has(
            "see https://x.io/cb?state=1&code=4f9aKz81Lq0PmZ7x2Wc, then",
            Kind::Url
        ));
        assert_none(&[
            "https://example.com/page?id=42",
            "https://user@example.com/",
            "https://user:password@host.example.com",
            "https://example.com/search?q=token&key=value",
            "ftp://ftp.example.org/pub/",
        ]);
    }

    #[test]
    fn output_is_ordered_and_does_not_overlap() {
        let doc = ocr(&[
            "b@example.org then +31 6 1234 5678",
            "a@example.com 203.0.113.9",
        ]);
        let f = scan(&doc);
        let k: Vec<Kind> = f.iter().map(|x| x.kind).collect();
        assert_eq!(
            k,
            vec![Kind::Email, Kind::Phone, Kind::Email, Kind::IpAddress]
        );
        // Two detectors on one span: credential URL beats the email inside it.
        assert_eq!(
            kinds("ssh://bob:Pa55word@mail.example.com"),
            vec![Kind::Url]
        );
        for w in f.windows(2) {
            let (a, b) = (w[0].rects[0], w[1].rects[0]);
            assert!((a.y, a.x) <= (b.y, b.x));
        }
    }

    #[test]
    fn preview_never_contains_the_secret() {
        let ghp = format!("ghp_{}", rnd(36, 40, ALNUM));
        let aws = format!("AKIA{}", rnd(16, 41, "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"));
        let tok = rnd(24, 42, ALNUM);
        // (text on screen, the secret part that must not appear in the preview)
        let samples: Vec<(String, String)> = vec![
            ("jane.doe@example.com".into(), "jane.doe".into()),
            ("+31 6 1234 5678".into(), "612345678".into()),
            ("4111 1111 1111 1111".into(), "4111111111111111".into()),
            ("NL91 ABNA 0417 1643 00".into(), "ABNA04171643".into()),
            (ghp.clone(), ghp[4..].to_string()),
            (aws.clone(), aws[4..].to_string()),
            (JWT.into(), JWT[37..].to_string()),
            ("Password: hunter22".into(), "hunter22".into()),
            ("203.0.113.7".into(), "0.113.7".into()),
            ("SSN: 536-22-8417".into(), "536-22".into()),
            (
                "postgres://admin:s3cretPw@db.internal/app".into(),
                "s3cretPw".into(),
            ),
            (format!("token={tok}"), tok[..12].to_string()),
        ];
        for (text, secret) in &samples {
            let f = scan(&ocr(&[text]));
            assert_eq!(f.len(), 1, "{text}: {f:?}");
            let p: String = f[0].preview.chars().filter(|c| *c != ' ').collect();
            let compact: String = text.chars().filter(|c| *c != ' ').collect();
            assert!(!p.contains(secret.as_str()), "{text} -> {}", f[0].preview);
            assert!(!p.contains(&compact), "{text} -> {}", f[0].preview);
        }
    }

    #[test]
    fn empty_and_unicode_input() {
        assert!(scan(&OcrResult::default()).is_empty());
        assert_none(&["Ünïcödé tëxt — “quoted” • bullet ½ 3×4", ""]);
        assert!(has("Wachtwoord: geheim123 ✓", Kind::Password));
    }

    #[test]
    fn multibyte_whitespace_inside_a_word_does_not_panic() {
        let f = scan(&ocr(&["a\u{a0}b@example.com"]));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::Email);
    }

    #[test]
    fn labelled_base64_secret_with_slashes_is_found() {
        let v = format!(
            "{}/{}/{}",
            rnd(13, 50, ALNUM),
            rnd(7, 51, ALNUM),
            rnd(18, 52, ALNUM)
        );
        assert_eq!(
            kinds(&format!("aws_secret_access_key = {v}")),
            vec![Kind::ApiKey]
        );
    }

    #[test]
    fn order_follows_lines_despite_jittered_words() {
        // The right-hand word sits 2 px higher than the left one on the same line.
        let words = vec![
            OcrWord {
                text: "a@example.com".into(),
                rect: Rect::new(0, 102, 130, 20),
            },
            OcrWord {
                text: "b@example.com".into(),
                rect: Rect::new(400, 100, 130, 20),
            },
        ];
        let doc = OcrResult {
            lines: vec![OcrLine { words }],
            language: String::new(),
        };
        let f = scan(&doc);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].preview, "a•••@example.com");
        assert_eq!(f[1].preview, "b•••@example.com");
    }

    #[test]
    fn benchmark_full_screen() {
        let filler = [
            "Lorem",
            "ipsum",
            "dolor",
            "sit",
            "amet,",
            "build",
            "10.0.26300.0",
            "2024-05-01",
            "Order",
            "#12345",
            "version",
            "1.2.3",
            "the",
            "quick",
            "brown",
            "fox",
            "3f2a9c1e8b7d",
            "14:30:00",
            "Total:",
            "$1,299.00",
        ];
        let mut lines = Vec::new();
        for i in 0..400 {
            let mut words: Vec<String> = (0..10)
                .map(|j| filler[(i * 7 + j * 3) % filler.len()].to_string())
                .collect();
            match i % 40 {
                0 => words[3] = "user@example.com".into(),
                10 => words[5] = "4111-1111-1111-1111".into(),
                20 => words[2] = "+31612345678".into(),
                30 => words[0] = "192.168.0.12".into(),
                _ => {}
            }
            lines.push(words.join(" "));
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let doc = ocr(&refs);
        assert_eq!(doc.lines.iter().map(|l| l.words.len()).sum::<usize>(), 4000);
        scan(&doc); // compile patterns outside the timing
        let mut best = std::time::Duration::MAX;
        let mut n = 0;
        for _ in 0..5 {
            let t0 = std::time::Instant::now();
            n = scan(&doc).len();
            best = best.min(t0.elapsed());
        }
        eprintln!("redact::scan 400 lines / 4000 words: {best:?} ({n} findings)");
        assert_eq!(n, 40);
        if !cfg!(debug_assertions) {
            // Loose bound: other builds may share the machine. Typical is a few ms.
            assert!(best.as_millis() < 50, "scan took {best:?}");
        }
    }
}
