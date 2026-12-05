use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::credential::is_credential_rejection_code;
use crate::protocol_strategy::is_musicu_rate_limited_code;
use crate::qq_web_crypto::{decode_ag1_response, encode_ag1_request, zzc_sign};
use crate::{Credential, HttpRequest, HttpTransport, LoginType, QqMusicClient};

const MUSICU_URL: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const MUSICS_URL: &str = "https://u6.y.qq.com/cgi-bin/musics.fcg";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const SIGNED_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LIKED_SONGS_DIRECTORY_ID: u64 = 201;
const WRITE_REJECTED_CODE_80105: i64 = 80_105;

/// Write-only browser-compatible User-Agent scoped exclusively to QQ Liked
/// Songs (`dirId = 201`) compatibility profiles C1–C3. Never applied globally
/// to `QqProtocolProfile::Web` or other QQ Music endpoints.
const FAVORITE_WRITE_BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
     AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// Controlled write-only compatibility profiles for QQ Liked Songs
/// (`dirId = 201`) `AddSonglist` / `DelSonglist`.
///
/// Production uses one fixed profile (`PRODUCTION_ACTIVE`) and never rotates
/// profiles automatically after a failure. Matrix variants exist so controlled
/// live compatibility validation changes one factor at a time with direct
/// readback after every attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqTrackLikeWriteProfile {
    /// C0: Current Fura signed Web (`u6.y.qq.com/cgi-bin/musics.fcg`,
    /// `encoding=ag-1`, `sign=zzc`, `ct=24`, `cv=4747474`, `platform=yqq.json`,
    /// default Fura User-Agent, minimal reconstructed cookies).
    WebSignedBaseline,
    /// C1: Write-only browser User-Agent over C0 (identical payload and
    /// cookies).
    WebSignedBrowser,
    /// C2: C1 plus independently evidenced Web payload fields (`tid: 0`,
    /// `bFmtUtf8: true`).
    WebSignedNormalized,
    /// C3: C1 plus Provider-owned `euin` cookie when already present in the
    /// credential (never fabricated).
    WebSignedExtendedCookie,
    /// C4: Independently evidenced modern `ct=11` / `cv=13020508` write
    /// profile (`musicu.fcg`, `tid: 0`, `bFmtUtf8: true`). Never selected
    /// automatically as a fallback.
    AppModernWrite,
}

impl QqTrackLikeWriteProfile {
    /// The single frozen profile used by production `set_track_liked`.
    pub const PRODUCTION_ACTIVE: Self = Self::WebSignedBaseline;

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::WebSignedBaseline => "web_signed_baseline_c0",
            Self::WebSignedBrowser => "web_signed_browser_c1",
            Self::WebSignedNormalized => "web_signed_normalized_c2",
            Self::WebSignedExtendedCookie => "web_signed_extended_cookie_c3",
            Self::AppModernWrite => "app_modern_write_c4",
        }
    }

    #[must_use]
    pub const fn ua_profile_name(self) -> &'static str {
        match self {
            Self::WebSignedBaseline | Self::AppModernWrite => "fura_default",
            Self::WebSignedBrowser | Self::WebSignedNormalized | Self::WebSignedExtendedCookie => {
                "write_only_chrome_desktop"
            }
        }
    }

    #[must_use]
    pub const fn uses_ag1(self) -> bool {
        !matches!(self, Self::AppModernWrite)
    }

    #[must_use]
    pub const fn uses_browser_ua(self) -> bool {
        matches!(
            self,
            Self::WebSignedBrowser | Self::WebSignedNormalized | Self::WebSignedExtendedCookie
        )
    }

    #[must_use]
    pub const fn includes_tid_and_utf8(self) -> bool {
        matches!(self, Self::WebSignedNormalized | Self::AppModernWrite)
    }

    #[must_use]
    pub const fn uses_extended_cookie(self) -> bool {
        matches!(self, Self::WebSignedExtendedCookie)
    }

    #[must_use]
    pub fn from_env_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "c0" | "web_signed_baseline_c0" => Some(Self::WebSignedBaseline),
            "c1" | "web_signed_browser_c1" => Some(Self::WebSignedBrowser),
            "c2" | "web_signed_normalized_c2" => Some(Self::WebSignedNormalized),
            "c3" | "web_signed_extended_cookie_c3" => Some(Self::WebSignedExtendedCookie),
            "c4" | "app_modern_write_c4" => Some(Self::AppModernWrite),
            _ => None,
        }
    }
}

/// Explicit source of QQ Web CSRF tokens (`g_tk` and `g_tk_new_20200303`).
///
/// Fura's native QR and desktop quick-login flows obtain a `musicu` JSON
/// credential (`music_key`) rather than a full `y.qq.com` browser cookie jar
/// (`skey`/`p_skey`), so both tokens derive deterministically from `music_key`
/// without guessing across uncaptured cookie keys.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqGtkSource {
    MusicKey,
}

impl QqGtkSource {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::MusicKey => "music_key",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QqWebCsrfTokens {
    pub g_tk: u32,
    pub g_tk_new: u32,
    pub source: QqGtkSource,
}

impl QqWebCsrfTokens {
    #[must_use]
    pub fn from_credential(credential: &Credential) -> Self {
        let token = g_tk(credential.music_key());
        Self {
            g_tk: token,
            g_tk_new: token,
            source: QqGtkSource::MusicKey,
        }
    }
}

/// Secret-free diagnostic record for one favorite write attempt, including
/// `80105` classification fields required for compatibility triage.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QqTrackLikeWriteDiagnostic {
    pub profile_id: &'static str,
    pub login_family: &'static str,
    pub http_status_bucket: &'static str,
    pub global_code: Option<i64>,
    pub module_code: Option<i64>,
    pub data_code: Option<i64>,
    pub data_subcode: Option<i64>,
    pub ret_code: Option<i64>,
    pub is_80105: bool,
    pub uses_browser_ua: bool,
    pub uses_ag1: bool,
    pub includes_tid_and_utf8: bool,
    pub uses_extended_cookie: bool,
    pub gtk_source: &'static str,
}

/// Secret-free snapshot of a serialized favorite write request's structure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QqTrackLikeRequestShape {
    pub profile_id: &'static str,
    pub endpoint: &'static str,
    pub query_keys: Vec<&'static str>,
    pub header_names: Vec<String>,
    pub content_type: &'static str,
    pub origin: &'static str,
    pub referer: &'static str,
    pub ua_profile_name: &'static str,
    pub comm_field_names: Vec<String>,
    pub rpc_key: &'static str,
    pub module: &'static str,
    pub method: &'static str,
    pub dir_id: u64,
    pub tid: Option<u64>,
    pub b_fmt_utf8: Option<bool>,
    pub v_song_info_len: usize,
    pub v_song_info_keys: Vec<&'static str>,
    pub ag1_enabled: bool,
    pub follow_redirects: bool,
    pub write_retry_enabled: bool,
    pub gtk_source: Option<&'static str>,
    pub cookie_names: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicPlaylistTrackState {
    Present,
    Absent,
}

impl QqMusicPlaylistTrackState {
    const fn method(self) -> &'static str {
        match self {
            Self::Present => "AddSonglist",
            Self::Absent => "DelSonglist",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicTrackLikeState {
    Liked,
    NotLiked,
}

impl From<QqMusicTrackLikeState> for QqMusicPlaylistTrackState {
    fn from(value: QqMusicTrackLikeState) -> Self {
        match value {
            QqMusicTrackLikeState::Liked => Self::Present,
            QqMusicTrackLikeState::NotLiked => Self::Absent,
        }
    }
}

#[derive(PartialEq)]
pub enum QqMusicPlaylistTrackError<E> {
    InvalidDirectoryId,
    InvalidSongId,
    Serialize,
    Transport(E),
    HttpStatus(u16),
    RateLimited,
    InvalidJson,
    MissingGlobalCode,
    MissingResult,
    MissingResultCode,
    Rejected {
        code: i64,
    },
    Upstream {
        global_code: i64,
        result_code: Option<i64>,
    },
    MissingData,
    MissingMutationCode,
    MutationRejected {
        code: i64,
    },
}

pub type QqMusicTrackLikeError<E> = QqMusicPlaylistTrackError<E>;

impl<E> QqMusicPlaylistTrackError<E> {
    #[must_use]
    pub const fn is_80105(&self) -> bool {
        matches!(
            self,
            Self::Upstream {
                global_code: WRITE_REJECTED_CODE_80105,
                ..
            } | Self::Upstream {
                result_code: Some(WRITE_REJECTED_CODE_80105),
                ..
            } | Self::MutationRejected {
                code: WRITE_REJECTED_CODE_80105,
            }
        )
    }
}

impl<E> fmt::Debug for QqMusicPlaylistTrackError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDirectoryId => formatter.write_str("InvalidDirectoryId"),
            Self::InvalidSongId => formatter.write_str("InvalidSongId"),
            Self::Serialize => formatter.write_str("Serialize"),
            Self::Transport(_) => formatter.write_str("Transport([REDACTED])"),
            Self::HttpStatus(status) => formatter.debug_tuple("HttpStatus").field(status).finish(),
            Self::RateLimited => formatter.write_str("RateLimited"),
            Self::InvalidJson => formatter.write_str("InvalidJson([REDACTED])"),
            Self::MissingGlobalCode => formatter.write_str("MissingGlobalCode"),
            Self::MissingResult => formatter.write_str("MissingResult"),
            Self::MissingResultCode => formatter.write_str("MissingResultCode"),
            Self::Rejected { code } => formatter
                .debug_struct("Rejected")
                .field("code", code)
                .finish(),
            Self::Upstream {
                global_code,
                result_code,
            } => formatter
                .debug_struct("Upstream")
                .field("global_code", global_code)
                .field("result_code", result_code)
                .finish(),
            Self::MissingData => formatter.write_str("MissingData"),
            Self::MissingMutationCode => formatter.write_str("MissingMutationCode"),
            Self::MutationRejected { code } => formatter
                .debug_struct("MutationRejected")
                .field("code", code)
                .finish(),
        }
    }
}

impl<E> fmt::Display for QqMusicPlaylistTrackError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDirectoryId => formatter.write_str("playlist directory ID is invalid"),
            Self::InvalidSongId => formatter.write_str("playlist Track song ID is invalid"),
            Self::Serialize => formatter.write_str("could not serialize playlist Track request"),
            Self::Transport(_) => formatter.write_str("QQ Music playlist Track request failed"),
            Self::HttpStatus(status) => {
                write!(formatter, "playlist Track request returned HTTP {status}")
            }
            Self::RateLimited => {
                formatter.write_str("QQ Music rate-limited playlist Track mutation")
            }
            Self::InvalidJson => formatter.write_str("playlist Track response was not valid JSON"),
            Self::MissingGlobalCode => {
                formatter.write_str("playlist Track response has no global code")
            }
            Self::MissingResult => formatter.write_str("playlist Track result is missing"),
            Self::MissingResultCode => formatter.write_str("playlist Track result has no code"),
            Self::Rejected { code } => {
                write!(
                    formatter,
                    "QQ Music rejected the credential with code {code}"
                )
            }
            Self::Upstream {
                global_code,
                result_code,
            } => write!(
                formatter,
                "playlist Track request failed with global code {global_code} and result code {result_code:?}"
            ),
            Self::MissingData => formatter.write_str("playlist Track result data is missing"),
            Self::MissingMutationCode => {
                formatter.write_str("playlist Track mutation result has no code")
            }
            Self::MutationRejected { code } => {
                write!(
                    formatter,
                    "playlist Track mutation was rejected with code {code}"
                )
            }
        }
    }
}

impl<E> std::error::Error for QqMusicPlaylistTrackError<E>
where
    E: std::error::Error + 'static,
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            _ => None,
        }
    }
}

impl<T> QqMusicClient<T>
where
    T: HttpTransport,
{
    /// Requests one exact desired membership state in the built-in liked-song
    /// collection (`dirId = 201`) using the frozen active compatibility
    /// profile. Never retries or rotates profiles automatically.
    ///
    /// # Errors
    ///
    /// Keeps credential rejection, rate limiting, service rejection, transport
    /// uncertainty, and malformed responses distinct without retaining account
    /// or Track content in diagnostics.
    pub async fn set_track_liked(
        &self,
        credential: &Credential,
        song_id: u64,
        song_type: u32,
        state: QqMusicTrackLikeState,
    ) -> Result<(), QqMusicTrackLikeError<T::Error>> {
        self.set_track_liked_with_profile(
            credential,
            song_id,
            song_type,
            state,
            QqTrackLikeWriteProfile::PRODUCTION_ACTIVE,
        )
        .await
    }

    /// Sends one exact liked-song write under the specified controlled
    /// compatibility profile. Never retries or falls back to another profile.
    ///
    /// # Errors
    ///
    /// Returns the exact typed failure for that single write attempt.
    pub async fn set_track_liked_with_profile(
        &self,
        credential: &Credential,
        song_id: u64,
        song_type: u32,
        state: QqMusicTrackLikeState,
        profile: QqTrackLikeWriteProfile,
    ) -> Result<(), QqMusicTrackLikeError<T::Error>> {
        self.set_track_liked_with_profile_detailed(credential, song_id, song_type, state, profile)
            .await
            .0
    }

    /// Sends one exact liked-song write under the specified controlled
    /// compatibility profile and returns both the typed outcome and a
    /// secret-free diagnostic record.
    pub async fn set_track_liked_with_profile_detailed(
        &self,
        credential: &Credential,
        song_id: u64,
        song_type: u32,
        state: QqMusicTrackLikeState,
        profile: QqTrackLikeWriteProfile,
    ) -> (
        Result<(), QqMusicTrackLikeError<T::Error>>,
        QqTrackLikeWriteDiagnostic,
    ) {
        let mut diagnostic = QqTrackLikeWriteDiagnostic {
            profile_id: profile.id(),
            login_family: login_family_label(credential.login_type()),
            http_status_bucket: "not_sent",
            global_code: None,
            module_code: None,
            data_code: None,
            data_subcode: None,
            ret_code: None,
            is_80105: false,
            uses_browser_ua: profile.uses_browser_ua(),
            uses_ag1: profile.uses_ag1(),
            includes_tid_and_utf8: profile.includes_tid_and_utf8(),
            uses_extended_cookie: profile.uses_extended_cookie(),
            gtk_source: if profile.uses_ag1() {
                QqGtkSource::MusicKey.label()
            } else {
                "none"
            },
        };
        if song_id == 0 {
            return (Err(QqMusicTrackLikeError::InvalidSongId), diagnostic);
        }
        let timestamp = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => duration.as_millis().to_string(),
            Err(_) => return (Err(QqMusicTrackLikeError::Serialize), diagnostic),
        };
        let request = match build_track_like_http_request(
            credential,
            song_id,
            song_type,
            state.into(),
            profile,
            &timestamp,
        ) {
            Ok(request) => request,
            Err(error) => return (Err(error), diagnostic),
        };
        let response = match self.transport().execute(request).await {
            Ok(response) => response,
            Err(error) => {
                diagnostic.http_status_bucket = "transport";
                return (Err(QqMusicTrackLikeError::Transport(error)), diagnostic);
            }
        };
        diagnostic.http_status_bucket = http_status_bucket(response.status());
        if response.status() == 429 {
            return (Err(QqMusicTrackLikeError::RateLimited), diagnostic);
        }
        if !(200..300).contains(&response.status()) {
            return (
                Err(QqMusicTrackLikeError::HttpStatus(response.status())),
                diagnostic,
            );
        }
        let envelope = if profile.uses_ag1() {
            let decoded = decode_ag1_response(response.body());
            let Ok(signed) = serde_json::from_str::<SignedPlaylistTrackResponse>(&decoded) else {
                return (Err(QqMusicTrackLikeError::InvalidJson), diagnostic);
            };
            PlaylistTrackResponse {
                code: signed.code,
                result: signed.playlist,
            }
        } else {
            let Ok(plain) = serde_json::from_slice::<PlaylistTrackResponse>(response.body()) else {
                return (Err(QqMusicTrackLikeError::InvalidJson), diagnostic);
            };
            plain
        };
        diagnostic.global_code = envelope.code;
        diagnostic.module_code = envelope.result.as_ref().and_then(|result| result.code);
        if let Some(data) = envelope
            .result
            .as_ref()
            .and_then(|result| result.data.as_ref())
        {
            diagnostic.data_code = data.code;
            diagnostic.data_subcode = data.subcode;
            diagnostic.ret_code = data.mutation_code;
        }
        let outcome = map_response(envelope);
        diagnostic.is_80105 = outcome
            .as_ref()
            .err()
            .is_some_and(QqMusicPlaylistTrackError::is_80105);
        (outcome, diagnostic)
    }

    /// Requests one exact Track membership state in one playlist directory.
    /// The caller must obtain the nonzero directory ID from an owned playlist.
    /// Cancellation or transport failure cannot prove that the remote write did
    /// not happen.
    ///
    /// # Errors
    ///
    /// Rejects invalid IDs before transport and keeps credential rejection,
    /// rate limiting, service rejection, transport uncertainty, and malformed
    /// responses distinct without retaining account, playlist, or Track
    /// content in diagnostics.
    pub async fn set_playlist_track_membership(
        &self,
        credential: &Credential,
        directory_id: u64,
        song_id: u64,
        song_type: u32,
        state: QqMusicPlaylistTrackState,
    ) -> Result<(), QqMusicPlaylistTrackError<T::Error>> {
        if directory_id == 0 {
            return Err(QqMusicPlaylistTrackError::InvalidDirectoryId);
        }
        if song_id == 0 {
            return Err(QqMusicPlaylistTrackError::InvalidSongId);
        }
        let body = serde_json::to_vec(&PlaylistTrackRequest::new(
            credential,
            directory_id,
            song_id,
            song_type,
            state,
        ))
        .map_err(|_| QqMusicPlaylistTrackError::Serialize)?;
        let response = self
            .transport()
            .execute(
                HttpRequest::post(MUSICU_URL)
                    .header("Content-Type", "application/json")
                    .header("Origin", "https://y.qq.com")
                    .header("Referer", crate::profile::QqProtocolProfile::Web.referer())
                    .header("Cookie", credential.musicu_cookie_header())
                    .body(body)
                    .response_body_limit(MAX_RESPONSE_BYTES)
                    .timeout(REQUEST_TIMEOUT)
                    .follow_redirects(false),
            )
            .await
            .map_err(QqMusicPlaylistTrackError::Transport)?;
        if response.status() == 429 {
            return Err(QqMusicPlaylistTrackError::RateLimited);
        }
        if !(200..300).contains(&response.status()) {
            return Err(QqMusicPlaylistTrackError::HttpStatus(response.status()));
        }
        let envelope: PlaylistTrackResponse = serde_json::from_slice(response.body())
            .map_err(|_| QqMusicPlaylistTrackError::InvalidJson)?;
        map_response(envelope)
    }
}

/// Builds a secret-free structural snapshot of the serialized favorite write
/// HTTP request for deterministic compatibility verification.
///
/// # Errors
///
/// Rejects invalid zero `song_id` or serialization errors without exposing any
/// secret material.
pub fn inspect_track_like_request_shape(
    credential: &Credential,
    song_id: u64,
    song_type: u32,
    state: QqMusicTrackLikeState,
    profile: QqTrackLikeWriteProfile,
) -> Result<QqTrackLikeRequestShape, QqMusicTrackLikeError<std::convert::Infallible>> {
    if song_id == 0 {
        return Err(QqMusicTrackLikeError::InvalidSongId);
    }
    let write_state: QqMusicPlaylistTrackState = state.into();
    let payload_json =
        serialize_track_like_payload(credential, song_id, song_type, write_state, profile)?;
    let parsed: serde_json::Value =
        serde_json::from_str(&payload_json).map_err(|_| QqMusicTrackLikeError::Serialize)?;
    let request = build_track_like_http_request(
        credential,
        song_id,
        song_type,
        write_state,
        profile,
        "1700000000000",
    )?;
    let mut comm_field_names: Vec<String> = parsed["comm"]
        .as_object()
        .map_or_else(Vec::new, |map| map.keys().cloned().collect());
    comm_field_names.sort();
    let rpc_key = if profile.uses_ag1() {
        "playlist"
    } else {
        "req_0"
    };
    let header_names = request
        .headers()
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    let query_keys = if profile.uses_ag1() {
        vec!["_", "encoding", "sign"]
    } else {
        Vec::new()
    };
    Ok(QqTrackLikeRequestShape {
        profile_id: profile.id(),
        endpoint: if profile.uses_ag1() {
            MUSICS_URL
        } else {
            MUSICU_URL
        },
        query_keys,
        header_names,
        content_type: if profile.uses_ag1() {
            "text/plain"
        } else {
            "application/json"
        },
        origin: "https://y.qq.com",
        referer: crate::profile::QqProtocolProfile::Web.referer(),
        ua_profile_name: profile.ua_profile_name(),
        comm_field_names,
        rpc_key,
        module: "music.musicasset.PlaylistDetailWrite",
        method: write_state.method(),
        dir_id: LIKED_SONGS_DIRECTORY_ID,
        tid: profile.includes_tid_and_utf8().then_some(0),
        b_fmt_utf8: profile.includes_tid_and_utf8().then_some(true),
        v_song_info_len: 1,
        v_song_info_keys: vec!["songId", "songType"],
        ag1_enabled: profile.uses_ag1(),
        follow_redirects: request.redirects_are_followed(),
        write_retry_enabled: false,
        gtk_source: profile.uses_ag1().then_some(QqGtkSource::MusicKey.label()),
        cookie_names: credential.musicu_cookie_field_names(profile.uses_extended_cookie()),
    })
}

fn build_track_like_http_request<E>(
    credential: &Credential,
    song_id: u64,
    song_type: u32,
    state: QqMusicPlaylistTrackState,
    profile: QqTrackLikeWriteProfile,
    timestamp: &str,
) -> Result<HttpRequest, QqMusicTrackLikeError<E>> {
    let payload = serialize_track_like_payload(credential, song_id, song_type, state, profile)?;
    let cookie = if profile.uses_extended_cookie() {
        credential.musicu_extended_cookie_header()
    } else {
        credential.musicu_cookie_header()
    };
    let mut request = if profile.uses_ag1() {
        let sign = zzc_sign(&payload);
        let encrypted =
            encode_ag1_request(&payload).map_err(|_| QqMusicTrackLikeError::Serialize)?;
        HttpRequest::post(MUSICS_URL)
            .query("_", timestamp)
            .query("encoding", "ag-1")
            .query("sign", sign)
            .header("Content-Type", "text/plain")
            .header("Accept", "application/octet-stream")
            .header("Origin", "https://y.qq.com")
            .header("Referer", crate::profile::QqProtocolProfile::Web.referer())
            .header("Cookie", cookie)
            .body(encrypted.into_bytes())
            .response_body_limit(MAX_RESPONSE_BYTES)
            .timeout(SIGNED_REQUEST_TIMEOUT)
            .follow_redirects(false)
    } else {
        HttpRequest::post(MUSICU_URL)
            .header("Content-Type", "application/json")
            .header("Origin", "https://y.qq.com")
            .header("Referer", crate::profile::QqProtocolProfile::Web.referer())
            .header("Cookie", cookie)
            .body(payload.into_bytes())
            .response_body_limit(MAX_RESPONSE_BYTES)
            .timeout(SIGNED_REQUEST_TIMEOUT)
            .follow_redirects(false)
    };
    if profile.uses_browser_ua() {
        request = request.header("User-Agent", FAVORITE_WRITE_BROWSER_USER_AGENT);
    }
    Ok(request)
}

fn serialize_track_like_payload<E>(
    credential: &Credential,
    song_id: u64,
    song_type: u32,
    state: QqMusicPlaylistTrackState,
    profile: QqTrackLikeWriteProfile,
) -> Result<String, QqMusicTrackLikeError<E>> {
    match profile {
        QqTrackLikeWriteProfile::WebSignedBaseline
        | QqTrackLikeWriteProfile::WebSignedBrowser
        | QqTrackLikeWriteProfile::WebSignedExtendedCookie => serde_json::to_string(
            &SignedPlaylistTrackRequest::new(credential, song_id, song_type, state, false),
        ),
        QqTrackLikeWriteProfile::WebSignedNormalized => serde_json::to_string(
            &SignedPlaylistTrackRequest::new(credential, song_id, song_type, state, true),
        ),
        QqTrackLikeWriteProfile::AppModernWrite => serde_json::to_string(
            &AppModernPlaylistTrackRequest::new(credential, song_id, song_type, state),
        ),
    }
    .map_err(|_| QqMusicTrackLikeError::Serialize)
}

const fn login_family_label(login_type: LoginType) -> &'static str {
    if login_type.value() == LoginType::WECHAT.value() {
        "wechat"
    } else if login_type.value() == LoginType::QQ.value() {
        "qq"
    } else {
        "other"
    }
}

const fn http_status_bucket(status: u16) -> &'static str {
    match status {
        200..=299 => "2xx",
        300..=399 => "3xx",
        429 => "429",
        400..=499 => "4xx",
        500..=599 => "5xx",
        _ => "other",
    }
}

fn g_tk(key: &str) -> u32 {
    let mut hash = 5_381_i32;
    for byte in key.bytes() {
        hash = hash
            .wrapping_add(hash.wrapping_shl(5))
            .wrapping_add(i32::from(byte));
    }
    (hash & 0x7fff_ffff).unsigned_abs()
}

#[derive(Serialize)]
struct SignedPlaylistTrackRequest<'a> {
    comm: SignedPlaylistTrackComm<'a>,
    playlist: PlaylistTrackRpc,
}

impl<'a> SignedPlaylistTrackRequest<'a> {
    fn new(
        credential: &'a Credential,
        song_id: u64,
        song_type: u32,
        state: QqMusicPlaylistTrackState,
        include_tid_and_utf8: bool,
    ) -> Self {
        let tokens = QqWebCsrfTokens::from_credential(credential);
        Self {
            comm: SignedPlaylistTrackComm {
                client_version: crate::profile::WEB_LIBRARY_VERSION,
                client_type: crate::profile::WEB_PUBLIC_TYPE,
                format: "json",
                platform: crate::profile::WEB_JSON_PLATFORM,
                account_id: credential.music_id(),
                auth_key: credential.music_key(),
                g_tk: tokens.g_tk,
                g_tk_new: tokens.g_tk_new,
                in_charset: "utf-8",
                out_charset: "utf-8",
                notice: 0,
                need_new_code: 1,
            },
            playlist: PlaylistTrackRpc {
                module: "music.musicasset.PlaylistDetailWrite",
                method: state.method(),
                param: PlaylistTrackParam {
                    directory_id: LIKED_SONGS_DIRECTORY_ID,
                    tid: include_tid_and_utf8.then_some(0),
                    b_fmt_utf8: include_tid_and_utf8.then_some(true),
                    songs: [PlaylistTrackSong { song_id, song_type }],
                },
            },
        }
    }
}

#[derive(Serialize)]
struct SignedPlaylistTrackComm<'a> {
    #[serde(rename = "cv")]
    client_version: u32,
    #[serde(rename = "ct")]
    client_type: u32,
    format: &'static str,
    platform: &'static str,
    #[serde(rename = "uin")]
    account_id: &'a str,
    #[serde(rename = "authst")]
    auth_key: &'a str,
    g_tk: u32,
    #[serde(rename = "g_tk_new_20200303")]
    g_tk_new: u32,
    #[serde(rename = "inCharset")]
    in_charset: &'static str,
    #[serde(rename = "outCharset")]
    out_charset: &'static str,
    notice: u8,
    #[serde(rename = "needNewCode")]
    need_new_code: u8,
}

#[derive(Serialize)]
struct AppModernPlaylistTrackRequest<'a> {
    comm: AppModernPlaylistTrackComm<'a>,
    #[serde(rename = "req_0")]
    request: PlaylistTrackRpc,
}

impl<'a> AppModernPlaylistTrackRequest<'a> {
    fn new(
        credential: &'a Credential,
        song_id: u64,
        song_type: u32,
        state: QqMusicPlaylistTrackState,
    ) -> Self {
        Self {
            comm: AppModernPlaylistTrackComm {
                cv: crate::profile::WEB_MODERN_VERSION,
                version: crate::profile::WEB_MODERN_VERSION,
                client_type: crate::profile::WEB_MODERN_TYPE,
                app_id: crate::profile::WEB_APP_ID,
                format: "json",
                input_charset: "utf-8",
                output_charset: "utf-8",
                user_id: credential.music_id(),
                account_id: credential.music_id(),
                auth_key: credential.music_key(),
                login_type: credential.login_type().value(),
                login_uin: credential.music_id(),
            },
            request: PlaylistTrackRpc {
                module: "music.musicasset.PlaylistDetailWrite",
                method: state.method(),
                param: PlaylistTrackParam {
                    directory_id: LIKED_SONGS_DIRECTORY_ID,
                    tid: Some(0),
                    b_fmt_utf8: Some(true),
                    songs: [PlaylistTrackSong { song_id, song_type }],
                },
            },
        }
    }
}

#[derive(Serialize)]
struct AppModernPlaylistTrackComm<'a> {
    cv: u32,
    #[serde(rename = "v")]
    version: u32,
    #[serde(rename = "ct")]
    client_type: &'static str,
    #[serde(rename = "tmeAppID")]
    app_id: &'static str,
    format: &'static str,
    #[serde(rename = "inCharset")]
    input_charset: &'static str,
    #[serde(rename = "outCharset")]
    output_charset: &'static str,
    #[serde(rename = "uid")]
    user_id: &'a str,
    #[serde(rename = "qq")]
    account_id: &'a str,
    #[serde(rename = "authst")]
    auth_key: &'a str,
    #[serde(rename = "tmeLoginType")]
    login_type: u32,
    #[serde(rename = "loginUin")]
    login_uin: &'a str,
}

#[derive(Deserialize)]
struct SignedPlaylistTrackResponse {
    code: Option<i64>,
    playlist: Option<PlaylistTrackResult>,
}

#[derive(Serialize)]
struct PlaylistTrackRequest<'a> {
    comm: PlaylistTrackComm<'a>,
    #[serde(rename = "req_0")]
    request: PlaylistTrackRpc,
}

impl<'a> PlaylistTrackRequest<'a> {
    fn new(
        credential: &'a Credential,
        directory_id: u64,
        song_id: u64,
        song_type: u32,
        state: QqMusicPlaylistTrackState,
    ) -> Self {
        Self {
            comm: PlaylistTrackComm {
                client_version: crate::profile::WEB_LIBRARY_VERSION,
                client_type: crate::profile::WEB_PUBLIC_TYPE,
                format: "json",
                account_id: credential.music_id(),
                auth_key: credential.music_key(),
                login_type: credential.login_type().value(),
            },
            request: PlaylistTrackRpc {
                module: "music.musicasset.PlaylistDetailWrite",
                method: state.method(),
                param: PlaylistTrackParam {
                    directory_id,
                    tid: None,
                    b_fmt_utf8: None,
                    songs: [PlaylistTrackSong { song_id, song_type }],
                },
            },
        }
    }
}

#[derive(Serialize)]
struct PlaylistTrackComm<'a> {
    #[serde(rename = "cv")]
    client_version: u32,
    #[serde(rename = "ct")]
    client_type: u32,
    format: &'static str,
    #[serde(rename = "uin")]
    account_id: &'a str,
    #[serde(rename = "authst")]
    auth_key: &'a str,
    #[serde(rename = "tmeLoginType")]
    login_type: u32,
}

#[derive(Serialize)]
struct PlaylistTrackRpc {
    module: &'static str,
    method: &'static str,
    param: PlaylistTrackParam,
}

#[derive(Serialize)]
struct PlaylistTrackParam {
    #[serde(rename = "dirId")]
    directory_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    tid: Option<u64>,
    #[serde(rename = "bFmtUtf8", skip_serializing_if = "Option::is_none")]
    b_fmt_utf8: Option<bool>,
    #[serde(rename = "v_songInfo")]
    songs: [PlaylistTrackSong; 1],
}

#[derive(Serialize)]
struct PlaylistTrackSong {
    #[serde(rename = "songId")]
    song_id: u64,
    #[serde(rename = "songType")]
    song_type: u32,
}

#[derive(Deserialize)]
struct PlaylistTrackResponse {
    code: Option<i64>,
    #[serde(rename = "req_0")]
    result: Option<PlaylistTrackResult>,
}

#[derive(Deserialize)]
struct PlaylistTrackResult {
    code: Option<i64>,
    data: Option<PlaylistTrackData>,
}

#[derive(Deserialize)]
struct PlaylistTrackData {
    code: Option<i64>,
    subcode: Option<i64>,
    #[serde(rename = "retCode")]
    mutation_code: Option<i64>,
}

fn map_response<E>(envelope: PlaylistTrackResponse) -> Result<(), QqMusicPlaylistTrackError<E>> {
    let global_code = envelope
        .code
        .ok_or(QqMusicPlaylistTrackError::MissingGlobalCode)?;
    let result_code = envelope.result.as_ref().and_then(|result| result.code);
    if let Some(code) = [Some(global_code), result_code]
        .into_iter()
        .flatten()
        .find(|code| *code == 301 || is_credential_rejection_code(*code))
    {
        return Err(QqMusicPlaylistTrackError::Rejected { code });
    }
    if [Some(global_code), result_code]
        .into_iter()
        .flatten()
        .any(is_musicu_rate_limited_code)
    {
        return Err(QqMusicPlaylistTrackError::RateLimited);
    }
    if global_code != 0 || result_code.is_some_and(|code| code != 0) {
        return Err(QqMusicPlaylistTrackError::Upstream {
            global_code,
            result_code,
        });
    }
    let result = envelope
        .result
        .ok_or(QqMusicPlaylistTrackError::MissingResult)?;
    result
        .code
        .ok_or(QqMusicPlaylistTrackError::MissingResultCode)?;
    let data = result.data.ok_or(QqMusicPlaylistTrackError::MissingData)?;
    for code in [data.code, data.subcode].into_iter().flatten() {
        if code == 301 || is_credential_rejection_code(code) {
            return Err(QqMusicPlaylistTrackError::Rejected { code });
        }
        if is_musicu_rate_limited_code(code) {
            return Err(QqMusicPlaylistTrackError::RateLimited);
        }
        if code != 0 {
            return Err(QqMusicPlaylistTrackError::MutationRejected { code });
        }
    }
    let mutation_code = data
        .mutation_code
        .ok_or(QqMusicPlaylistTrackError::MissingMutationCode)?;
    if mutation_code != 0 {
        return Err(QqMusicPlaylistTrackError::MutationRejected {
            code: mutation_code,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Mutex;

    use serde_json::{Value, json};

    use super::{
        FAVORITE_WRITE_BROWSER_USER_AGENT, QqGtkSource, QqMusicPlaylistTrackError,
        QqMusicPlaylistTrackState, QqMusicTrackLikeError, QqMusicTrackLikeState,
        QqTrackLikeWriteProfile, g_tk, inspect_track_like_request_shape,
    };
    use crate::profile::QqProtocolProfile;
    use crate::qq_web_crypto::{
        decode_ag1_request_for_test, encode_ag1_response_for_test, zzc_sign,
    };
    use crate::{
        Credential, CredentialSessionSecrets, HttpMethod, HttpRequest, HttpResponse, HttpTransport,
        LoginType, QqMusicClient,
    };

    struct FakeTransport {
        response: HttpResponse,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl FakeTransport {
        fn new(response: &Value) -> Self {
            Self {
                response: HttpResponse::new(
                    200,
                    serde_json::to_vec(response).expect("fixture JSON"),
                ),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn signed(response: &Value) -> Self {
            let json = serde_json::to_string(response).expect("fixture JSON");
            Self {
                response: HttpResponse::new(200, encode_ag1_response_for_test(&json)),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn status(status: u16, body: Vec<u8>) -> Self {
            Self {
                response: HttpResponse::new(status, body),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl HttpTransport for FakeTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self.response.clone())
        }
    }

    fn credential() -> Credential {
        Credential::new("123456", "W_X_fixture-key", LoginType::WECHAT)
            .expect("fixture credential")
            .with_session_secrets(CredentialSessionSecrets::new(
                None,
                None,
                None,
                None,
                None,
                Some("encrypted-fixture-uin".to_owned()),
            ))
    }

    fn success() -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {"retCode": 0}
            }
        })
    }

    fn signed_success() -> Value {
        json!({
            "code": 0,
            "playlist": {
                "code": 0,
                "data": {"retCode": 0}
            }
        })
    }

    #[tokio::test]
    async fn sends_exact_single_track_like_and_unlike_requests() {
        for (state, method) in [
            (QqMusicTrackLikeState::Liked, "AddSonglist"),
            (QqMusicTrackLikeState::NotLiked, "DelSonglist"),
        ] {
            let client = QqMusicClient::new(FakeTransport::signed(&signed_success()));

            client
                .set_track_liked(&credential(), 41_001, 7, state)
                .await
                .expect("confirmed mutation");

            let requests = client.transport().requests();
            assert_eq!(requests.len(), 1);
            let request = &requests[0];
            assert_eq!(request.method(), HttpMethod::Post);
            assert_eq!(request.url(), "https://u6.y.qq.com/cgi-bin/musics.fcg");
            assert!(!request.redirects_are_followed());
            assert_eq!(request.max_response_body_bytes(), 256 * 1024);
            assert_eq!(
                request.request_timeout(),
                Some(std::time::Duration::from_secs(10))
            );
            let query = request
                .query_pairs()
                .iter()
                .cloned()
                .collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(query.get("encoding").map(String::as_str), Some("ag-1"));
            assert!(
                query
                    .get("_")
                    .is_some_and(|value| value.parse::<u128>().is_ok())
            );
            let payload =
                decode_ag1_request_for_test(request.body_bytes().expect("encrypted request body"))
                    .expect("ag-1 request decrypts");
            assert_eq!(query.get("sign"), Some(&zzc_sign(&payload)));
            assert!(
                request
                    .headers()
                    .iter()
                    .any(|(name, value)| name.eq_ignore_ascii_case("Content-Type")
                        && value == "text/plain")
            );
            assert!(
                request
                    .headers()
                    .iter()
                    .any(|(name, value)| name.eq_ignore_ascii_case("Accept")
                        && value == "application/octet-stream")
            );
            let debug = format!("{request:?}");
            assert!(!debug.contains("W_X_fixture-key"));
            assert!(!debug.contains("41001"));
            let body: Value = serde_json::from_str(&payload).expect("request JSON");
            assert_eq!(body["comm"]["ct"], 24);
            assert_eq!(body["comm"]["cv"], 4_747_474);
            assert_eq!(body["comm"]["platform"], "yqq.json");
            assert_eq!(body["comm"]["uin"], "123456");
            assert_eq!(body["comm"]["authst"], "W_X_fixture-key");
            assert_eq!(body["comm"]["g_tk"], json!(g_tk("W_X_fixture-key")));
            assert_eq!(
                body["comm"]["g_tk_new_20200303"],
                json!(g_tk("W_X_fixture-key"))
            );
            assert_eq!(
                body["playlist"]["module"],
                "music.musicasset.PlaylistDetailWrite"
            );
            assert_eq!(body["playlist"]["method"], method);
            assert_eq!(body["playlist"]["param"]["dirId"], 201);
            assert!(body["playlist"]["param"].get("tid").is_none());
            assert!(body["playlist"]["param"].get("bFmtUtf8").is_none());
            assert_eq!(
                body["playlist"]["param"]["v_songInfo"],
                json!([{"songId": 41_001, "songType": 7}])
            );
        }
    }

    #[allow(clippy::too_many_lines)]
    #[tokio::test]
    async fn controlled_compatibility_profiles_change_one_axis_without_global_pollution() {
        // Global QqProtocolProfile::Web UA must remain untouched.
        assert_eq!(
            QqProtocolProfile::Web.user_agent(),
            concat!("flutterustmusic/", env!("CARGO_PKG_VERSION"))
        );

        let cred = credential();

        // C0 baseline: Fura default UA, no tid/bFmtUtf8, minimal cookie.
        let c0_client = QqMusicClient::new(FakeTransport::signed(&signed_success()));
        let (c0_outcome, c0_diag) = c0_client
            .set_track_liked_with_profile_detailed(
                &cred,
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::WebSignedBaseline,
            )
            .await;
        assert!(c0_outcome.is_ok());
        assert!(!c0_diag.uses_browser_ua);
        assert!(c0_diag.uses_ag1);
        assert!(!c0_diag.includes_tid_and_utf8);
        assert!(!c0_diag.uses_extended_cookie);
        let c0_requests = c0_client.transport().requests();
        let c0_ua = c0_requests[0]
            .headers()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("User-Agent"))
            .map(|(_, v)| v.as_str());
        assert_eq!(c0_ua, Some(QqProtocolProfile::Web.user_agent()));

        // C1 browser UA only: replaces User-Agent, keeps exact payload & cookie.
        let c1_client = QqMusicClient::new(FakeTransport::signed(&signed_success()));
        let (c1_outcome, c1_diag) = c1_client
            .set_track_liked_with_profile_detailed(
                &cred,
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::WebSignedBrowser,
            )
            .await;
        assert!(c1_outcome.is_ok());
        assert!(c1_diag.uses_browser_ua);
        assert!(c1_diag.uses_ag1);
        assert!(!c1_diag.includes_tid_and_utf8);
        assert!(!c1_diag.uses_extended_cookie);
        let c1_requests = c1_client.transport().requests();
        let c1_ua = c1_requests[0]
            .headers()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("User-Agent"))
            .map(|(_, v)| v.as_str());
        assert_eq!(c1_ua, Some(FAVORITE_WRITE_BROWSER_USER_AGENT));
        let c1_cookie = c1_requests[0]
            .headers()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("Cookie"))
            .map(|(_, v)| v.as_str())
            .expect("cookie");
        assert!(!c1_cookie.contains("euin="));

        // C2 normalized: adds tid=0 and bFmtUtf8=true.
        let c2_client = QqMusicClient::new(FakeTransport::signed(&signed_success()));
        c2_client
            .set_track_liked_with_profile(
                &cred,
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::WebSignedNormalized,
            )
            .await
            .expect("c2 write");
        let c2_payload = decode_ag1_request_for_test(
            c2_client.transport().requests()[0]
                .body_bytes()
                .expect("c2 body"),
        )
        .expect("c2 decrypt");
        let c2_json: Value = serde_json::from_str(&c2_payload).expect("c2 json");
        assert_eq!(c2_json["playlist"]["param"]["tid"], 0);
        assert_eq!(c2_json["playlist"]["param"]["bFmtUtf8"], true);

        // C3 extended cookie: adds captured Provider-owned euin only (no fabricated cookies).
        let c3_client = QqMusicClient::new(FakeTransport::signed(&signed_success()));
        c3_client
            .set_track_liked_with_profile(
                &cred,
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::WebSignedExtendedCookie,
            )
            .await
            .expect("c3 write");
        let c3_requests = c3_client.transport().requests();
        let c3_cookie = c3_requests[0]
            .headers()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("Cookie"))
            .map(|(_, v)| v.as_str())
            .expect("c3 cookie");
        assert!(c3_cookie.contains("euin=encrypted-fixture-uin;"));
        assert!(!c3_cookie.contains("p_skey="));
        assert!(!c3_cookie.contains("skey="));

        // C4 app modern write profile: musicu.fcg, ct="11", cv=13020508, tid=0, bFmtUtf8=true.
        let c4_client = QqMusicClient::new(FakeTransport::new(&success()));
        c4_client
            .set_track_liked_with_profile(
                &cred,
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::AppModernWrite,
            )
            .await
            .expect("c4 write");
        let c4_requests = c4_client.transport().requests();
        assert_eq!(
            c4_requests[0].url(),
            "https://u.y.qq.com/cgi-bin/musicu.fcg"
        );
        assert!(!c4_requests[0].redirects_are_followed());
        let c4_json: Value =
            serde_json::from_slice(c4_requests[0].body_bytes().expect("c4 body")).expect("c4 json");
        assert_eq!(c4_json["comm"]["ct"], "11");
        assert_eq!(c4_json["comm"]["cv"], 13_020_508);
        assert_eq!(c4_json["comm"]["tmeLoginType"], 1);
        assert_eq!(c4_json["req_0"]["param"]["tid"], 0);
        assert_eq!(c4_json["req_0"]["param"]["bFmtUtf8"], true);
    }

    #[test]
    fn request_shape_snapshot_captures_all_structural_fields_without_secrets() {
        let cred = credential();
        for profile in [
            QqTrackLikeWriteProfile::WebSignedBaseline,
            QqTrackLikeWriteProfile::WebSignedBrowser,
            QqTrackLikeWriteProfile::WebSignedNormalized,
            QqTrackLikeWriteProfile::WebSignedExtendedCookie,
            QqTrackLikeWriteProfile::AppModernWrite,
        ] {
            let shape = inspect_track_like_request_shape(
                &cred,
                41_001,
                7,
                QqMusicTrackLikeState::Liked,
                profile,
            )
            .expect("shape snapshot");
            assert_eq!(shape.profile_id, profile.id());
            assert_eq!(
                QqTrackLikeWriteProfile::from_env_id(profile.id()),
                Some(profile)
            );
            assert_eq!(shape.module, "music.musicasset.PlaylistDetailWrite");
            assert_eq!(shape.method, "AddSonglist");
            assert_eq!(shape.dir_id, 201);
            assert_eq!(shape.origin, "https://y.qq.com");
            assert_eq!(shape.referer, "https://y.qq.com/");
            assert_eq!(shape.v_song_info_len, 1);
            assert_eq!(shape.v_song_info_keys, vec!["songId", "songType"]);
            assert!(!shape.follow_redirects);
            assert!(!shape.write_retry_enabled);
            assert_eq!(shape.ag1_enabled, profile.uses_ag1());
            if profile.uses_ag1() {
                assert_eq!(shape.endpoint, "https://u6.y.qq.com/cgi-bin/musics.fcg");
                assert_eq!(shape.query_keys, vec!["_", "encoding", "sign"]);
                assert_eq!(shape.content_type, "text/plain");
                assert_eq!(shape.gtk_source, Some(QqGtkSource::MusicKey.label()));
            } else {
                assert_eq!(shape.endpoint, "https://u.y.qq.com/cgi-bin/musicu.fcg");
                assert_eq!(shape.query_keys, Vec::<&str>::new());
                assert_eq!(shape.content_type, "application/json");
                assert_eq!(shape.gtk_source, None);
            }
            let debug = format!("{shape:?}");
            for secret in [
                "123456",
                "W_X_fixture-key",
                "encrypted-fixture-uin",
                "41001",
            ] {
                assert!(!debug.contains(secret), "leaked secret {secret} in {debug}");
            }
        }
    }

    #[tokio::test]
    async fn classifies_80105_and_2000_as_non_auth_rejection_with_secret_safe_diagnostics() {
        // Module-level 80105 with misleading retCode=0 must fail as Upstream (not success, not Rejected).
        let module_80105 = json!({
            "code": 0,
            "playlist": {
                "code": 80_105,
                "data": {"retCode": 0}
            }
        });
        let client = QqMusicClient::new(FakeTransport::signed(&module_80105));
        let (result, diag) = client
            .set_track_liked_with_profile_detailed(
                &credential(),
                41_001,
                0,
                QqMusicTrackLikeState::Liked,
                QqTrackLikeWriteProfile::WebSignedBaseline,
            )
            .await;
        assert_eq!(
            result,
            Err(QqMusicTrackLikeError::Upstream {
                global_code: 0,
                result_code: Some(80_105),
            })
        );
        assert!(result.as_ref().unwrap_err().is_80105());
        assert!(diag.is_80105);
        assert_eq!(diag.http_status_bucket, "2xx");
        assert_eq!(diag.global_code, Some(0));
        assert_eq!(diag.module_code, Some(80_105));
        assert_eq!(diag.ret_code, Some(0));
        assert_eq!(diag.login_family, "wechat");

        // Code 2000 (signature required) must never map to Rejected.
        let sig_2000 = json!({
            "code": 2000,
            "playlist": {"code": 0, "data": {"retCode": 0}}
        });
        let client_2000 = QqMusicClient::new(FakeTransport::signed(&sig_2000));
        assert_eq!(
            client_2000
                .set_track_liked(&credential(), 41_001, 0, QqMusicTrackLikeState::Liked)
                .await,
            Err(QqMusicTrackLikeError::Upstream {
                global_code: 2000,
                result_code: Some(0),
            })
        );

        // HTTP 429 and code 2001 map to RateLimited.
        let client_429 = QqMusicClient::new(FakeTransport::status(429, Vec::new()));
        assert_eq!(
            client_429
                .set_track_liked(&credential(), 41_001, 0, QqMusicTrackLikeState::Liked)
                .await,
            Err(QqMusicTrackLikeError::RateLimited)
        );
        let client_2001 = QqMusicClient::new(FakeTransport::signed(&json!({
            "code": 0,
            "playlist": {"code": 2001}
        })));
        assert_eq!(
            client_2001
                .set_track_liked(&credential(), 41_001, 0, QqMusicTrackLikeState::Liked)
                .await,
            Err(QqMusicTrackLikeError::RateLimited)
        );
    }

    #[tokio::test]
    async fn sends_exact_owned_playlist_membership_requests() {
        for (state, method) in [
            (QqMusicPlaylistTrackState::Present, "AddSonglist"),
            (QqMusicPlaylistTrackState::Absent, "DelSonglist"),
        ] {
            let client = QqMusicClient::new(FakeTransport::new(&success()));

            client
                .set_playlist_track_membership(&credential(), 902, 41_001, 7, state)
                .await
                .expect("confirmed playlist membership");

            let requests = client.transport().requests();
            assert_eq!(requests.len(), 1);
            assert!(!requests[0].redirects_are_followed());
            let body: Value =
                serde_json::from_slice(requests[0].body_bytes().expect("playlist mutation body"))
                    .expect("playlist mutation JSON");
            assert_eq!(body["req_0"]["method"], method);
            assert_eq!(body["req_0"]["param"]["dirId"], 902);
            assert!(body["req_0"]["param"].get("tid").is_none());
            assert!(body["req_0"]["param"].get("bFmtUtf8").is_none());
            assert_eq!(
                body["req_0"]["param"]["v_songInfo"],
                json!([{"songId": 41_001, "songType": 7}])
            );
        }
    }

    #[tokio::test]
    async fn rejects_invalid_identity_before_transport() {
        let client = QqMusicClient::new(FakeTransport::new(&success()));

        assert_eq!(
            client
                .set_playlist_track_membership(
                    &credential(),
                    0,
                    41_001,
                    0,
                    QqMusicPlaylistTrackState::Present,
                )
                .await,
            Err(QqMusicPlaylistTrackError::InvalidDirectoryId)
        );

        assert_eq!(
            client
                .set_track_liked(&credential(), 0, 0, QqMusicTrackLikeState::Liked)
                .await,
            Err(QqMusicTrackLikeError::InvalidSongId)
        );
        assert!(client.transport().requests().is_empty());
    }

    #[tokio::test]
    async fn preserves_credential_service_and_response_failures() {
        let cases = [
            (
                json!({"code": 104_401, "playlist": {"code": 0, "data": {"retCode": 0}}}),
                QqMusicTrackLikeError::Rejected { code: 104_401 },
            ),
            (
                json!({"code": 0, "playlist": {"code": 301, "data": {"retCode": 0}}}),
                QqMusicTrackLikeError::Rejected { code: 301 },
            ),
            (
                json!({"code": 0, "playlist": {"code": 0, "data": {"code": 301, "retCode": 0}}}),
                QqMusicTrackLikeError::Rejected { code: 301 },
            ),
            (
                json!({"code": 0, "playlist": {"code": 0, "data": {"subcode": 50_006, "retCode": 0}}}),
                QqMusicTrackLikeError::MutationRejected { code: 50_006 },
            ),
            (
                json!({"code": 0, "playlist": {"code": 50_006}}),
                QqMusicTrackLikeError::Upstream {
                    global_code: 0,
                    result_code: Some(50_006),
                },
            ),
            (
                json!({"code": 0, "playlist": {"code": 0, "data": {"retCode": 80_092}}}),
                QqMusicTrackLikeError::MutationRejected { code: 80_092 },
            ),
            (
                json!({"code": 0, "playlist": {"code": 0, "data": {}}}),
                QqMusicTrackLikeError::MissingMutationCode,
            ),
        ];
        for (fixture, expected) in cases {
            let client = QqMusicClient::new(FakeTransport::signed(&fixture));
            assert_eq!(
                client
                    .set_track_liked(&credential(), 41_001, 0, QqMusicTrackLikeState::Liked)
                    .await,
                Err(expected)
            );
        }
    }
}
