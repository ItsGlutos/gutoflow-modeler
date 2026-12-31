// SPDX-License-Identifier: MIT
//! GitHub Releases update checks, verified installer downloads and the in-app
//! update window. The only network requests are optional automatic checks of
//! the public release feed (on startup and periodically while the app stays
//! open) and the download the person explicitly asks for.

use crate::ui::{palette, primary_button, soft_button};
use chrono::Utc;
use eframe::egui::{self, Align2, Context, RichText};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RELEASES_PAGE: &str = "https://github.com/ItsGlutos/gutoflow-modeler/releases";
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/ItsGlutos/gutoflow-modeler/releases/latest";
pub const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
pub const INSTALLER_PREFIX: &str = "GutoFlow-Modeler-Setup-";
/// While the app stays open, automatic checks repeat at this interval.
pub const CHECK_INTERVAL_SECONDS: i64 = 15 * 60;
const MAX_RELEASE_JSON: usize = 512 * 1024;
const MAX_CHECKSUMS_BYTES: usize = 128 * 1024;
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;
const MAX_URL_CHARS: usize = 2_048;
const USER_AGENT: &str = concat!("GutoFlow-Modeler/", env!("CARGO_PKG_VERSION"));
static UPDATE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Accepts the stable `vX.Y.Z` (or `X.Y.Z`) tags used by our releases.
pub fn parse_version(tag: &str) -> Option<Version> {
    let cleaned = tag
        .trim()
        .strip_prefix('v')
        .or_else(|| tag.trim().strip_prefix('V'))
        .unwrap_or(tag.trim());
    let mut parts = cleaned.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Version {
        major,
        minor,
        patch,
    })
}

pub fn current_version() -> Version {
    parse_version(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION must be X.Y.Z")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: Version,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub page_url: String,
    pub published_at: String,
    pub installer: Option<Asset>,
    pub checksums: Option<Asset>,
}

impl ReleaseInfo {
    /// Why the one-click installer cannot be used here, if it cannot.
    pub fn install_block_reason(&self) -> Option<&'static str> {
        if !cfg!(target_os = "windows") {
            return Some(
                "A instalação pelo próprio aplicativo está disponível na versão para Windows. Use “Abrir no GitHub” para baixar a versão adequada ao seu sistema.",
            );
        }
        if self.installer.is_none() || self.checksums.is_none() {
            return Some(
                "Esta versão não trouxe o instalador para Windows junto com o arquivo de verificação. Baixe pela página da versão no GitHub.",
            );
        }
        None
    }
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    prerelease: Option<bool>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn plain_url(url: &str) -> bool {
    !url.is_empty()
        && url.len() <= MAX_URL_CHARS
        && url.is_ascii()
        && !url.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '"' | '\\' | '<' | '>' | '^' | '`' | '{' | '|' | '}')
        })
}

fn safe_url_suffix(rest: &str) -> bool {
    !rest.is_empty()
        && !rest.contains(['?', '#'])
        && rest
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn official_release_url(url: &str) -> bool {
    const PREFIX: &str = "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/";
    let Some(tag) = url.strip_prefix(PREFIX) else {
        return false;
    };
    plain_url(url)
        && !tag.is_empty()
        && tag.len() <= 128
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn official_download_url(url: &str) -> bool {
    const PREFIX: &str = "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/";
    let Some(rest) = url.strip_prefix(PREFIX) else {
        return false;
    };
    plain_url(url) && safe_url_suffix(rest) && rest.split('/').count() >= 2
}

fn asset_url_matches(url: &str, tag: &str, name: &str) -> bool {
    const PREFIX: &str = "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/";
    let Some(rest) = url.strip_prefix(PREFIX) else {
        return false;
    };
    let mut parts = rest.split('/');
    let (Some(url_tag), Some(url_name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    official_download_url(url) && url_tag == tag && url_name == name
}

fn safe_file_name(name: &str) -> Option<String> {
    let base = name.trim();
    if base.is_empty()
        || base == "."
        || base == ".."
        || base.starts_with(' ')
        || base.ends_with(['.', ' '])
        || base.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
    {
        return None;
    }
    let stem = base.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if reserved {
        return None;
    }
    Some(base.to_string())
}

/// Reads a GitHub release payload using the same rules as the running app.
pub fn release_from_json(json: &str) -> Result<ReleaseInfo, String> {
    let raw: GitHubRelease = serde_json::from_str(json)
        .map_err(|_| "O GitHub respondeu em um formato inesperado.".to_string())?;
    if raw.draft == Some(true) || raw.prerelease == Some(true) {
        return Err(
            "A versão mais recente do GitHub ainda não é um lançamento estável.".to_string(),
        );
    }
    let tag = raw.tag_name.trim().to_string();
    let version = parse_version(&tag)
        .ok_or_else(|| "A tag da versão mais recente não segue o formato vX.Y.Z.".to_string())?;
    let page_url = raw.html_url.trim().to_string();
    if page_url != format!("{RELEASES_PAGE}/tag/{tag}") || !official_release_url(&page_url) {
        return Err("O endereço da versão recebida não é do repositório oficial.".to_string());
    }

    let mut assets: Vec<Asset> = Vec::new();
    for a in raw.assets {
        let Some(name) = safe_file_name(&a.name) else {
            continue;
        };
        if !asset_url_matches(&a.browser_download_url, &tag, &name) {
            continue;
        }
        if assets
            .iter()
            .any(|existing: &Asset| existing.name.eq_ignore_ascii_case(&name))
        {
            return Err("O GitHub listou um arquivo de atualização duplicado.".to_string());
        }
        assets.push(Asset {
            name,
            url: a.browser_download_url,
            size: a.size,
        });
    }

    // Only the exact installer for this release tag is accepted: picking any
    // similarly named .exe could install a different version than advertised.
    let exact = format!("{INSTALLER_PREFIX}{version}.exe").to_ascii_lowercase();
    let installer = assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase() == exact)
        .cloned();
    let checksums = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(CHECKSUMS_NAME))
        .cloned();

    let title = raw
        .name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("GutoFlow Modeler {version}"));
    let notes = raw
        .body
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .trim()
        .to_string();
    Ok(ReleaseInfo {
        version,
        tag,
        title,
        notes,
        page_url,
        published_at: raw.published_at.unwrap_or_default(),
        installer,
        checksums,
    })
}

/// Returns the hash for `file_name` from a GNU-style `sha256sum` file.
pub fn expected_checksum(text: &str, file_name: &str) -> Option<String> {
    let wanted = safe_file_name(file_name)?.to_ascii_lowercase();
    checksums_from_text(text)?.get(&wanted).cloned()
}

fn checksums_from_text(text: &str) -> Option<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for raw_line in text.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let name = parts.collect::<Vec<_>>().join(" ");
        let Some(name) = safe_file_name(name.trim_start_matches('*')) else {
            continue;
        };
        let key = name.to_ascii_lowercase();
        // Duplicate entries are ambiguous; fail closed instead of letting the
        // last line silently replace the first.
        if result.contains_key(&key) {
            return None;
        }
        result.insert(key, hash.to_ascii_lowercase());
    }
    Some(result)
}

fn checksum_matches(expected: &str, actual: &str) -> bool {
    if expected.len() != actual.len() || expected.is_empty() {
        return false;
    }
    expected
        .bytes()
        .zip(actual.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Small streaming SHA-256 used only to verify the downloaded installer.
pub struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffered: usize,
    total: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buffer: [0; 64],
            buffered: 0,
            total: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(data.len() as u64);
        if self.buffered > 0 {
            let need = 64 - self.buffered;
            if data.len() < need {
                self.buffer[self.buffered..self.buffered + data.len()].copy_from_slice(data);
                self.buffered += data.len();
                return;
            }
            self.buffer[self.buffered..].copy_from_slice(&data[..need]);
            let block = self.buffer;
            self.compress(&block);
            self.buffered = 0;
            data = &data[need..];
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffered = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total.wrapping_mul(8);
        self.buffer[self.buffered] = 0x80;
        self.buffered += 1;
        if self.buffered > 56 {
            for byte in &mut self.buffer[self.buffered..] {
                *byte = 0;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buffered = 0;
        }
        for byte in &mut self.buffer[self.buffered..56] {
            *byte = 0;
        }
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);
        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write as _;
            let _ = write!(out, "{word:08x}");
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
}

#[cfg(test)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize_hex()
}

#[cfg(target_os = "windows")]
mod http {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    type RawHandle = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    // WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP (default).
    const WINHTTP_OPTION_REDIRECT_POLICY_DEFAULT: u32 = 1;
    // WINHTTP_OPTION_URL is 34 (91 is MAX_RESPONSE_HEADER_SIZE).
    const WINHTTP_OPTION_URL: u32 = 34;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    #[link(name = "winhttp")]
    extern "system" {
        #[link_name = "WinHttpOpen"]
        fn win_http_open(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> RawHandle;
        #[link_name = "WinHttpConnect"]
        fn win_http_connect(
            session: RawHandle,
            host: *const u16,
            port: u16,
            reserved: u32,
        ) -> RawHandle;
        #[link_name = "WinHttpOpenRequest"]
        fn win_http_open_request(
            connect: RawHandle,
            verb: *const u16,
            path: *const u16,
            version: *const u16,
            referrer: *const u16,
            accept_types: *const *const u16,
            flags: u32,
        ) -> RawHandle;
        #[link_name = "WinHttpSetOption"]
        fn win_http_set_option(
            handle: RawHandle,
            option: u32,
            buffer: *mut c_void,
            length: u32,
        ) -> i32;
        #[link_name = "WinHttpQueryOption"]
        fn win_http_query_option(
            handle: RawHandle,
            option: u32,
            buffer: *mut c_void,
            length: *mut u32,
        ) -> i32;
        #[link_name = "WinHttpSetTimeouts"]
        fn win_http_set_timeouts(
            handle: RawHandle,
            resolve_timeout: i32,
            connect_timeout: i32,
            send_timeout: i32,
            receive_timeout: i32,
        ) -> i32;
        #[link_name = "WinHttpSendRequest"]
        fn win_http_send_request(
            request: RawHandle,
            headers: *const u16,
            headers_length: u32,
            optional: *mut c_void,
            optional_length: u32,
            total_length: u32,
            context: usize,
        ) -> i32;
        #[link_name = "WinHttpReceiveResponse"]
        fn win_http_receive_response(request: RawHandle, reserved: *mut c_void) -> i32;
        #[link_name = "WinHttpQueryHeaders"]
        fn win_http_query_headers(
            request: RawHandle,
            info_level: u32,
            name: *const u16,
            buffer: *mut c_void,
            buffer_length: *mut u32,
            index: *mut u32,
        ) -> i32;
        #[link_name = "WinHttpQueryDataAvailable"]
        fn win_http_query_data_available(request: RawHandle, available: *mut u32) -> i32;
        #[link_name = "WinHttpReadData"]
        fn win_http_read_data(
            request: RawHandle,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
        ) -> i32;
        #[link_name = "WinHttpCloseHandle"]
        fn win_http_close_handle(handle: RawHandle) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn win_error(action: &str) -> String {
        let code = std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or_default();
        format!(
            "Não foi possível {action} (erro {code} do Windows). Verifique sua conexão e tente novamente."
        )
    }

    struct OwnedHandle(RawHandle);

    impl OwnedHandle {
        fn new(raw: RawHandle, action: &str) -> Result<Self, String> {
            if raw.is_null() {
                Err(win_error(action))
            } else {
                Ok(Self(raw))
            }
        }
    }

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: the handle is non-null and owned only by this value.
            unsafe {
                win_http_close_handle(self.0);
            }
        }
    }

    struct HttpsUrl {
        host: String,
        port: u16,
        path: String,
    }

    fn parse_https_url(url: &str) -> Result<HttpsUrl, String> {
        if !url.is_ascii()
            || url
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '\\')
        {
            return Err("O endereço de atualização é inválido.".to_string());
        }
        let rest = url
            .strip_prefix("https://")
            .ok_or_else(|| "O endereço de atualização precisa usar HTTPS.".to_string())?;
        let (authority, path) = match rest.find('/') {
            Some(index) => (&rest[..index], &rest[index..]),
            None => (rest, "/"),
        };
        if authority.is_empty() || authority.contains('@') {
            return Err("O endereço de atualização é inválido.".to_string());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (
                host,
                port.parse::<u16>()
                    .map_err(|_| "O endereço de atualização é inválido.".to_string())?,
            ),
            None => (authority, 443),
        };
        if host.is_empty()
            || host.len() > 253
            || host.starts_with(['.', '-'])
            || host.ends_with(['.', '-'])
            || host.contains("..")
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return Err("O endereço de atualização é inválido.".to_string());
        }
        if port != 443 || path.split('/').any(|segment| segment == "..") {
            return Err("O endereço de atualização é inválido.".to_string());
        }
        Ok(HttpsUrl {
            host: host.to_ascii_lowercase(),
            port,
            path: path.to_string(),
        })
    }

    fn host_allowed(host: &str) -> bool {
        host == "github.com" || host == "api.github.com" || host.ends_with(".githubusercontent.com")
    }

    fn verify_final_url(request: &OwnedHandle) -> Result<(), String> {
        let mut buffer = vec![0u16; 8_192];
        let mut length = (buffer.len() * 2) as u32;
        // SAFETY: request is live and buffer is valid for `length` bytes.
        if unsafe {
            win_http_query_option(
                request.0,
                WINHTTP_OPTION_URL,
                buffer.as_mut_ptr().cast::<c_void>(),
                &mut length,
            )
        } == 0
        {
            return Err(win_error("confirmar o endereço final da conexão"));
        }
        let byte_len = length as usize;
        if byte_len < 2 || byte_len > buffer.len() * 2 || !byte_len.is_multiple_of(2) {
            return Err("O GitHub redirecionou para um endereço inválido.".to_string());
        }
        let units = &buffer[..byte_len / 2];
        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
        let final_url = String::from_utf16(&units[..end])
            .map_err(|_| "O GitHub redirecionou para um endereço inválido.".to_string())?;
        let parsed = parse_https_url(&final_url)?;
        if !host_allowed(&parsed.host) {
            return Err("O GitHub redirecionou para um endereço não oficial.".to_string());
        }
        Ok(())
    }

    fn status_message(status: u32) -> String {
        match status {
            404 => "Nenhuma versão publicada foi encontrada no GitHub Releases.".to_string(),
            403 | 429 => {
                "O GitHub limitou as consultas por agora. Tente novamente mais tarde.".to_string()
            }
            500..=599 => format!(
                "O GitHub está temporariamente indisponível (HTTP {status}). Tente novamente em instantes."
            ),
            _ => format!("O GitHub respondeu com HTTP {status}. Tente novamente mais tarde."),
        }
    }

    pub struct Response {
        request: OwnedHandle,
        _connect: OwnedHandle,
        _session: OwnedHandle,
        content_length: Option<u64>,
    }

    impl Response {
        pub fn content_length(&self) -> Option<u64> {
            self.content_length
        }

        pub fn read_chunk(&mut self, buffer: &mut [u8]) -> Result<usize, String> {
            if buffer.is_empty() {
                return Ok(0);
            }
            let mut available: u32 = 0;
            // SAFETY: request is a live WinHTTP handle and available points to a valid u32.
            if unsafe { win_http_query_data_available(self.request.0, &mut available) } == 0 {
                return Err(win_error("continuar recebendo os dados do GitHub"));
            }
            if available == 0 {
                return Ok(0);
            }
            let want = available.min(buffer.len().min(u32::MAX as usize) as u32);
            let mut read: u32 = 0;
            // SAFETY: the buffer is valid for `want` bytes and `read` is a valid out pointer.
            if unsafe {
                win_http_read_data(
                    self.request.0,
                    buffer.as_mut_ptr().cast::<c_void>(),
                    want,
                    &mut read,
                )
            } == 0
            {
                return Err(win_error("receber os dados do GitHub"));
            }
            Ok(read as usize)
        }
    }

    pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Response, String> {
        let parsed = parse_https_url(url)?;
        if parsed.host != "github.com" && parsed.host != "api.github.com" {
            return Err("O endereço de atualização não é do GitHub oficial.".to_string());
        }
        let agent = wide(USER_AGENT);
        // SAFETY: agent is a valid, NUL-terminated UTF-16 string and the remaining
        // arguments use WinHTTP's documented defaults (automatic proxy, no proxy
        // overrides, synchronous mode).
        let session = OwnedHandle::new(
            unsafe {
                win_http_open(
                    agent.as_ptr(),
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    ptr::null(),
                    ptr::null(),
                    0,
                )
            },
            "conectar ao GitHub",
        )?;
        // SAFETY: session is live; timeouts are plain integers.
        unsafe {
            win_http_set_timeouts(session.0, 10_000, 20_000, 30_000, 45_000);
        }
        let host = wide(&parsed.host);
        // SAFETY: host is NUL-terminated and session is live.
        let connect = OwnedHandle::new(
            unsafe { win_http_connect(session.0, host.as_ptr(), parsed.port, 0) },
            "conectar ao GitHub",
        )?;
        let verb = wide("GET");
        let path = wide(&parsed.path);
        // SAFETY: all pointers are valid for the duration of the call; null optional
        // arguments are explicitly allowed by WinHttpOpenRequest.
        let request = OwnedHandle::new(
            unsafe {
                win_http_open_request(
                    connect.0,
                    verb.as_ptr(),
                    path.as_ptr(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    WINHTTP_FLAG_SECURE,
                )
            },
            "preparar a consulta ao GitHub",
        )?;
        // Follow normal redirects (such as GitHub's release CDN), but never
        // allow an HTTPS-to-HTTP downgrade. The final URL host is checked below.
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DEFAULT;
        // SAFETY: request is live and policy points to a readable u32.
        let policy_ok = unsafe {
            win_http_set_option(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&policy as *const u32).cast_mut().cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if policy_ok == 0 {
            return Err(win_error("configurar a conexão com o GitHub"));
        }

        let mut header_text = String::new();
        for (name, value) in headers {
            header_text.push_str(name);
            header_text.push_str(": ");
            header_text.push_str(value);
            header_text.push_str("\r\n");
        }
        let header_wide = if header_text.is_empty() {
            Vec::new()
        } else {
            wide(&header_text)
        };
        let (header_ptr, header_len) = if header_wide.is_empty() {
            (ptr::null(), 0)
        } else {
            (header_wide.as_ptr(), u32::MAX)
        };
        // SAFETY: request is live; headers, when present, are NUL-terminated UTF-16;
        // GET requests pass no optional body.
        if unsafe {
            win_http_send_request(request.0, header_ptr, header_len, ptr::null_mut(), 0, 0, 0)
        } == 0
        {
            return Err(win_error("enviar a consulta ao GitHub"));
        }
        // SAFETY: request is live and reserved must be null.
        if unsafe { win_http_receive_response(request.0, ptr::null_mut()) } == 0 {
            return Err(win_error("receber a resposta do GitHub"));
        }
        verify_final_url(&request)?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        // SAFETY: status is a valid out buffer of status_len bytes; no header name or
        // index is used for a numeric query.
        let status_ok = unsafe {
            win_http_query_headers(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                (&mut status as *mut u32).cast::<c_void>(),
                &mut status_len,
                ptr::null_mut(),
            )
        };
        if status_ok == 0 {
            return Err(win_error("ler a resposta do GitHub"));
        }
        if status != 200 {
            return Err(status_message(status));
        }

        let mut content_length: u32 = 0;
        let mut content_len_size = std::mem::size_of::<u32>() as u32;
        // SAFETY: same numeric-query pattern as above; failures only mean the
        // server used chunked encoding, so the length is treated as unknown.
        let content_ok = unsafe {
            win_http_query_headers(
                request.0,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                (&mut content_length as *mut u32).cast::<c_void>(),
                &mut content_len_size,
                ptr::null_mut(),
            )
        };
        Ok(Response {
            request,
            _connect: connect,
            _session: session,
            content_length: (content_ok != 0).then_some(content_length as u64),
        })
    }

    pub fn get_bytes(url: &str, headers: &[(&str, &str)], limit: usize) -> Result<Vec<u8>, String> {
        let mut response = get(url, headers)?;
        let mut data = Vec::new();
        let mut buffer = [0u8; 32 * 1024];
        loop {
            let read = response.read_chunk(&mut buffer)?;
            if read == 0 {
                break;
            }
            if data.len().saturating_add(read) > limit {
                return Err("A resposta do GitHub é grande demais para ser lida.".to_string());
            }
            data.extend_from_slice(&buffer[..read]);
        }
        Ok(data)
    }
}

#[cfg(not(target_os = "windows"))]
fn unsupported_message() -> String {
    "A atualização pelo próprio aplicativo está disponível na versão para Windows. Use “Abrir no GitHub” para baixar o instalador.".to_string()
}

#[cfg(not(target_os = "windows"))]
mod http {
    pub struct Response;

    impl Response {
        pub fn content_length(&self) -> Option<u64> {
            None
        }

        pub fn read_chunk(&mut self, _buffer: &mut [u8]) -> Result<usize, String> {
            Err(super::unsupported_message())
        }
    }

    pub fn get(_url: &str, _headers: &[(&str, &str)]) -> Result<Response, String> {
        Err(super::unsupported_message())
    }

    pub fn get_bytes(
        _url: &str,
        _headers: &[(&str, &str)],
        _limit: usize,
    ) -> Result<Vec<u8>, String> {
        Err(super::unsupported_message())
    }
}

fn api_headers() -> [(&'static str, &'static str); 3] {
    [
        ("Accept", "application/vnd.github+json"),
        ("X-GitHub-Api-Version", "2022-11-28"),
        ("User-Agent", USER_AGENT),
    ]
}

/// Fetches the latest stable release from the public GitHub Releases feed.
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let bytes = http::get_bytes(LATEST_RELEASE_API, &api_headers(), MAX_RELEASE_JSON)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "O GitHub respondeu em um formato inesperado.".to_string())?;
    release_from_json(&text)
}

fn updates_dir() -> PathBuf {
    std::env::temp_dir().join("GutoFlowModeler").join("updates")
}

/// Creates a fresh, unpredictable per-download directory under the system
/// temporary folder and refuses paths that resolve outside it (symlinks or
/// directory junctions created by another local process).
fn prepare_download_dir(base: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(base)
        .map_err(|e| format!("Não foi possível preparar a pasta de download: {e}"))?;
    let temp_root = fs::canonicalize(std::env::temp_dir())
        .map_err(|e| format!("Não foi possível confirmar a pasta temporária: {e}"))?;
    let base_canonical = fs::canonicalize(base)
        .map_err(|e| format!("Não foi possível confirmar a pasta de download: {e}"))?;
    if !base_canonical.starts_with(&temp_root) {
        return Err(
            "A pasta de atualizações não está dentro da pasta temporária do sistema.".to_string(),
        );
    }
    for _ in 0..32 {
        let sequence = UPDATE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        std::process::id().hash(&mut hasher);
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
            .hash(&mut hasher);
        sequence.hash(&mut hasher);
        let token = hasher.finish();
        let dir = base.join(format!("download-{}-{token:016x}", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => {
                let canonical = fs::canonicalize(&dir)
                    .map_err(|e| format!("Não foi possível confirmar a pasta de download: {e}"))?;
                if !canonical.starts_with(&base_canonical) {
                    let _ = fs::remove_dir_all(&dir);
                    return Err(
                        "A pasta de download criada não é segura. Tente novamente.".to_string()
                    );
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
                }
                return Ok(dir);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Não foi possível preparar a pasta de download: {error}"
                ));
            }
        }
    }
    Err("Não foi possível preparar uma pasta de download exclusiva.".to_string())
}

fn download_installer(
    release: &ReleaseInfo,
    destination_dir: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(PathBuf, String), String> {
    let installer = release.installer.as_ref().ok_or_else(|| {
        "Esta versão não trouxe o instalador para Windows. Baixe pela página da versão no GitHub."
            .to_string()
    })?;
    let checksums_asset = release.checksums.as_ref().ok_or_else(|| {
        "Esta versão não trouxe o arquivo de verificação do instalador. Baixe pela página da versão no GitHub."
            .to_string()
    })?;
    let file_name = safe_file_name(&installer.name)
        .ok_or_else(|| "O nome do instalador recebido do GitHub é inválido.".to_string())?;
    let expected_name = format!("{INSTALLER_PREFIX}{}.exe", release.version).to_ascii_lowercase();
    if file_name.to_ascii_lowercase() != expected_name {
        return Err("O GitHub não trouxe o instalador correspondente a esta versão.".to_string());
    }
    if !asset_url_matches(&installer.url, &release.tag, &installer.name)
        || !asset_url_matches(&checksums_asset.url, &release.tag, &checksums_asset.name)
    {
        return Err("O GitHub não trouxe endereços oficiais para a atualização.".to_string());
    }
    let sums_bytes = http::get_bytes(
        &checksums_asset.url,
        &[
            ("Accept", "application/octet-stream"),
            ("User-Agent", USER_AGENT),
        ],
        MAX_CHECKSUMS_BYTES,
    )?;
    let sums_text = String::from_utf8(sums_bytes).map_err(|_| {
        "O arquivo de verificação do instalador está em um formato inválido.".to_string()
    })?;
    let expected = expected_checksum(&sums_text, &file_name).ok_or_else(|| {
        format!("O arquivo {CHECKSUMS_NAME} não contém a soma SHA-256 de {file_name}.")
    })?;

    let run_dir = prepare_download_dir(destination_dir)?;
    let destination = run_dir.join(&file_name);
    let part = run_dir.join(format!(".{file_name}.part"));

    let result = (|| -> Result<(PathBuf, String), String> {
        let mut response = http::get(
            &installer.url,
            &[
                ("Accept", "application/octet-stream"),
                ("User-Agent", USER_AGENT),
            ],
        )?;
        let total = if installer.size > 0 {
            installer.size
        } else {
            response.content_length().unwrap_or(0)
        };
        if total > MAX_INSTALLER_BYTES {
            return Err(
                "O instalador desta versão é maior do que o limite de segurança.".to_string(),
            );
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
            .map_err(|e| format!("Não foi possível criar o arquivo de download: {e}"))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 64 * 1024];
        let mut received: u64 = 0;
        let mut last_report = Instant::now() - Duration::from_millis(250);
        loop {
            let read = response.read_chunk(&mut buffer)?;
            if read == 0 {
                break;
            }
            received = received
                .checked_add(read as u64)
                .ok_or_else(|| "O instalador baixado é grande demais.".to_string())?;
            if received > MAX_INSTALLER_BYTES {
                return Err("O instalador baixado ultrapassou o limite de segurança.".to_string());
            }
            file.write_all(&buffer[..read])
                .map_err(|e| format!("Não foi possível gravar o instalador baixado: {e}"))?;
            hasher.update(&buffer[..read]);
            if last_report.elapsed() >= Duration::from_millis(120) {
                last_report = Instant::now();
                progress(received, total.max(received));
            }
        }
        file.flush()
            .map_err(|e| format!("Não foi possível gravar o instalador baixado: {e}"))?;
        if total > 0 && received != total {
            return Err(
                "O download do instalador ficou incompleto. Verifique sua conexão e tente novamente."
                    .to_string(),
            );
        }
        let actual = hasher.finalize_hex();
        if !checksum_matches(&expected, &actual) {
            return Err(
                "A verificação de segurança do instalador não confere. O download pode ter sido corrompido ou substituído; tente novamente."
                    .to_string(),
            );
        }
        progress(received, total.max(received));
        drop(file);
        fs::rename(&part, &destination)
            .map_err(|e| format!("Não foi possível concluir o download do instalador: {e}"))?;
        Ok((destination, actual))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
        let _ = fs::remove_dir_all(&run_dir);
    }
    result
}

/// Opens the official release page in the default browser.
pub fn open_release_page(url: &str) -> Result<(), String> {
    if !official_release_url(url) {
        return Err("O endereço da versão não é do repositório oficial.".to_string());
    }
    #[cfg(target_os = "windows")]
    let spawned = {
        // Use an absolute system path: `rundll32.exe` resolved through PATH
        // could run a planted binary from the current folder.
        let system_root = std::env::var_os("SystemRoot")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let helper = system_root.join("System32").join("rundll32.exe");
        if !system_root.is_absolute()
            || system_root.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir | std::path::Component::CurDir
                )
            })
            || !helper.is_file()
        {
            return Err("Não foi possível localizar o abridor de links do Windows.".to_string());
        }
        std::process::Command::new(&helper)
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
    };
    #[cfg(target_os = "macos")]
    let spawned = {
        if !Path::new("/usr/bin/open").is_file() {
            return Err("Não foi possível localizar o abridor de links.".to_string());
        }
        std::process::Command::new("/usr/bin/open").arg(url).spawn()
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = {
        if !Path::new("/usr/bin/xdg-open").is_file() {
            return Err("Não foi possível localizar o abridor de links.".to_string());
        }
        std::process::Command::new("/usr/bin/xdg-open")
            .arg(url)
            .spawn()
    };
    spawned
        .map(|_| ())
        .map_err(|e| format!("Não foi possível abrir o navegador: {e}"))
}

fn verify_installer(path: &Path, expected_sha256: &str) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| {
        "O instalador baixado não foi encontrado. Baixe a atualização novamente.".to_string()
    })?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > MAX_INSTALLER_BYTES
    {
        return Err(
            "O instalador baixado não é um arquivo válido. Baixe a atualização novamente."
                .to_string(),
        );
    }
    #[cfg(target_os = "windows")]
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| !e.eq_ignore_ascii_case("exe"))
        .unwrap_or(true)
    {
        return Err("O instalador baixado não tem a extensão esperada.".to_string());
    }
    let mut file = File::open(path)
        .map_err(|e| format!("Não foi possível abrir o instalador baixado: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut read_total: u64 = 0;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("Não foi possível verificar o instalador: {e}"))?;
        if read == 0 {
            break;
        }
        read_total = read_total
            .checked_add(read as u64)
            .ok_or_else(|| "O instalador baixado é grande demais.".to_string())?;
        if read_total > MAX_INSTALLER_BYTES {
            return Err("O instalador baixado é grande demais.".to_string());
        }
        hasher.update(&buffer[..read]);
    }
    let after = file
        .metadata()
        .map_err(|e| format!("Não foi possível confirmar o instalador baixado: {e}"))?;
    if read_total != metadata.len() || after.len() != metadata.len() || !after.is_file() {
        return Err(
            "O instalador mudou durante a verificação. Baixe a atualização novamente.".to_string(),
        );
    }
    let actual = hasher.finalize_hex();
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if !checksum_matches(&expected, &actual) {
        return Err(
            "A verificação de segurança do instalador não confere. Baixe a atualização novamente."
                .to_string(),
        );
    }
    Ok(())
}

/// Re-verifies the downloaded installer and starts it silently. It closes this
/// app if needed and relaunches it after installing because the updater passes
/// `/RELAUNCH=1`.
pub fn run_installer(path: &Path, expected_sha256: &str) -> Result<(), String> {
    verify_installer(path, expected_sha256)?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(path)
            .args(["/SILENT", "/CLOSEAPPLICATIONS", "/RELAUNCH=1", "/NORESTART"])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Não foi possível abrir o instalador: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(unsupported_message())
    }
}

/// Makes Markdown release notes comfortable to read as plain window text.
pub fn readable_notes(notes: &str) -> String {
    let mut out = Vec::new();
    for raw in notes.lines() {
        let mut line = raw.trim().to_string();
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && line.chars().nth(hashes) == Some(' ') {
            line = line[hashes + 1..].to_string();
        }
        if let Some(rest) = line.strip_prefix("- ") {
            line = format!("• {rest}");
        } else if let Some(rest) = line.strip_prefix("* ") {
            line = format!("• {rest}");
        }
        let line = line.replace("**", "").replace('`', "");
        out.push(line);
    }
    out.join("\n").trim().to_string()
}

enum Msg {
    Checked(Result<Box<ReleaseInfo>, String>),
    Progress { received: u64, total: u64 },
    Downloaded(Result<(PathBuf, String), String>),
}

#[derive(Default)]
pub enum Phase {
    #[default]
    Idle,
    Checking {
        manual: bool,
    },
    UpToDate {
        current: Version,
        latest: Version,
    },
    Available(Box<ReleaseInfo>),
    Downloading {
        release: Box<ReleaseInfo>,
        received: u64,
        total: u64,
    },
    Ready {
        release: Box<ReleaseInfo>,
        installer: PathBuf,
        /// SHA-256 verified at download time; checked again right before launch.
        sha256: String,
    },
    Error {
        message: String,
        release: Option<Box<ReleaseInfo>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateAction {
    None,
    Check,
    Download,
    OpenRelease(String),
    Install(PathBuf, String),
    SaveAndInstall(PathBuf, String),
    Close,
    PreferencesChanged,
}

pub struct Updater {
    pub open: bool,
    pub auto_check: bool,
    /// Unix time of the last completed check, persisted in config.json.
    pub last_check: i64,
    pub phase: Phase,
    rx: Option<Receiver<Msg>>,
    auto_attempted: bool,
    /// Unix time of the last automatic attempt in this app session. It also
    /// throttles retries when the background worker could not be started.
    last_auto_attempt: i64,
}

impl Updater {
    pub fn new(auto_check: bool, last_check: i64) -> Self {
        Self {
            open: false,
            auto_check,
            last_check,
            phase: Phase::Idle,
            rx: None,
            auto_attempted: false,
            last_auto_attempt: 0,
        }
    }

    fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking { .. } | Phase::Downloading { .. }
        )
    }

    /// Available/UpToDate are reusable results; an Error must be retried for real.
    fn has_cached_result(&self) -> bool {
        matches!(self.phase, Phase::Available(_) | Phase::UpToDate { .. })
    }

    fn auto_check_blocked(&self) -> bool {
        self.open
            || self.is_busy()
            || matches!(
                self.phase,
                Phase::Available(_) | Phase::Ready { .. } | Phase::Error { .. }
            )
    }

    /// The first frame of every app session checks right away, even if the
    /// previous session checked recently. Once running, checks repeat at
    /// `CHECK_INTERVAL_SECONDS` while the app stays open.
    fn auto_check_due(&self, now: i64) -> bool {
        if self.auto_check_blocked() {
            return false;
        }
        if !self.auto_attempted {
            return true;
        }
        now.saturating_sub(self.last_check.max(self.last_auto_attempt)) >= CHECK_INTERVAL_SECONDS
    }

    /// Starts an automatic check when due and wakes the UI for the next one.
    /// A failed automatic check stays silent; a newer release opens the window.
    pub fn auto_tick(&mut self, ctx: &Context, allowed: bool) {
        if !allowed || !self.auto_check || self.auto_check_blocked() {
            return;
        }
        let now = Utc::now().timestamp();
        if self.auto_check_due(now) {
            self.auto_attempted = true;
            self.last_auto_attempt = now;
            self.start_check(false, ctx);
            return;
        }
        let last = self.last_check.max(self.last_auto_attempt);
        let wait = (last + CHECK_INTERVAL_SECONDS).saturating_sub(now).max(1);
        ctx.request_repaint_after(Duration::from_secs(wait as u64));
    }

    pub fn start_check(&mut self, manual: bool, ctx: &Context) {
        if self.is_busy() {
            if manual {
                self.open = true;
            }
            return;
        }
        if matches!(self.phase, Phase::Ready { .. }) {
            if manual {
                self.open = true;
            }
            return;
        }
        if manual && self.has_cached_result() {
            self.open = true;
            return;
        }
        self.phase = Phase::Checking { manual };
        self.open = manual;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let worker_ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("gutoflow-update-check".to_string())
            .spawn(move || {
                let result = fetch_latest_release().map(Box::new);
                let _ = tx.send(Msg::Checked(result));
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.rx = None;
            if manual {
                self.phase = Phase::Error {
                    message: format!("Não foi possível iniciar a verificação: {error}"),
                    release: None,
                };
                self.open = true;
            } else {
                // Automatic failures stay silent; the throttled check is retried later.
                self.phase = Phase::Idle;
                self.open = false;
            }
        }
    }

    pub fn start_download(&mut self, ctx: &Context) {
        let release = match &self.phase {
            Phase::Available(release) => (**release).clone(),
            Phase::Error {
                release: Some(release),
                ..
            } => (**release).clone(),
            _ => return,
        };
        if release.install_block_reason().is_some() {
            return;
        }
        let total = release.installer.as_ref().map(|a| a.size).unwrap_or(0);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.open = true;
        self.phase = Phase::Downloading {
            release: Box::new(release.clone()),
            received: 0,
            total,
        };
        let worker_ctx = ctx.clone();
        let progress_tx = tx.clone();
        let progress_ctx = ctx.clone();
        let worker_release = release.clone();
        let spawned = std::thread::Builder::new()
            .name("gutoflow-update-download".to_string())
            .spawn(move || {
                let mut last_report = Instant::now() - Duration::from_millis(250);
                let mut report = |received: u64, total: u64| {
                    if last_report.elapsed() >= Duration::from_millis(120) {
                        last_report = Instant::now();
                        let _ = progress_tx.send(Msg::Progress { received, total });
                        progress_ctx.request_repaint();
                    }
                };
                let result = download_installer(&worker_release, &updates_dir(), &mut report);
                let _ = tx.send(Msg::Downloaded(result));
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.rx = None;
            self.phase = Phase::Error {
                message: format!("Não foi possível iniciar o download: {error}"),
                release: Some(Box::new(release)),
            };
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        if matches!(self.phase, Phase::Checking { .. }) {
            // Abandon an in-flight manual check: its eventual answer is dropped.
            self.rx = None;
            self.phase = Phase::Idle;
        }
    }

    /// Applies queued worker messages. Returns true when persisted settings
    /// (the last-check timestamp) changed.
    pub fn poll(&mut self, _ctx: &Context) -> bool {
        let mut messages = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(message) = rx.try_recv() {
                messages.push(message);
            }
        }
        let mut config_changed = false;
        for message in messages {
            config_changed |= self.apply(message);
        }
        if !self.is_busy() && !matches!(self.phase, Phase::Idle) {
            self.rx = None;
        }
        config_changed
    }

    fn apply(&mut self, message: Msg) -> bool {
        match message {
            Msg::Checked(result) => {
                let manual = matches!(self.phase, Phase::Checking { manual: true });
                self.last_check = Utc::now().timestamp();
                match result {
                    Ok(release) => {
                        let release = *release;
                        let current = current_version();
                        if release.version > current {
                            self.phase = Phase::Available(Box::new(release));
                            self.open = true;
                        } else if manual {
                            let latest = release.version;
                            self.phase = Phase::UpToDate { current, latest };
                            self.open = true;
                        } else {
                            self.phase = Phase::Idle;
                        }
                    }
                    Err(message) => {
                        if manual {
                            self.phase = Phase::Error {
                                message,
                                release: None,
                            };
                            self.open = true;
                        } else {
                            self.phase = Phase::Idle;
                        }
                    }
                }
                true
            }
            Msg::Progress { received, total } => {
                if let Phase::Downloading {
                    received: current,
                    total: known,
                    ..
                } = &mut self.phase
                {
                    *current = received;
                    if total > 0 {
                        *known = total;
                    }
                }
                false
            }
            Msg::Downloaded(result) => {
                let release = match &self.phase {
                    Phase::Downloading { release, .. } => Some((**release).clone()),
                    _ => None,
                };
                match result {
                    Ok((installer, sha256)) => {
                        if let Some(release) = release {
                            self.phase = Phase::Ready {
                                release: Box::new(release),
                                installer,
                                sha256,
                            };
                            self.open = true;
                        } else {
                            self.phase = Phase::Idle;
                        }
                    }
                    Err(message) => {
                        self.phase = Phase::Error {
                            message,
                            release: release.map(Box::new),
                        };
                        self.open = true;
                    }
                }
                false
            }
        }
    }

    pub fn fail_install(&mut self, message: String) {
        let release = match &self.phase {
            Phase::Ready { release, .. } => Some(release.clone()),
            _ => None,
        };
        self.phase = Phase::Error { message, release };
        self.open = true;
    }

    pub fn installing(&mut self) {
        self.phase = Phase::Idle;
        self.open = false;
        self.rx = None;
    }

    fn heading(&self) -> &'static str {
        match &self.phase {
            Phase::Available(_) | Phase::Downloading { .. } | Phase::Ready { .. } => {
                "Atualização disponível"
            }
            Phase::Error {
                release: Some(_), ..
            } => "Não foi possível atualizar",
            _ => "Verificar atualizações",
        }
    }

    /// Draws the in-app update window and reports the chosen action.
    pub fn ui(&mut self, ctx: &Context, dirty_docs: usize) -> UpdateAction {
        if !self.open {
            return UpdateAction::None;
        }
        let t = palette(ctx);
        let mut window_open = true;
        let mut close_clicked = false;
        let mut action = UpdateAction::None;
        egui::Window::new(self.heading())
            .open(&mut window_open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(520.0)
            .min_width(500.0)
            .show(ctx, |ui| {
                let current = current_version();
                match &self.phase {
                    Phase::Idle => {
                        ui.label(
                            RichText::new("Procure uma nova versão do GutoFlow Modeler no GitHub Releases.")
                                .size(13.0)
                                .color(t.text),
                        );
                    }
                    Phase::Checking { .. } => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Procurando uma versão mais nova no GitHub...")
                                    .size(13.0)
                                    .color(t.text),
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("A consulta é feita somente ao GitHub Releases.")
                                .size(12.0)
                                .color(t.muted),
                        );
                    }
                    Phase::UpToDate { current, latest } => {
                        ui.label(
                            RichText::new(format!("Você está usando a versão {current}."))
                                .size(15.0)
                                .color(t.text)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        let text = if latest == current {
                            "O GutoFlow Modeler está atualizado. Não há uma versão mais nova publicada no GitHub Releases.".to_string()
                        } else {
                            format!("A versão estável mais recente do GitHub Releases é {latest}, anterior à sua. Nada a fazer.")
                        };
                        ui.label(RichText::new(text).size(13.0).color(t.text));
                    }
                    Phase::Available(release) => {
                        ui.label(
                            RichText::new(format!(
                                "A versão {} está disponível. Você está usando a {}.",
                                release.version, current
                            ))
                            .size(15.0)
                            .color(t.text)
                            .strong(),
                        );
                        ui.add_space(8.0);
                        if !release.notes.is_empty() {
                            ui.label(
                                RichText::new("Novidades desta versão")
                                    .size(12.5)
                                    .color(t.accent_text)
                                    .strong(),
                            );
                            ui.add_space(3.0);
                            egui::ScrollArea::vertical()
                                .id_salt("update_notes")
                                .max_height(190.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(readable_notes(&release.notes))
                                                .size(12.5)
                                                .color(t.text),
                                        )
                                        .wrap(),
                                    );
                                });
                            ui.add_space(8.0);
                        }
                        if let Some(reason) = release.install_block_reason() {
                            ui.label(RichText::new(reason).size(12.0).color(t.muted));
                        } else {
                            let size = release
                                .installer
                                .as_ref()
                                .map(|a| a.size)
                                .unwrap_or(0);
                            ui.label(
                                RichText::new(format!(
                                    "O aplicativo baixa o instalador oficial{}, confere a soma SHA-256 publicada no GitHub e abre o instalador. Seus diagramas abertos serão preservados.",
                                    if size > 0 {
                                        format!(" ({:.1} MB)", size as f64 / (1024.0 * 1024.0))
                                    } else {
                                        String::new()
                                    }
                                ))
                                .size(12.0)
                                .color(t.muted),
                            );
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if release.install_block_reason().is_some() {
                                if primary_button(ui, "Abrir no GitHub").clicked() {
                                    action = UpdateAction::OpenRelease(release.page_url.clone());
                                }
                                if soft_button(ui, "Depois").clicked() {
                                    action = UpdateAction::Close;
                                }
                            } else {
                                if primary_button(ui, "Baixar e instalar").clicked() {
                                    action = UpdateAction::Download;
                                }
                                if soft_button(ui, "Abrir no GitHub").clicked() {
                                    action = UpdateAction::OpenRelease(release.page_url.clone());
                                }
                                if soft_button(ui, "Depois").clicked() {
                                    action = UpdateAction::Close;
                                }
                            }
                        });
                    }
                    Phase::Downloading {
                        release,
                        received,
                        total,
                    } => {
                        let total = (*total).max(installer_size(release));
                        ui.label(
                            RichText::new(format!(
                                "Baixando a versão {} pelo GitHub...",
                                release.version
                            ))
                            .size(14.0)
                            .color(t.text)
                            .strong(),
                        );
                        ui.add_space(8.0);
                        let fraction = if total > 0 {
                            (*received as f32 / total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .desired_width(ui.available_width())
                                .text(if total > 0 {
                                    format!(
                                        "{:.1} MB de {:.1} MB",
                                        *received as f64 / (1024.0 * 1024.0),
                                        total as f64 / (1024.0 * 1024.0)
                                    )
                                } else {
                                    format!(
                                        "{:.1} MB recebidos",
                                        *received as f64 / (1024.0 * 1024.0)
                                    )
                                }),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("O instalador só será aberto depois de conferir a soma SHA-256 publicada no GitHub. Você pode continuar usando o editor; se fechar esta janela, o aviso volta quando o download terminar.")
                                .size(12.0)
                                .color(t.muted),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if soft_button(ui, "Ocultar").clicked() {
                                action = UpdateAction::Close;
                            }
                        });
                    }
                    Phase::Ready { release, .. } => {
                        ui.label(
                            RichText::new(format!(
                                "A versão {} foi baixada e verificada.",
                                release.version
                            ))
                            .size(15.0)
                            .color(t.text)
                            .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Ao continuar, o GutoFlow Modeler será fechado, o instalador substituirá o programa e o GutoFlow abrirá de novo já atualizado. Seus projetos e preferências continuam guardados.")
                                .size(12.5)
                                .color(t.text),
                        );
                        ui.add_space(6.0);
                        if dirty_docs > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "Há {} diagrama(s) com alterações não salvas. Eles serão salvos antes de fechar; se você cancelar o diálogo de salvar, nada será instalado.",
                                    dirty_docs
                                ))
                                .size(12.0)
                                .color(t.accent_text),
                            );
                            ui.add_space(8.0);
                        }
                        ui.horizontal(|ui| {
                            let install_clicked = if dirty_docs > 0 {
                                primary_button(ui, "Salvar tudo e atualizar").clicked()
                            } else {
                                primary_button(ui, "Instalar e reiniciar").clicked()
                            };
                            if install_clicked {
                                action = if dirty_docs > 0 {
                                    UpdateAction::SaveAndInstall(
                                        installer_path(&self.phase),
                                        installer_sha256(&self.phase),
                                    )
                                } else {
                                    UpdateAction::Install(
                                        installer_path(&self.phase),
                                        installer_sha256(&self.phase),
                                    )
                                };
                            }
                            if soft_button(ui, "Depois").clicked() {
                                action = UpdateAction::Close;
                            }
                        });
                    }
                    Phase::Error { message, release } => {
                        ui.label(
                            RichText::new("Não foi possível concluir a atualização")
                                .size(14.5)
                                .color(t.text)
                                .strong(),
                        );
                        ui.add_space(5.0);
                        ui.label(RichText::new(message).size(12.5).color(t.text));
                        if let Some(release) = release {
                            ui.add_space(5.0);
                            ui.label(
                                RichText::new(format!(
                                    "A versão {} continua disponível na página do GitHub Releases.",
                                    release.version
                                ))
                                .size(12.0)
                                .color(t.muted),
                            );
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if let Some(release) = release {
                                if primary_button(ui, "Tentar baixar novamente").clicked() {
                                    action = UpdateAction::Download;
                                }
                                if soft_button(ui, "Abrir no GitHub").clicked() {
                                    action = UpdateAction::OpenRelease(release.page_url.clone());
                                }
                            } else if primary_button(ui, "Tentar novamente").clicked() {
                                action = UpdateAction::Check;
                            }
                            if soft_button(ui, "Fechar").clicked() {
                                action = UpdateAction::Close;
                            }
                        });
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(4.0);
                let mut auto = self.auto_check;
                if ui
                    .checkbox(
                        &mut auto,
                        RichText::new("Verificar atualizações automaticamente")
                            .size(12.0)
                            .color(t.muted),
                    )
                    .changed()
                {
                    self.auto_check = auto;
                    action = UpdateAction::PreferencesChanged;
                }
                ui.label(
                    RichText::new(format!(
                        "A verificação consulta apenas o GitHub Releases (ao abrir e a cada {} minutos enquanto o aplicativo estiver aberto) e não envia seus diagramas nem dados pessoais.",
                        CHECK_INTERVAL_SECONDS / 60
                    ))
                        .size(11.5)
                        .color(t.muted),
                );
            });
        if !window_open && !close_clicked {
            close_clicked = true;
        }
        if matches!(action, UpdateAction::None) && close_clicked {
            return UpdateAction::Close;
        }
        action
    }
}

fn installer_size(release: &ReleaseInfo) -> u64 {
    release.installer.as_ref().map(|a| a.size).unwrap_or(0)
}

fn installer_path(phase: &Phase) -> PathBuf {
    match phase {
        Phase::Ready { installer, .. } => installer.clone(),
        _ => PathBuf::new(),
    }
}

fn installer_sha256(phase: &Phase) -> String {
    match phase {
        Phase::Ready { sha256, .. } => sha256.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str, with_installer: bool) -> String {
        let version = parse_version(tag).unwrap();
        let assets = if with_installer {
            format!(
                r##", "assets": [
                    {{ "name": "SHA256SUMS.txt", "browser_download_url": "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/{tag}/SHA256SUMS.txt", "size": 90 }},
                    {{ "name": "GutoFlow-Modeler-Setup-{version}.exe", "browser_download_url": "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/{tag}/GutoFlow-Modeler-Setup-{version}.exe", "size": 123456 }}
                ]"##
            )
        } else {
            String::new()
        };
        format!(
            r###"{{
                "tag_name": "{tag}",
                "name": "GutoFlow Modeler {version}",
                "body": "## Novidades\r\n\r\n- **Instalador** com atualização.\r\n",
                "html_url": "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/{tag}",
                "published_at": "2026-12-22T12:00:00Z",
                "draft": false,
                "prerelease": false
                {assets}
            }}"###
        )
    }

    #[test]
    fn version_parser_accepts_v_tags_and_compares_numerically() {
        assert_eq!(
            parse_version("v0.10.2"),
            Some(Version {
                major: 0,
                minor: 10,
                patch: 2
            })
        );
        assert_eq!(parse_version("1.2.3"), parse_version("V1.2.3"));
        assert!(parse_version("v0.3").is_none());
        assert!(parse_version("v0.3.0-beta.1").is_none());
        assert!(parse_version("release").is_none());
        assert!(parse_version("v0.9.9") < parse_version("v0.10.0"));
        assert_eq!(current_version().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn release_payload_selects_the_installer_and_checksums() {
        let release = release_from_json(&fixture("v0.4.0", true)).unwrap();
        assert_eq!(release.version.to_string(), "0.4.0");
        assert_eq!(
            release.installer.as_ref().unwrap().name,
            "GutoFlow-Modeler-Setup-0.4.0.exe"
        );
        assert_eq!(release.checksums.as_ref().unwrap().name, CHECKSUMS_NAME);
        assert!(release.notes.contains("**Instalador**"));
        assert!(release.install_block_reason().is_none() || !cfg!(target_os = "windows"));
    }

    #[test]
    fn release_payload_rejects_wrong_repository_prerelease_and_unsafe_assets() {
        let wrong_url = fixture("v0.4.0", true).replace(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/v0.4.0",
            "https://example.com/releases/tag/v0.4.0",
        );
        assert!(release_from_json(&wrong_url).is_err());

        let prerelease =
            fixture("v0.4.0", true).replace("\"prerelease\": false", "\"prerelease\": true");
        assert!(release_from_json(&prerelease).is_err());

        let foreign_asset = fixture("v0.4.0", true).replace(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/v0.4.0/GutoFlow-Modeler-Setup-0.4.0.exe",
            "https://evil.example/GutoFlow-Modeler-Setup-0.4.0.exe",
        );
        let release = release_from_json(&foreign_asset).unwrap();
        assert!(release.installer.is_none());
        assert!(release.install_block_reason().is_some());
    }

    #[test]
    fn release_without_installer_stays_usable_through_the_github_page() {
        let release = release_from_json(&fixture("v0.4.0", false)).unwrap();
        assert!(release.installer.is_none());
        assert!(release.checksums.is_none());
        assert!(release.page_url.ends_with("/tag/v0.4.0"));
    }

    #[test]
    fn checksum_file_parses_gnu_format_and_matches_names() {
        let file = "GutoFlow-Modeler-Setup-0.4.0.exe";
        let hash = "a".repeat(64);
        let text = format!(
            "\u{feff}{}  {file}\r\n{}  SHA256SUMS.txt\r\n",
            hash.to_uppercase(),
            "b".repeat(64)
        );
        assert_eq!(
            expected_checksum(&text, file).as_deref(),
            Some(hash.as_str())
        );
        assert_eq!(
            expected_checksum(&text, "GUTOFLOW-MODELER-SETUP-0.4.0.EXE").as_deref(),
            Some(hash.as_str())
        );
        assert!(expected_checksum(&text, "other.exe").is_none());
        assert!(expected_checksum("not a checksum  file.exe", file).is_none());
        assert!(!checksum_matches(&hash, &"c".repeat(64)));
        assert!(checksum_matches(&hash, &"a".repeat(64)));
    }

    #[test]
    fn sha256_matches_known_test_vectors_and_streaming_input() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million = vec![b'a'; 1_000_000];
        let expected = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";
        assert_eq!(sha256_hex(&million), expected);
        let mut streamed = Sha256::new();
        for chunk in million.chunks(997) {
            streamed.update(chunk);
        }
        assert_eq!(streamed.finalize_hex(), expected);
    }

    #[test]
    fn notes_are_made_readable_as_plain_text() {
        let notes =
            readable_notes("## Novidades\r\n\r\n- **Instalador** com `update`.\r\n* Outro item");
        assert!(notes.contains("Novidades"));
        assert!(notes.contains("• Instalador com update."));
        assert!(notes.contains("• Outro item"));
        assert!(!notes.contains("**"));
        assert!(!notes.contains('`'));
    }

    #[test]
    fn auto_check_opens_only_when_a_newer_release_exists() {
        let checked = |tag: &str| {
            Msg::Checked(Ok(Box::new(
                release_from_json(&fixture(tag, true)).unwrap(),
            )))
        };
        let mut updater = Updater::new(true, 0);
        updater.phase = Phase::Checking { manual: false };
        let changed = updater.apply(checked("v99.0.0"));
        assert!(changed);
        assert!(updater.open);
        assert!(matches!(updater.phase, Phase::Available(_)));

        let mut updater = Updater::new(true, 0);
        updater.phase = Phase::Checking { manual: false };
        updater.apply(checked("v0.0.1"));
        assert!(!updater.open);
        assert!(matches!(updater.phase, Phase::Idle));

        updater.phase = Phase::Checking { manual: true };
        updater.apply(checked("v0.0.1"));
        assert!(updater.open);
        assert!(matches!(updater.phase, Phase::UpToDate { .. }));

        let mut updater = Updater::new(true, 0);
        updater.phase = Phase::Checking { manual: false };
        updater.apply(Msg::Checked(Err("sem rede".into())));
        assert!(!updater.open);
        assert!(matches!(updater.phase, Phase::Idle));

        updater.phase = Phase::Checking { manual: true };
        updater.apply(Msg::Checked(Err("sem rede".into())));
        assert!(updater.open);
        assert!(matches!(updater.phase, Phase::Error { release: None, .. }));
        assert!(
            !updater.has_cached_result(),
            "Tentar novamente must run a fresh check instead of reopening the cached error"
        );
    }

    #[test]
    fn automatic_check_runs_on_every_app_session_and_repeats_while_open() {
        let now = 1_800_000_000;
        let mut updater = Updater::new(true, now - 60);
        assert!(
            updater.auto_check_due(now),
            "reopening the app must check even if the previous session checked less than 24 hours ago"
        );

        updater.auto_attempted = true;
        updater.last_auto_attempt = now;
        updater.last_check = now - 60;
        assert!(!updater.auto_check_due(now));
        assert!(!updater.auto_check_due(now + CHECK_INTERVAL_SECONDS - 1));
        assert!(updater.auto_check_due(now + CHECK_INTERVAL_SECONDS));

        updater.last_check = now + CHECK_INTERVAL_SECONDS - 1;
        assert!(!updater.auto_check_due(now + CHECK_INTERVAL_SECONDS));
        assert!(updater.auto_check_due(now + 2 * CHECK_INTERVAL_SECONDS - 1));

        let restarted = Updater::new(true, now);
        assert!(restarted.auto_check_due(now));
    }

    #[test]
    fn automatic_check_is_skipped_while_window_is_open_or_update_is_known() {
        let now = 1_800_000_000;
        let release = || Box::new(release_from_json(&fixture("v99.0.0", true)).unwrap());
        let mut updater = Updater::new(true, 0);

        updater.open = true;
        assert!(!updater.auto_check_due(now));
        updater.open = false;

        updater.phase = Phase::Checking { manual: true };
        assert!(!updater.auto_check_due(now));

        updater.phase = Phase::Available(release());
        assert!(!updater.auto_check_due(now));

        updater.phase = Phase::Ready {
            release: release(),
            installer: std::env::temp_dir().join("GutoFlow-Modeler-Setup-99.0.0.exe"),
            sha256: "a".repeat(64),
        };
        assert!(!updater.auto_check_due(now));

        updater.phase = Phase::Error {
            message: "Sem conexão com o GitHub.".into(),
            release: None,
        };
        assert!(!updater.auto_check_due(now));

        updater.phase = Phase::UpToDate {
            current: current_version(),
            latest: current_version(),
        };
        assert!(updater.auto_check_due(now));
    }

    #[test]
    fn automatic_check_is_disabled_by_preference_or_batch_mode() {
        let ctx = egui::Context::default();

        let mut disabled = Updater::new(false, 0);
        disabled.auto_tick(&ctx, true);
        assert!(matches!(disabled.phase, Phase::Idle));

        let mut batch = Updater::new(true, 0);
        batch.auto_tick(&ctx, false);
        assert!(matches!(batch.phase, Phase::Idle));
    }

    #[test]
    fn idle_updater_requests_a_repaint_for_the_next_periodic_check() {
        let ctx = egui::Context::default();
        let now = Utc::now().timestamp();
        let mut updater = Updater::new(true, now);
        updater.auto_attempted = true;
        updater.last_auto_attempt = now;
        updater.last_check = now;

        updater.auto_tick(&ctx, true);
        assert!(matches!(updater.phase, Phase::Idle));
        assert!(ctx.has_requested_repaint());
    }

    #[test]
    fn download_progress_and_completion_drive_the_window() {
        let release = release_from_json(&fixture("v99.0.0", true)).unwrap();
        let mut updater = Updater::new(true, 0);
        updater.phase = Phase::Downloading {
            release: Box::new(release),
            received: 0,
            total: 100,
        };
        updater.open = false;
        updater.apply(Msg::Progress {
            received: 40,
            total: 100,
        });
        assert!(matches!(
            updater.phase,
            Phase::Downloading { received: 40, .. }
        ));
        assert!(!updater.open);

        updater.apply(Msg::Downloaded(Err("falhou".into())));
        assert!(updater.open);
        assert!(matches!(
            updater.phase,
            Phase::Error {
                release: Some(_),
                ..
            }
        ));

        let path = std::env::temp_dir().join("GutoFlow-Modeler-Setup-99.0.0.exe");
        updater.phase = Phase::Downloading {
            release: Box::new(release_from_json(&fixture("v99.0.0", true)).unwrap()),
            received: 0,
            total: 0,
        };
        updater.open = false;
        updater.apply(Msg::Downloaded(Ok((path.clone(), "a".repeat(64)))));
        assert!(updater.open);
        assert!(matches!(updater.phase, Phase::Ready { .. }));
        assert_eq!(installer_path(&updater.phase), path);
        assert_eq!(installer_sha256(&updater.phase), "a".repeat(64));

        updater.close();
        assert!(!updater.open);
        updater.close();
        assert!(matches!(updater.phase, Phase::Ready { .. }));
    }

    #[test]
    fn download_installer_rejects_path_like_asset_names_without_writing() {
        let mut release = ReleaseInfo {
            version: Version {
                major: 1,
                minor: 0,
                patch: 0,
            },
            tag: "v1.0.0".into(),
            title: "Teste".into(),
            notes: String::new(),
            page_url: format!("{RELEASES_PAGE}/tag/v1.0.0"),
            published_at: String::new(),
            installer: None,
            checksums: None,
        };
        let dir = std::env::temp_dir().join("gutoflow-modeler-tests-updater-download");
        let _ = fs::remove_dir_all(&dir);
        assert!(download_installer(&release, &dir, &mut |_, _| {}).is_err());
        assert!(!dir.exists());
        release.installer = Some(Asset {
            name: "..\\GutoFlow-Modeler-Setup-1.0.0.exe".into(),
            url: format!("{RELEASES_PAGE}/download/v1.0.0/x.exe"),
            size: 1,
        });
        assert!(download_installer(&release, &dir, &mut |_, _| {}).is_err());
        assert!(!dir.exists());
    }

    #[test]
    fn every_update_window_state_renders_and_waits_for_a_click() {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1500.0, 940.0),
            )),
            time: Some(1.0),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(1.0);
        let release = || Box::new(release_from_json(&fixture("v99.0.0", true)).unwrap());
        let phases = vec![
            (Phase::Idle, 0),
            (Phase::Checking { manual: true }, 0),
            (
                Phase::UpToDate {
                    current: current_version(),
                    latest: current_version(),
                },
                0,
            ),
            (Phase::Available(release()), 0),
            (
                Phase::Downloading {
                    release: release(),
                    received: 1_000_000,
                    total: 5_000_000,
                },
                0,
            ),
            (
                Phase::Ready {
                    release: release(),
                    installer: std::env::temp_dir().join("GutoFlow-Modeler-Setup-99.0.0.exe"),
                    sha256: "a".repeat(64),
                },
                0,
            ),
            (
                Phase::Ready {
                    release: release(),
                    installer: std::env::temp_dir().join("GutoFlow-Modeler-Setup-99.0.0.exe"),
                    sha256: "a".repeat(64),
                },
                2,
            ),
            (
                Phase::Error {
                    message: "Sem conexão com o GitHub.".into(),
                    release: None,
                },
                0,
            ),
            (
                Phase::Error {
                    message: "O download falhou.".into(),
                    release: Some(release()),
                },
                0,
            ),
        ];
        for (index, (phase, dirty)) in phases.into_iter().enumerate() {
            let ctx = egui::Context::default();
            crate::ui::apply_style(&ctx, crate::ui::Theme::Dark);
            // Let egui settle the viewport and fonts like the first frames of the real app.
            let _ = ctx.run(input.clone(), |_| {});
            let mut updater = Updater::new(true, 0);
            updater.open = true;
            updater.phase = phase;
            input.time = Some(1.0 + index as f64 / 60.0);
            let _ = ctx.run(input.clone(), |ctx| {
                assert_eq!(updater.ui(ctx, dirty), UpdateAction::None);
            });
            assert!(
                updater.open,
                "a window stays open until an action is chosen"
            );
        }
    }

    #[test]
    fn update_window_survives_the_download_transitions() {
        let ctx = egui::Context::default();
        crate::ui::apply_style(&ctx, crate::ui::Theme::Dark);
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1500.0, 940.0),
            )),
            time: Some(1.0),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(1.0);
        let _ = ctx.run(input.clone(), |_| {});
        let release = || Box::new(release_from_json(&fixture("v99.0.0", true)).unwrap());
        let mut updater = Updater::new(true, 0);
        updater.open = true;
        let mut frame = 0;
        let mut render = |ctx: &egui::Context, updater: &mut Updater| {
            frame += 1;
            input.time = Some(1.0 + frame as f64 / 60.0);
            let _ = ctx.run(input.clone(), |ctx| {
                let _ = updater.ui(ctx, 0);
            });
        };
        updater.phase = Phase::Available(release());
        for _ in 0..3 {
            render(&ctx, &mut updater);
        }
        updater.phase = Phase::Downloading {
            release: release(),
            received: 1_000_000,
            total: 5_000_000,
        };
        for _ in 0..3 {
            render(&ctx, &mut updater);
        }
        updater.phase = Phase::Ready {
            release: release(),
            installer: std::env::temp_dir().join("GutoFlow-Modeler-Setup-99.0.0.exe"),
            sha256: "a".repeat(64),
        };
        for _ in 0..3 {
            render(&ctx, &mut updater);
        }
    }

    #[test]
    fn release_urls_names_and_checksums_fail_closed() {
        assert!(official_release_url(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/v1.0.0"
        ));
        assert!(!official_release_url(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/../x"
        ));
        assert!(!official_release_url(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/v1.0.0?x=1"
        ));
        assert!(official_download_url(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/v1.0.0/GutoFlow-Modeler-Setup-1.0.0.exe"
        ));
        assert!(!official_download_url(
            "https://github.com/ItsGlutos/gutoflow-modeler/releases/download/../../x"
        ));
        assert!(safe_file_name("GutoFlow-Modeler-Setup-1.0.0.exe").is_some());
        assert!(safe_file_name("..\\GutoFlow-Modeler-Setup-1.0.0.exe").is_none());
        assert!(safe_file_name("sub/GutoFlow-Modeler-Setup-1.0.0.exe").is_none());
        assert!(safe_file_name("CON.exe").is_none());
        assert!(safe_file_name("arquivo.exe.").is_none());

        let wrong_version = fixture("v0.4.0", true).replace(
            "GutoFlow-Modeler-Setup-0.4.0.exe",
            "GutoFlow-Modeler-Setup-0.3.0.exe",
        );
        let release = release_from_json(&wrong_version).unwrap();
        assert!(
            release.installer.is_none(),
            "a different installer version must not be substituted"
        );

        let hash = "a".repeat(64);
        let duplicate = format!("{hash}  x.exe\n{hash}  x.exe\n");
        assert!(expected_checksum(&duplicate, "x.exe").is_none());
    }

    #[test]
    fn installer_hash_is_checked_again_before_launch() {
        let dir = std::env::temp_dir().join(format!(
            "gutoflow-modeler-tests-verify-installer-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("GutoFlow-Modeler-Setup-9.9.9.exe");
        fs::write(&path, b"dummy installer bytes").unwrap();
        let good = sha256_hex(b"dummy installer bytes");
        verify_installer(&path, &good).unwrap();
        assert!(verify_installer(&path, &"0".repeat(64)).is_err());
        fs::write(&path, b"tampered bytes").unwrap();
        assert!(verify_installer(&path, &good).is_err());
        assert!(verify_installer(&dir.join("sumiu.exe"), &good).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn downloads_use_unique_directories_inside_temp() {
        let base = std::env::temp_dir().join(format!(
            "gutoflow-modeler-tests-download-runs-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let first = prepare_download_dir(&base).unwrap();
        let second = prepare_download_dir(&base).unwrap();
        assert_ne!(first, second);
        let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
        assert!(fs::canonicalize(&first).unwrap().starts_with(&temp));
        assert!(fs::symlink_metadata(&first).unwrap().is_dir());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn download_rejects_path_like_or_wrong_version_names_before_network() {
        let base_release = ReleaseInfo {
            version: Version {
                major: 1,
                minor: 0,
                patch: 0,
            },
            tag: "v1.0.0".into(),
            title: "Teste".into(),
            notes: String::new(),
            page_url: format!("{RELEASES_PAGE}/tag/v1.0.0"),
            published_at: String::new(),
            installer: None,
            checksums: Some(Asset {
                name: CHECKSUMS_NAME.into(),
                url: format!("{RELEASES_PAGE}/download/v1.0.0/{CHECKSUMS_NAME}"),
                size: 90,
            }),
        };
        let valid_url = format!("{RELEASES_PAGE}/download/v1.0.0/GutoFlow-Modeler-Setup-1.0.0.exe");
        let mut path_like = base_release.clone();
        path_like.installer = Some(Asset {
            name: "..\\GutoFlow-Modeler-Setup-1.0.0.exe".into(),
            url: valid_url.clone(),
            size: 1,
        });
        let dir = std::env::temp_dir().join("gutoflow-modeler-tests-updater-path-like");
        let _ = fs::remove_dir_all(&dir);
        assert!(download_installer(&path_like, &dir, &mut |_, _| {}).is_err());
        assert!(!dir.exists());

        let mut wrong_version = base_release;
        wrong_version.installer = Some(Asset {
            name: "GutoFlow-Modeler-Setup-0.9.0.exe".into(),
            url: format!("{RELEASES_PAGE}/download/v1.0.0/GutoFlow-Modeler-Setup-0.9.0.exe"),
            size: 1,
        });
        assert!(download_installer(&wrong_version, &dir, &mut |_, _| {}).is_err());
        assert!(!dir.exists());
    }
}
