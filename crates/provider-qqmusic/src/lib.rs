//! QQ Music provider mapping layer.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use music_domain::{
    AccountSummary, AlbumDetails, AlbumId, AlbumSearchPage, AlbumSummary, AlbumTracksPage,
    ArtistAlbumsPage, ArtistId, ArtistSearchPage, ArtistSummary, ArtistTracksPage, AudioFormat,
    AudioQuality, FavoriteAlbumsPage, FavoriteArtistsPage, MusicVideo, MusicVideoId,
    MusicVideoQuality, MusicVideoSource, NewAlbumRegion, NewAlbumRelease, NewAlbumReleasesPage,
    NewSongCategory, NewSongCollection, OfficialPlaylistSummary, OfficialPlaylistsPage,
    OwnedPlaylistsCollection, PersonalizedPlaylistsCollection, PersonalizedTracksCollection,
    PlaylistId, PlaylistOwnership, PlaylistPurpose, PlaylistSearchPage, PlaylistSummary,
    PlaylistTracksPage, ProviderId, RadarTrackPage, RankingGroup, RankingGroupsCollection,
    RankingId, RankingSummary, RankingTracksPage, RecommendedPlaylistsPage,
    RelatedTracksCollection, ResolvedMediaSource, SynchronizedLyricLine, SynchronizedLyrics,
    TimedLyricSegment, TrackComment, TrackCommentId, TrackCommentsPage, TrackId, TrackSearchItem,
    TrackSearchPage, TrackSummary, UserPlaylistsCollection,
};
use provider_api::{
    AccountSummaryError, AccountSummaryProvider, AlbumDetailsProvider,
    AlbumFavoriteMutationProvider, AlbumSearchProvider, AlbumTracksProvider, ArtistAlbumsProvider,
    ArtistSearchProvider, ArtistTracksProvider, AuthenticationError, AuxiliaryLyricLine,
    CatalogError, CommentsError, DailyRecommendationError, DailyRecommendationProvider,
    DesktopQuickAuthenticationAccount, DesktopQuickAuthenticationError,
    DesktopQuickAuthenticationProvider, DesktopQuickAuthenticationSession, FavoriteAlbumsProvider,
    FavoriteArtistsProvider, LibraryMutationError, LyricsError, LyricsProvider,
    MediaResolutionError, MediaSourceResolver, MusicProvider, MusicVideoError,
    NewAlbumReleasesProvider, NewSongsProvider, OfficialPlaylistsProvider, OwnedPlaylistsProvider,
    PersonalizedPlaylistsError, PersonalizedPlaylistsProvider, PersonalizedTracksError,
    PersonalizedTracksProvider, PlaylistCreationProvider, PlaylistDeletionProvider,
    PlaylistDetailsProvider, PlaylistSearchProvider, PlaylistTrackMutationProvider,
    ProviderCapability, ProviderDescriptor, QrAuthenticationChallenge, QrAuthenticationChannel,
    QrAuthenticationProgress, QrAuthenticationProvider, QrAuthenticationSession, QrImageFormat,
    RadarRecommendationError, RadarRecommendationsProvider, RankingsProvider,
    RecentHistoryProvider, RecommendationError, RecommendedPlaylistsProvider, RelatedTracksError,
    RelatedTracksProvider, SearchError, TrackCommentsProvider, TrackLikeMutationProvider,
    TrackMusicVideoProvider, TrackSearchProvider, UserLibraryError, UserPlaylistsProvider,
    align_auxiliary_lyric_track,
};
use qqmusic_client::{
    Credential, CredentialPersistenceError, CredentialRefreshError, CredentialRestorePlan,
    CredentialRotation, CredentialRotationError, CredentialTransferError,
    CredentialTransferPackage, CredentialVerificationError, HttpTransport, LoginType,
    QqDesktopQuickLoginError, QqDesktopQuickLoginSession, QqMusicAlbumDetailsError,
    QqMusicAlbumFavoriteError, QqMusicAlbumFavoriteState, QqMusicAlbumSearchError,
    QqMusicAlbumSummary, QqMusicAlbumTracksError, QqMusicArtistAlbumsError,
    QqMusicArtistSearchError, QqMusicArtistTracksError, QqMusicAudioProfile, QqMusicCdnDispatch,
    QqMusicClient, QqMusicCreatePlaylistError, QqMusicDailyRecommendation,
    QqMusicDailyRecommendationError, QqMusicDeletePlaylistError, QqMusicFavoriteAlbumsError,
    QqMusicFavoriteArtistsError, QqMusicFavoritePlaylist, QqMusicFavoritePlaylistsError,
    QqMusicLyrics, QqMusicLyricsError, QqMusicMediaError, QqMusicMediaSource,
    QqMusicMusicVideoQuality, QqMusicNewAlbumArea, QqMusicNewAlbumsError, QqMusicNewSongCategory,
    QqMusicNewSongsError, QqMusicOfficialPlaylist, QqMusicOfficialPlaylistsError,
    QqMusicOmittedTrackCandidate, QqMusicOwnedPlaylist, QqMusicOwnedPlaylistsError,
    QqMusicPersonalizedPlaylist, QqMusicPersonalizedPlaylistsError, QqMusicPersonalizedTracksError,
    QqMusicPlaylistDetailError, QqMusicPlaylistSearchError, QqMusicPlaylistSearchSummary,
    QqMusicPlaylistTrackError, QqMusicPlaylistTrackState, QqMusicRadarError, QqMusicRankingSummary,
    QqMusicRankingsError, QqMusicRecentPlaysError, QqMusicRecentPlaysPage,
    QqMusicRecentPlaysSnapshot, QqMusicRecentTrackSummary, QqMusicRecommendedPlaylist,
    QqMusicRecommendedPlaylistsError, QqMusicRelatedTracksError, QqMusicSearchError,
    QqMusicTimedLyricLine, QqMusicTrackComment, QqMusicTrackCommentsError, QqMusicTrackDetailError,
    QqMusicTrackLikeState, QqMusicTrackLikeStatusError, QqMusicTrackMusicVideo,
    QqMusicTrackMusicVideoError, QqMusicTrackSummary, QqQrError, QqTrackLikeWriteDiagnostic,
    QrImageMediaType, QrLoginChannel, WechatCredentialExchangeError, WechatQrError,
    WechatQrLoginCancellation, WechatQrLoginCoordinator, WechatQrLoginError, WechatQrLoginProgress,
    WechatQrLoginSession, export_encrypted_credential_bundle, import_encrypted_credential_bundle,
    validate_credential_refresh_material,
};
pub use qqmusic_client::{
    MAX_TRACK_LIKE_STATUS_BATCH_SIZE, QqMusicTrackLikeStatus, QqTrackLikeWriteProfile,
};

const FAVORITE_PLAYLIST_PAGE_SIZE: u32 = 100;
const MAX_FAVORITE_PLAYLIST_PAGES: usize = 10;
const MEDIA_ROUTE_COMPATIBILITY_CODE: i64 = 104_003;
const MAX_OMITTED_TRACK_RECOVERY_BUDGET: usize = 3;
const MAX_OMITTED_TRACK_RECOVERY_CACHE_ENTRIES: usize = 256;
/// Conservative in-memory TTL for direct `SongFavRead/IsSongFanByMid` status
/// entries. Long enough to absorb UI rebuilds and track revisits without
/// persisting remote favorite changes indefinitely or replacing the full
/// Liked Songs snapshot.
const DIRECT_TRACK_LIKE_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(120);
const MAX_DIRECT_TRACK_LIKE_CACHE_ENTRIES: usize = 512;
const MAX_DIRECT_TRACK_LIKE_SINGLE_FLIGHT_RETRIES: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicCredentialRestoreState {
    SignedOut,
    VerificationRequired,
    LocallyExpired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicCredentialTransferError {
    NoAuthenticatedCredential,
    AlreadyConsumed,
    Transfer(CredentialTransferError),
}

impl std::fmt::Display for QqMusicCredentialTransferError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAuthenticatedCredential => {
                formatter.write_str("an authenticated QQ Music credential is required")
            }
            Self::AlreadyConsumed => {
                formatter.write_str("credential transfer session was already consumed")
            }
            Self::Transfer(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for QqMusicCredentialTransferError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transfer(error) => Some(error),
            Self::NoAuthenticatedCredential | Self::AlreadyConsumed => None,
        }
    }
}

#[derive(Debug, Default)]
enum QqMusicCredentialState {
    #[default]
    SignedOut,
    PendingVerification(Credential),
    LocallyExpired(Credential),
    /// A definitive authenticated-read rejection retains the owning credential
    /// and generation until the bounded continuation decision completes.
    ContinuationRequired(Credential),
    Authenticated(Credential, RecentPlaysCache),
}

/// Monotonic session identity is distinct from credential equality: restoring
/// the same account after logout must not revive an old signed source.
#[derive(Debug, Default)]
struct QqCredentialOwner {
    state: QqMusicCredentialState,
    generation: u64,
}

#[derive(Clone)]
struct QqCredentialSnapshot {
    credential: Credential,
    generation: u64,
}

impl std::ops::Deref for QqCredentialSnapshot {
    type Target = Credential;
    fn deref(&self) -> &Self::Target {
        &self.credential
    }
}

struct CredentialGuard<'a>(std::sync::MutexGuard<'a, QqCredentialOwner>);
impl std::ops::Deref for CredentialGuard<'_> {
    type Target = QqMusicCredentialState;
    fn deref(&self) -> &Self::Target {
        &self.0.state
    }
}
impl std::ops::DerefMut for CredentialGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0.state
    }
}
impl CredentialGuard<'_> {
    fn replace(&mut self, state: QqMusicCredentialState) {
        self.0.generation = self
            .0
            .generation
            .checked_add(1)
            .expect("session generation exhausted");
        self.0.state = state;
    }
    fn generation(&self) -> u64 {
        self.0.generation
    }
    fn snapshot(&self) -> Option<QqCredentialSnapshot> {
        match &self.0.state {
            QqMusicCredentialState::Authenticated(credential, _) => Some(QqCredentialSnapshot {
                credential: credential.clone(),
                generation: self.generation(),
            }),
            _ => None,
        }
    }
    fn matches_snapshot(&self, snapshot: &QqCredentialSnapshot) -> bool {
        self.generation() == snapshot.generation
            && matches!(
                &self.0.state,
                QqMusicCredentialState::Authenticated(current, _)
                    | QqMusicCredentialState::ContinuationRequired(current)
                    if current == &snapshot.credential
            )
    }

    fn mark_continuation_required(&mut self, snapshot: &QqCredentialSnapshot) {
        debug_assert!(self.matches_snapshot(snapshot));
        self.0.state = QqMusicCredentialState::ContinuationRequired(snapshot.credential.clone());
    }
}

// The snapshot belongs to this exact authenticated state, so sign-out,
// rejection and every credential replacement drop it together with the session.
#[derive(Debug, Default)]
struct RecentPlaysCache {
    request: Option<Arc<()>>,
    snapshot: Option<QqMusicRecentPlaysSnapshot>,
}

#[derive(Debug)]
struct CdnDispatchCacheEntry {
    dispatch: QqMusicCdnDispatch,
    valid_until: tokio::time::Instant,
}

type OmittedTrackRecoveryKey = (u64, u32);

#[derive(Clone)]
enum OmittedTrackRecoverySignal {
    Pending,
    Unrecoverable,
    Recovered(Box<TrackSummary>),
}

type OmittedTrackRecoveryWaiter = tokio::sync::watch::Receiver<OmittedTrackRecoverySignal>;

enum OmittedTrackLookupAction {
    Cached(Option<Box<TrackSummary>>),
    Wait(OmittedTrackRecoveryWaiter),
    Fetch(tokio::sync::watch::Sender<OmittedTrackRecoverySignal>),
    BudgetExhausted,
}

#[derive(Default)]
struct OmittedTrackRecoveryState {
    generation: u64,
    resolved: HashMap<OmittedTrackRecoveryKey, Option<TrackSummary>>,
    in_flight: HashMap<OmittedTrackRecoveryKey, OmittedTrackRecoveryWaiter>,
}

impl std::fmt::Debug for OmittedTrackRecoveryState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OmittedTrackRecoveryState")
            .field("generation", &self.generation)
            .field("resolved_count", &self.resolved.len())
            .field("in_flight_count", &self.in_flight.len())
            .finish()
    }
}

impl OmittedTrackRecoveryState {
    fn reset_if_generation_changed(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.resolved.clear();
            self.in_flight.clear();
        }
    }
}

struct InFlightOmittedRecoveryGuard<'a> {
    state: &'a Mutex<OmittedTrackRecoveryState>,
    generation: u64,
    key: OmittedTrackRecoveryKey,
    completed: bool,
}

impl Drop for InFlightOmittedRecoveryGuard<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.generation == self.generation {
            state.in_flight.remove(&self.key);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicDirectTrackLikeStatusError {
    InvalidTrack,
    AuthenticationRequired,
    CredentialRejected,
    RateLimited,
    Network,
    ServiceUnavailable,
    InvalidResponse,
    Replaced,
}

impl std::fmt::Display for QqMusicDirectTrackLikeStatusError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidTrack => {
                formatter.write_str("invalid QQ Music Track identity for direct favorite status")
            }
            Self::AuthenticationRequired => {
                formatter.write_str("QQ Music authentication is required for favorite status")
            }
            Self::CredentialRejected => formatter.write_str("QQ Music rejected the credential"),
            Self::RateLimited => {
                formatter.write_str("QQ Music rate-limited direct favorite status")
            }
            Self::Network => formatter.write_str("QQ Music direct favorite status network failure"),
            Self::ServiceUnavailable => {
                formatter.write_str("QQ Music direct favorite status service unavailable")
            }
            Self::InvalidResponse => {
                formatter.write_str("QQ Music returned an invalid direct favorite status response")
            }
            Self::Replaced => {
                formatter.write_str("QQ Music account session changed during favorite status read")
            }
        }
    }
}

impl std::error::Error for QqMusicDirectTrackLikeStatusError {}

#[derive(Clone, Copy, Debug)]
struct ConfirmedTrackLikeOverride {
    liked: bool,
    sequence: u64,
}

#[derive(Clone, Copy, Debug)]
struct DirectTrackLikeCacheEntry {
    liked: bool,
    valid_until: tokio::time::Instant,
}

#[derive(Clone, Copy, Debug)]
enum DirectTrackLikeSignal {
    Pending,
    Resolved(Result<QqMusicTrackLikeStatus, QqMusicDirectTrackLikeStatusError>),
}

type DirectTrackLikeWaiter = tokio::sync::watch::Receiver<DirectTrackLikeSignal>;

enum DirectTrackLikeLookupAction {
    Cached {
        status: QqMusicTrackLikeStatus,
        from_override: bool,
    },
    Wait(DirectTrackLikeWaiter),
    Fetch {
        sender: tokio::sync::watch::Sender<DirectTrackLikeSignal>,
        token: u64,
        mutation_revision: u64,
    },
}

#[derive(Default)]
struct DirectTrackLikeState {
    generation: u64,
    override_sequence: u64,
    mutation_revision: u64,
    in_flight_sequence: u64,
    confirmed_overrides: HashMap<String, ConfirmedTrackLikeOverride>,
    direct_entries: HashMap<String, DirectTrackLikeCacheEntry>,
    in_flight: HashMap<String, (u64, DirectTrackLikeWaiter)>,
}

impl std::fmt::Debug for DirectTrackLikeState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DirectTrackLikeState")
            .field("generation", &self.generation)
            .field("mutation_revision", &self.mutation_revision)
            .field("confirmed_override_count", &self.confirmed_overrides.len())
            .field("direct_entry_count", &self.direct_entries.len())
            .field("in_flight_count", &self.in_flight.len())
            .finish_non_exhaustive()
    }
}

impl DirectTrackLikeState {
    fn reset_if_generation_changed(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.override_sequence = 0;
            self.mutation_revision = 0;
            self.in_flight_sequence = 0;
            self.confirmed_overrides.clear();
            self.direct_entries.clear();
            self.in_flight.clear();
        }
    }

    fn clear(&mut self) {
        self.override_sequence = 0;
        self.mutation_revision = 0;
        self.in_flight_sequence = 0;
        self.confirmed_overrides.clear();
        self.direct_entries.clear();
        self.in_flight.clear();
    }

    fn lookup_cached(
        &mut self,
        now: tokio::time::Instant,
        song_mid: &str,
    ) -> Option<(QqMusicTrackLikeStatus, bool)> {
        if let Some(entry) = self.confirmed_overrides.get(song_mid) {
            return Some((
                if entry.liked {
                    QqMusicTrackLikeStatus::Liked
                } else {
                    QqMusicTrackLikeStatus::NotLiked
                },
                true,
            ));
        }
        if let Some(entry) = self.direct_entries.get(song_mid).copied() {
            if entry.valid_until > now {
                return Some((
                    if entry.liked {
                        QqMusicTrackLikeStatus::Liked
                    } else {
                        QqMusicTrackLikeStatus::NotLiked
                    },
                    false,
                ));
            }
            self.direct_entries.remove(song_mid);
        }
        None
    }

    fn record_direct(&mut self, now: tokio::time::Instant, song_mid: &str, liked: bool) {
        self.direct_entries
            .retain(|_, entry| entry.valid_until > now);
        if self.direct_entries.len() >= MAX_DIRECT_TRACK_LIKE_CACHE_ENTRIES
            && !self.direct_entries.contains_key(song_mid)
            && let Some(oldest_key) = self
                .direct_entries
                .iter()
                .min_by_key(|(_, entry)| entry.valid_until)
                .map(|(key, _)| key.clone())
        {
            self.direct_entries.remove(&oldest_key);
        }
        self.direct_entries.insert(
            song_mid.to_owned(),
            DirectTrackLikeCacheEntry {
                liked,
                valid_until: now + DIRECT_TRACK_LIKE_CACHE_TTL,
            },
        );
    }

    fn record_confirmed(&mut self, now: tokio::time::Instant, song_mid: &str, liked: bool) {
        if self.confirmed_overrides.len() >= MAX_DIRECT_TRACK_LIKE_CACHE_ENTRIES
            && !self.confirmed_overrides.contains_key(song_mid)
            && let Some(oldest_key) = self
                .confirmed_overrides
                .iter()
                .min_by_key(|(_, entry)| entry.sequence)
                .map(|(key, _)| key.clone())
        {
            self.confirmed_overrides.remove(&oldest_key);
        }
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        self.override_sequence = self.override_sequence.saturating_add(1);
        self.in_flight.remove(song_mid);
        self.confirmed_overrides.insert(
            song_mid.to_owned(),
            ConfirmedTrackLikeOverride {
                liked,
                sequence: self.override_sequence,
            },
        );
        self.record_direct(now, song_mid, liked);
    }

    fn evict_target(&mut self, song_mid: &str) {
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        self.confirmed_overrides.remove(song_mid);
        self.direct_entries.remove(song_mid);
        self.in_flight.remove(song_mid);
    }
}

struct InFlightDirectTrackLikeGuard<'a> {
    state: &'a Mutex<DirectTrackLikeState>,
    generation: u64,
    token: u64,
    song_mid: String,
    completed: bool,
}

impl Drop for InFlightDirectTrackLikeGuard<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.generation == self.generation
            && state
                .in_flight
                .get(&self.song_mid)
                .is_some_and(|(active_token, _)| *active_token == self.token)
        {
            state.in_flight.remove(&self.song_mid);
        }
    }
}

const QQ_REFRESH_SAFETY_WINDOW_SECONDS: u64 = 5 * 60;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct QqRefreshActivation {
    wechat: bool,
    qq_type_two: bool,
}

impl QqRefreshActivation {
    fn allows(self, login_type: LoginType) -> bool {
        if login_type == LoginType::WECHAT {
            self.wechat
        } else if login_type == LoginType::QQ {
            self.qq_type_two
        } else {
            false
        }
    }

    const fn any(self) -> bool {
        self.wechat || self.qq_type_two
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicRefreshTrigger {
    AuthenticatedReadRejection,
    Checkpoint { now_unix_seconds: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicRefreshFailure {
    ProductionGateDisabled,
    NoCredential,
    NotDue,
    NotRefreshable,
    UnsupportedLoginType,
    Network,
    RateLimited,
    ServiceUnavailable,
    InvalidResponse,
    ReauthenticationRequired,
    Replaced,
    StorageUnavailable,
}

#[derive(Clone, Eq, PartialEq)]
pub struct QqMusicRefreshPreparation {
    pub reservation_id: u32,
    pub staged_secret_bytes: Vec<u8>,
}

impl std::fmt::Debug for QqMusicRefreshPreparation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QqMusicRefreshPreparation")
            .field("reservation_id", &self.reservation_id)
            .field(
                "staged_secret_bytes",
                &format_args!("[{} bytes]", self.staged_secret_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicRefreshPrepareState {
    Candidate,
    ReusedNewGeneration,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QqMusicRefreshPrepareResult {
    pub state: QqMusicRefreshPrepareState,
    pub preparation: Option<QqMusicRefreshPreparation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QqMusicStagedRecoveryAction {
    VerifyCandidate,
    VerifyCommittedCurrent,
    Stale,
}

#[derive(Debug)]
struct QqRefreshReservation {
    id: u32,
    source_generation: u64,
    source: Credential,
    candidate: Credential,
    verified: bool,
    completed: Arc<tokio::sync::Notify>,
}

#[derive(Debug, Default)]
enum QqRefreshCoordinatorState {
    #[default]
    Idle,
    Active(Box<QqRefreshReservation>),
    Completed {
        source_generation: u64,
        installed_generation: Option<u64>,
        result: Result<(), QqMusicRefreshFailure>,
    },
}

fn provider_diagnostic(message: std::fmt::Arguments<'_>) {
    if matches!(
        std::env::var("FURA_PROVIDER_DIAGNOSTIC").as_deref(),
        Ok("1" | "true")
    ) {
        eprintln!("FURA_PROVIDER_DIAGNOSTIC provider=qq-music {message}");
    }
}

fn library_read_phase<T>(
    phase: &'static str,
    result: Result<T, UserLibraryError>,
) -> Result<T, UserLibraryError> {
    let outcome = match &result {
        Ok(_) => "accepted",
        Err(UserLibraryError::AuthenticationRequired) => "authentication_required",
        Err(UserLibraryError::CredentialRejected) => "rejected",
        Err(UserLibraryError::Network) => "transport",
        Err(UserLibraryError::ServiceUnavailable) => "upstream",
        Err(UserLibraryError::InvalidResponse) => "malformed",
        Err(UserLibraryError::Replaced) => "replaced",
    };
    provider_diagnostic(format_args!("library phase={phase} outcome={outcome}"));
    result
}

fn session_diagnostic(message: std::fmt::Arguments<'_>) {
    if cfg!(debug_assertions)
        || matches!(
            std::env::var("FURA_SESSION_DIAGNOSTIC").as_deref(),
            Ok("1" | "true")
        )
    {
        eprintln!("FURA_SESSION_DIAGNOSTIC provider=qq-music {message}");
    }
}

fn qq_login_type_label(login_type: LoginType) -> &'static str {
    if login_type == LoginType::WECHAT {
        "wechat"
    } else if login_type == LoginType::QQ {
        "qq"
    } else {
        "other"
    }
}

const fn refresh_trigger_label(trigger: QqMusicRefreshTrigger) -> &'static str {
    match trigger {
        QqMusicRefreshTrigger::AuthenticatedReadRejection => "read_rejection",
        QqMusicRefreshTrigger::Checkpoint { .. } => "checkpoint",
    }
}

impl QqMusicCredentialState {
    fn authenticated(credential: Credential) -> Self {
        Self::Authenticated(credential, RecentPlaysCache::default())
    }
}

#[derive(Debug)]
pub struct QqMusicProvider<T> {
    login: WechatQrLoginCoordinator<T>,
    credential: Arc<Mutex<QqCredentialOwner>>,
    active_desktop_quick_login: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    next_restore_verification: AtomicU32,
    active_restore_verification: Mutex<Option<u32>>,
    consumed_credential_transfer_sessions: Mutex<HashSet<String>>,
    cdn_dispatch_cache: tokio::sync::Mutex<Option<CdnDispatchCacheEntry>>,
    media_cache: tokio::sync::Mutex<provider_api::MediaResolutionCache>,
    omitted_track_recovery: Mutex<OmittedTrackRecoveryState>,
    direct_track_like: Mutex<DirectTrackLikeState>,
    refresh_activation: QqRefreshActivation,
    next_refresh_reservation: AtomicU32,
    refresh: Mutex<QqRefreshCoordinatorState>,
}

/// QQ-owned immediate-playback source edge. It deliberately borrows the
/// catalog/account provider so both responsibilities share one authenticated
/// session without making the provider itself the generic playback router.
#[derive(Clone, Copy)]
pub struct QqMusicMediaSourceResolver<'a, T> {
    provider: &'a QqMusicProvider<T>,
}

impl<T> QqMusicProvider<T> {
    #[must_use]
    pub fn new(client: QqMusicClient<T>) -> Self {
        Self::new_with_refresh_activation(client, false)
    }

    /// Enables the evidence-bounded `WeChat` refresh candidate for callers that
    /// have accepted its protocol and risk-control gate. Eligibility remains
    /// credential-owned: unsupported QQ login types never enter this path.
    #[must_use]
    pub fn new_with_refresh_activation(client: QqMusicClient<T>, refresh_enabled: bool) -> Self {
        Self::new_with_refresh_activations(client, refresh_enabled, false)
    }

    /// Selectively enables evidence-bounded refresh protocol candidates.
    ///
    /// Production callers may enable `qq_type_two_enabled` only after their
    /// Human-operated QQ gate has passed. This constructor keeps the two login
    /// types explicit while reusing one owner, staging, recovery and
    /// single-flight lifecycle.
    #[must_use]
    pub fn new_with_refresh_activations(
        client: QqMusicClient<T>,
        wechat_enabled: bool,
        qq_type_two_enabled: bool,
    ) -> Self {
        Self {
            login: WechatQrLoginCoordinator::new(client),
            credential: Arc::new(Mutex::new(QqCredentialOwner::default())),
            active_desktop_quick_login: Arc::new(Mutex::new(None)),
            next_restore_verification: AtomicU32::new(1),
            active_restore_verification: Mutex::new(None),
            consumed_credential_transfer_sessions: Mutex::new(HashSet::new()),
            cdn_dispatch_cache: tokio::sync::Mutex::new(None),
            media_cache: tokio::sync::Mutex::new(provider_api::MediaResolutionCache::default()),
            omitted_track_recovery: Mutex::new(OmittedTrackRecoveryState::default()),
            direct_track_like: Mutex::new(DirectTrackLikeState::default()),
            refresh_activation: QqRefreshActivation {
                wechat: wechat_enabled,
                qq_type_two: qq_type_two_enabled,
            },
            next_refresh_reservation: AtomicU32::new(1),
            refresh: Mutex::new(QqRefreshCoordinatorState::Idle),
        }
    }

    /// Bounded, single-flight, session-generation-scoped exact detail recovery
    /// for playlist rows that failed `SongMid` validation while carrying valid
    /// numeric `(track_id, song_type)`.
    ///
    /// Recovery never performs fuzzy title/artist substitution, never invents
    /// MIDs, caps per-call remote lookups at
    /// `MAX_OMITTED_TRACK_RECOVERY_BUDGET`, stops immediately on rate limits,
    /// and discards stale results if the provider session generation changes.
    pub async fn recover_omitted_tracks(
        &self,
        candidates: &[QqMusicOmittedTrackCandidate],
        max_requests: usize,
    ) -> Vec<(usize, TrackSummary)>
    where
        T: HttpTransport,
    {
        let budget = max_requests.min(MAX_OMITTED_TRACK_RECOVERY_BUDGET);
        if candidates.is_empty() || budget == 0 {
            return Vec::new();
        }
        let generation = credential_guard(&self.credential).generation();
        let mut recovered = Vec::new();
        let mut requests_spent = 0_usize;

        for candidate in candidates {
            if credential_guard(&self.credential).generation() != generation {
                break;
            }
            let key = (candidate.track_id(), candidate.song_type());
            let action =
                self.plan_omitted_track_lookup(generation, key, &mut requests_spent, budget);
            match action {
                OmittedTrackLookupAction::Cached(Some(track)) => {
                    recovered.push((candidate.raw_index(), *track));
                }
                OmittedTrackLookupAction::Cached(None)
                | OmittedTrackLookupAction::BudgetExhausted => {}
                OmittedTrackLookupAction::Wait(receiver) => {
                    if let Some(track) = Self::await_omitted_track_recovery(receiver).await
                        && credential_guard(&self.credential).generation() == generation
                    {
                        recovered.push((candidate.raw_index(), track));
                    }
                }
                OmittedTrackLookupAction::Fetch(sender) => {
                    let (track, rate_limited) = self
                        .fetch_omitted_track_recovery(generation, *candidate, sender)
                        .await;
                    if credential_guard(&self.credential).generation() == generation
                        && let Some(track) = track
                    {
                        recovered.push((candidate.raw_index(), track));
                    }
                    if rate_limited {
                        break;
                    }
                }
            }
        }
        recovered
    }

    fn plan_omitted_track_lookup(
        &self,
        generation: u64,
        key: OmittedTrackRecoveryKey,
        requests_spent: &mut usize,
        budget: usize,
    ) -> OmittedTrackLookupAction {
        let mut state = self
            .omitted_track_recovery
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reset_if_generation_changed(generation);
        if let Some(cached) = state.resolved.get(&key) {
            return OmittedTrackLookupAction::Cached(cached.clone().map(Box::new));
        }
        if let Some(waiter) = state.in_flight.get(&key) {
            if waiter.has_changed().is_ok() {
                return OmittedTrackLookupAction::Wait(waiter.clone());
            }
            state.in_flight.remove(&key);
        }
        if *requests_spent >= budget {
            return OmittedTrackLookupAction::BudgetExhausted;
        }
        *requests_spent += 1;
        let (sender, receiver) = tokio::sync::watch::channel(OmittedTrackRecoverySignal::Pending);
        state.in_flight.insert(key, receiver);
        OmittedTrackLookupAction::Fetch(sender)
    }

    async fn await_omitted_track_recovery(
        mut receiver: OmittedTrackRecoveryWaiter,
    ) -> Option<TrackSummary> {
        let current = receiver.borrow().clone();
        let signal = match current {
            OmittedTrackRecoverySignal::Pending => {
                if receiver.changed().await.is_ok() {
                    receiver.borrow().clone()
                } else {
                    OmittedTrackRecoverySignal::Unrecoverable
                }
            }
            done => done,
        };
        match signal {
            OmittedTrackRecoverySignal::Recovered(track) => Some(*track),
            OmittedTrackRecoverySignal::Pending | OmittedTrackRecoverySignal::Unrecoverable => None,
        }
    }

    async fn fetch_omitted_track_recovery(
        &self,
        generation: u64,
        candidate: QqMusicOmittedTrackCandidate,
        sender: tokio::sync::watch::Sender<OmittedTrackRecoverySignal>,
    ) -> (Option<TrackSummary>, bool)
    where
        T: HttpTransport,
    {
        let key = (candidate.track_id(), candidate.song_type());
        let mut guard = InFlightOmittedRecoveryGuard {
            state: &self.omitted_track_recovery,
            generation,
            key,
            completed: false,
        };
        let outcome = self
            .client()
            .recover_omitted_track_by_identity(candidate.track_id(), candidate.song_type())
            .await;
        let rate_limited = matches!(outcome, Err(QqMusicTrackDetailError::RateLimited { .. }));
        let cacheable_result = match outcome {
            Ok(Some(track)) => Some(map_track_summary(&track).ok()),
            Ok(None)
            | Err(
                QqMusicTrackDetailError::IdentityMismatch
                | QqMusicTrackDetailError::InvalidTrack { .. },
            ) => Some(None),
            Err(_) => None,
        };
        let resolved_track = cacheable_result.clone().flatten();
        {
            let mut state = self
                .omitted_track_recovery
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.generation == generation {
                state.in_flight.remove(&key);
                if let Some(entry) = cacheable_result
                    && state.resolved.len() < MAX_OMITTED_TRACK_RECOVERY_CACHE_ENTRIES
                {
                    state.resolved.insert(key, entry);
                }
            }
            guard.completed = true;
        }
        let signal = match resolved_track.clone() {
            Some(track) => OmittedTrackRecoverySignal::Recovered(Box::new(track)),
            None => OmittedTrackRecoverySignal::Unrecoverable,
        };
        let _ = sender.send(signal);
        (resolved_track, rate_limited)
    }

    #[must_use]
    pub fn client(&self) -> &QqMusicClient<T> {
        self.login.client()
    }

    #[must_use]
    pub const fn media_source_resolver(&self) -> QqMusicMediaSourceResolver<'_, T> {
        QqMusicMediaSourceResolver { provider: self }
    }

    #[must_use]
    pub fn has_authenticated_credential(&self) -> bool {
        matches!(
            *credential_guard(&self.credential),
            QqMusicCredentialState::Authenticated(_, _)
        )
    }

    fn authenticated_account_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, AccountSummaryError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(AccountSummaryError::AuthenticationRequired)
    }

    /// A read from generation G can finish after the one shared refresh has
    /// already installed generation G+1. Only that exact, successful refresh
    /// is allowed to turn the late rejection back into a continuation signal;
    /// logout, account replacement and an unrelated later refresh remain
    /// `Replaced`.
    fn snapshot_was_just_refreshed(
        &self,
        state: &CredentialGuard<'_>,
        snapshot: &QqCredentialSnapshot,
    ) -> bool {
        let QqMusicCredentialState::Authenticated(current, _) = &**state else {
            return false;
        };
        if state.generation() <= snapshot.generation
            || !current.same_account_as(&snapshot.credential)
        {
            return false;
        }
        matches!(
            &*refresh_guard(&self.refresh),
            QqRefreshCoordinatorState::Completed {
                source_generation,
                installed_generation: Some(installed_generation),
                result: Ok(()),
            } if *source_generation == snapshot.generation
                && *installed_generation == state.generation()
        )
    }

    fn finish_account_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), AccountSummaryError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(AccountSummaryError::CredentialRejected);
            }
            return Err(AccountSummaryError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=account action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(AccountSummaryError::CredentialRejected);
        }
        Ok(())
    }

    fn authenticated_credential(&self) -> Result<QqCredentialSnapshot, UserLibraryError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(UserLibraryError::AuthenticationRequired)
    }

    fn finish_library_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), UserLibraryError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(UserLibraryError::CredentialRejected);
            }
            return Err(UserLibraryError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=library action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(UserLibraryError::CredentialRejected);
        }
        Ok(())
    }

    fn media_credential(&self) -> Result<Option<QqCredentialSnapshot>, MediaResolutionError> {
        let state = credential_guard(&self.credential);
        match &*state {
            QqMusicCredentialState::Authenticated(credential, _) => {
                Ok(Some(QqCredentialSnapshot {
                    credential: credential.clone(),
                    generation: state.generation(),
                }))
            }
            QqMusicCredentialState::SignedOut => Ok(None),
            QqMusicCredentialState::PendingVerification(_)
            | QqMusicCredentialState::LocallyExpired(_)
            | QqMusicCredentialState::ContinuationRequired(_) => {
                Err(MediaResolutionError::AuthenticationRequired)
            }
        }
    }

    fn media_generation(&self) -> u64 {
        credential_guard(&self.credential).generation()
    }
    fn check_media_generation(&self, generation: u64) -> Result<(), MediaResolutionError> {
        if self.media_generation() == generation {
            Ok(())
        } else {
            Err(MediaResolutionError::Replaced)
        }
    }

    async fn cached_cdn_dispatch(&self) -> Result<QqMusicCdnDispatch, QqMusicMediaError<T::Error>>
    where
        T: HttpTransport,
    {
        let joined = self.cdn_dispatch_cache.try_lock().is_err();
        let mut cache = self.cdn_dispatch_cache.lock().await;
        let now = tokio::time::Instant::now();
        if let Some(entry) = cache.as_ref()
            && entry.valid_until > now
        {
            provider_diagnostic(format_args!(
                "operation=media_dispatch phase=resolve cache=hit \
                 single_flight_join={joined} network_requests=0 outcome=success"
            ));
            return Ok(entry.dispatch.clone());
        }

        // Holding this narrow provider-owned lock across the one dispatch
        // request makes concurrent media resolves a single flight. The cache
        // contains only public CDN roots and server TTLs: never a vkey, media
        // URL or credential, and it is never persisted.
        provider_diagnostic(format_args!(
            "operation=media_dispatch phase=request_started cache=miss \
             single_flight_join={joined} network_requests=1"
        ));
        let dispatch = match self.client().cdn_dispatch().await {
            Ok(dispatch) => dispatch,
            Err(error) => {
                provider_diagnostic(format_args!(
                    "operation=media_dispatch phase=request_finished cache=miss \
                     single_flight_join={joined} network_requests=1 outcome=failure"
                ));
                return Err(error);
            }
        };
        let valid_for_seconds = dispatch
            .expiration_seconds()
            .min(dispatch.refresh_after_seconds())
            .min(dispatch.cache_for_seconds());
        if valid_for_seconds == 0 {
            *cache = None;
        } else {
            *cache = Some(CdnDispatchCacheEntry {
                dispatch: dispatch.clone(),
                valid_until: now + std::time::Duration::from_secs(u64::from(valid_for_seconds)),
            });
        }
        provider_diagnostic(format_args!(
            "operation=media_dispatch phase=request_finished cache=miss \
             single_flight_join={joined} network_requests=1 outcome=success"
        ));
        Ok(dispatch)
    }

    fn finish_media_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), MediaResolutionError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(MediaResolutionError::CredentialRejected);
            }
            return Err(MediaResolutionError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=media action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(MediaResolutionError::CredentialRejected);
        }
        Ok(())
    }

    fn lyrics_credential(&self) -> Option<QqCredentialSnapshot> {
        credential_guard(&self.credential).snapshot()
    }

    fn finish_lyrics_await(
        &self,
        candidate: Option<&QqCredentialSnapshot>,
        rejected: bool,
    ) -> Result<(), LyricsError> {
        let Some(candidate) = candidate else {
            return if rejected {
                Err(LyricsError::AuthenticationRequired)
            } else {
                Ok(())
            };
        };
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(LyricsError::CredentialRejected);
            }
            return Err(LyricsError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=lyrics action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(LyricsError::CredentialRejected);
        }
        Ok(())
    }

    fn authenticated_radar_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, RadarRecommendationError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(RadarRecommendationError::AuthenticationRequired)
    }

    fn finish_radar_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), RadarRecommendationError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(RadarRecommendationError::CredentialRejected);
            }
            return Err(RadarRecommendationError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=radar action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(RadarRecommendationError::CredentialRejected);
        }
        Ok(())
    }

    fn authenticated_daily_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, DailyRecommendationError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(DailyRecommendationError::AuthenticationRequired)
    }

    fn finish_daily_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), DailyRecommendationError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(DailyRecommendationError::CredentialRejected);
            }
            return Err(DailyRecommendationError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=daily action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(DailyRecommendationError::CredentialRejected);
        }
        Ok(())
    }

    fn authenticated_personalized_playlists_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, PersonalizedPlaylistsError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(PersonalizedPlaylistsError::AuthenticationRequired)
    }

    fn finish_personalized_playlists_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), PersonalizedPlaylistsError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(PersonalizedPlaylistsError::CredentialRejected);
            }
            return Err(PersonalizedPlaylistsError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=personalized_playlists action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(PersonalizedPlaylistsError::CredentialRejected);
        }
        Ok(())
    }

    fn authenticated_personalized_tracks_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, PersonalizedTracksError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(PersonalizedTracksError::AuthenticationRequired)
    }

    fn finish_personalized_tracks_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), PersonalizedTracksError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(PersonalizedTracksError::CredentialRejected);
            }
            return Err(PersonalizedTracksError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=personalized_tracks action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(PersonalizedTracksError::CredentialRejected);
        }
        Ok(())
    }

    /// Returns a cloned startup candidate for server verification or a future
    /// refresh decision. Authenticated QR credentials are intentionally not
    /// exposed through this restore-only accessor.
    #[must_use]
    pub fn restored_credential(&self) -> Option<(QqMusicCredentialRestoreState, Credential)> {
        match &*credential_guard(&self.credential) {
            QqMusicCredentialState::PendingVerification(credential) => Some((
                QqMusicCredentialRestoreState::VerificationRequired,
                credential.clone(),
            )),
            QqMusicCredentialState::LocallyExpired(credential) => Some((
                QqMusicCredentialRestoreState::LocallyExpired,
                credential.clone(),
            )),
            QqMusicCredentialState::SignedOut
            | QqMusicCredentialState::ContinuationRequired(_)
            | QqMusicCredentialState::Authenticated(_, _) => None,
        }
    }

    /// Reserves exact cancellation authority for one server-verification
    /// attempt. A newer reservation supersedes the older ID.
    #[must_use]
    pub fn reserve_restored_credential_verification(&self) -> Option<u32> {
        if !matches!(
            *credential_guard(&self.credential),
            QqMusicCredentialState::PendingVerification(_)
        ) {
            return None;
        }
        let attempt_id = self
            .next_restore_verification
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |current| {
                Some(if current == u32::MAX { 1 } else { current + 1 })
            })
            .unwrap_or_else(std::convert::identity);
        *restore_verification_guard(&self.active_restore_verification) = Some(attempt_id);
        Some(attempt_id)
    }

    /// Cancels only the matching verification attempt while retaining the
    /// candidate for an explicit retry.
    #[must_use]
    pub fn cancel_restored_credential_verification(&self, attempt_id: u32) -> bool {
        let mut active = restore_verification_guard(&self.active_restore_verification);
        if *active != Some(attempt_id) {
            return false;
        }
        *active = None;
        true
    }

    /// Cancels the currently creating or active QR generation.
    ///
    /// Higher layers should prefer a generation-specific session cancellation
    /// handle after QR creation completes.
    #[must_use]
    pub fn cancel_active_authentication(&self) -> bool {
        self.login.cancel_active()
    }

    /// Cancels local authentication work and removes every retained QQ Music
    /// credential state from this process. Platform-vault cleanup remains the
    /// responsibility of the application edge.
    pub fn sign_out(&self) {
        self.login.cancel_active();
        if let Some(active) = self
            .active_desktop_quick_login
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            active.store(false, Ordering::SeqCst);
        }
        let mut credential = credential_guard(&self.credential);
        let mut verification = restore_verification_guard(&self.active_restore_verification);
        credential.replace(QqMusicCredentialState::SignedOut);
        *verification = None;
        drop(verification);
        drop(credential);
        self.clear_direct_track_like_state();
    }

    fn clear_direct_track_like_state(&self) {
        let mut state = self
            .direct_track_like
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.clear();
    }

    fn authenticated_direct_like_credential(
        &self,
    ) -> Result<QqCredentialSnapshot, QqMusicDirectTrackLikeStatusError> {
        credential_guard(&self.credential)
            .snapshot()
            .ok_or(QqMusicDirectTrackLikeStatusError::AuthenticationRequired)
    }

    fn finish_direct_like_await(
        &self,
        candidate: &QqCredentialSnapshot,
        rejected: bool,
    ) -> Result<(), QqMusicDirectTrackLikeStatusError> {
        let mut state = credential_guard(&self.credential);
        let still_current = state.matches_snapshot(candidate);
        if !still_current {
            if rejected && self.snapshot_was_just_refreshed(&state, candidate) {
                return Err(QqMusicDirectTrackLikeStatusError::CredentialRejected);
            }
            return Err(QqMusicDirectTrackLikeStatusError::Replaced);
        }
        if rejected {
            session_diagnostic(format_args!(
                "phase=read_rejection owner=track_like_status action=continuation_required login_type={}",
                qq_login_type_label(candidate.credential.login_type())
            ));
            state.mark_continuation_required(candidate);
            return Err(QqMusicDirectTrackLikeStatusError::CredentialRejected);
        }
        Ok(())
    }

    fn current_direct_track_like_mutation_revision(&self, generation: u64) -> u64 {
        let mut state = self
            .direct_track_like
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reset_if_generation_changed(generation);
        state.mutation_revision
    }

    fn plan_direct_track_like_lookup(
        &self,
        generation: u64,
        song_mid: &str,
    ) -> DirectTrackLikeLookupAction {
        let now = tokio::time::Instant::now();
        let mut state = self
            .direct_track_like
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reset_if_generation_changed(generation);
        if let Some((status, from_override)) = state.lookup_cached(now, song_mid) {
            return DirectTrackLikeLookupAction::Cached {
                status,
                from_override,
            };
        }
        if let Some((_, waiter)) = state.in_flight.get(song_mid) {
            if waiter.has_changed().is_ok() {
                return DirectTrackLikeLookupAction::Wait(waiter.clone());
            }
            state.in_flight.remove(song_mid);
        }
        state.in_flight_sequence = state.in_flight_sequence.saturating_add(1);
        let token = state.in_flight_sequence;
        let mutation_revision = state.mutation_revision;
        let (sender, receiver) = tokio::sync::watch::channel(DirectTrackLikeSignal::Pending);
        state
            .in_flight
            .insert(song_mid.to_owned(), (token, receiver));
        DirectTrackLikeLookupAction::Fetch {
            sender,
            token,
            mutation_revision,
        }
    }

    fn record_direct_track_like_outcome(
        &self,
        generation: u64,
        song_mid: &str,
        status: QqMusicTrackLikeStatus,
        is_confirmed_override: bool,
        bypass_cache: bool,
        expected_mutation_revision: Option<u64>,
    ) {
        let now = tokio::time::Instant::now();
        let mut state = self
            .direct_track_like
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reset_if_generation_changed(generation);
        if expected_mutation_revision.is_some_and(|expected| state.mutation_revision != expected) {
            return;
        }
        match status {
            QqMusicTrackLikeStatus::Liked => {
                if is_confirmed_override {
                    state.record_confirmed(now, song_mid, true);
                } else {
                    if bypass_cache {
                        state.confirmed_overrides.remove(song_mid);
                    }
                    state.record_direct(now, song_mid, true);
                }
            }
            QqMusicTrackLikeStatus::NotLiked => {
                if is_confirmed_override {
                    state.record_confirmed(now, song_mid, false);
                } else {
                    if bypass_cache {
                        state.confirmed_overrides.remove(song_mid);
                    }
                    state.record_direct(now, song_mid, false);
                }
            }
            QqMusicTrackLikeStatus::Unknown => {}
        }
    }

    fn evict_direct_track_like_target(&self, generation: u64, song_mid: &str) {
        let mut state = self
            .direct_track_like
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reset_if_generation_changed(generation);
        state.evict_target(song_mid);
    }

    /// Exports the current credential as a short-lived, versioned secret
    /// document for the platform secure-storage adapter.
    ///
    /// # Errors
    ///
    /// Returns a serialization error without exposing credential content.
    pub fn encode_authenticated_credential(
        &self,
    ) -> Result<Option<Vec<u8>>, CredentialPersistenceError> {
        let credential = credential_guard(&self.credential);
        match &*credential {
            QqMusicCredentialState::Authenticated(credential, _) => {
                credential.encode_for_secure_storage().map(Some)
            }
            QqMusicCredentialState::SignedOut
            | QqMusicCredentialState::PendingVerification(_)
            | QqMusicCredentialState::LocallyExpired(_)
            | QqMusicCredentialState::ContinuationRequired(_) => Ok(None),
        }
    }

    /// Creates a short-lived encrypted transfer package from the current
    /// authenticated credential. This is a protocol experiment primitive, not
    /// a product pairing flow.
    ///
    /// # Errors
    ///
    /// Requires an authenticated credential and maps crypto failures without
    /// exposing account or key material.
    pub fn encode_authenticated_credential_transfer(
        &self,
        issued_at_unix_seconds: u64,
    ) -> Result<CredentialTransferPackage, QqMusicCredentialTransferError> {
        let credential = credential_guard(&self.credential);
        let QqMusicCredentialState::Authenticated(credential, _) = &*credential else {
            return Err(QqMusicCredentialTransferError::NoAuthenticatedCredential);
        };
        export_encrypted_credential_bundle(credential, issued_at_unix_seconds)
            .map_err(QqMusicCredentialTransferError::Transfer)
    }

    /// Imports a single-use encrypted transfer as an unauthenticated candidate.
    /// The caller must reserve and complete the existing server-verification
    /// flow before the provider exposes any authenticated capability.
    ///
    /// # Errors
    ///
    /// Malformed, expired, tampered, or replayed transfers leave the current
    /// credential state unchanged.
    pub fn restore_credential_from_transfer(
        &self,
        encrypted_bundle: &[u8],
        transfer_secret: &[u8],
        now_unix_seconds: u64,
    ) -> Result<QqMusicCredentialRestoreState, QqMusicCredentialTransferError> {
        let imported =
            import_encrypted_credential_bundle(encrypted_bundle, transfer_secret, now_unix_seconds)
                .map_err(QqMusicCredentialTransferError::Transfer)?;
        let session_id = imported.session_id().to_owned();
        let plan =
            CredentialRestorePlan::from_loaded(Some(imported.into_credential()), now_unix_seconds);
        let (state, result) = match plan {
            CredentialRestorePlan::SignedOut => unreachable!("import always contains a credential"),
            CredentialRestorePlan::VerifyWithServer(credential) => (
                QqMusicCredentialState::PendingVerification(credential),
                QqMusicCredentialRestoreState::VerificationRequired,
            ),
            CredentialRestorePlan::LocallyExpired(credential) => (
                QqMusicCredentialState::LocallyExpired(credential),
                QqMusicCredentialRestoreState::LocallyExpired,
            ),
        };

        let mut consumed = self
            .consumed_credential_transfer_sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !consumed.insert(session_id) {
            return Err(QqMusicCredentialTransferError::AlreadyConsumed);
        }
        credential_guard(&self.credential).replace(state);
        *restore_verification_guard(&self.active_restore_verification) = None;
        Ok(result)
    }

    /// Loads an optional versioned credential document and classifies the next
    /// action without treating the credential as authenticated.
    ///
    /// # Errors
    ///
    /// Returns a diagnostics-safe persistence error and leaves the previous
    /// in-memory state unchanged when the document is malformed or invalid.
    pub fn restore_credential_from_secure_storage(
        &self,
        secret_bytes: Option<&[u8]>,
        now_unix_seconds: u64,
    ) -> Result<QqMusicCredentialRestoreState, CredentialPersistenceError> {
        let credential = secret_bytes
            .map(Credential::decode_from_secure_storage)
            .transpose()?;
        let plan = CredentialRestorePlan::from_loaded(credential, now_unix_seconds);
        let (state, result) = match plan {
            CredentialRestorePlan::SignedOut => (
                QqMusicCredentialState::SignedOut,
                QqMusicCredentialRestoreState::SignedOut,
            ),
            CredentialRestorePlan::VerifyWithServer(credential) => (
                QqMusicCredentialState::PendingVerification(credential),
                QqMusicCredentialRestoreState::VerificationRequired,
            ),
            CredentialRestorePlan::LocallyExpired(credential) => (
                QqMusicCredentialState::LocallyExpired(credential),
                QqMusicCredentialRestoreState::LocallyExpired,
            ),
        };
        credential_guard(&self.credential).replace(state);
        *restore_verification_guard(&self.active_restore_verification) = None;
        Ok(result)
    }
}

impl<T> QqMusicProvider<T>
where
    T: HttpTransport,
{
    /// Starts or joins the one QQ-specific refresh decision for the current
    /// credential generation. The returned stage document is opaque and must
    /// be durably written before candidate verification.
    ///
    /// # Errors
    ///
    /// Returns a typed refresh failure when the gate is disabled, the current
    /// generation is not eligible, the bounded request fails, or another
    /// authentication action supersedes this decision.
    #[allow(clippy::too_many_lines)]
    pub async fn prepare_credential_refresh(
        &self,
        trigger: QqMusicRefreshTrigger,
    ) -> Result<QqMusicRefreshPrepareResult, QqMusicRefreshFailure> {
        if !self.refresh_activation.any() {
            if matches!(trigger, QqMusicRefreshTrigger::AuthenticatedReadRejection) {
                let mut credential = credential_guard(&self.credential);
                if matches!(
                    &*credential,
                    QqMusicCredentialState::ContinuationRequired(_)
                ) {
                    credential.replace(QqMusicCredentialState::SignedOut);
                }
            }
            return Err(QqMusicRefreshFailure::ProductionGateDisabled);
        }

        loop {
            if matches!(trigger, QqMusicRefreshTrigger::AuthenticatedReadRejection) {
                let completed_generations = {
                    let refresh = refresh_guard(&self.refresh);
                    match &*refresh {
                        QqRefreshCoordinatorState::Completed {
                            source_generation,
                            installed_generation: Some(installed_generation),
                            result: Ok(()),
                        } => Some((*source_generation, *installed_generation)),
                        _ => None,
                    }
                };
                if let Some((source_generation, installed_generation)) = completed_generations {
                    let credential = credential_guard(&self.credential);
                    if installed_generation > source_generation
                        && credential.generation() == installed_generation
                        && matches!(&*credential, QqMusicCredentialState::Authenticated(_, _))
                    {
                        return Ok(QqMusicRefreshPrepareResult {
                            state: QqMusicRefreshPrepareState::ReusedNewGeneration,
                            preparation: None,
                        });
                    }
                }
            }

            let source = {
                let state = credential_guard(&self.credential);
                let credential = match (&*state, trigger) {
                    (
                        QqMusicCredentialState::ContinuationRequired(credential)
                        | QqMusicCredentialState::LocallyExpired(credential),
                        _,
                    ) => credential,
                    (
                        QqMusicCredentialState::Authenticated(credential, _),
                        QqMusicRefreshTrigger::Checkpoint { now_unix_seconds },
                    ) if credential
                        .refresh_due_at(now_unix_seconds, QQ_REFRESH_SAFETY_WINDOW_SECONDS) =>
                    {
                        credential
                    }
                    (QqMusicCredentialState::Authenticated(_, _), _) => {
                        return Err(QqMusicRefreshFailure::NotDue);
                    }
                    (
                        QqMusicCredentialState::SignedOut
                        | QqMusicCredentialState::PendingVerification(_),
                        _,
                    ) => return Err(QqMusicRefreshFailure::NoCredential),
                };
                QqCredentialSnapshot {
                    credential: credential.clone(),
                    generation: state.generation(),
                }
            };

            let login_type = source.credential.login_type();
            let refresh_allowed = self.refresh_activation.allows(login_type);
            let source_secrets = source.credential.session_secrets();
            session_diagnostic(format_args!(
                "phase=refresh_prepare trigger={} login_type={} allowed={} openid_present={} refresh_token_present={} unionid_present={} refresh_key_present={} key_expiry_present={} refresh_expiry_present={}",
                refresh_trigger_label(trigger),
                qq_login_type_label(login_type),
                refresh_allowed,
                source_secrets.open_id().is_some(),
                source_secrets.refresh_token().is_some(),
                source_secrets.union_id().is_some(),
                source_secrets.refresh_key().is_some(),
                source.credential.expires_at_unix_seconds().is_some(),
                source.credential.refresh_expiry_value().is_some()
            ));
            if !refresh_allowed {
                if matches!(trigger, QqMusicRefreshTrigger::AuthenticatedReadRejection) {
                    let mut credential = credential_guard(&self.credential);
                    if credential.generation() == source.generation
                        && matches!(
                            &*credential,
                            QqMusicCredentialState::ContinuationRequired(_)
                        )
                    {
                        credential.replace(QqMusicCredentialState::SignedOut);
                    }
                }
                session_diagnostic(format_args!(
                    "phase=refresh_prepare trigger={} outcome=production_gate_disabled action={}",
                    refresh_trigger_label(trigger),
                    if matches!(trigger, QqMusicRefreshTrigger::AuthenticatedReadRejection) {
                        "signed_out"
                    } else {
                        "retained"
                    }
                ));
                return Err(QqMusicRefreshFailure::ProductionGateDisabled);
            }

            let wait = {
                let mut refresh = refresh_guard(&self.refresh);
                match &*refresh {
                    QqRefreshCoordinatorState::Active(active)
                        if active.source_generation == source.generation =>
                    {
                        Some(Arc::clone(&active.completed).notified_owned())
                    }
                    QqRefreshCoordinatorState::Completed {
                        source_generation,
                        result,
                        ..
                    } if *source_generation == source.generation => {
                        return match result {
                            Ok(()) => Ok(QqMusicRefreshPrepareResult {
                                state: QqMusicRefreshPrepareState::ReusedNewGeneration,
                                preparation: None,
                            }),
                            Err(failure) => Err(*failure),
                        };
                    }
                    _ => {
                        let reservation_id = self
                            .next_refresh_reservation
                            .try_update(Ordering::SeqCst, Ordering::SeqCst, |current| {
                                Some(if current == u32::MAX { 1 } else { current + 1 })
                            })
                            .unwrap_or_else(std::convert::identity);
                        *refresh =
                            QqRefreshCoordinatorState::Active(Box::new(QqRefreshReservation {
                                id: reservation_id,
                                source_generation: source.generation,
                                source: source.credential.clone(),
                                candidate: source.credential.clone(),
                                verified: false,
                                completed: Arc::new(tokio::sync::Notify::new()),
                            }));
                        None
                    }
                }
            };
            if let Some(completed) = wait {
                completed.await;
                continue;
            }

            let refreshed = self.client().refresh_credential(&source).await;
            let candidate = match refreshed {
                Ok(candidate) => candidate,
                Err(error) => {
                    let failure = map_refresh_error(error);
                    session_diagnostic(format_args!(
                        "phase=refresh_request trigger={} outcome=failure failure={failure:?}",
                        refresh_trigger_label(trigger)
                    ));
                    self.finish_refresh_failure(source.generation, failure);
                    return Err(failure);
                }
            };
            let Ok(rotation) =
                CredentialRotation::new(source.credential.clone(), candidate.clone())
            else {
                let failure = QqMusicRefreshFailure::ReauthenticationRequired;
                self.finish_refresh_failure(source.generation, failure);
                return Err(failure);
            };
            let Ok(staged_secret_bytes) = rotation.encode_for_secure_storage() else {
                let failure = QqMusicRefreshFailure::InvalidResponse;
                self.finish_refresh_failure(source.generation, failure);
                return Err(failure);
            };

            let credential = credential_guard(&self.credential);
            let mut refresh = refresh_guard(&self.refresh);
            let QqRefreshCoordinatorState::Active(active) = &mut *refresh else {
                return Err(QqMusicRefreshFailure::Replaced);
            };
            let still_current = active.source_generation == source.generation
                && active.source == source.credential
                && credential.matches_snapshot(&source);
            if !still_current {
                let completed = Arc::clone(&active.completed);
                *refresh = QqRefreshCoordinatorState::Completed {
                    source_generation: source.generation,
                    installed_generation: None,
                    result: Err(QqMusicRefreshFailure::Replaced),
                };
                completed.notify_waiters();
                return Err(QqMusicRefreshFailure::Replaced);
            }
            let candidate_secrets = candidate.session_secrets();
            session_diagnostic(format_args!(
                "phase=refresh_request trigger={} outcome=candidate_ready candidate_openid_present={} candidate_refresh_token_present={} candidate_unionid_present={} candidate_refresh_key_present={} candidate_encrypted_uin_present={} candidate_next_refreshable={}",
                refresh_trigger_label(trigger),
                candidate_secrets.open_id().is_some(),
                candidate_secrets.refresh_token().is_some(),
                candidate_secrets.union_id().is_some(),
                candidate_secrets.refresh_key().is_some(),
                candidate_secrets.encrypted_uin().is_some(),
                validate_credential_refresh_material(&candidate).is_ok(),
            ));
            active.candidate = candidate;
            return Ok(QqMusicRefreshPrepareResult {
                state: QqMusicRefreshPrepareState::Candidate,
                preparation: Some(QqMusicRefreshPreparation {
                    reservation_id: active.id,
                    staged_secret_bytes,
                }),
            });
        }
    }

    /// Verifies a durably staged candidate without installing it. The returned
    /// opaque bytes are suitable for the current vault slot.
    ///
    /// # Errors
    ///
    /// Returns a typed verification or replacement failure when the reservation
    /// is stale, the candidate is rejected, or the bounded verification fails.
    pub async fn verify_staged_refresh_candidate(
        &self,
        reservation_id: u32,
    ) -> Result<Vec<u8>, QqMusicRefreshFailure> {
        let (source_generation, source, candidate) = {
            let refresh = refresh_guard(&self.refresh);
            let QqRefreshCoordinatorState::Active(active) = &*refresh else {
                return Err(QqMusicRefreshFailure::Replaced);
            };
            if active.id != reservation_id {
                return Err(QqMusicRefreshFailure::Replaced);
            }
            (
                active.source_generation,
                active.source.clone(),
                active.candidate.clone(),
            )
        };

        let verification = self.client().verify_credential(&candidate).await;
        let failure = match verification {
            Ok(_) => None,
            Err(CredentialVerificationError::Rejected { .. }) => {
                Some(QqMusicRefreshFailure::ReauthenticationRequired)
            }
            Err(error) => Some(match map_verification_error(&error) {
                AuthenticationError::Network => QqMusicRefreshFailure::Network,
                AuthenticationError::ServiceUnavailable
                | AuthenticationError::Cancelled
                | AuthenticationError::SessionClosed
                | AuthenticationError::SessionFinished
                | AuthenticationError::TimedOut
                | AuthenticationError::TooManyNetworkFailures
                | AuthenticationError::SecurityVerificationRequired
                | AuthenticationError::SecondaryVerificationRequired => {
                    QqMusicRefreshFailure::ServiceUnavailable
                }
                AuthenticationError::InvalidResponse => QqMusicRefreshFailure::InvalidResponse,
                AuthenticationError::Rejected => QqMusicRefreshFailure::ReauthenticationRequired,
                AuthenticationError::Replaced => QqMusicRefreshFailure::Replaced,
            }),
        };

        let mut credential = credential_guard(&self.credential);
        let mut refresh = refresh_guard(&self.refresh);
        let QqRefreshCoordinatorState::Active(active) = &mut *refresh else {
            return Err(QqMusicRefreshFailure::Replaced);
        };
        if active.id != reservation_id
            || active.source_generation != source_generation
            || active.source != source
            || credential.generation() != source_generation
            || !matches!(
                &*credential,
                QqMusicCredentialState::Authenticated(current, _)
                    | QqMusicCredentialState::ContinuationRequired(current)
                    | QqMusicCredentialState::LocallyExpired(current)
                    if current == &source
            )
        {
            return Err(QqMusicRefreshFailure::Replaced);
        }
        if let Some(failure) = failure {
            session_diagnostic(format_args!(
                "phase=refresh_verify outcome=failure failure={failure:?}"
            ));
            let completed = Arc::clone(&active.completed);
            if failure == QqMusicRefreshFailure::ReauthenticationRequired {
                credential.replace(QqMusicCredentialState::SignedOut);
            }
            *refresh = QqRefreshCoordinatorState::Completed {
                source_generation,
                installed_generation: None,
                result: Err(failure),
            };
            completed.notify_waiters();
            return Err(failure);
        }
        let Ok(encoded) = candidate.encode_for_secure_storage() else {
            let completed = Arc::clone(&active.completed);
            *refresh = QqRefreshCoordinatorState::Completed {
                source_generation,
                installed_generation: None,
                result: Err(QqMusicRefreshFailure::InvalidResponse),
            };
            completed.notify_waiters();
            return Err(QqMusicRefreshFailure::InvalidResponse);
        };
        active.verified = true;
        Ok(encoded)
    }

    /// Installs a verified candidate only after Flutter has durably published
    /// its opaque bytes as the current credential.
    ///
    /// # Errors
    ///
    /// Returns `Replaced` when the reservation is not verified or its exact
    /// source generation/account is no longer current.
    pub fn commit_staged_refresh_candidate(
        &self,
        reservation_id: u32,
    ) -> Result<(), QqMusicRefreshFailure> {
        let mut credential = credential_guard(&self.credential);
        let mut refresh = refresh_guard(&self.refresh);
        let QqRefreshCoordinatorState::Active(active) = &*refresh else {
            return Err(QqMusicRefreshFailure::Replaced);
        };
        if active.id != reservation_id
            || !active.verified
            || credential.generation() != active.source_generation
            || !matches!(
                &*credential,
                QqMusicCredentialState::Authenticated(current, _)
                    | QqMusicCredentialState::ContinuationRequired(current)
                    | QqMusicCredentialState::LocallyExpired(current)
                    if current == &active.source
            )
        {
            return Err(QqMusicRefreshFailure::Replaced);
        }
        let source_generation = active.source_generation;
        let candidate = active.candidate.clone();
        let completed = Arc::clone(&active.completed);
        credential.replace(QqMusicCredentialState::authenticated(candidate));
        let installed_generation = credential.generation();
        *refresh = QqRefreshCoordinatorState::Completed {
            source_generation,
            installed_generation: Some(installed_generation),
            result: Ok(()),
        };
        completed.notify_waiters();
        Ok(())
    }

    /// Ends one in-process attempt after platform storage failure. The source
    /// credential remains recoverable and waiters observe the same outcome.
    ///
    /// # Errors
    ///
    /// Returns `Replaced` when the reservation is no longer the active flight.
    pub fn abort_credential_refresh(
        &self,
        reservation_id: u32,
    ) -> Result<(), QqMusicRefreshFailure> {
        let mut refresh = refresh_guard(&self.refresh);
        let QqRefreshCoordinatorState::Active(active) = &*refresh else {
            return Err(QqMusicRefreshFailure::Replaced);
        };
        if active.id != reservation_id {
            return Err(QqMusicRefreshFailure::Replaced);
        }
        let source_generation = active.source_generation;
        let completed = Arc::clone(&active.completed);
        *refresh = QqRefreshCoordinatorState::Completed {
            source_generation,
            installed_generation: None,
            result: Err(QqMusicRefreshFailure::StorageUnavailable),
        };
        completed.notify_waiters();
        Ok(())
    }

    fn finish_refresh_failure(&self, source_generation: u64, failure: QqMusicRefreshFailure) {
        let mut credential = credential_guard(&self.credential);
        let mut refresh = refresh_guard(&self.refresh);
        let QqRefreshCoordinatorState::Active(active) = &*refresh else {
            return;
        };
        if active.source_generation != source_generation {
            return;
        }
        let completed = Arc::clone(&active.completed);
        if matches!(
            failure,
            QqMusicRefreshFailure::ReauthenticationRequired
                | QqMusicRefreshFailure::NotRefreshable
                | QqMusicRefreshFailure::UnsupportedLoginType
        ) && credential.generation() == source_generation
        {
            credential.replace(QqMusicCredentialState::SignedOut);
        }
        *refresh = QqRefreshCoordinatorState::Completed {
            source_generation,
            installed_generation: None,
            result: Err(failure),
        };
        completed.notify_waiters();
    }

    /// Imports only a stage document that is bound to the current opaque
    /// credential. A different/no current credential makes the stage stale.
    ///
    /// # Errors
    ///
    /// Returns a redacted rotation/credential error for malformed, unsupported
    /// or cross-account stage documents.
    pub fn restore_staged_credential_rotation(
        &self,
        current_secret_bytes: Option<&[u8]>,
        staged_secret_bytes: &[u8],
        now_unix_seconds: u64,
    ) -> Result<QqMusicStagedRecoveryAction, CredentialRotationError> {
        let rotation = CredentialRotation::decode_from_secure_storage(staged_secret_bytes)?;
        let Some(current_bytes) = current_secret_bytes else {
            return Ok(QqMusicStagedRecoveryAction::Stale);
        };
        let current = Credential::decode_from_secure_storage(current_bytes)
            .map_err(CredentialRotationError::Credential)?;
        let (candidate, action) = if current == *rotation.candidate() {
            (current, QqMusicStagedRecoveryAction::VerifyCommittedCurrent)
        } else if current == *rotation.source() {
            (
                rotation.candidate().clone(),
                QqMusicStagedRecoveryAction::VerifyCandidate,
            )
        } else {
            return Ok(QqMusicStagedRecoveryAction::Stale);
        };
        let plan = CredentialRestorePlan::from_loaded(Some(candidate), now_unix_seconds);
        let state = match plan {
            CredentialRestorePlan::VerifyWithServer(credential)
            | CredentialRestorePlan::LocallyExpired(credential) => {
                QqMusicCredentialState::PendingVerification(credential)
            }
            CredentialRestorePlan::SignedOut => unreachable!("recovery has a candidate"),
        };
        credential_guard(&self.credential).replace(state);
        *restore_verification_guard(&self.active_restore_verification) = None;
        Ok(action)
    }

    /// Verifies the retained startup candidate and promotes it only if no
    /// newer authentication action has superseded that exact credential.
    ///
    /// # Errors
    ///
    /// Keeps credential rejection distinct from transient transport, service,
    /// and response-shape failures. Transient failures retain the candidate for
    /// an explicit retry; a verified rejection clears it.
    pub async fn verify_restored_credential(
        &self,
        attempt_id: u32,
    ) -> Result<(), AuthenticationError> {
        let candidate = {
            let state = credential_guard(&self.credential);
            let active = restore_verification_guard(&self.active_restore_verification);
            let QqMusicCredentialState::PendingVerification(candidate) = &*state else {
                return Err(AuthenticationError::Replaced);
            };
            if *active != Some(attempt_id) {
                return Err(AuthenticationError::Replaced);
            }
            candidate.clone()
        };

        let verification = self.client().verify_credential(&candidate).await;
        let mut state = credential_guard(&self.credential);
        let mut active = restore_verification_guard(&self.active_restore_verification);
        let still_current = *active == Some(attempt_id)
            && matches!(
                &*state,
                QqMusicCredentialState::PendingVerification(current) if current == &candidate
            );
        if !still_current {
            return Err(AuthenticationError::Replaced);
        }
        *active = None;

        match verification {
            Ok(_) => {
                state.replace(QqMusicCredentialState::authenticated(candidate));
                Ok(())
            }
            Err(CredentialVerificationError::Rejected { .. }) => {
                state.replace(QqMusicCredentialState::SignedOut);
                Err(AuthenticationError::Rejected)
            }
            Err(error) => Err(map_verification_error(&error)),
        }
    }
}

impl<T> MusicProvider for QqMusicProvider<T> {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: qq_music_provider_id(),
            display_name: "QQ Music".into(),
            capabilities: vec![
                ProviderCapability::Search,
                ProviderCapability::Catalog,
                ProviderCapability::Recommendations,
                ProviderCapability::Authentication,
                ProviderCapability::UserLibrary,
                ProviderCapability::RecentHistoryRead,
                ProviderCapability::TrackLikeMutation,
                ProviderCapability::AlbumFavoriteMutation,
                ProviderCapability::PlaylistTrackMutation,
                ProviderCapability::PlaylistCreation,
                ProviderCapability::PlaylistDeletion,
                ProviderCapability::PlaylistMutation,
                ProviderCapability::Lyrics,
                ProviderCapability::Comments,
                ProviderCapability::MusicVideo,
            ],
        }
    }
}

impl<T> TrackSearchProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = SearchError;

    async fn search_tracks(
        &self,
        query: String,
        page: u32,
        size: u32,
    ) -> Result<TrackSearchPage, Self::Error> {
        let response = self.client().search_tracks(&query, page, size).await;
        let page = response.as_ref().map_err(map_search_error)?;
        let mut omitted = page.omitted_track_count();
        let mut items = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_search_item(track) {
                Ok(item) => items.push(item),
                Err(()) => {
                    omitted = omitted.checked_add(1).ok_or(SearchError::InvalidResponse)?;
                }
            }
        }
        Ok(
            TrackSearchPage::new(page.page(), page.total(), page.has_more(), items)
                .with_omitted_item_count(omitted),
        )
    }
}

impl<T> ArtistSearchProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = SearchError;

    async fn search_artists(
        &self,
        query: String,
        page: u32,
        size: u32,
    ) -> Result<ArtistSearchPage, Self::Error> {
        let response = self.client().search_artists(&query, page, size).await;
        let page = response.as_ref().map_err(map_artist_search_error)?;
        let mut omitted = page.omitted_artist_count();
        let mut artists = Vec::with_capacity(page.artists().len());
        for artist in page.artists() {
            match map_artist_summary(artist) {
                Ok(artist) => artists.push(artist),
                Err(()) => omitted = omitted.checked_add(1).ok_or(SearchError::InvalidResponse)?,
            }
        }
        Ok(
            ArtistSearchPage::new(page.page(), page.total(), page.has_more(), artists)
                .with_omitted_artist_count(omitted),
        )
    }
}

impl<T> AlbumSearchProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = SearchError;

    async fn search_albums(
        &self,
        query: String,
        page: u32,
        size: u32,
    ) -> Result<AlbumSearchPage, Self::Error> {
        let response = self.client().search_albums(&query, page, size).await;
        let page = response.as_ref().map_err(map_album_search_error)?;
        let mut omitted = page.omitted_album_count();
        let mut albums = Vec::with_capacity(page.albums().len());
        for album in page.albums() {
            match map_album_summary(album) {
                Ok(album) => albums.push(album),
                Err(()) => omitted = omitted.checked_add(1).ok_or(SearchError::InvalidResponse)?,
            }
        }
        Ok(
            AlbumSearchPage::new(page.page(), page.total(), page.has_more(), albums)
                .with_omitted_album_count(omitted),
        )
    }
}

impl<T> PlaylistSearchProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = SearchError;

    async fn search_playlists(
        &self,
        query: String,
        page: u32,
        size: u32,
    ) -> Result<PlaylistSearchPage, Self::Error> {
        let response = self.client().search_playlists(&query, page, size).await;
        let page = response.as_ref().map_err(map_playlist_search_error)?;
        let mut omitted = page.omitted_playlist_count();
        let mut playlists = Vec::with_capacity(page.playlists().len());
        for playlist in page.playlists() {
            match map_playlist_search_summary(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(_) => omitted = omitted.checked_add(1).ok_or(SearchError::InvalidResponse)?,
            }
        }
        Ok(
            PlaylistSearchPage::new(page.page(), page.total(), page.has_more(), playlists)
                .with_omitted_playlist_count(omitted),
        )
    }
}

impl<T> AlbumTracksProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn album_tracks(
        &self,
        requested_id: AlbumId,
        offset: u32,
        size: u32,
    ) -> Result<AlbumTracksPage, Self::Error> {
        let catalog_mid = parse_album_mid(&requested_id)?;
        let response = self.client().album_tracks(catalog_mid, offset, size).await;
        let page = response.as_ref().map_err(map_album_tracks_error)?;
        let mut omitted = page.omitted_track_count();
        let mut tracks = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(
            AlbumTracksPage::new(page.offset(), page.total(), page.has_more(), tracks)
                .with_integrity(page.next_offset(), omitted),
        )
    }
}

impl<T> AlbumDetailsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn album_details(&self, requested_id: AlbumId) -> Result<AlbumDetails, Self::Error> {
        let catalog_mid = parse_album_mid(&requested_id)?;
        let response = self.client().album_details(catalog_mid).await;
        let details = response.as_ref().map_err(map_album_details_error)?;
        let album =
            map_album_summary(details.album()).map_err(|()| CatalogError::InvalidResponse)?;
        let artists = details
            .artists()
            .iter()
            .map(map_artist_summary)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|()| CatalogError::InvalidResponse)?;
        Ok(AlbumDetails::new(album, artists)
            .with_subtitle(details.subtitle().map(str::to_owned))
            .with_release_date(details.release_date().map(str::to_owned))
            .with_description(details.description().map(str::to_owned))
            .with_language(details.language().map(str::to_owned))
            .with_album_type(details.album_type().map(str::to_owned))
            .with_genre(details.genre().map(str::to_owned))
            .with_company(details.company().map(str::to_owned)))
    }
}

impl<T> ArtistTracksProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn artist_tracks(
        &self,
        requested_id: ArtistId,
        offset: u32,
        size: u32,
    ) -> Result<ArtistTracksPage, Self::Error> {
        let (numeric_id, artist_mid) = parse_artist_identity(&requested_id)?;
        let response = match numeric_id {
            Some(numeric_id) => {
                self.client()
                    .artist_tracks(numeric_id, artist_mid, offset, size)
                    .await
            }
            None => {
                self.client()
                    .artist_tracks_by_mid(artist_mid, offset, size)
                    .await
            }
        };
        let page = response.as_ref().map_err(map_artist_tracks_error)?;
        let mut omitted = page.omitted_track_count();
        let mut tracks = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(
            ArtistTracksPage::new(page.offset(), page.total(), page.has_more(), tracks)
                .with_integrity(page.next_offset(), omitted),
        )
    }
}

impl<T> ArtistAlbumsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn artist_albums(
        &self,
        requested_id: ArtistId,
        offset: u32,
        size: u32,
    ) -> Result<ArtistAlbumsPage, Self::Error> {
        let (_, artist_mid) = parse_artist_identity(&requested_id)?;
        let response = self.client().artist_albums(artist_mid, offset, size).await;
        let page = response.as_ref().map_err(map_artist_albums_error)?;
        let mut omitted = page.omitted_album_count();
        let mut albums = Vec::with_capacity(page.albums().len());
        for album in page.albums() {
            match map_album_summary(album) {
                Ok(album) => albums.push(album),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(
            ArtistAlbumsPage::new(page.offset(), page.total(), page.has_more(), albums)
                .with_integrity(page.next_offset(), omitted),
        )
    }
}

impl<T> NewAlbumReleasesProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn new_album_releases(
        &self,
        region: NewAlbumRegion,
        offset: u32,
        size: u32,
    ) -> Result<NewAlbumReleasesPage, Self::Error> {
        let response = self
            .client()
            .new_album_releases(map_new_album_region(region), offset, size)
            .await;
        let page = response.as_ref().map_err(map_new_albums_error)?;
        let mut omitted = page.omitted_release_count();
        let mut releases = Vec::with_capacity(page.releases().len());
        for release in page.releases() {
            match map_album_summary(release.album()) {
                Ok(album) => releases.push(NewAlbumRelease::new(
                    album,
                    release
                        .artists()
                        .iter()
                        .filter_map(|artist| map_artist_summary(artist).ok())
                        .collect(),
                    release.release_date().map(str::to_owned),
                )),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(NewAlbumReleasesPage::new(
            region,
            page.offset(),
            page.total(),
            page.has_more(),
            releases,
        )
        .with_integrity(page.next_offset(), omitted))
    }
}

impl<T> NewSongsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn new_songs(&self, category: NewSongCategory) -> Result<NewSongCollection, Self::Error> {
        let response = self
            .client()
            .new_songs(map_new_song_category(category))
            .await;
        let collection = response.as_ref().map_err(map_new_songs_error)?;
        let mut omitted = collection.omitted_track_count();
        let mut tracks = Vec::with_capacity(collection.tracks().len());
        for track in collection.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(NewSongCollection::new(category, tracks).with_omitted_track_count(omitted))
    }
}

impl<T> RecommendedPlaylistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = RecommendationError;

    async fn recommended_playlists(
        &self,
        offset: u32,
        size: u32,
    ) -> Result<RecommendedPlaylistsPage, Self::Error> {
        let response = self.client().recommended_playlists(offset, size).await;
        let page = response.as_ref().map_err(map_recommendations_error)?;
        let mut omitted = page.omitted_playlist_count();
        let mut playlists = Vec::with_capacity(page.playlists().len());
        for playlist in page.playlists() {
            match map_recommended_playlist(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(RecommendationError::InvalidResponse) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(RecommendationError::InvalidResponse)?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(
            RecommendedPlaylistsPage::new(page.offset(), page.has_more(), playlists)
                .with_integrity(page.next_offset(), omitted),
        )
    }
}

impl<T> OfficialPlaylistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = RecommendationError;

    async fn official_playlists(
        &self,
        page: u32,
        size: u32,
    ) -> Result<OfficialPlaylistsPage, Self::Error> {
        let response = self.client().official_playlists(page, size).await;
        let source = response.as_ref().map_err(map_official_playlists_error)?;
        let mut omitted = source.omitted_playlist_count();
        let mut playlists = Vec::with_capacity(source.playlists().len());
        for playlist in source.playlists() {
            match map_official_playlist(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(RecommendationError::InvalidResponse) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(RecommendationError::InvalidResponse)?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(
            OfficialPlaylistsPage::new(source.page(), source.total(), source.has_more(), playlists)
                .with_integrity(source.next_page(), omitted),
        )
    }
}

impl<T> DailyRecommendationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = DailyRecommendationError;

    async fn daily_recommendation(&self) -> Result<Option<PlaylistSummary>, Self::Error> {
        let candidate = self.authenticated_daily_credential()?;
        let response = self.client().daily_recommendation(&candidate).await;
        self.finish_daily_await(
            &candidate,
            matches!(
                response,
                Err(QqMusicDailyRecommendationError::Rejected { .. })
            ),
        )?;
        response
            .as_ref()
            .map_err(map_daily_recommendation_error)?
            .as_ref()
            .map(map_daily_recommendation)
            .transpose()
    }
}

impl<T> PersonalizedPlaylistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = PersonalizedPlaylistsError;

    async fn personalized_playlists(&self) -> Result<PersonalizedPlaylistsCollection, Self::Error> {
        let candidate = self.authenticated_personalized_playlists_credential()?;
        let response = self.client().personalized_playlists(&candidate).await;
        self.finish_personalized_playlists_await(
            &candidate,
            matches!(
                response,
                Err(QqMusicPersonalizedPlaylistsError::Rejected { .. })
            ),
        )?;
        let collection = response
            .as_ref()
            .map_err(map_personalized_playlists_error)?;
        let mut omitted = collection.omitted_playlist_count();
        let mut playlists = Vec::with_capacity(collection.playlists().len());
        for playlist in collection.playlists() {
            match map_personalized_playlist(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(PersonalizedPlaylistsError::InvalidResponse) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(PersonalizedPlaylistsError::InvalidResponse)?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(PersonalizedPlaylistsCollection::new(playlists, omitted))
    }
}

impl<T> PersonalizedTracksProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = PersonalizedTracksError;

    async fn personalized_tracks(&self) -> Result<PersonalizedTracksCollection, Self::Error> {
        let candidate = self.authenticated_personalized_tracks_credential()?;
        let response = self.client().personalized_tracks(&candidate).await;
        self.finish_personalized_tracks_await(
            &candidate,
            matches!(
                response,
                Err(QqMusicPersonalizedTracksError::Rejected { .. })
            ),
        )?;
        let collection = response.as_ref().map_err(map_personalized_tracks_error)?;
        let mut omitted = collection.omitted_track_count();
        let mut tracks = Vec::with_capacity(collection.tracks().len());
        for track in collection.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(PersonalizedTracksError::InvalidResponse)?;
                }
            }
        }
        Ok(PersonalizedTracksCollection::new(tracks, omitted))
    }
}

impl<T> RelatedTracksProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = RelatedTracksError;

    async fn related_tracks(&self, seed: TrackId) -> Result<RelatedTracksCollection, Self::Error> {
        let identity =
            parse_track_identity(&seed).map_err(|()| RelatedTracksError::InvalidTrack)?;
        let song_id = identity.song_id.ok_or(RelatedTracksError::InvalidTrack)?;
        let result = self.client().related_tracks(song_id).await;
        let response = result.as_ref().map_err(map_related_tracks_error)?;
        let mut omitted = response.omitted_track_count();
        let mut tracks = Vec::with_capacity(response.tracks().len());
        for track in response.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(RelatedTracksError::InvalidResponse)?;
                }
            }
        }
        Ok(RelatedTracksCollection::new(tracks, omitted))
    }
}

impl<T> RadarRecommendationsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = RadarRecommendationError;

    async fn radar_tracks(&self, page: u32) -> Result<RadarTrackPage, Self::Error> {
        let candidate = self.authenticated_radar_credential()?;
        let response = self.client().radar_tracks(&candidate, page).await;
        self.finish_radar_await(
            &candidate,
            matches!(response, Err(QqMusicRadarError::Rejected { .. })),
        )?;
        let page = response.as_ref().map_err(map_radar_error)?;
        let mut omitted = page.omitted_track_count();
        let mut tracks = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(RadarRecommendationError::InvalidResponse)?;
                }
            }
        }
        Ok(RadarTrackPage::new(page.page(), page.has_more(), tracks)
            .with_omitted_track_count(omitted))
    }
}

impl<T> RankingsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CatalogError;

    async fn ranking_groups(&self) -> Result<RankingGroupsCollection, Self::Error> {
        let response = self.client().ranking_groups().await;
        let collection = response.as_ref().map_err(map_rankings_error)?;
        let groups = collection
            .groups()
            .as_ref()
            .iter()
            .map(|group| {
                let rankings = group
                    .rankings()
                    .iter()
                    .map(map_ranking_summary)
                    .collect::<Result<Vec<_>, _>>()?;
                RankingGroup::new(group.title(), rankings)
                    .map_err(|_| CatalogError::InvalidResponse)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(RankingGroupsCollection::new(
            groups,
            collection.omitted_ranking_count(),
        ))
    }

    async fn ranking_tracks(
        &self,
        requested_id: RankingId,
        offset: u32,
        size: u32,
    ) -> Result<RankingTracksPage, Self::Error> {
        let top_id = parse_ranking_id(&requested_id)?;
        let response = self.client().ranking_tracks(top_id, offset, size).await;
        let page = response.as_ref().map_err(map_rankings_error)?;
        let ranking = map_ranking_summary(page.ranking())?;
        let mut omitted = page.omitted_track_count();
        let mut tracks = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(CatalogError::InvalidResponse)?;
                }
            }
        }
        Ok(RankingTracksPage::new(
            ranking,
            page.offset(),
            page.total(),
            page.has_more(),
            tracks,
        )
        .with_raw_cursor(page.next_offset(), omitted))
    }
}

impl<T> OwnedPlaylistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn owned_playlists(&self) -> Result<OwnedPlaylistsCollection, Self::Error> {
        let candidate = self.authenticated_credential()?;

        let response = self.client().owned_playlists(&candidate).await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicOwnedPlaylistsError::Rejected { .. })),
        )?;
        let collection = response.as_ref().map_err(map_owned_playlists_error)?;
        let mut omitted = collection.omitted_playlist_count();
        let mut playlists = Vec::with_capacity(collection.playlists().len());
        for playlist in collection.playlists() {
            match map_owned_playlist(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(UserLibraryError::InvalidResponse) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(UserLibraryError::InvalidResponse)?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(OwnedPlaylistsCollection::new(playlists, omitted))
    }
}

impl<T> UserPlaylistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn user_playlists(&self) -> Result<UserPlaylistsCollection, Self::Error> {
        let candidate = library_read_phase("credential_snapshot", self.authenticated_credential())?;
        let encrypted_uin_present = candidate
            .session_secrets()
            .encrypted_uin()
            .is_some_and(|value| !value.trim().is_empty());
        let outcome = if encrypted_uin_present {
            "accepted"
        } else {
            "missing_material"
        };
        provider_diagnostic(format_args!(
            "library phase=credential_preflight login_type={} encrypted_uin_present={encrypted_uin_present} request_sent=false outcome={outcome}",
            candidate.login_type().value()
        ));
        if !encrypted_uin_present {
            return Err(UserLibraryError::InvalidResponse);
        }

        let owned_response = self.client().owned_playlists(&candidate).await;
        let owned = library_read_phase(
            "owned_request",
            self.finish_library_await(
                &candidate,
                matches!(
                    owned_response,
                    Err(QqMusicOwnedPlaylistsError::Rejected { .. })
                ),
            )
            .and_then(|()| owned_response.as_ref().map_err(map_owned_playlists_error)),
        )?;
        let mut omitted = owned.omitted_playlist_count();
        let mut seen = HashSet::with_capacity(owned.playlists().len());
        let mut playlists = Vec::with_capacity(owned.playlists().len());
        for playlist in owned.playlists() {
            seen.insert(playlist.playlist_id());
            match map_owned_playlist(playlist) {
                Ok(playlist) => playlists.push(playlist),
                Err(UserLibraryError::InvalidResponse) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(UserLibraryError::InvalidResponse)?;
                }
                Err(error) => return Err(error),
            }
        }
        let owned_count = playlists.len();

        let mut offset = 0_u32;
        for _ in 0..MAX_FAVORITE_PLAYLIST_PAGES {
            let favorite_response = self
                .client()
                .favorite_playlists_page(&candidate, offset, FAVORITE_PLAYLIST_PAGE_SIZE)
                .await;
            let page = library_read_phase(
                "favorite_request",
                self.finish_library_await(
                    &candidate,
                    matches!(
                        favorite_response,
                        Err(QqMusicFavoritePlaylistsError::Rejected { .. })
                    ),
                )
                .and_then(|()| {
                    favorite_response
                        .as_ref()
                        .map_err(map_favorite_playlists_error)
                }),
            )?;
            omitted = omitted
                .checked_add(page.omitted_playlist_count())
                .ok_or(UserLibraryError::InvalidResponse)?;
            for playlist in page.playlists() {
                if seen.insert(playlist.playlist_id()) {
                    match map_favorite_playlist(playlist) {
                        Ok(playlist) => playlists.push(playlist),
                        Err(UserLibraryError::InvalidResponse) => {
                            omitted = omitted
                                .checked_add(1)
                                .ok_or(UserLibraryError::InvalidResponse)?;
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            if !page.has_more() {
                let favorite_count = playlists.len() - owned_count;
                provider_diagnostic(format_args!(
                    "library phase=map owned_count={owned_count} favorite_count={favorite_count} omitted_count={omitted}"
                ));
                provider_diagnostic(format_args!("library phase=complete outcome=accepted"));
                return Ok(UserPlaylistsCollection::new(playlists, omitted));
            }
            if page.next_offset() <= offset {
                provider_diagnostic(format_args!("library phase=complete outcome=pagination"));
                return Err(UserLibraryError::InvalidResponse);
            }
            offset = page.next_offset();
        }

        provider_diagnostic(format_args!("library phase=complete outcome=pagination"));
        Err(UserLibraryError::InvalidResponse)
    }
}

impl<T> FavoriteAlbumsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn favorite_albums(
        &self,
        offset: u32,
        size: u32,
    ) -> Result<FavoriteAlbumsPage, Self::Error> {
        let candidate = self.authenticated_credential()?;
        let response = self
            .client()
            .favorite_albums(&candidate, offset, size)
            .await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicFavoriteAlbumsError::Rejected { .. })),
        )?;
        let page = response.as_ref().map_err(map_favorite_albums_error)?;
        let mut omitted = page.omitted_album_count();
        let mut albums = Vec::with_capacity(page.albums().len());
        for album in page.albums() {
            match map_album_summary(album) {
                Ok(album) => albums.push(album),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(UserLibraryError::InvalidResponse)?;
                }
            }
        }
        let membership_album_ids = page
            .membership_identities()
            .iter()
            .filter_map(|identity| {
                AlbumId::new(
                    qq_music_provider_id(),
                    format!("album:{}:{}", identity.album_id(), identity.media_mid()),
                )
                .ok()
            })
            .collect();
        Ok(
            FavoriteAlbumsPage::new(page.offset(), page.total(), page.has_more(), albums)
                .with_integrity(page.next_offset(), omitted)
                .with_membership_album_ids(membership_album_ids)
                .with_membership_exact(page.membership_is_exact()),
        )
    }
}

impl<T> FavoriteArtistsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn favorite_artists(
        &self,
        offset: u32,
        size: u32,
    ) -> Result<FavoriteArtistsPage, Self::Error> {
        let candidate = self.authenticated_credential()?;
        let response = self
            .client()
            .favorite_artists(&candidate, offset, size)
            .await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicFavoriteArtistsError::Rejected { .. })),
        )?;
        let page = response.as_ref().map_err(map_favorite_artists_error)?;
        let mut omitted = page.omitted_artist_count();
        let mut artists = Vec::with_capacity(page.artists().len());
        for artist in page.artists() {
            match map_favorite_artist_summary(artist) {
                Ok(artist) => artists.push(artist),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(UserLibraryError::InvalidResponse)?;
                }
            }
        }
        Ok(
            FavoriteArtistsPage::new(page.offset(), page.total(), page.has_more(), artists)
                .with_integrity(page.next_offset(), omitted),
        )
    }
}

impl<T> PlaylistDetailsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn playlist_tracks_page(
        &self,
        playlist_id: PlaylistId,
        offset: u32,
        size: u32,
    ) -> Result<PlaylistTracksPage, Self::Error> {
        let route = parse_playlist_route(&playlist_id)?;
        let response = match route {
            QqMusicPlaylistRoute::Public { playlist_id } => {
                self.client()
                    .public_playlist_tracks_page(playlist_id, offset, size)
                    .await
            }
            QqMusicPlaylistRoute::Account { playlist_id } => {
                let candidate = self.authenticated_credential()?;
                let response = self
                    .client()
                    .playlist_tracks_page(&candidate, playlist_id, offset, size)
                    .await;
                self.finish_library_await(
                    &candidate,
                    matches!(response, Err(QqMusicPlaylistDetailError::Rejected { .. })),
                )?;
                response
            }
            QqMusicPlaylistRoute::LikedSongs => {
                let candidate = self.authenticated_credential()?;
                let response = self
                    .client()
                    .liked_songs_page(&candidate, offset, size)
                    .await;
                self.finish_library_await(
                    &candidate,
                    matches!(response, Err(QqMusicPlaylistDetailError::Rejected { .. })),
                )?;
                response
            }
        };
        let page = response.as_ref().map_err(map_playlist_detail_error)?;
        if page.next_offset() < page.offset()
            || page.next_offset() > page.total()
            || (page.has_more() && page.next_offset() == page.offset())
        {
            return Err(UserLibraryError::InvalidResponse);
        }
        let mut omitted = page.omitted_track_count();
        let mut tracks = Vec::with_capacity(page.tracks().len());
        for track in page.tracks() {
            match map_track_summary(track) {
                Ok(track) => tracks.push(track),
                Err(()) => {
                    omitted = omitted
                        .checked_add(1)
                        .ok_or(UserLibraryError::InvalidResponse)?;
                }
            }
        }
        let membership_track_opaque_ids = page
            .membership_identities()
            .iter()
            .map(map_track_membership_opaque_id)
            .collect();
        Ok(PlaylistTracksPage::new_with_cursor(
            page.offset(),
            page.next_offset(),
            page.total(),
            page.has_more(),
            omitted,
            tracks,
        )
        .with_membership_track_opaque_ids(membership_track_opaque_ids)
        .with_membership_exact(page.membership_is_exact()))
    }
}

impl<T> RecentHistoryProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = UserLibraryError;

    async fn recent_tracks_page(
        &self,
        offset: u32,
        size: u32,
    ) -> Result<PlaylistTracksPage, Self::Error> {
        if !(1..=100).contains(&size) {
            return Err(UserLibraryError::InvalidResponse);
        }
        let (candidate, request) = {
            let mut state = credential_guard(&self.credential);
            let QqMusicCredentialState::Authenticated(credential, cache) = &mut *state else {
                return Err(UserLibraryError::AuthenticationRequired);
            };
            // Every first page is an explicit fresh snapshot, including refresh.
            // Later pages read the same immutable snapshot without another RPC.
            if offset != 0
                && let Some(snapshot) = &cache.snapshot
            {
                let page = snapshot
                    .page(offset, size)
                    .map_err(|error| map_recent_plays_error(&error))?;
                return map_recent_plays_page(&page);
            }
            let request = Arc::new(());
            cache.request = Some(Arc::clone(&request));
            cache.snapshot = None;
            (
                QqCredentialSnapshot {
                    credential: credential.clone(),
                    generation: state.generation(),
                },
                request,
            )
        };
        let response = self.client().recent_plays_snapshot(&candidate).await;
        let mut state = credential_guard(&self.credential);
        if matches!(response, Err(QqMusicRecentPlaysError::Rejected { .. })) {
            let owns_active_request = state.generation() == candidate.generation
                && match &*state {
                    QqMusicCredentialState::Authenticated(current, cache) => {
                        current == &candidate.credential
                            && cache
                                .request
                                .as_ref()
                                .is_some_and(|active| Arc::ptr_eq(active, &request))
                    }
                    QqMusicCredentialState::ContinuationRequired(current) => {
                        current == &candidate.credential
                    }
                    _ => false,
                };
            if owns_active_request {
                state.mark_continuation_required(&candidate);
                return Err(UserLibraryError::CredentialRejected);
            }
            return Err(UserLibraryError::Replaced);
        }
        let QqMusicCredentialState::Authenticated(current, cache) = &mut *state else {
            return Err(UserLibraryError::Replaced);
        };
        if *current != candidate.credential
            || !cache
                .request
                .as_ref()
                .is_some_and(|active| Arc::ptr_eq(active, &request))
        {
            return Err(UserLibraryError::Replaced);
        }
        let snapshot = response.map_err(|error| map_recent_plays_error(&error))?;
        let page = snapshot
            .page(offset, size)
            .map_err(|error| map_recent_plays_error(&error))?;
        cache.snapshot = Some(snapshot);
        map_recent_plays_page(&page)
    }
}

impl<T> QqMusicProvider<T>
where
    T: HttpTransport,
{
    /// Resolves one QQ Music Track's liked status using the promoted
    /// `SongFavRead / IsSongFanByMid` path with generation-scoped bounded
    /// caching and per-MID single-flight deduplication.
    ///
    /// Missing keys, non-booleans, malformed responses, and upstream failures
    /// never fabricate `NotLiked`. Account replacement or sign-out discards
    /// stale entries.
    ///
    /// # Errors
    ///
    /// Returns a typed error for invalid Track identities, unauthenticated or
    /// replaced sessions, credential rejections, rate limits, transport errors,
    /// upstream failures, or malformed responses.
    pub async fn direct_track_like_status(
        &self,
        track_id: &TrackId,
        bypass_cache: bool,
    ) -> Result<QqMusicTrackLikeStatus, QqMusicDirectTrackLikeStatusError> {
        let identity = parse_track_identity(track_id)
            .map_err(|()| QqMusicDirectTrackLikeStatusError::InvalidTrack)?;
        let song_mid = identity.song_mid;
        let candidate = self.authenticated_direct_like_credential()?;

        if !bypass_cache {
            for _ in 0..=MAX_DIRECT_TRACK_LIKE_SINGLE_FLIGHT_RETRIES {
                match self.plan_direct_track_like_lookup(candidate.generation, song_mid) {
                    DirectTrackLikeLookupAction::Cached {
                        status,
                        from_override,
                    } => {
                        provider_diagnostic(format_args!(
                            "operation=track_like_status phase=resolve cache=hit \
                             source={} single_flight_join=false network_requests=0 outcome={}",
                            if from_override { "override" } else { "direct" },
                            direct_status_label(status),
                        ));
                        return Ok(status);
                    }
                    DirectTrackLikeLookupAction::Wait(mut receiver) => {
                        let signal = {
                            let current = *receiver.borrow();
                            match current {
                                DirectTrackLikeSignal::Pending => {
                                    if receiver.changed().await.is_ok() {
                                        Some(*receiver.borrow())
                                    } else {
                                        None
                                    }
                                }
                                resolved @ DirectTrackLikeSignal::Resolved(_) => Some(resolved),
                            }
                        };
                        self.finish_direct_like_await(&candidate, false)?;
                        if let Some(DirectTrackLikeSignal::Resolved(outcome)) = signal {
                            provider_diagnostic(format_args!(
                                "operation=track_like_status phase=resolve cache=miss \
                                 single_flight_join=true network_requests=0 outcome={}",
                                direct_outcome_label(outcome),
                            ));
                            return outcome;
                        }
                    }
                    DirectTrackLikeLookupAction::Fetch {
                        sender,
                        token,
                        mutation_revision,
                    } => {
                        return self
                            .fetch_direct_track_like_status(
                                &candidate,
                                song_mid,
                                Some((sender, token)),
                                false,
                                mutation_revision,
                            )
                            .await;
                    }
                }
            }
        }

        let start_mutation_revision =
            self.current_direct_track_like_mutation_revision(candidate.generation);
        self.fetch_direct_track_like_status(
            &candidate,
            song_mid,
            None,
            bypass_cache,
            start_mutation_revision,
        )
        .await
    }

    /// Resolves up to `MAX_TRACK_LIKE_STATUS_BATCH_SIZE` unique QQ Music Tracks
    /// via `SongFavRead / IsSongFanByMid`, reusing valid generation-scoped
    /// cache entries when `!bypass_cache`.
    ///
    /// # Errors
    ///
    /// Rejects empty, oversized, non-QQ, invalid, or duplicate-MID batches
    /// before transport and preserves session/rate-limit/protocol errors.
    pub async fn direct_track_like_statuses(
        &self,
        track_ids: &[TrackId],
        bypass_cache: bool,
    ) -> Result<Vec<QqMusicTrackLikeStatus>, QqMusicDirectTrackLikeStatusError> {
        if track_ids.is_empty() || track_ids.len() > MAX_TRACK_LIKE_STATUS_BATCH_SIZE {
            return Err(QqMusicDirectTrackLikeStatusError::InvalidTrack);
        }
        let mut song_mids = Vec::with_capacity(track_ids.len());
        let mut seen = HashSet::with_capacity(track_ids.len());
        for track_id in track_ids {
            let identity = parse_track_identity(track_id)
                .map_err(|()| QqMusicDirectTrackLikeStatusError::InvalidTrack)?;
            if !seen.insert(identity.song_mid) {
                return Err(QqMusicDirectTrackLikeStatusError::InvalidTrack);
            }
            song_mids.push(identity.song_mid);
        }

        let candidate = self.authenticated_direct_like_credential()?;
        let mut resolved: Vec<Option<QqMusicTrackLikeStatus>> = vec![None; song_mids.len()];
        let mut missing_indices = Vec::new();
        let mut missing_mids = Vec::new();
        let start_mutation_revision = if bypass_cache {
            for (index, mid) in song_mids.iter().copied().enumerate() {
                missing_indices.push(index);
                missing_mids.push(mid);
            }
            self.current_direct_track_like_mutation_revision(candidate.generation)
        } else {
            let now = tokio::time::Instant::now();
            let mut state = self
                .direct_track_like
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.reset_if_generation_changed(candidate.generation);
            for (index, mid) in song_mids.iter().copied().enumerate() {
                if let Some((status, _)) = state.lookup_cached(now, mid) {
                    resolved[index] = Some(status);
                } else {
                    missing_indices.push(index);
                    missing_mids.push(mid);
                }
            }
            state.mutation_revision
        };
        if missing_mids.is_empty() {
            return Ok(resolved
                .into_iter()
                .map(|status| status.unwrap_or(QqMusicTrackLikeStatus::Unknown))
                .collect());
        }

        let response = self
            .client()
            .track_like_statuses(&candidate, &missing_mids)
            .await;
        self.finish_direct_like_await(
            &candidate,
            matches!(response, Err(QqMusicTrackLikeStatusError::Rejected { .. })),
        )?;
        let batch = response.map_err(|error| map_direct_track_like_status_error(&error))?;
        if batch.statuses().len() != missing_indices.len() {
            return Err(QqMusicDirectTrackLikeStatusError::InvalidResponse);
        }
        for (&index, &status) in missing_indices.iter().zip(batch.statuses()) {
            self.record_direct_track_like_outcome(
                candidate.generation,
                song_mids[index],
                status,
                false,
                bypass_cache,
                Some(start_mutation_revision),
            );
            resolved[index] = Some(status);
        }
        Ok(resolved
            .into_iter()
            .map(|status| status.unwrap_or(QqMusicTrackLikeStatus::Unknown))
            .collect())
    }

    async fn fetch_direct_track_like_status(
        &self,
        candidate: &QqCredentialSnapshot,
        song_mid: &str,
        in_flight: Option<(tokio::sync::watch::Sender<DirectTrackLikeSignal>, u64)>,
        bypass_cache: bool,
        start_mutation_revision: u64,
    ) -> Result<QqMusicTrackLikeStatus, QqMusicDirectTrackLikeStatusError> {
        let (sender, token) = match in_flight {
            Some((sender, token)) => (Some(sender), Some(token)),
            None => (None, None),
        };
        let mut guard = token.map(|token| InFlightDirectTrackLikeGuard {
            state: &self.direct_track_like,
            generation: candidate.generation,
            token,
            song_mid: song_mid.to_owned(),
            completed: false,
        });
        let response = self
            .client()
            .track_like_statuses(candidate, &[song_mid])
            .await;
        let outcome = match self.finish_direct_like_await(
            candidate,
            matches!(response, Err(QqMusicTrackLikeStatusError::Rejected { .. })),
        ) {
            Err(error) => Err(error),
            Ok(()) => match response {
                Ok(batch) => Ok(batch
                    .statuses()
                    .first()
                    .copied()
                    .unwrap_or(QqMusicTrackLikeStatus::Unknown)),
                Err(error) => Err(map_direct_track_like_status_error(&error)),
            },
        };
        {
            let now = tokio::time::Instant::now();
            let mut state = self
                .direct_track_like
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.generation == candidate.generation {
                if let Some(active_token) = token
                    && state
                        .in_flight
                        .get(song_mid)
                        .is_some_and(|(current_token, _)| *current_token == active_token)
                {
                    state.in_flight.remove(song_mid);
                }
                if state.mutation_revision == start_mutation_revision
                    && let Ok(status) = outcome
                {
                    match status {
                        QqMusicTrackLikeStatus::Liked => {
                            if bypass_cache {
                                state.confirmed_overrides.remove(song_mid);
                            }
                            state.record_direct(now, song_mid, true);
                        }
                        QqMusicTrackLikeStatus::NotLiked => {
                            if bypass_cache {
                                state.confirmed_overrides.remove(song_mid);
                            }
                            state.record_direct(now, song_mid, false);
                        }
                        QqMusicTrackLikeStatus::Unknown => {}
                    }
                }
            }
            if let Some(ref mut active_guard) = guard {
                active_guard.completed = true;
            }
        }
        if let Some(sender) = sender {
            let _ = sender.send(DirectTrackLikeSignal::Resolved(outcome));
        }
        provider_diagnostic(format_args!(
            "operation=track_like_status phase=resolve cache=miss \
             single_flight_join=false network_requests=1 outcome={}",
            direct_outcome_label(outcome),
        ));
        outcome
    }

    /// Executes the 9-step QQ Music single-track favorite mutation state
    /// machine with one explicit write compatibility profile:
    ///
    /// 1. Preflight direct status read (`IsSongFanByMid`).
    /// 2. No-op success with zero writes if already in desired state.
    /// 3. Verify unchanged account generation and evict cached state.
    /// 4. Send at most one write request with zero automatic retry or profile
    ///    rotation.
    /// 5. Mandatory post-write direct status readback confirming actual cloud
    ///    state before reporting confirmation, rejection, or unknown outcome.
    ///
    /// # Errors
    ///
    /// Returns a typed `LibraryMutationError` distinguishing invalid requests,
    /// credential rejections (never triggered by `80105` or `2000`),
    /// confirmed non-mutation failures, account replacement, and unknown
    /// outcomes.
    pub async fn set_track_liked_with_profile(
        &self,
        track_id: TrackId,
        liked: bool,
        profile: QqTrackLikeWriteProfile,
    ) -> Result<(), LibraryMutationError> {
        let candidate = self
            .authenticated_credential()
            .map_err(map_library_state_to_mutation_error)?;
        let identity =
            parse_track_identity(&track_id).map_err(|()| LibraryMutationError::InvalidRequest)?;
        let song_id = identity
            .song_id
            .ok_or(LibraryMutationError::InvalidRequest)?;
        let primary_song_type = identity
            .primary_song_type
            .ok_or(LibraryMutationError::InvalidRequest)?;
        let direct_mid = identity.song_mid.to_owned();
        let desired_status = if liked {
            QqMusicTrackLikeStatus::Liked
        } else {
            QqMusicTrackLikeStatus::NotLiked
        };
        let write_state = if liked {
            QqMusicTrackLikeState::Liked
        } else {
            QqMusicTrackLikeState::NotLiked
        };

        // Step 1: Preflight direct status read (fresh, never blind-write).
        let pre_status = self
            .preflight_track_like_status(&candidate, &direct_mid, profile)
            .await?;

        // Step 2: Already in desired state -> no-op success with 0 writes.
        if pre_status == desired_status {
            self.record_direct_track_like_outcome(
                candidate.generation,
                &direct_mid,
                desired_status,
                true,
                false,
                None,
            );
            provider_diagnostic(format_args!(
                "operation=track_like_mutation profile={} login_family={} phase=preflight \
                 pre_state={} post_state={} outcome=noop_already_desired writes=0",
                profile.id(),
                qq_login_type_label(candidate.credential.login_type()),
                direct_status_label(pre_status),
                direct_status_label(pre_status),
            ));
            return Ok(());
        }

        // Step 3: Verify account generation is unchanged and evict cached
        // target state BEFORE sending the write so cancellation/drop cannot
        // leave stale pre-write state behind.
        self.finish_library_await(&candidate, false)
            .map_err(map_library_state_to_mutation_error)?;
        self.evict_direct_track_like_target(candidate.generation, &direct_mid);

        // Steps 4 & 5: Send EXACTLY ONE write; never auto-retry or rotate profile.
        let (write_result, diagnostic) = self
            .client()
            .set_track_liked_with_profile_detailed(
                &candidate,
                song_id,
                primary_song_type,
                write_state,
                profile,
            )
            .await;

        // Check replacement and explicit auth rejection (`301`/`1000`/`104400`/`104401`).
        // `80105` and `2000` are NOT auth rejections and never clear login state.
        self.finish_library_await(
            &candidate,
            matches!(
                write_result,
                Err(QqMusicPlaylistTrackError::Rejected { .. })
            ),
        )
        .map_err(map_library_state_to_mutation_error)?;

        if matches!(
            write_result,
            Err(QqMusicPlaylistTrackError::InvalidDirectoryId
                | QqMusicPlaylistTrackError::InvalidSongId
                | QqMusicPlaylistTrackError::Serialize)
        ) {
            emit_track_like_mutation_diagnostic(
                &diagnostic,
                pre_status,
                QqMusicTrackLikeStatus::Unknown,
                "invalid_request",
            );
            return Err(LibraryMutationError::InvalidRequest);
        }
        if matches!(write_result, Err(QqMusicPlaylistTrackError::RateLimited)) {
            emit_track_like_mutation_diagnostic(
                &diagnostic,
                pre_status,
                QqMusicTrackLikeStatus::Unknown,
                "rate_limited",
            );
            return Err(LibraryMutationError::ServiceUnavailable);
        }

        // Steps 6-9: Mandatory post-write direct readback.
        self.reconcile_post_write_track_like(
            &candidate,
            &direct_mid,
            pre_status,
            desired_status,
            &write_result,
            &diagnostic,
        )
        .await
    }

    async fn preflight_track_like_status(
        &self,
        candidate: &QqCredentialSnapshot,
        song_mid: &str,
        profile: QqTrackLikeWriteProfile,
    ) -> Result<QqMusicTrackLikeStatus, LibraryMutationError> {
        let preflight = self
            .client()
            .track_like_statuses(candidate, &[song_mid])
            .await;
        self.finish_library_await(
            candidate,
            matches!(preflight, Err(QqMusicTrackLikeStatusError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;
        match preflight {
            Ok(batch) => {
                let status = batch
                    .statuses()
                    .first()
                    .copied()
                    .unwrap_or(QqMusicTrackLikeStatus::Unknown);
                if status == QqMusicTrackLikeStatus::Unknown {
                    provider_diagnostic(format_args!(
                        "operation=track_like_mutation profile={} login_family={} \
                         phase=preflight pre_state=unknown outcome=aborted_before_write writes=0",
                        profile.id(),
                        qq_login_type_label(candidate.credential.login_type()),
                    ));
                    return Err(LibraryMutationError::ServiceUnavailable);
                }
                Ok(status)
            }
            Err(
                QqMusicTrackLikeStatusError::InvalidBatchSize { .. }
                | QqMusicTrackLikeStatusError::InvalidSongMid { .. }
                | QqMusicTrackLikeStatusError::DuplicateSongMid { .. }
                | QqMusicTrackLikeStatusError::InvalidSongId { .. }
                | QqMusicTrackLikeStatusError::DuplicateSongId { .. }
                | QqMusicTrackLikeStatusError::Serialize,
            ) => Err(LibraryMutationError::InvalidRequest),
            Err(_) => {
                // Zero writes have been sent; abort definitively without
                // reporting unknown remote write outcome.
                provider_diagnostic(format_args!(
                    "operation=track_like_mutation profile={} login_family={} \
                     phase=preflight pre_state=unknown outcome=preflight_failed writes=0",
                    profile.id(),
                    qq_login_type_label(candidate.credential.login_type()),
                ));
                Err(LibraryMutationError::ServiceUnavailable)
            }
        }
    }

    async fn reconcile_post_write_track_like(
        &self,
        candidate: &QqCredentialSnapshot,
        song_mid: &str,
        pre_status: QqMusicTrackLikeStatus,
        desired_status: QqMusicTrackLikeStatus,
        write_result: &Result<(), QqMusicPlaylistTrackError<T::Error>>,
        diagnostic: &QqTrackLikeWriteDiagnostic,
    ) -> Result<(), LibraryMutationError> {
        let readback = self
            .client()
            .track_like_statuses(candidate, &[song_mid])
            .await;
        self.finish_library_await(
            candidate,
            matches!(readback, Err(QqMusicTrackLikeStatusError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;

        match readback {
            Ok(batch) => {
                let post_status = batch
                    .statuses()
                    .first()
                    .copied()
                    .unwrap_or(QqMusicTrackLikeStatus::Unknown);
                if post_status == desired_status {
                    // Step 7: Cloud state confirmed at desired state.
                    self.record_direct_track_like_outcome(
                        candidate.generation,
                        song_mid,
                        desired_status,
                        true,
                        false,
                        None,
                    );
                    let outcome = if write_result.is_ok() {
                        "confirmed"
                    } else {
                        "confirmed_by_readback"
                    };
                    emit_track_like_mutation_diagnostic(
                        diagnostic,
                        pre_status,
                        post_status,
                        outcome,
                    );
                    Ok(())
                } else if post_status != QqMusicTrackLikeStatus::Unknown {
                    // Step 8: Cloud state remained unchanged -> never report success.
                    self.record_direct_track_like_outcome(
                        candidate.generation,
                        song_mid,
                        post_status,
                        false,
                        true,
                        None,
                    );
                    let outcome = if diagnostic.is_80105 {
                        "rejected_80105_unchanged"
                    } else {
                        "rejected_unchanged"
                    };
                    emit_track_like_mutation_diagnostic(
                        diagnostic,
                        pre_status,
                        post_status,
                        outcome,
                    );
                    Err(LibraryMutationError::ServiceUnavailable)
                } else {
                    // Step 9: Readback returned unknown key/non-boolean.
                    emit_track_like_mutation_diagnostic(
                        diagnostic,
                        pre_status,
                        QqMusicTrackLikeStatus::Unknown,
                        "outcome_unknown",
                    );
                    Err(outcome_unknown_error(write_result, None))
                }
            }
            Err(ref readback_error) => {
                // Step 9: Readback unavailable after write was sent.
                emit_track_like_mutation_diagnostic(
                    diagnostic,
                    pre_status,
                    QqMusicTrackLikeStatus::Unknown,
                    "readback_unavailable",
                );
                Err(outcome_unknown_error(write_result, Some(readback_error)))
            }
        }
    }
}

impl<T> TrackLikeMutationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LibraryMutationError;

    async fn set_track_liked(&self, track_id: TrackId, liked: bool) -> Result<(), Self::Error> {
        self.set_track_liked_with_profile(
            track_id,
            liked,
            QqTrackLikeWriteProfile::PRODUCTION_ACTIVE,
        )
        .await
    }
}

impl<T> AlbumFavoriteMutationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LibraryMutationError;

    async fn set_album_favorite(
        &self,
        album_id: AlbumId,
        favorite: bool,
    ) -> Result<(), Self::Error> {
        let candidate = self
            .authenticated_credential()
            .map_err(map_library_state_to_mutation_error)?;
        let numeric_album_id = parse_album_mutation_id(&album_id)?;
        let state = if favorite {
            QqMusicAlbumFavoriteState::Favorite
        } else {
            QqMusicAlbumFavoriteState::NotFavorite
        };
        let response = self
            .client()
            .set_album_favorite(&candidate, numeric_album_id, state)
            .await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicAlbumFavoriteError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;
        response.as_ref().map_err(map_album_favorite_error).copied()
    }
}

impl<T> PlaylistTrackMutationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LibraryMutationError;

    async fn set_playlist_track_membership(
        &self,
        playlist_id: PlaylistId,
        track_id: TrackId,
        present: bool,
    ) -> Result<(), Self::Error> {
        let directory_id = parse_owned_playlist_mutation_target(&playlist_id)
            .map_err(|()| LibraryMutationError::InvalidRequest)?;
        let identity =
            parse_track_identity(&track_id).map_err(|()| LibraryMutationError::InvalidRequest)?;
        let song_id = identity
            .song_id
            .ok_or(LibraryMutationError::InvalidRequest)?;
        let primary_song_type = identity
            .primary_song_type
            .ok_or(LibraryMutationError::InvalidRequest)?;
        let candidate = self
            .authenticated_credential()
            .map_err(map_library_state_to_mutation_error)?;
        let state = if present {
            QqMusicPlaylistTrackState::Present
        } else {
            QqMusicPlaylistTrackState::Absent
        };
        let response = self
            .client()
            .set_playlist_track_membership(
                &candidate,
                directory_id,
                song_id,
                primary_song_type,
                state,
            )
            .await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicPlaylistTrackError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;
        response.as_ref().map_err(map_playlist_track_error).copied()
    }
}

impl<T> PlaylistCreationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LibraryMutationError;

    async fn create_playlist(&self, name: String) -> Result<PlaylistSummary, Self::Error> {
        let candidate = self
            .authenticated_credential()
            .map_err(map_library_state_to_mutation_error)?;
        let response = self.client().create_playlist(&candidate, &name).await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicCreatePlaylistError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;
        let created = response.as_ref().map_err(map_create_playlist_error)?;
        let id = PlaylistId::new(
            qq_music_provider_id(),
            format!("owned:{}:{}", created.playlist_id(), created.directory_id()),
        )
        .map_err(|_| LibraryMutationError::InvalidResponseOutcomeUnknown)?;
        PlaylistSummary::new(id, created.name())
            .map_err(|_| LibraryMutationError::InvalidResponseOutcomeUnknown)
    }
}

impl<T> PlaylistDeletionProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LibraryMutationError;

    async fn delete_playlist(&self, playlist_id: PlaylistId) -> Result<(), Self::Error> {
        let directory_id = parse_owned_playlist_mutation_target(&playlist_id)
            .map_err(|()| LibraryMutationError::InvalidRequest)?;
        let candidate = self
            .authenticated_credential()
            .map_err(map_library_state_to_mutation_error)?;
        let response = self
            .client()
            .delete_playlist(&candidate, directory_id)
            .await;
        self.finish_library_await(
            &candidate,
            matches!(response, Err(QqMusicDeletePlaylistError::Rejected { .. })),
        )
        .map_err(map_library_state_to_mutation_error)?;
        response
            .as_ref()
            .map_err(map_delete_playlist_error)
            .copied()
    }
}

impl<T> QqMusicMediaSourceResolver<'_, T>
where
    T: HttpTransport + 'static,
{
    async fn request_profile(
        &self,
        candidate: Option<&QqCredentialSnapshot>,
        route: QqMusicMediaTrack<'_>,
        profile: QqMusicAudioProfile,
        dispatch: &QqMusicCdnDispatch,
    ) -> Result<Result<QqMusicMediaSource, QqMusicMediaError<T::Error>>, MediaResolutionError> {
        provider_diagnostic(format_args!(
            "operation=media_vkey phase=request_started cache=miss network_requests=1"
        ));
        let mut response = match candidate {
            Some(candidate) => {
                self.provider
                    .client()
                    .media_source(
                        candidate,
                        route.song_mid,
                        route.file_media_mid,
                        profile,
                        dispatch,
                    )
                    .await
            }
            None => {
                self.provider
                    .client()
                    .anonymous_media_source(route.song_mid, route.file_media_mid, profile, dispatch)
                    .await
            }
        };
        provider_diagnostic(format_args!(
            "operation=media_vkey phase=request_finished cache=miss network_requests=1 outcome={}",
            if response.is_ok() {
                "success"
            } else {
                "failure"
            }
        ));
        let Some(candidate) = candidate else {
            return Ok(response);
        };
        self.provider.finish_media_await(
            candidate,
            matches!(response, Err(QqMusicMediaError::Rejected { .. })),
        )?;
        if matches!(
            response,
            Err(QqMusicMediaError::Unavailable {
                result_code: MEDIA_ROUTE_COMPATIBILITY_CODE
            })
        ) {
            provider_diagnostic(format_args!(
                "operation=media_vkey_compatibility phase=request_started cache=miss \
                 network_requests=1"
            ));
            response = self
                .provider
                .client()
                .compatible_authenticated_media_source(
                    candidate,
                    route.song_mid,
                    route.file_media_mid,
                    profile,
                    dispatch,
                )
                .await;
            provider_diagnostic(format_args!(
                "operation=media_vkey_compatibility phase=request_finished cache=miss \
                 network_requests=1 outcome={}",
                if response.is_ok() {
                    "success"
                } else {
                    "failure"
                }
            ));
            self.provider.finish_media_await(
                candidate,
                matches!(response, Err(QqMusicMediaError::Rejected { .. })),
            )?;
        }
        Ok(response)
    }
}

impl<T> MediaSourceResolver for QqMusicMediaSourceResolver<'_, T>
where
    T: HttpTransport + 'static,
{
    fn supports(&self, track_id: &TrackId) -> bool {
        track_id.provider().as_str() == "qq-music"
    }

    async fn resolve_media(
        &self,
        track_id: TrackId,
        preferred_quality: AudioQuality,
    ) -> Result<ResolvedMediaSource, MediaResolutionError> {
        // Provider-owned single flight; re-read session only after acquiring
        // the lock so waiters cannot resolve using an obsolete credential.
        let mut cache = self.provider.media_cache.lock().await;
        let generation = self.provider.media_generation();
        let candidate = self.provider.media_credential()?;
        self.provider.check_media_generation(generation)?;
        let route = parse_media_track(&track_id)?;
        let started = std::time::Instant::now();
        if let Some(source) = cache.get(&track_id, preferred_quality, generation, started) {
            self.provider.check_media_generation(generation)?;
            return Ok(source);
        }

        let dispatch_response = self.provider.cached_cdn_dispatch().await;
        self.provider.check_media_generation(generation)?;
        if let Some(candidate) = candidate.as_ref() {
            self.provider.finish_media_await(
                candidate,
                matches!(dispatch_response, Err(QqMusicMediaError::Rejected { .. })),
            )?;
        }
        let dispatch = dispatch_response.as_ref().map_err(map_media_error)?;

        let profiles = media_profiles(candidate.is_some(), preferred_quality);
        for (index, profile) in profiles.iter().copied().enumerate() {
            let source_response = self
                .request_profile(candidate.as_ref(), route, profile, dispatch)
                .await;
            if matches!(
                source_response,
                Err(MediaResolutionError::CredentialRejected)
            ) {
                return Err(MediaResolutionError::CredentialRejected);
            }
            self.provider.check_media_generation(generation)?;
            let source_response = source_response?;
            match source_response {
                Ok(source) => {
                    let (format, actual_quality) = map_media_profile(source.profile());
                    let resolved = ResolvedMediaSource::new(
                        track_id,
                        source.uri().to_owned(),
                        format,
                        actual_quality,
                        source.valid_for_seconds(),
                    )
                    .map_err(|_| MediaResolutionError::InvalidResponse)?;
                    cache.insert(resolved.clone(), preferred_quality, generation, started);
                    return Ok(resolved);
                }
                Err(QqMusicMediaError::Unavailable { .. }) if index + 1 < profiles.len() => {}
                Err(QqMusicMediaError::Unavailable { .. }) if candidate.is_none() => {
                    return Err(MediaResolutionError::AuthenticationRequired);
                }
                Err(error) => return Err(map_media_error(&error)),
            }
        }
        Err(MediaResolutionError::Unavailable)
    }
}

impl<T> LyricsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = LyricsError;

    async fn lyrics(&self, track_id: TrackId) -> Result<SynchronizedLyrics, Self::Error> {
        let candidate = self.lyrics_credential();
        let route = parse_lyrics_track(&track_id)?;
        let response = self
            .client()
            .lyrics(candidate.as_deref(), route.song_mid, route.song_type)
            .await;
        self.finish_lyrics_await(
            candidate.as_ref(),
            matches!(response, Err(QqMusicLyricsError::Rejected { .. })),
        )?;
        response
            .as_ref()
            .map_err(map_lyrics_error)
            .and_then(|lyrics| map_lyrics(track_id, lyrics))
    }
}

impl<T> TrackCommentsProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = CommentsError;

    async fn track_comments(
        &self,
        track_id: TrackId,
        offset: u32,
        size: u32,
    ) -> Result<TrackCommentsPage, Self::Error> {
        let route = parse_track_identity(&track_id).map_err(|()| CommentsError::InvalidResponse)?;
        let song_id = route.song_id.ok_or(CommentsError::InvalidResponse)?;
        let response = self.client().track_comments(song_id, offset, size).await;
        let page = response.as_ref().map_err(map_comments_error)?;
        let mut omitted_hot = page.omitted_hot_comment_count();
        let mut hot_comments = Vec::with_capacity(page.hot_comments().len());
        for comment in page.hot_comments() {
            match map_comment(comment) {
                Ok(comment) => hot_comments.push(comment),
                Err(_) => {
                    omitted_hot = omitted_hot
                        .checked_add(1)
                        .ok_or(CommentsError::InvalidResponse)?;
                }
            }
        }
        let mut omitted_latest = page.omitted_latest_comment_count();
        let mut latest_comments = Vec::with_capacity(page.latest_comments().len());
        for comment in page.latest_comments() {
            match map_comment(comment) {
                Ok(comment) => latest_comments.push(comment),
                Err(_) => {
                    omitted_latest = omitted_latest
                        .checked_add(1)
                        .ok_or(CommentsError::InvalidResponse)?;
                }
            }
        }
        Ok(TrackCommentsPage::new(
            page.offset(),
            page.total(),
            page.has_more(),
            hot_comments,
            latest_comments,
        )
        .with_integrity(page.next_offset(), omitted_hot, omitted_latest))
    }
}

impl<T> TrackMusicVideoProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = MusicVideoError;

    async fn track_music_video(
        &self,
        track_id: TrackId,
    ) -> Result<Option<MusicVideo>, Self::Error> {
        let route =
            parse_track_identity(&track_id).map_err(|()| MusicVideoError::InvalidResponse)?;
        self.client()
            .track_music_video(route.song_mid)
            .await
            .as_ref()
            .map_err(map_music_video_error)?
            .as_ref()
            .map(map_music_video)
            .transpose()
    }
}

impl<T> QrAuthenticationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = AuthenticationError;
    type Session = QqMusicQrAuthenticationSession<T>;

    async fn begin_qr_authentication(
        &self,
        channel: QrAuthenticationChannel,
    ) -> Result<Self::Session, Self::Error> {
        {
            let mut credential = credential_guard(&self.credential);
            if matches!(
                *credential,
                QqMusicCredentialState::PendingVerification(_)
                    | QqMusicCredentialState::LocallyExpired(_)
                    | QqMusicCredentialState::ContinuationRequired(_)
            ) {
                credential.replace(QqMusicCredentialState::SignedOut);
            }
        }
        *restore_verification_guard(&self.active_restore_verification) = None;
        let session = self
            .login
            .begin_channel(match channel {
                QrAuthenticationChannel::Qq | QrAuthenticationChannel::ProviderDefault => {
                    QrLoginChannel::Qq
                }
                QrAuthenticationChannel::Wechat => QrLoginChannel::Wechat,
            })
            .await
            .map_err(map_login_error)?;
        Ok(QqMusicQrAuthenticationSession {
            cancellation: QqMusicQrAuthenticationCancellation {
                inner: session.cancellation_handle(),
            },
            session,
            credential: Arc::clone(&self.credential),
        })
    }

    fn has_authenticated_credential(&self) -> bool {
        QqMusicProvider::has_authenticated_credential(self)
    }

    fn sign_out(&self) {
        QqMusicProvider::sign_out(self);
    }
}

pub struct QqMusicDesktopQuickAuthenticationSession<T> {
    client: Arc<QqMusicClient<T>>,
    session: QqDesktopQuickLoginSession,
    credential: Arc<Mutex<QqCredentialOwner>>,
    active: Arc<AtomicBool>,
}

impl<T> std::fmt::Debug for QqMusicDesktopQuickAuthenticationSession<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QqMusicDesktopQuickAuthenticationSession")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

impl<T> DesktopQuickAuthenticationSession for QqMusicDesktopQuickAuthenticationSession<T>
where
    T: HttpTransport + 'static,
{
    fn accounts(&self) -> Vec<DesktopQuickAuthenticationAccount> {
        self.session
            .accounts()
            .into_iter()
            .map(|account| {
                DesktopQuickAuthenticationAccount::new(
                    account.selection_id(),
                    account.display_name().to_owned(),
                    account.account_hint().to_owned(),
                )
            })
            .collect()
    }

    async fn authorize(
        &mut self,
        selection_id: u32,
    ) -> Result<(), DesktopQuickAuthenticationError> {
        if !self.active.load(Ordering::SeqCst) {
            return Err(DesktopQuickAuthenticationError::Replaced);
        }
        let credential = self
            .client
            .authorize_desktop_qq_account(&self.session, selection_id)
            .await
            .map_err(map_desktop_quick_login_error)?;
        if !self.active.swap(false, Ordering::SeqCst) {
            return Err(DesktopQuickAuthenticationError::Replaced);
        }
        credential_guard(&self.credential)
            .replace(QqMusicCredentialState::authenticated(credential));
        Ok(())
    }
}

impl<T> Drop for QqMusicDesktopQuickAuthenticationSession<T> {
    fn drop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
    }
}

impl<T> DesktopQuickAuthenticationProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Session = QqMusicDesktopQuickAuthenticationSession<T>;

    async fn begin_desktop_quick_authentication(
        &self,
    ) -> Result<Self::Session, DesktopQuickAuthenticationError> {
        {
            let mut credential = credential_guard(&self.credential);
            if matches!(
                *credential,
                QqMusicCredentialState::PendingVerification(_)
                    | QqMusicCredentialState::LocallyExpired(_)
                    | QqMusicCredentialState::ContinuationRequired(_)
            ) {
                credential.replace(QqMusicCredentialState::SignedOut);
            }
        }
        *restore_verification_guard(&self.active_restore_verification) = None;
        let session = self
            .client()
            .discover_desktop_qq_accounts()
            .await
            .map_err(map_desktop_quick_login_error)?;
        let active = Arc::new(AtomicBool::new(true));
        if let Some(previous) = self
            .active_desktop_quick_login
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .replace(Arc::clone(&active))
        {
            previous.store(false, Ordering::SeqCst);
        }
        Ok(QqMusicDesktopQuickAuthenticationSession {
            client: self.login.client_handle(),
            session,
            credential: Arc::clone(&self.credential),
            active,
        })
    }
}

impl<T> AccountSummaryProvider for QqMusicProvider<T>
where
    T: HttpTransport + 'static,
{
    type Error = AccountSummaryError;

    async fn account_summary(&self) -> Result<AccountSummary, Self::Error> {
        let candidate = self.authenticated_account_credential()?;
        let response = self.client().verify_credential(&candidate).await;
        let rejected = matches!(response, Err(CredentialVerificationError::Rejected { .. }));
        self.finish_account_await(&candidate, rejected)?;
        let summary = response
            .as_ref()
            .map_err(map_account_summary_error)?
            .as_ref()
            .ok_or(AccountSummaryError::InvalidResponse)?;

        AccountSummary::new(qq_music_provider_id(), summary.display_name())
            .map(|summary_domain| {
                summary_domain.with_avatar_uri(summary.avatar_uri().map(str::to_owned))
            })
            .map_err(|_| AccountSummaryError::InvalidResponse)
    }
}

#[derive(Clone, Debug)]
pub struct QqMusicQrAuthenticationCancellation {
    inner: WechatQrLoginCancellation,
}

impl QqMusicQrAuthenticationCancellation {
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.inner.is_active()
    }

    #[must_use]
    pub fn cancel(&self) -> bool {
        self.inner.cancel()
    }
}

pub struct QqMusicQrAuthenticationSession<T> {
    session: WechatQrLoginSession<T>,
    cancellation: QqMusicQrAuthenticationCancellation,
    credential: Arc<Mutex<QqCredentialOwner>>,
}

impl<T> std::fmt::Debug for QqMusicQrAuthenticationSession<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QqMusicQrAuthenticationSession")
            .field("active", &self.cancellation.is_active())
            .finish_non_exhaustive()
    }
}

impl<T> QqMusicQrAuthenticationSession<T> {
    #[must_use]
    pub fn cancellation_handle(&self) -> QqMusicQrAuthenticationCancellation {
        self.cancellation.clone()
    }
}

impl<T> QrAuthenticationSession for QqMusicQrAuthenticationSession<T>
where
    T: HttpTransport + 'static,
{
    type Error = AuthenticationError;

    fn challenge(&self) -> QrAuthenticationChallenge {
        let image = self.session.image();
        let format = match image.media_type() {
            QrImageMediaType::Png => QrImageFormat::Png,
            QrImageMediaType::Jpeg => QrImageFormat::Jpeg,
        };
        QrAuthenticationChallenge::new(format, image.bytes().to_vec())
    }

    fn is_active(&self) -> bool {
        self.cancellation.is_active()
    }

    fn cancel(&self) -> bool {
        self.cancellation.cancel()
    }

    async fn advance(&mut self) -> Result<QrAuthenticationProgress, Self::Error> {
        match self.session.advance().await.map_err(map_login_error)? {
            WechatQrLoginProgress::WaitingForScan => Ok(QrAuthenticationProgress::WaitingForScan),
            WechatQrLoginProgress::ScannedAwaitingConfirmation => {
                Ok(QrAuthenticationProgress::ScannedAwaitingConfirmation)
            }
            WechatQrLoginProgress::Authenticated(credential) => {
                credential_guard(&self.credential)
                    .replace(QqMusicCredentialState::authenticated(*credential));
                Ok(QrAuthenticationProgress::Authenticated)
            }
            WechatQrLoginProgress::Expired => Ok(QrAuthenticationProgress::Expired),
            WechatQrLoginProgress::Refused => Ok(QrAuthenticationProgress::Refused),
            WechatQrLoginProgress::TimedOut => Ok(QrAuthenticationProgress::TimedOut),
        }
    }
}

fn credential_guard(credential: &Mutex<QqCredentialOwner>) -> CredentialGuard<'_> {
    CredentialGuard(
        credential
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

fn restore_verification_guard(
    attempt: &Mutex<Option<u32>>,
) -> std::sync::MutexGuard<'_, Option<u32>> {
    attempt
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn refresh_guard(
    refresh: &Mutex<QqRefreshCoordinatorState>,
) -> std::sync::MutexGuard<'_, QqRefreshCoordinatorState> {
    refresh
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

const fn map_refresh_error(error: CredentialRefreshError) -> QqMusicRefreshFailure {
    match error {
        CredentialRefreshError::NotRefreshable => QqMusicRefreshFailure::NotRefreshable,
        CredentialRefreshError::UnsupportedLoginType => QqMusicRefreshFailure::UnsupportedLoginType,
        CredentialRefreshError::Network => QqMusicRefreshFailure::Network,
        CredentialRefreshError::RateLimited => QqMusicRefreshFailure::RateLimited,
        CredentialRefreshError::CredentialRejected | CredentialRefreshError::AccountChanged => {
            QqMusicRefreshFailure::ReauthenticationRequired
        }
        CredentialRefreshError::RiskControl
        | CredentialRefreshError::SecondaryVerificationRequired
        | CredentialRefreshError::ProtocolUnavailable => QqMusicRefreshFailure::ServiceUnavailable,
        CredentialRefreshError::InvalidResponse
        | CredentialRefreshError::MalformedResponse
        | CredentialRefreshError::UpstreamRejected
        | CredentialRefreshError::InvalidCredential
        | CredentialRefreshError::InvalidExpiry
        | CredentialRefreshError::UnexpectedLoginType
        | CredentialRefreshError::IncompleteRotation => QqMusicRefreshFailure::InvalidResponse,
    }
}

fn qq_music_provider_id() -> ProviderId {
    ProviderId::new("qq-music").expect("static provider id is valid")
}

fn map_owned_playlist(
    playlist: &QqMusicOwnedPlaylist,
) -> Result<PlaylistSummary, UserLibraryError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!(
            "owned:{}:{}",
            playlist.playlist_id(),
            playlist.directory_id()
        ),
    )
    .map_err(|_| UserLibraryError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.name())
        .map(|summary| {
            summary
                .with_artwork_uri(playlist.cover_url().map(str::to_owned))
                .with_track_count(playlist.track_count())
                .with_ownership(PlaylistOwnership::Owned)
                .with_purpose(if playlist.directory_id() == 201 {
                    PlaylistPurpose::LikedSongs
                } else {
                    PlaylistPurpose::Standard
                })
        })
        .map_err(|_| UserLibraryError::InvalidResponse)
}

fn map_favorite_playlist(
    playlist: &QqMusicFavoritePlaylist,
) -> Result<PlaylistSummary, UserLibraryError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("favorite:{}", playlist.playlist_id()),
    )
    .map_err(|_| UserLibraryError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.name())
        .map(|summary| {
            summary
                .with_artwork_uri(playlist.cover_url().map(str::to_owned))
                .with_track_count(playlist.track_count())
                .with_ownership(PlaylistOwnership::Saved)
        })
        .map_err(|_| UserLibraryError::InvalidResponse)
}

fn map_recommended_playlist(
    playlist: &QqMusicRecommendedPlaylist,
) -> Result<PlaylistSummary, RecommendationError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("catalog:{}", playlist.playlist_id()),
    )
    .map_err(|_| RecommendationError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.title())
        .map(|summary| {
            summary
                .with_artwork_uri(playlist.cover_url().map(str::to_owned))
                .with_track_count(playlist.track_count())
        })
        .map_err(|_| RecommendationError::InvalidResponse)
}

fn map_official_playlist(
    playlist: &QqMusicOfficialPlaylist,
) -> Result<OfficialPlaylistSummary, RecommendationError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("catalog:{}", playlist.playlist_id()),
    )
    .map_err(|_| RecommendationError::InvalidResponse)?;
    let summary = PlaylistSummary::new(id, playlist.title())
        .map(|summary| summary.with_artwork_uri(playlist.cover_url().map(str::to_owned)))
        .map_err(|_| RecommendationError::InvalidResponse)?;
    Ok(OfficialPlaylistSummary::new(summary)
        .with_creator(playlist.creator().map(str::to_owned))
        .with_play_count(playlist.play_count())
        .with_categories(playlist.categories().to_vec()))
}

fn map_daily_recommendation(
    playlist: &QqMusicDailyRecommendation,
) -> Result<PlaylistSummary, DailyRecommendationError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("catalog:{}", playlist.playlist_id()),
    )
    .map_err(|_| DailyRecommendationError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.title())
        .map(|summary| summary.with_artwork_uri(playlist.artwork_uri().map(str::to_owned)))
        .map_err(|_| DailyRecommendationError::InvalidResponse)
}

fn map_personalized_playlist(
    playlist: &QqMusicPersonalizedPlaylist,
) -> Result<PlaylistSummary, PersonalizedPlaylistsError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("catalog:{}", playlist.playlist_id()),
    )
    .map_err(|_| PersonalizedPlaylistsError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.title())
        .map(|summary| summary.with_artwork_uri(playlist.artwork_uri().map(str::to_owned)))
        .map_err(|_| PersonalizedPlaylistsError::InvalidResponse)
}

fn map_ranking_summary(ranking: &QqMusicRankingSummary) -> Result<RankingSummary, CatalogError> {
    let id = RankingId::new(
        qq_music_provider_id(),
        format!("ranking:{}", ranking.top_id()),
    )
    .map_err(|_| CatalogError::InvalidResponse)?;
    RankingSummary::new(id, ranking.title())
        .map(|summary| {
            summary
                .with_period(ranking.period().map(str::to_owned))
                .with_artwork_uri(ranking.artwork_uri().map(str::to_owned))
                .with_track_count(ranking.total())
        })
        .map_err(|_| CatalogError::InvalidResponse)
}

fn map_playlist_search_summary(
    playlist: &QqMusicPlaylistSearchSummary,
) -> Result<PlaylistSummary, SearchError> {
    let id = PlaylistId::new(
        qq_music_provider_id(),
        format!("catalog:{}", playlist.playlist_id()),
    )
    .map_err(|_| SearchError::InvalidResponse)?;
    PlaylistSummary::new(id, playlist.title())
        .map(|summary| {
            summary
                .with_artwork_uri(playlist.artwork_uri().map(str::to_owned))
                .with_track_count(playlist.track_count())
        })
        .map_err(|_| SearchError::InvalidResponse)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QqMusicPlaylistRoute {
    Public { playlist_id: u64 },
    Account { playlist_id: u64 },
    LikedSongs,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct QqMusicMediaTrack<'a> {
    song_mid: &'a str,
    file_media_mid: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct QqMusicLyricTrack<'a> {
    song_mid: &'a str,
    song_type: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct QqMusicTrackIdentity<'a> {
    song_id: Option<u64>,
    song_mid: &'a str,
    file_media_mid: Option<&'a str>,
    primary_song_type: Option<u32>,
}

fn parse_track_identity(track_id: &TrackId) -> Result<QqMusicTrackIdentity<'_>, ()> {
    if track_id.provider() != &qq_music_provider_id() {
        return Err(());
    }
    let mut parts = track_id.opaque().split(':');
    let (prefix, raw_id, raw_primary_type, raw_song_mid, raw_file_media_mid, extra) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    );
    if prefix != Some("track") || extra.is_some() {
        return Err(());
    }
    let numeric_song_id = match raw_id {
        Some("-") => None,
        Some(value) => Some(
            value
                .parse::<u64>()
                .ok()
                .filter(|value| *value != 0)
                .ok_or(())?,
        ),
        None => return Err(()),
    };
    let primary_song_type = match raw_primary_type {
        Some("-") => None,
        Some(value) => Some(value.parse::<u32>().map_err(|_| ())?),
        None => return Err(()),
    };
    let song_mid = raw_song_mid
        .filter(|value| is_safe_track_mid(value))
        .ok_or(())?;
    let file_media_mid = match raw_file_media_mid {
        Some("-") => None,
        Some(value) if is_safe_track_mid(value) => Some(value),
        _ => return Err(()),
    };
    Ok(QqMusicTrackIdentity {
        song_id: numeric_song_id,
        song_mid,
        file_media_mid,
        primary_song_type,
    })
}

fn is_safe_track_mid(value: &str) -> bool {
    !value.is_empty() && value.len() <= 64 && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn parse_media_track(track_id: &TrackId) -> Result<QqMusicMediaTrack<'_>, MediaResolutionError> {
    let identity =
        parse_track_identity(track_id).map_err(|()| MediaResolutionError::InvalidResponse)?;
    Ok(QqMusicMediaTrack {
        song_mid: identity.song_mid,
        file_media_mid: identity.file_media_mid,
    })
}

fn media_profiles(
    authenticated: bool,
    preferred_quality: AudioQuality,
) -> &'static [QqMusicAudioProfile] {
    match (authenticated, preferred_quality) {
        (false, _) | (true, AudioQuality::Standard) => &[
            QqMusicAudioProfile::StandardMp3,
            QqMusicAudioProfile::LowM4a,
        ],
        (true, AudioQuality::High) => &[
            QqMusicAudioProfile::HighMp3,
            QqMusicAudioProfile::StandardMp3,
            QqMusicAudioProfile::LowM4a,
        ],
        (true, AudioQuality::Lossless) => &[
            QqMusicAudioProfile::LosslessFlac,
            QqMusicAudioProfile::HighMp3,
            QqMusicAudioProfile::StandardMp3,
            QqMusicAudioProfile::LowM4a,
        ],
        (true, AudioQuality::Low) => &[QqMusicAudioProfile::LowM4a],
    }
}

const fn map_media_profile(profile: QqMusicAudioProfile) -> (AudioFormat, AudioQuality) {
    match profile {
        QqMusicAudioProfile::LowM4a => (AudioFormat::M4a, AudioQuality::Low),
        QqMusicAudioProfile::StandardMp3 => (AudioFormat::Mp3, AudioQuality::Standard),
        QqMusicAudioProfile::HighMp3 => (AudioFormat::Mp3, AudioQuality::High),
        QqMusicAudioProfile::LosslessFlac => (AudioFormat::Flac, AudioQuality::Lossless),
    }
}

fn parse_lyrics_track(track_id: &TrackId) -> Result<QqMusicLyricTrack<'_>, LyricsError> {
    let identity = parse_track_identity(track_id).map_err(|()| LyricsError::InvalidResponse)?;
    let song_type = identity
        .primary_song_type
        .ok_or(LyricsError::InvalidResponse)?;
    Ok(QqMusicLyricTrack {
        song_mid: identity.song_mid,
        song_type,
    })
}

fn parse_playlist_route(
    playlist_id: &PlaylistId,
) -> Result<QqMusicPlaylistRoute, UserLibraryError> {
    if playlist_id.provider() != &qq_music_provider_id() {
        return Err(UserLibraryError::InvalidResponse);
    }
    let mut parts = playlist_id.opaque().split(':');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("catalog"), Some(raw_id), None, None) => parse_nonzero_u64(raw_id)
            .map(|playlist_id| QqMusicPlaylistRoute::Public { playlist_id }),
        (Some("favorite"), Some(raw_id), None, None) => parse_nonzero_u64(raw_id)
            .map(|playlist_id| QqMusicPlaylistRoute::Account { playlist_id }),
        (Some("owned"), Some(raw_id), Some(raw_directory_id), None) => {
            let playlist_id = parse_nonzero_u64(raw_id)?;
            let directory_id = parse_nonzero_u64(raw_directory_id)?;
            if directory_id == 201 {
                Ok(QqMusicPlaylistRoute::LikedSongs)
            } else {
                Ok(QqMusicPlaylistRoute::Account { playlist_id })
            }
        }
        _ => Err(UserLibraryError::InvalidResponse),
    }
}

fn parse_owned_playlist_mutation_target(playlist_id: &PlaylistId) -> Result<u64, ()> {
    if playlist_id.provider() != &qq_music_provider_id() {
        return Err(());
    }
    let mut parts = playlist_id.opaque().split(':');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("owned"), Some(raw_playlist_id), Some(raw_directory_id), None) => {
            raw_playlist_id
                .parse::<u64>()
                .ok()
                .filter(|value| *value != 0)
                .ok_or(())?;
            raw_directory_id
                .parse::<u64>()
                .ok()
                .filter(|value| *value != 0)
                .ok_or(())
        }
        _ => Err(()),
    }
}

fn parse_nonzero_u64(value: &str) -> Result<u64, UserLibraryError> {
    value
        .parse::<u64>()
        .ok()
        .filter(|value| *value != 0)
        .ok_or(UserLibraryError::InvalidResponse)
}

fn parse_album_mid(requested_id: &AlbumId) -> Result<&str, CatalogError> {
    if requested_id.provider() != &qq_music_provider_id() {
        return Err(CatalogError::InvalidResponse);
    }
    let mut parts = requested_id.opaque().split(':');
    let (prefix, numeric_id, catalog_mid, extra) =
        (parts.next(), parts.next(), parts.next(), parts.next());
    if prefix != Some("album") || extra.is_some() {
        return Err(CatalogError::InvalidResponse);
    }
    match numeric_id {
        Some("-") => {}
        Some(value) => {
            value
                .parse::<u64>()
                .ok()
                .filter(|value| *value != 0)
                .ok_or(CatalogError::InvalidResponse)?;
        }
        None => return Err(CatalogError::InvalidResponse),
    }
    catalog_mid
        .filter(|value| is_safe_track_mid(value))
        .ok_or(CatalogError::InvalidResponse)
}

fn parse_album_mutation_id(requested_id: &AlbumId) -> Result<u64, LibraryMutationError> {
    if requested_id.provider() != &qq_music_provider_id() {
        return Err(LibraryMutationError::InvalidRequest);
    }
    let mut parts = requested_id.opaque().split(':');
    let (prefix, numeric_id, album_mid, extra) =
        (parts.next(), parts.next(), parts.next(), parts.next());
    if prefix != Some("album") || extra.is_some() {
        return Err(LibraryMutationError::InvalidRequest);
    }
    album_mid
        .filter(|value| is_safe_track_mid(value))
        .ok_or(LibraryMutationError::InvalidRequest)?;
    numeric_id
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value != 0)
        .ok_or(LibraryMutationError::InvalidRequest)
}

fn parse_artist_identity(requested_id: &ArtistId) -> Result<(Option<u64>, &str), CatalogError> {
    if requested_id.provider() != &qq_music_provider_id() {
        return Err(CatalogError::InvalidResponse);
    }
    let mut parts = requested_id.opaque().split(':');
    let (prefix, numeric_id, artist_mid, extra) =
        (parts.next(), parts.next(), parts.next(), parts.next());
    if prefix != Some("artist") || extra.is_some() {
        return Err(CatalogError::InvalidResponse);
    }
    let numeric_id = match numeric_id {
        Some("-") => None,
        Some(value) => Some(
            value
                .parse::<u64>()
                .ok()
                .filter(|value| *value != 0)
                .ok_or(CatalogError::InvalidResponse)?,
        ),
        None => return Err(CatalogError::InvalidResponse),
    };
    let artist_mid = artist_mid
        .filter(|value| is_safe_track_mid(value))
        .ok_or(CatalogError::InvalidResponse)?;
    Ok((numeric_id, artist_mid))
}

fn parse_ranking_id(requested_id: &RankingId) -> Result<u64, CatalogError> {
    if requested_id.provider() != &qq_music_provider_id() {
        return Err(CatalogError::InvalidResponse);
    }
    let mut parts = requested_id.opaque().split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("ranking"), Some(raw_id), None) => raw_id
            .parse::<u64>()
            .ok()
            .filter(|value| *value != 0)
            .ok_or(CatalogError::InvalidResponse),
        _ => Err(CatalogError::InvalidResponse),
    }
}

fn map_search_item(track: &QqMusicTrackSummary) -> Result<TrackSearchItem, ()> {
    let summary = map_track_summary(track)?;
    let album = summary.album().cloned();
    let artists = summary.artists().to_vec();
    Ok(TrackSearchItem::new(summary, album, artists))
}

fn map_artist_summary(artist: &qqmusic_client::QqMusicArtistSummary) -> Result<ArtistSummary, ()> {
    let numeric_id = artist.artist_id().filter(|value| *value != 0).ok_or(())?;
    let mid = artist
        .media_mid()
        .filter(|value| is_safe_track_mid(value))
        .ok_or(())?;
    let id = ArtistId::new(qq_music_provider_id(), format!("artist:{numeric_id}:{mid}"))
        .map_err(|_| ())?;
    ArtistSummary::new(id, artist.name())
        .map(|summary| summary.with_artwork_uri(artist_artwork_uri(mid)))
        .map_err(|_| ())
}

fn map_favorite_artist_summary(
    artist: &qqmusic_client::QqMusicArtistSummary,
) -> Result<ArtistSummary, ()> {
    if artist.artist_id().is_some() {
        return Err(());
    }
    let mid = artist
        .media_mid()
        .filter(|value| is_safe_track_mid(value))
        .ok_or(())?;
    let id = ArtistId::new(qq_music_provider_id(), format!("artist:-:{mid}")).map_err(|_| ())?;
    ArtistSummary::new(id, artist.name())
        .map(|summary| summary.with_artwork_uri(artist_artwork_uri(mid)))
        .map_err(|_| ())
}

fn map_album_summary(album: &QqMusicAlbumSummary) -> Result<AlbumSummary, ()> {
    let mid = album
        .media_mid()
        .filter(|value| is_safe_track_mid(value))
        .ok_or(())?;
    let title = album.name().ok_or(())?;
    let opaque = format!(
        "album:{}:{mid}",
        album.album_id().map_or("-".into(), |id| id.to_string())
    );
    let id = AlbumId::new(qq_music_provider_id(), opaque).map_err(|_| ())?;
    AlbumSummary::new(id, title)
        .map(|summary| summary.with_artwork_uri(album_artwork_uri(mid)))
        .map_err(|_| ())
}

const fn map_new_album_region(region: NewAlbumRegion) -> QqMusicNewAlbumArea {
    match region {
        NewAlbumRegion::MainlandChina => QqMusicNewAlbumArea::MainlandChina,
        NewAlbumRegion::HongKongTaiwan => QqMusicNewAlbumArea::HongKongTaiwan,
        NewAlbumRegion::Western => QqMusicNewAlbumArea::Western,
        NewAlbumRegion::Korea => QqMusicNewAlbumArea::Korea,
        NewAlbumRegion::Japan => QqMusicNewAlbumArea::Japan,
        NewAlbumRegion::Other => QqMusicNewAlbumArea::Other,
    }
}

const fn map_new_song_category(category: NewSongCategory) -> QqMusicNewSongCategory {
    match category {
        NewSongCategory::MainlandChina => QqMusicNewSongCategory::MainlandChina,
        NewSongCategory::Western => QqMusicNewSongCategory::Western,
        NewSongCategory::Japan => QqMusicNewSongCategory::Japan,
        NewSongCategory::Korea => QqMusicNewSongCategory::Korea,
        NewSongCategory::Latest => QqMusicNewSongCategory::Latest,
        NewSongCategory::HongKongTaiwan => QqMusicNewSongCategory::HongKongTaiwan,
    }
}

fn map_track_summary(track: &QqMusicTrackSummary) -> Result<TrackSummary, ()> {
    let file_media_mid = track.file_media_mid().unwrap_or("-");
    let id = TrackId::new(
        qq_music_provider_id(),
        format!(
            "track:{}:{}:{}:{}",
            track.track_id(),
            track.song_type(),
            track.song_mid(),
            file_media_mid
        ),
    )
    .map_err(|_| ())?;
    let artists = track
        .artists()
        .iter()
        .map(|artist| artist.name().to_owned())
        .collect();
    let credited_artists = track
        .artists()
        .iter()
        .filter_map(|artist| map_artist_summary(artist).ok())
        .collect();
    let album_title = track
        .album()
        .and_then(qqmusic_client::QqMusicAlbumSummary::name)
        .map(str::to_owned);
    let artwork_uri = track
        .album()
        .and_then(qqmusic_client::QqMusicAlbumSummary::media_mid)
        .and_then(album_artwork_uri);
    let album = track
        .album()
        .and_then(|album| map_album_summary(album).ok());
    TrackSummary::new(id, track.title(), artists)
        .map(|summary| {
            summary
                .with_membership_opaque_id(track_membership_opaque_id(
                    track.track_id(),
                    track.song_type(),
                ))
                .with_subtitle(track.subtitle().map(str::to_owned))
                .with_artists(credited_artists)
                .with_album_title(album_title)
                .with_album(album)
                .with_artwork_uri(artwork_uri)
                .with_duration_seconds(Some(track.duration_seconds()))
        })
        .map_err(|_| ())
}

fn map_track_membership_opaque_id(
    identity: &qqmusic_client::QqMusicTrackMembershipIdentity,
) -> String {
    track_membership_opaque_id(identity.track_id(), identity.song_type())
}

fn track_membership_opaque_id(song_id: u64, primary_song_type: u32) -> String {
    format!("track-membership:{song_id}:{primary_song_type}")
}

fn map_recent_track_summary(track: &QqMusicRecentTrackSummary) -> Result<TrackSummary, ()> {
    let file_media_mid = track.file_media_mid().unwrap_or("-");
    let numeric_track_id = track.track_id().filter(|value| *value != 0).ok_or(())?;
    let song_type = track.song_type().ok_or(())?;
    let id = TrackId::new(
        qq_music_provider_id(),
        format!(
            "track:{numeric_track_id}:{song_type}:{}:{file_media_mid}",
            track.song_mid()
        ),
    )
    .map_err(|_| ())?;
    let artists = track
        .artists()
        .iter()
        .map(|artist| artist.name().to_owned())
        .collect();
    let credited_artists = track
        .artists()
        .iter()
        .filter_map(|artist| {
            map_artist_summary(artist)
                .or_else(|()| map_favorite_artist_summary(artist))
                .ok()
        })
        .collect();
    let album_title = track
        .album()
        .and_then(QqMusicAlbumSummary::name)
        .map(str::to_owned);
    let artwork_uri = track
        .album()
        .and_then(QqMusicAlbumSummary::media_mid)
        .and_then(album_artwork_uri);
    let album = track
        .album()
        .and_then(|album| map_album_summary(album).ok());
    TrackSummary::new(id, track.title(), artists)
        .map(|summary| {
            summary
                .with_membership_opaque_id(track_membership_opaque_id(numeric_track_id, song_type))
                .with_subtitle(track.subtitle().map(str::to_owned))
                .with_artists(credited_artists)
                .with_album_title(album_title)
                .with_album(album)
                .with_artwork_uri(artwork_uri)
                .with_duration_seconds(Some(track.duration_seconds()))
        })
        .map_err(|_| ())
}

fn map_comment(comment: &QqMusicTrackComment) -> Result<TrackComment, CommentsError> {
    let id = TrackCommentId::new(
        qq_music_provider_id(),
        format!("comment:{}", comment.comment_id()),
    )
    .map_err(|_| CommentsError::InvalidResponse)?;
    TrackComment::new(
        id,
        comment.author_display_name(),
        comment.content(),
        comment.published_at_unix_seconds(),
        comment.praise_count(),
    )
    .map(|comment_domain| {
        comment_domain.with_author_avatar_uri(comment.author_avatar_uri().map(str::to_owned))
    })
    .map_err(|_| CommentsError::InvalidResponse)
}

fn map_music_video(video: &QqMusicTrackMusicVideo) -> Result<MusicVideo, MusicVideoError> {
    let id = MusicVideoId::new(qq_music_provider_id(), format!("mv:{}", video.vid()))
        .map_err(|_| MusicVideoError::InvalidResponse)?;
    let quality = match video.quality() {
        QqMusicMusicVideoQuality::FullHd => MusicVideoQuality::FullHd,
        QqMusicMusicVideoQuality::Hd => MusicVideoQuality::Hd,
        QqMusicMusicVideoQuality::Sd => MusicVideoQuality::Sd,
        QqMusicMusicVideoQuality::Low => MusicVideoQuality::Low,
    };
    let source = MusicVideoSource::new(video.source_uri(), quality)
        .map_err(|_| MusicVideoError::InvalidResponse)?;
    MusicVideo::new(id, video.title(), video.artist_names().to_vec(), source)
        .map(|video_domain| {
            video_domain
                .with_artwork_uri(video.artwork_uri().map(str::to_owned))
                .with_duration_seconds(Some(video.duration_seconds()))
        })
        .map_err(|_| MusicVideoError::InvalidResponse)
}

fn album_artwork_uri(media_mid: &str) -> Option<String> {
    let safe = !media_mid.is_empty()
        && media_mid
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    safe.then(|| format!("https://y.gtimg.cn/music/photo_new/T002R300x300M000{media_mid}.jpg"))
}

fn artist_artwork_uri(media_mid: &str) -> Option<String> {
    is_safe_track_mid(media_mid)
        .then(|| format!("https://y.gtimg.cn/music/photo_new/T001R300x300M000{media_mid}.jpg"))
}

fn map_lyrics(
    track_id: TrackId,
    lyrics: &QqMusicLyrics,
) -> Result<SynchronizedLyrics, LyricsError> {
    const AUXILIARY_TOLERANCE_MS: u32 = 10;

    let translations = normalize_qq_auxiliary(
        lyrics
            .translation()
            .iter()
            .map(|line| (line.start_ms(), line.text())),
        QqAuxiliaryTrack::Translation,
    );
    let romanizations = normalize_qq_auxiliary(
        lyrics
            .romanization()
            .iter()
            .map(|line| (line.start_ms(), line.text())),
        QqAuxiliaryTrack::Romanization,
    );
    let original_starts = lyrics
        .original()
        .iter()
        .map(QqMusicTimedLyricLine::start_ms)
        .collect::<Vec<_>>();
    let translation_rows = translations
        .lines
        .iter()
        .map(|(start_ms, text)| AuxiliaryLyricLine::new(*start_ms, text))
        .collect::<Vec<_>>();
    let romanization_rows = romanizations
        .lines
        .iter()
        .map(|(start_ms, text)| AuxiliaryLyricLine::new(*start_ms, text))
        .collect::<Vec<_>>();
    let translation_alignment =
        align_auxiliary_lyric_track(&original_starts, &translation_rows, AUXILIARY_TOLERANCE_MS);
    let romanization_alignment =
        align_auxiliary_lyric_track(&original_starts, &romanization_rows, AUXILIARY_TOLERANCE_MS);
    lyric_alignment_debug("translation", &translations, translation_alignment.stats());
    lyric_alignment_debug(
        "romanization",
        &romanizations,
        romanization_alignment.stats(),
    );
    let mut lines = Vec::with_capacity(lyrics.original().len());
    let mut omitted_line_count = lyrics.omitted_line_count();
    for (original_index, line) in lyrics.original().iter().enumerate() {
        let segments = line
            .segments()
            .iter()
            .map(|segment| {
                TimedLyricSegment::new(segment.text(), segment.start_ms(), segment.duration_ms())
                    .map_err(|_| LyricsError::InvalidResponse)
            })
            .collect::<Result<Vec<_>, _>>();
        let mapped = segments.and_then(|segments| {
            SynchronizedLyricLine::new(line.text(), line.start_ms(), line.duration_ms(), segments)
                .map(|mapped| {
                    mapped
                        .with_translation(aligned_auxiliary_text(
                            &translations.lines,
                            &translation_alignment,
                            original_index,
                        ))
                        .with_romanization(aligned_auxiliary_text(
                            &romanizations.lines,
                            &romanization_alignment,
                            original_index,
                        ))
                })
                .map_err(|_| LyricsError::InvalidResponse)
        });
        match mapped {
            Ok(line) => lines.push(line),
            Err(LyricsError::InvalidResponse) => {
                omitted_line_count = omitted_line_count
                    .checked_add(1)
                    .ok_or(LyricsError::InvalidResponse)?;
            }
            Err(error) => return Err(error),
        }
    }
    SynchronizedLyrics::new(track_id, lines)
        .map(|lyrics| lyrics.with_omitted_line_count(omitted_line_count))
        .map_err(|_| LyricsError::InvalidResponse)
}

#[derive(Clone, Copy)]
enum QqAuxiliaryTrack {
    Translation,
    Romanization,
}

struct NormalizedQqAuxiliaryTrack {
    lines: Vec<(u32, String)>,
    raw_line_count: usize,
    placeholder_omitted: usize,
}

fn normalize_qq_auxiliary<'a>(
    lines: impl IntoIterator<Item = (u32, &'a str)>,
    track: QqAuxiliaryTrack,
) -> NormalizedQqAuxiliaryTrack {
    let mut normalized = NormalizedQqAuxiliaryTrack {
        lines: Vec::new(),
        raw_line_count: 0,
        placeholder_omitted: 0,
    };
    for (start_ms, text) in lines {
        normalized.raw_line_count = normalized.raw_line_count.saturating_add(1);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if matches!(track, QqAuxiliaryTrack::Translation) && text == "//" {
            normalized.placeholder_omitted = normalized.placeholder_omitted.saturating_add(1);
            continue;
        }
        normalized.lines.push((start_ms, text.to_owned()));
    }
    normalized
}

fn aligned_auxiliary_text(
    lines: &[(u32, String)],
    alignment: &provider_api::LyricAuxiliaryAlignment,
    original_index: usize,
) -> Option<String> {
    alignment
        .auxiliary_index_for_original(original_index)
        .and_then(|index| lines.get(index))
        .map(|(_, text)| text.clone())
}

fn lyric_alignment_debug(
    auxiliary: &str,
    track: &NormalizedQqAuxiliaryTrack,
    stats: provider_api::LyricAuxiliaryAlignmentStats,
) {
    if std::env::var_os("FURA_LYRIC_ALIGNMENT_DEBUG").is_none() {
        return;
    }
    let [
        delta_0,
        delta_1_20,
        delta_21_100,
        delta_101_250,
        delta_251_500,
        delta_over_500,
    ] = stats.nearest_delta_buckets;
    eprintln!(
        "FURA_DIAGNOSTIC lyric_alignment provider=qq aux={auxiliary} raw_lines={} normalized_lines={} placeholder_omitted={} exact_matches={} near_matches={} ambiguous={} unmatched={} deduplicated={} delta_0={} delta_1_20={} delta_21_100={} delta_101_250={} delta_251_500={} delta_over_500={}",
        track.raw_line_count,
        track.lines.len(),
        track.placeholder_omitted,
        stats.exact_matches,
        stats.near_matches,
        stats.ambiguous_rows,
        stats.unmatched_rows,
        stats.deduplicated_rows,
        delta_0,
        delta_1_20,
        delta_21_100,
        delta_101_250,
        delta_251_500,
        delta_over_500,
    );
}

fn map_owned_playlists_error<E>(error: &QqMusicOwnedPlaylistsError<E>) -> UserLibraryError {
    match error {
        QqMusicOwnedPlaylistsError::Transport(_) => UserLibraryError::Network,
        QqMusicOwnedPlaylistsError::HttpStatus(_) | QqMusicOwnedPlaylistsError::Upstream { .. } => {
            UserLibraryError::ServiceUnavailable
        }
        QqMusicOwnedPlaylistsError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicOwnedPlaylistsError::Serialize
        | QqMusicOwnedPlaylistsError::InvalidJson
        | QqMusicOwnedPlaylistsError::MissingGlobalCode
        | QqMusicOwnedPlaylistsError::MissingResult
        | QqMusicOwnedPlaylistsError::MissingResultCode
        | QqMusicOwnedPlaylistsError::MissingData
        | QqMusicOwnedPlaylistsError::MissingPlaylists
        | QqMusicOwnedPlaylistsError::InvalidPlaylist { .. } => UserLibraryError::InvalidResponse,
    }
}

fn map_favorite_playlists_error<E>(error: &QqMusicFavoritePlaylistsError<E>) -> UserLibraryError {
    match error {
        QqMusicFavoritePlaylistsError::Transport(_) => UserLibraryError::Network,
        QqMusicFavoritePlaylistsError::HttpStatus(_)
        | QqMusicFavoritePlaylistsError::Upstream { .. } => UserLibraryError::ServiceUnavailable,
        QqMusicFavoritePlaylistsError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicFavoritePlaylistsError::MissingEncryptedUin
        | QqMusicFavoritePlaylistsError::InvalidPageSize { .. }
        | QqMusicFavoritePlaylistsError::Serialize
        | QqMusicFavoritePlaylistsError::InvalidJson
        | QqMusicFavoritePlaylistsError::MissingGlobalCode
        | QqMusicFavoritePlaylistsError::MissingResult
        | QqMusicFavoritePlaylistsError::MissingResultCode
        | QqMusicFavoritePlaylistsError::MissingData
        | QqMusicFavoritePlaylistsError::MissingPlaylists
        | QqMusicFavoritePlaylistsError::MissingTotal
        | QqMusicFavoritePlaylistsError::MissingHasMore
        | QqMusicFavoritePlaylistsError::InvalidHasMore
        | QqMusicFavoritePlaylistsError::InvalidPagination
        | QqMusicFavoritePlaylistsError::InvalidPlaylist { .. } => {
            UserLibraryError::InvalidResponse
        }
    }
}

fn map_favorite_albums_error<E>(error: &QqMusicFavoriteAlbumsError<E>) -> UserLibraryError {
    match error {
        QqMusicFavoriteAlbumsError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicFavoriteAlbumsError::Transport(_) => UserLibraryError::Network,
        QqMusicFavoriteAlbumsError::HttpStatus(_) | QqMusicFavoriteAlbumsError::Upstream { .. } => {
            UserLibraryError::ServiceUnavailable
        }
        QqMusicFavoriteAlbumsError::InvalidPageSize { .. }
        | QqMusicFavoriteAlbumsError::InvalidRange
        | QqMusicFavoriteAlbumsError::InvalidJson
        | QqMusicFavoriteAlbumsError::MissingGlobalCode
        | QqMusicFavoriteAlbumsError::MissingData
        | QqMusicFavoriteAlbumsError::MissingAlbums
        | QqMusicFavoriteAlbumsError::MissingTotal
        | QqMusicFavoriteAlbumsError::MissingHasMore
        | QqMusicFavoriteAlbumsError::InvalidHasMore
        | QqMusicFavoriteAlbumsError::InvalidPagination
        | QqMusicFavoriteAlbumsError::InvalidAlbum { .. } => UserLibraryError::InvalidResponse,
    }
}

fn map_favorite_artists_error<E>(error: &QqMusicFavoriteArtistsError<E>) -> UserLibraryError {
    match error {
        QqMusicFavoriteArtistsError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicFavoriteArtistsError::Transport(_) => UserLibraryError::Network,
        QqMusicFavoriteArtistsError::HttpStatus(_)
        | QqMusicFavoriteArtistsError::Upstream { .. } => UserLibraryError::ServiceUnavailable,
        QqMusicFavoriteArtistsError::MissingEncryptedUin
        | QqMusicFavoriteArtistsError::InvalidPageSize { .. }
        | QqMusicFavoriteArtistsError::Serialize
        | QqMusicFavoriteArtistsError::InvalidJson
        | QqMusicFavoriteArtistsError::MissingGlobalCode
        | QqMusicFavoriteArtistsError::MissingResult
        | QqMusicFavoriteArtistsError::MissingResultCode
        | QqMusicFavoriteArtistsError::MissingData
        | QqMusicFavoriteArtistsError::MissingArtists
        | QqMusicFavoriteArtistsError::MissingTotal
        | QqMusicFavoriteArtistsError::MissingHasMore
        | QqMusicFavoriteArtistsError::InvalidHasMore
        | QqMusicFavoriteArtistsError::InvalidPagination
        | QqMusicFavoriteArtistsError::InvalidArtist { .. } => UserLibraryError::InvalidResponse,
    }
}

fn map_playlist_detail_error<E>(error: &QqMusicPlaylistDetailError<E>) -> UserLibraryError {
    match error {
        QqMusicPlaylistDetailError::Transport(_) => UserLibraryError::Network,
        QqMusicPlaylistDetailError::HttpStatus(_)
        | QqMusicPlaylistDetailError::RateLimited { .. }
        | QqMusicPlaylistDetailError::Upstream { .. } => UserLibraryError::ServiceUnavailable,
        QqMusicPlaylistDetailError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicPlaylistDetailError::InvalidPlaylistId
        | QqMusicPlaylistDetailError::MissingEncryptedUin
        | QqMusicPlaylistDetailError::InvalidPageSize { .. }
        | QqMusicPlaylistDetailError::Serialize
        | QqMusicPlaylistDetailError::InvalidJson
        | QqMusicPlaylistDetailError::MissingGlobalCode
        | QqMusicPlaylistDetailError::MissingResult
        | QqMusicPlaylistDetailError::MissingResultCode
        | QqMusicPlaylistDetailError::MissingData
        | QqMusicPlaylistDetailError::MissingTracks
        | QqMusicPlaylistDetailError::MissingTotal
        | QqMusicPlaylistDetailError::MissingHasMore
        | QqMusicPlaylistDetailError::InvalidHasMore
        | QqMusicPlaylistDetailError::InvalidPagination
        | QqMusicPlaylistDetailError::InvalidTrack { .. }
        | QqMusicPlaylistDetailError::InvalidArtist { .. } => UserLibraryError::InvalidResponse,
    }
}

fn map_recent_plays_page(
    page: &QqMusicRecentPlaysPage,
) -> Result<PlaylistTracksPage, UserLibraryError> {
    let mut omitted = page.omitted_track_count();
    let mut tracks = Vec::with_capacity(page.records().len());
    for record in page.records() {
        match map_recent_track_summary(record.track()) {
            Ok(track) => tracks.push(track),
            Err(()) => {
                omitted = omitted
                    .checked_add(1)
                    .ok_or(UserLibraryError::InvalidResponse)?;
            }
        }
    }
    Ok(PlaylistTracksPage::new_with_cursor_and_total_certainty(
        page.offset(),
        page.next_offset(),
        page.total(),
        page.total_is_exact(),
        page.has_more(),
        omitted,
        tracks,
    ))
}

fn map_recent_plays_error<E>(error: &QqMusicRecentPlaysError<E>) -> UserLibraryError {
    match error {
        QqMusicRecentPlaysError::Transport(_) => UserLibraryError::Network,
        QqMusicRecentPlaysError::Rejected { .. } => UserLibraryError::CredentialRejected,
        QqMusicRecentPlaysError::HttpStatus(_)
        | QqMusicRecentPlaysError::RateLimited { .. }
        | QqMusicRecentPlaysError::DataFailure { .. }
        | QqMusicRecentPlaysError::Upstream { .. } => UserLibraryError::ServiceUnavailable,
        QqMusicRecentPlaysError::InvalidPageSize { .. }
        | QqMusicRecentPlaysError::Serialize
        | QqMusicRecentPlaysError::Signing
        | QqMusicRecentPlaysError::InvalidJson
        | QqMusicRecentPlaysError::MissingGlobalCode
        | QqMusicRecentPlaysError::MissingResult
        | QqMusicRecentPlaysError::MissingResultCode
        | QqMusicRecentPlaysError::MissingData
        | QqMusicRecentPlaysError::MissingRecords
        | QqMusicRecentPlaysError::MissingDataCode
        | QqMusicRecentPlaysError::UnexpectedHistoryType
        | QqMusicRecentPlaysError::ResponseTooLarge
        | QqMusicRecentPlaysError::InvalidPagination => UserLibraryError::InvalidResponse,
    }
}

const fn map_library_state_to_mutation_error(error: UserLibraryError) -> LibraryMutationError {
    match error {
        UserLibraryError::AuthenticationRequired => LibraryMutationError::AuthenticationRequired,
        UserLibraryError::CredentialRejected => LibraryMutationError::CredentialRejected,
        UserLibraryError::Network => LibraryMutationError::NetworkOutcomeUnknown,
        UserLibraryError::ServiceUnavailable => LibraryMutationError::ServiceUnavailable,
        UserLibraryError::InvalidResponse => LibraryMutationError::InvalidResponseOutcomeUnknown,
        UserLibraryError::Replaced => LibraryMutationError::Replaced,
    }
}

fn map_playlist_track_error<E>(error: &QqMusicPlaylistTrackError<E>) -> LibraryMutationError {
    match error {
        QqMusicPlaylistTrackError::Transport(_) => LibraryMutationError::NetworkOutcomeUnknown,
        QqMusicPlaylistTrackError::Rejected { .. } => LibraryMutationError::CredentialRejected,
        QqMusicPlaylistTrackError::HttpStatus(_)
        | QqMusicPlaylistTrackError::RateLimited
        | QqMusicPlaylistTrackError::Upstream { .. }
        | QqMusicPlaylistTrackError::MutationRejected { .. } => {
            LibraryMutationError::ServiceUnavailable
        }
        QqMusicPlaylistTrackError::InvalidDirectoryId
        | QqMusicPlaylistTrackError::InvalidSongId
        | QqMusicPlaylistTrackError::Serialize => LibraryMutationError::InvalidRequest,
        QqMusicPlaylistTrackError::InvalidJson
        | QqMusicPlaylistTrackError::MissingGlobalCode
        | QqMusicPlaylistTrackError::MissingResult
        | QqMusicPlaylistTrackError::MissingResultCode
        | QqMusicPlaylistTrackError::MissingData
        | QqMusicPlaylistTrackError::MissingMutationCode => {
            LibraryMutationError::InvalidResponseOutcomeUnknown
        }
    }
}

const fn map_direct_track_like_status_error<E>(
    error: &QqMusicTrackLikeStatusError<E>,
) -> QqMusicDirectTrackLikeStatusError {
    match error {
        QqMusicTrackLikeStatusError::InvalidBatchSize { .. }
        | QqMusicTrackLikeStatusError::InvalidSongMid { .. }
        | QqMusicTrackLikeStatusError::DuplicateSongMid { .. }
        | QqMusicTrackLikeStatusError::InvalidSongId { .. }
        | QqMusicTrackLikeStatusError::DuplicateSongId { .. }
        | QqMusicTrackLikeStatusError::Serialize => QqMusicDirectTrackLikeStatusError::InvalidTrack,
        QqMusicTrackLikeStatusError::Transport(_) => QqMusicDirectTrackLikeStatusError::Network,
        QqMusicTrackLikeStatusError::RateLimited => QqMusicDirectTrackLikeStatusError::RateLimited,
        QqMusicTrackLikeStatusError::Rejected { .. } => {
            QqMusicDirectTrackLikeStatusError::CredentialRejected
        }
        QqMusicTrackLikeStatusError::HttpStatus(_)
        | QqMusicTrackLikeStatusError::Upstream { .. } => {
            QqMusicDirectTrackLikeStatusError::ServiceUnavailable
        }
        QqMusicTrackLikeStatusError::InvalidJson
        | QqMusicTrackLikeStatusError::MissingGlobalCode
        | QqMusicTrackLikeStatusError::MissingResult
        | QqMusicTrackLikeStatusError::MissingResultCode
        | QqMusicTrackLikeStatusError::MissingData
        | QqMusicTrackLikeStatusError::MissingStatusMap => {
            QqMusicDirectTrackLikeStatusError::InvalidResponse
        }
    }
}

const fn direct_status_label(status: QqMusicTrackLikeStatus) -> &'static str {
    match status {
        QqMusicTrackLikeStatus::Liked => "liked",
        QqMusicTrackLikeStatus::NotLiked => "notLiked",
        QqMusicTrackLikeStatus::Unknown => "unknown",
    }
}

const fn direct_outcome_label(
    outcome: Result<QqMusicTrackLikeStatus, QqMusicDirectTrackLikeStatusError>,
) -> &'static str {
    match outcome {
        Ok(status) => direct_status_label(status),
        Err(QqMusicDirectTrackLikeStatusError::InvalidTrack) => "invalid_track",
        Err(QqMusicDirectTrackLikeStatusError::AuthenticationRequired) => "authentication_required",
        Err(QqMusicDirectTrackLikeStatusError::CredentialRejected) => "credential_rejected",
        Err(QqMusicDirectTrackLikeStatusError::RateLimited) => "rate_limited",
        Err(QqMusicDirectTrackLikeStatusError::Network) => "network",
        Err(QqMusicDirectTrackLikeStatusError::ServiceUnavailable) => "service_unavailable",
        Err(QqMusicDirectTrackLikeStatusError::InvalidResponse) => "invalid_response",
        Err(QqMusicDirectTrackLikeStatusError::Replaced) => "replaced",
    }
}

const fn outcome_unknown_error<E>(
    write_result: &Result<(), QqMusicPlaylistTrackError<E>>,
    readback_error: Option<&QqMusicTrackLikeStatusError<E>>,
) -> LibraryMutationError {
    if matches!(write_result, Err(QqMusicPlaylistTrackError::Transport(_)))
        || matches!(
            readback_error,
            Some(QqMusicTrackLikeStatusError::Transport(_))
        )
    {
        LibraryMutationError::NetworkOutcomeUnknown
    } else {
        LibraryMutationError::InvalidResponseOutcomeUnknown
    }
}

fn emit_track_like_mutation_diagnostic(
    diagnostic: &QqTrackLikeWriteDiagnostic,
    pre_state: QqMusicTrackLikeStatus,
    post_state: QqMusicTrackLikeStatus,
    outcome: &'static str,
) {
    provider_diagnostic(format_args!(
        "operation=track_like_mutation profile={} login_family={} http={} \
         global_code={} module_code={} data_code={} data_subcode={} ret_code={} \
         is_80105={} uses_browser_ua={} uses_ag1={} includes_tid_and_utf8={} \
         uses_extended_cookie={} gtk_source={} pre_state={} post_state={} outcome={outcome}",
        diagnostic.profile_id,
        diagnostic.login_family,
        diagnostic.http_status_bucket,
        diagnostic
            .global_code
            .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        diagnostic
            .module_code
            .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        diagnostic
            .data_code
            .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        diagnostic
            .data_subcode
            .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        diagnostic
            .ret_code
            .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        diagnostic.is_80105,
        diagnostic.uses_browser_ua,
        diagnostic.uses_ag1,
        diagnostic.includes_tid_and_utf8,
        diagnostic.uses_extended_cookie,
        diagnostic.gtk_source,
        direct_status_label(pre_state),
        direct_status_label(post_state),
    ));
}

fn map_create_playlist_error<E>(error: &QqMusicCreatePlaylistError<E>) -> LibraryMutationError {
    match error {
        QqMusicCreatePlaylistError::Transport(_) => LibraryMutationError::NetworkOutcomeUnknown,
        QqMusicCreatePlaylistError::Rejected { .. } => LibraryMutationError::CredentialRejected,
        QqMusicCreatePlaylistError::HttpStatus(_)
        | QqMusicCreatePlaylistError::Upstream { .. }
        | QqMusicCreatePlaylistError::MutationRejected { .. } => {
            LibraryMutationError::ServiceUnavailable
        }
        QqMusicCreatePlaylistError::InvalidName | QqMusicCreatePlaylistError::Serialize => {
            LibraryMutationError::InvalidRequest
        }
        QqMusicCreatePlaylistError::InvalidJson
        | QqMusicCreatePlaylistError::MissingGlobalCode
        | QqMusicCreatePlaylistError::MissingResult
        | QqMusicCreatePlaylistError::MissingResultCode
        | QqMusicCreatePlaylistError::MissingData
        | QqMusicCreatePlaylistError::MissingMutationCode
        | QqMusicCreatePlaylistError::MissingCreatedResult
        | QqMusicCreatePlaylistError::MissingPlaylistId
        | QqMusicCreatePlaylistError::ConflictingPlaylistId
        | QqMusicCreatePlaylistError::MissingDirectoryId
        | QqMusicCreatePlaylistError::InvalidReturnedName => {
            LibraryMutationError::InvalidResponseOutcomeUnknown
        }
    }
}

fn map_delete_playlist_error<E>(error: &QqMusicDeletePlaylistError<E>) -> LibraryMutationError {
    match error {
        QqMusicDeletePlaylistError::Transport(_) => LibraryMutationError::NetworkOutcomeUnknown,
        QqMusicDeletePlaylistError::Rejected { .. } => LibraryMutationError::CredentialRejected,
        QqMusicDeletePlaylistError::HttpStatus(_)
        | QqMusicDeletePlaylistError::Upstream { .. }
        | QqMusicDeletePlaylistError::MutationRejected { .. } => {
            LibraryMutationError::ServiceUnavailable
        }
        QqMusicDeletePlaylistError::InvalidDirectoryId | QqMusicDeletePlaylistError::Serialize => {
            LibraryMutationError::InvalidRequest
        }
        QqMusicDeletePlaylistError::InvalidJson
        | QqMusicDeletePlaylistError::MissingGlobalCode
        | QqMusicDeletePlaylistError::MissingResult
        | QqMusicDeletePlaylistError::MissingResultCode
        | QqMusicDeletePlaylistError::MissingData
        | QqMusicDeletePlaylistError::MissingMutationCode
        | QqMusicDeletePlaylistError::MissingDeletedResult
        | QqMusicDeletePlaylistError::MissingDirectoryId
        | QqMusicDeletePlaylistError::MismatchedDirectoryId => {
            LibraryMutationError::InvalidResponseOutcomeUnknown
        }
    }
}

fn map_album_favorite_error<E>(error: &QqMusicAlbumFavoriteError<E>) -> LibraryMutationError {
    match error {
        QqMusicAlbumFavoriteError::Transport(_) => LibraryMutationError::NetworkOutcomeUnknown,
        QqMusicAlbumFavoriteError::Rejected { .. } => LibraryMutationError::CredentialRejected,
        QqMusicAlbumFavoriteError::HttpStatus(_)
        | QqMusicAlbumFavoriteError::Upstream { .. }
        | QqMusicAlbumFavoriteError::MutationRejected { .. }
        | QqMusicAlbumFavoriteError::FailedAlbumIds => LibraryMutationError::ServiceUnavailable,
        QqMusicAlbumFavoriteError::InvalidAlbumId | QqMusicAlbumFavoriteError::Serialize => {
            LibraryMutationError::InvalidRequest
        }
        QqMusicAlbumFavoriteError::InvalidJson
        | QqMusicAlbumFavoriteError::MissingGlobalCode
        | QqMusicAlbumFavoriteError::MissingResult
        | QqMusicAlbumFavoriteError::MissingResultCode
        | QqMusicAlbumFavoriteError::MissingData
        | QqMusicAlbumFavoriteError::MissingMutationCode
        | QqMusicAlbumFavoriteError::MissingFailedAlbumIds
        | QqMusicAlbumFavoriteError::InvalidFailedAlbumIds => {
            LibraryMutationError::InvalidResponseOutcomeUnknown
        }
    }
}

fn map_search_error<E>(error: &QqMusicSearchError<E>) -> SearchError {
    match error {
        QqMusicSearchError::Transport(_) => SearchError::Network,
        QqMusicSearchError::HttpStatus(_)
        | QqMusicSearchError::RateLimited { .. }
        | QqMusicSearchError::Upstream { .. } => SearchError::ServiceUnavailable,
        QqMusicSearchError::InvalidQuery
        | QqMusicSearchError::InvalidPage { .. }
        | QqMusicSearchError::InvalidPageSize { .. }
        | QqMusicSearchError::Serialize
        | QqMusicSearchError::InvalidJson
        | QqMusicSearchError::MissingGlobalCode
        | QqMusicSearchError::MissingResult
        | QqMusicSearchError::MissingResultCode
        | QqMusicSearchError::MissingData
        | QqMusicSearchError::MissingBody
        | QqMusicSearchError::MissingSongResults
        | QqMusicSearchError::MissingTracks
        | QqMusicSearchError::MissingMeta
        | QqMusicSearchError::MissingCurrentPage
        | QqMusicSearchError::MissingNextPage
        | QqMusicSearchError::MissingTotal
        | QqMusicSearchError::InvalidPagination
        | QqMusicSearchError::InvalidTrack { .. }
        | QqMusicSearchError::InvalidArtist { .. } => SearchError::InvalidResponse,
    }
}

fn map_artist_search_error<E>(error: &QqMusicArtistSearchError<E>) -> SearchError {
    match error {
        QqMusicArtistSearchError::Transport(_) => SearchError::Network,
        QqMusicArtistSearchError::HttpStatus(_)
        | QqMusicArtistSearchError::RateLimited { .. }
        | QqMusicArtistSearchError::Upstream { .. } => SearchError::ServiceUnavailable,
        QqMusicArtistSearchError::InvalidQuery
        | QqMusicArtistSearchError::InvalidPage { .. }
        | QqMusicArtistSearchError::InvalidPageSize { .. }
        | QqMusicArtistSearchError::Serialize
        | QqMusicArtistSearchError::InvalidJson
        | QqMusicArtistSearchError::MissingGlobalCode
        | QqMusicArtistSearchError::MissingResult
        | QqMusicArtistSearchError::MissingResultCode
        | QqMusicArtistSearchError::MissingData
        | QqMusicArtistSearchError::MissingBody
        | QqMusicArtistSearchError::MissingArtistResults
        | QqMusicArtistSearchError::MissingArtists
        | QqMusicArtistSearchError::MissingMeta
        | QqMusicArtistSearchError::MissingCurrentPage
        | QqMusicArtistSearchError::MissingNextPage
        | QqMusicArtistSearchError::MissingTotal
        | QqMusicArtistSearchError::MissingPageSize
        | QqMusicArtistSearchError::InvalidPagination
        | QqMusicArtistSearchError::InvalidArtist { .. } => SearchError::InvalidResponse,
    }
}

fn map_album_search_error<E>(error: &QqMusicAlbumSearchError<E>) -> SearchError {
    match error {
        QqMusicAlbumSearchError::Transport(_) => SearchError::Network,
        QqMusicAlbumSearchError::HttpStatus(_)
        | QqMusicAlbumSearchError::RateLimited { .. }
        | QqMusicAlbumSearchError::Upstream { .. } => SearchError::ServiceUnavailable,
        QqMusicAlbumSearchError::InvalidQuery
        | QqMusicAlbumSearchError::InvalidPage { .. }
        | QqMusicAlbumSearchError::InvalidPageSize { .. }
        | QqMusicAlbumSearchError::Serialize
        | QqMusicAlbumSearchError::InvalidJson
        | QqMusicAlbumSearchError::MissingGlobalCode
        | QqMusicAlbumSearchError::MissingResult
        | QqMusicAlbumSearchError::MissingResultCode
        | QqMusicAlbumSearchError::MissingData
        | QqMusicAlbumSearchError::MissingBody
        | QqMusicAlbumSearchError::MissingAlbumResults
        | QqMusicAlbumSearchError::MissingAlbums
        | QqMusicAlbumSearchError::MissingMeta
        | QqMusicAlbumSearchError::MissingCurrentPage
        | QqMusicAlbumSearchError::MissingNextPage
        | QqMusicAlbumSearchError::MissingTotal
        | QqMusicAlbumSearchError::MissingPageSize
        | QqMusicAlbumSearchError::InvalidPagination
        | QqMusicAlbumSearchError::InvalidAlbum { .. } => SearchError::InvalidResponse,
    }
}

fn map_playlist_search_error<E>(error: &QqMusicPlaylistSearchError<E>) -> SearchError {
    match error {
        QqMusicPlaylistSearchError::Transport(_) => SearchError::Network,
        QqMusicPlaylistSearchError::HttpStatus(_)
        | QqMusicPlaylistSearchError::RateLimited { .. }
        | QqMusicPlaylistSearchError::Upstream { .. } => SearchError::ServiceUnavailable,
        QqMusicPlaylistSearchError::InvalidQuery
        | QqMusicPlaylistSearchError::InvalidPage { .. }
        | QqMusicPlaylistSearchError::InvalidPageSize { .. }
        | QqMusicPlaylistSearchError::Serialize
        | QqMusicPlaylistSearchError::InvalidJson
        | QqMusicPlaylistSearchError::MissingGlobalCode
        | QqMusicPlaylistSearchError::MissingResult
        | QqMusicPlaylistSearchError::MissingResultCode
        | QqMusicPlaylistSearchError::MissingData
        | QqMusicPlaylistSearchError::MissingBody
        | QqMusicPlaylistSearchError::MissingPlaylistResults
        | QqMusicPlaylistSearchError::MissingPlaylists
        | QqMusicPlaylistSearchError::MissingMeta
        | QqMusicPlaylistSearchError::MissingCurrentPage
        | QqMusicPlaylistSearchError::MissingNextPage
        | QqMusicPlaylistSearchError::MissingTotal
        | QqMusicPlaylistSearchError::MissingPageSize
        | QqMusicPlaylistSearchError::InvalidPagination
        | QqMusicPlaylistSearchError::InvalidPlaylist { .. } => SearchError::InvalidResponse,
    }
}

fn map_album_tracks_error<E>(error: &QqMusicAlbumTracksError<E>) -> CatalogError {
    match error {
        QqMusicAlbumTracksError::Transport(_) => CatalogError::Network,
        QqMusicAlbumTracksError::HttpStatus(_) | QqMusicAlbumTracksError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicAlbumTracksError::InvalidAlbumMid
        | QqMusicAlbumTracksError::InvalidPageSize { .. }
        | QqMusicAlbumTracksError::Serialize
        | QqMusicAlbumTracksError::InvalidJson
        | QqMusicAlbumTracksError::MissingGlobalCode
        | QqMusicAlbumTracksError::MissingResult
        | QqMusicAlbumTracksError::MissingResultCode
        | QqMusicAlbumTracksError::MissingData
        | QqMusicAlbumTracksError::MissingAlbumMid
        | QqMusicAlbumTracksError::MismatchedAlbumMid
        | QqMusicAlbumTracksError::MissingOffset
        | QqMusicAlbumTracksError::MissingTotal
        | QqMusicAlbumTracksError::MissingTracks
        | QqMusicAlbumTracksError::InvalidPagination
        | QqMusicAlbumTracksError::InvalidTrack { .. }
        | QqMusicAlbumTracksError::InvalidArtist { .. } => CatalogError::InvalidResponse,
    }
}

fn map_album_details_error<E>(error: &QqMusicAlbumDetailsError<E>) -> CatalogError {
    match error {
        QqMusicAlbumDetailsError::Transport(_) => CatalogError::Network,
        QqMusicAlbumDetailsError::HttpStatus(_) | QqMusicAlbumDetailsError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicAlbumDetailsError::InvalidAlbumMid
        | QqMusicAlbumDetailsError::Serialize
        | QqMusicAlbumDetailsError::InvalidJson
        | QqMusicAlbumDetailsError::MissingGlobalCode
        | QqMusicAlbumDetailsError::MissingResult
        | QqMusicAlbumDetailsError::MissingResultCode
        | QqMusicAlbumDetailsError::MissingData
        | QqMusicAlbumDetailsError::MissingBasicInfo
        | QqMusicAlbumDetailsError::MissingSingers
        | QqMusicAlbumDetailsError::InvalidAlbum { .. }
        | QqMusicAlbumDetailsError::MismatchedAlbumMid
        | QqMusicAlbumDetailsError::InvalidArtist { .. }
        | QqMusicAlbumDetailsError::InvalidMetadata { .. } => CatalogError::InvalidResponse,
    }
}

fn map_artist_tracks_error<E>(error: &QqMusicArtistTracksError<E>) -> CatalogError {
    match error {
        QqMusicArtistTracksError::Transport(_) => CatalogError::Network,
        QqMusicArtistTracksError::HttpStatus(_) | QqMusicArtistTracksError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicArtistTracksError::InvalidArtistId
        | QqMusicArtistTracksError::InvalidArtistMid
        | QqMusicArtistTracksError::InvalidPageSize { .. }
        | QqMusicArtistTracksError::Serialize
        | QqMusicArtistTracksError::InvalidJson
        | QqMusicArtistTracksError::MissingGlobalCode
        | QqMusicArtistTracksError::MissingResult
        | QqMusicArtistTracksError::MissingResultCode
        | QqMusicArtistTracksError::MissingData
        | QqMusicArtistTracksError::MissingArtistMid
        | QqMusicArtistTracksError::MismatchedArtistMid
        | QqMusicArtistTracksError::MissingTotal
        | QqMusicArtistTracksError::MissingTracks
        | QqMusicArtistTracksError::InvalidPagination
        | QqMusicArtistTracksError::InvalidTrack { .. }
        | QqMusicArtistTracksError::InvalidArtist { .. } => CatalogError::InvalidResponse,
    }
}

fn map_artist_albums_error<E>(error: &QqMusicArtistAlbumsError<E>) -> CatalogError {
    match error {
        QqMusicArtistAlbumsError::Transport(_) => CatalogError::Network,
        QqMusicArtistAlbumsError::HttpStatus(_) | QqMusicArtistAlbumsError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicArtistAlbumsError::InvalidArtistMid
        | QqMusicArtistAlbumsError::InvalidPageSize { .. }
        | QqMusicArtistAlbumsError::Serialize
        | QqMusicArtistAlbumsError::InvalidJson
        | QqMusicArtistAlbumsError::MissingGlobalCode
        | QqMusicArtistAlbumsError::MissingResult
        | QqMusicArtistAlbumsError::MissingResultCode
        | QqMusicArtistAlbumsError::MissingData
        | QqMusicArtistAlbumsError::MissingArtistMid
        | QqMusicArtistAlbumsError::MismatchedArtistMid
        | QqMusicArtistAlbumsError::MissingTotal
        | QqMusicArtistAlbumsError::MissingAlbums
        | QqMusicArtistAlbumsError::InvalidPagination
        | QqMusicArtistAlbumsError::InvalidAlbum { .. } => CatalogError::InvalidResponse,
    }
}

fn map_new_albums_error<E>(error: &QqMusicNewAlbumsError<E>) -> CatalogError {
    match error {
        QqMusicNewAlbumsError::Transport(_) => CatalogError::Network,
        QqMusicNewAlbumsError::HttpStatus(_) | QqMusicNewAlbumsError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicNewAlbumsError::InvalidPageSize { .. }
        | QqMusicNewAlbumsError::Serialize
        | QqMusicNewAlbumsError::InvalidJson
        | QqMusicNewAlbumsError::MissingGlobalCode
        | QqMusicNewAlbumsError::MissingResult
        | QqMusicNewAlbumsError::MissingResultCode
        | QqMusicNewAlbumsError::MissingData
        | QqMusicNewAlbumsError::MissingTotal
        | QqMusicNewAlbumsError::MissingAlbums
        | QqMusicNewAlbumsError::InvalidPagination
        | QqMusicNewAlbumsError::InvalidAlbum { .. }
        | QqMusicNewAlbumsError::InvalidArtist { .. } => CatalogError::InvalidResponse,
    }
}

fn map_new_songs_error<E>(error: &QqMusicNewSongsError<E>) -> CatalogError {
    match error {
        QqMusicNewSongsError::Transport(_) => CatalogError::Network,
        QqMusicNewSongsError::HttpStatus(_) | QqMusicNewSongsError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicNewSongsError::Serialize
        | QqMusicNewSongsError::InvalidJson
        | QqMusicNewSongsError::MissingGlobalCode
        | QqMusicNewSongsError::MissingResult
        | QqMusicNewSongsError::MissingResultCode
        | QqMusicNewSongsError::MissingData
        | QqMusicNewSongsError::MissingReturnedCategory
        | QqMusicNewSongsError::MismatchedCategory
        | QqMusicNewSongsError::MissingTracks
        | QqMusicNewSongsError::TooManyTracks { .. }
        | QqMusicNewSongsError::InvalidTrack { .. }
        | QqMusicNewSongsError::InvalidArtist { .. } => CatalogError::InvalidResponse,
    }
}

fn map_recommendations_error<E>(
    error: &QqMusicRecommendedPlaylistsError<E>,
) -> RecommendationError {
    match error {
        QqMusicRecommendedPlaylistsError::Transport(_) => RecommendationError::Network,
        QqMusicRecommendedPlaylistsError::HttpStatus(_)
        | QqMusicRecommendedPlaylistsError::Upstream { .. } => {
            RecommendationError::ServiceUnavailable
        }
        QqMusicRecommendedPlaylistsError::InvalidPageSize { .. }
        | QqMusicRecommendedPlaylistsError::Serialize
        | QqMusicRecommendedPlaylistsError::InvalidJson
        | QqMusicRecommendedPlaylistsError::MissingGlobalCode
        | QqMusicRecommendedPlaylistsError::MissingResult
        | QqMusicRecommendedPlaylistsError::MissingResultCode
        | QqMusicRecommendedPlaylistsError::MissingData
        | QqMusicRecommendedPlaylistsError::MissingPlaylists
        | QqMusicRecommendedPlaylistsError::MissingHasMore
        | QqMusicRecommendedPlaylistsError::InvalidPagination
        | QqMusicRecommendedPlaylistsError::InvalidPlaylist { .. } => {
            RecommendationError::InvalidResponse
        }
    }
}

fn map_official_playlists_error<E>(
    error: &QqMusicOfficialPlaylistsError<E>,
) -> RecommendationError {
    match error {
        QqMusicOfficialPlaylistsError::Transport(_) => RecommendationError::Network,
        QqMusicOfficialPlaylistsError::HttpStatus(_)
        | QqMusicOfficialPlaylistsError::Upstream { .. } => RecommendationError::ServiceUnavailable,
        QqMusicOfficialPlaylistsError::InvalidPage { .. }
        | QqMusicOfficialPlaylistsError::InvalidPageSize { .. }
        | QqMusicOfficialPlaylistsError::Serialize
        | QqMusicOfficialPlaylistsError::InvalidJson
        | QqMusicOfficialPlaylistsError::MissingGlobalCode
        | QqMusicOfficialPlaylistsError::MissingResult
        | QqMusicOfficialPlaylistsError::MissingResultCode
        | QqMusicOfficialPlaylistsError::MissingData
        | QqMusicOfficialPlaylistsError::MissingTotal
        | QqMusicOfficialPlaylistsError::MissingPlaylists
        | QqMusicOfficialPlaylistsError::InvalidPagination
        | QqMusicOfficialPlaylistsError::InvalidPlaylist { .. } => {
            RecommendationError::InvalidResponse
        }
    }
}

fn map_daily_recommendation_error<E>(
    error: &QqMusicDailyRecommendationError<E>,
) -> DailyRecommendationError {
    match error {
        QqMusicDailyRecommendationError::Rejected { .. } => {
            DailyRecommendationError::CredentialRejected
        }
        QqMusicDailyRecommendationError::Transport(_) => DailyRecommendationError::Network,
        QqMusicDailyRecommendationError::HttpStatus(_)
        | QqMusicDailyRecommendationError::Upstream { .. } => {
            DailyRecommendationError::ServiceUnavailable
        }
        QqMusicDailyRecommendationError::Serialize
        | QqMusicDailyRecommendationError::InvalidJson
        | QqMusicDailyRecommendationError::MissingGlobalCode
        | QqMusicDailyRecommendationError::MissingResult
        | QqMusicDailyRecommendationError::MissingResultCode
        | QqMusicDailyRecommendationError::MissingData
        | QqMusicDailyRecommendationError::MissingDataCode
        | QqMusicDailyRecommendationError::MissingShelves
        | QqMusicDailyRecommendationError::InvalidFeed
        | QqMusicDailyRecommendationError::MultipleDailyPlaylists
        | QqMusicDailyRecommendationError::InvalidDailyPlaylist { .. } => {
            DailyRecommendationError::InvalidResponse
        }
    }
}

fn map_personalized_playlists_error<E>(
    error: &QqMusicPersonalizedPlaylistsError<E>,
) -> PersonalizedPlaylistsError {
    match error {
        QqMusicPersonalizedPlaylistsError::Rejected { .. } => {
            PersonalizedPlaylistsError::CredentialRejected
        }
        QqMusicPersonalizedPlaylistsError::Transport(_) => PersonalizedPlaylistsError::Network,
        QqMusicPersonalizedPlaylistsError::HttpStatus(_)
        | QqMusicPersonalizedPlaylistsError::Upstream { .. } => {
            PersonalizedPlaylistsError::ServiceUnavailable
        }
        QqMusicPersonalizedPlaylistsError::Serialize
        | QqMusicPersonalizedPlaylistsError::InvalidJson
        | QqMusicPersonalizedPlaylistsError::MissingGlobalCode
        | QqMusicPersonalizedPlaylistsError::MissingResult
        | QqMusicPersonalizedPlaylistsError::MissingResultCode
        | QqMusicPersonalizedPlaylistsError::MissingData
        | QqMusicPersonalizedPlaylistsError::MissingDataCode
        | QqMusicPersonalizedPlaylistsError::MissingShelves
        | QqMusicPersonalizedPlaylistsError::InvalidFeed
        | QqMusicPersonalizedPlaylistsError::MultiplePlaylistShelves
        | QqMusicPersonalizedPlaylistsError::TooManyPlaylists
        | QqMusicPersonalizedPlaylistsError::DuplicatePlaylistId
        | QqMusicPersonalizedPlaylistsError::InvalidPlaylist { .. } => {
            PersonalizedPlaylistsError::InvalidResponse
        }
    }
}

fn map_personalized_tracks_error<E>(
    error: &QqMusicPersonalizedTracksError<E>,
) -> PersonalizedTracksError {
    match error {
        QqMusicPersonalizedTracksError::Rejected { .. } => {
            PersonalizedTracksError::CredentialRejected
        }
        QqMusicPersonalizedTracksError::Transport(_) => PersonalizedTracksError::Network,
        QqMusicPersonalizedTracksError::HttpStatus(_)
        | QqMusicPersonalizedTracksError::Upstream { .. } => {
            PersonalizedTracksError::ServiceUnavailable
        }
        QqMusicPersonalizedTracksError::Serialize
        | QqMusicPersonalizedTracksError::InvalidJson
        | QqMusicPersonalizedTracksError::MissingGlobalCode
        | QqMusicPersonalizedTracksError::MissingResult
        | QqMusicPersonalizedTracksError::MissingResultCode
        | QqMusicPersonalizedTracksError::MissingData
        | QqMusicPersonalizedTracksError::MissingTracks
        | QqMusicPersonalizedTracksError::TooManyTracks { .. }
        | QqMusicPersonalizedTracksError::DuplicateTrackIdentity
        | QqMusicPersonalizedTracksError::InvalidTrack { .. }
        | QqMusicPersonalizedTracksError::InvalidArtist { .. } => {
            PersonalizedTracksError::InvalidResponse
        }
    }
}

fn map_related_tracks_error<E>(error: &QqMusicRelatedTracksError<E>) -> RelatedTracksError {
    match error {
        QqMusicRelatedTracksError::Transport(_) => RelatedTracksError::Network,
        QqMusicRelatedTracksError::HttpStatus(_) | QqMusicRelatedTracksError::Upstream { .. } => {
            RelatedTracksError::ServiceUnavailable
        }
        QqMusicRelatedTracksError::InvalidSongId
        | QqMusicRelatedTracksError::Serialize
        | QqMusicRelatedTracksError::Signing
        | QqMusicRelatedTracksError::InvalidJson
        | QqMusicRelatedTracksError::MissingGlobalCode
        | QqMusicRelatedTracksError::MissingResult
        | QqMusicRelatedTracksError::MissingResultCode
        | QqMusicRelatedTracksError::MissingData
        | QqMusicRelatedTracksError::MissingTracks
        | QqMusicRelatedTracksError::TooManyTracks { .. }
        | QqMusicRelatedTracksError::DuplicateTrackIdentity
        | QqMusicRelatedTracksError::InvalidTrack { .. }
        | QqMusicRelatedTracksError::InvalidArtist { .. } => RelatedTracksError::InvalidResponse,
    }
}

fn map_radar_error<E>(error: &QqMusicRadarError<E>) -> RadarRecommendationError {
    match error {
        QqMusicRadarError::Rejected { .. } => RadarRecommendationError::CredentialRejected,
        QqMusicRadarError::Transport(_) => RadarRecommendationError::Network,
        QqMusicRadarError::HttpStatus(_) | QqMusicRadarError::Upstream { .. } => {
            RadarRecommendationError::ServiceUnavailable
        }
        QqMusicRadarError::InvalidPage { .. }
        | QqMusicRadarError::Serialize
        | QqMusicRadarError::InvalidJson
        | QqMusicRadarError::MissingGlobalCode
        | QqMusicRadarError::MissingResult
        | QqMusicRadarError::MissingResultCode
        | QqMusicRadarError::MissingData
        | QqMusicRadarError::MissingTracks
        | QqMusicRadarError::MissingHasMore
        | QqMusicRadarError::InvalidPagination
        | QqMusicRadarError::InvalidTrack { .. }
        | QqMusicRadarError::InvalidArtist { .. } => RadarRecommendationError::InvalidResponse,
    }
}

fn map_rankings_error<E>(error: &QqMusicRankingsError<E>) -> CatalogError {
    match error {
        QqMusicRankingsError::Transport(_) => CatalogError::Network,
        QqMusicRankingsError::HttpStatus(_) | QqMusicRankingsError::Upstream { .. } => {
            CatalogError::ServiceUnavailable
        }
        QqMusicRankingsError::InvalidRankingId
        | QqMusicRankingsError::InvalidPageSize { .. }
        | QqMusicRankingsError::Serialize
        | QqMusicRankingsError::InvalidJson
        | QqMusicRankingsError::MissingGlobalCode
        | QqMusicRankingsError::MissingResult
        | QqMusicRankingsError::MissingResultCode
        | QqMusicRankingsError::MissingData
        | QqMusicRankingsError::MissingGroups
        | QqMusicRankingsError::InvalidGroup { .. }
        | QqMusicRankingsError::InvalidRanking { .. }
        | QqMusicRankingsError::MismatchedRankingId
        | QqMusicRankingsError::MissingTotal
        | QqMusicRankingsError::MissingTracks
        | QqMusicRankingsError::InvalidPagination
        | QqMusicRankingsError::InvalidTrack { .. }
        | QqMusicRankingsError::InvalidArtist { .. } => CatalogError::InvalidResponse,
    }
}

fn map_comments_error<E>(error: &QqMusicTrackCommentsError<E>) -> CommentsError {
    match error {
        QqMusicTrackCommentsError::Transport(_) => CommentsError::Network,
        QqMusicTrackCommentsError::HttpStatus(_) | QqMusicTrackCommentsError::Upstream { .. } => {
            CommentsError::ServiceUnavailable
        }
        QqMusicTrackCommentsError::InvalidSongId
        | QqMusicTrackCommentsError::InvalidPageSize { .. }
        | QqMusicTrackCommentsError::InvalidOffset { .. }
        | QqMusicTrackCommentsError::InvalidJson
        | QqMusicTrackCommentsError::MissingLatestComments
        | QqMusicTrackCommentsError::MissingTotal
        | QqMusicTrackCommentsError::InvalidPagination
        | QqMusicTrackCommentsError::InvalidComment { .. } => CommentsError::InvalidResponse,
    }
}

fn map_music_video_error<E>(error: &QqMusicTrackMusicVideoError<E>) -> MusicVideoError {
    match error {
        QqMusicTrackMusicVideoError::Transport { .. } => MusicVideoError::Network,
        QqMusicTrackMusicVideoError::HttpStatus { .. }
        | QqMusicTrackMusicVideoError::Upstream { .. } => MusicVideoError::ServiceUnavailable,
        QqMusicTrackMusicVideoError::SourceUnavailable => MusicVideoError::SourceUnavailable,
        QqMusicTrackMusicVideoError::InvalidSongMid
        | QqMusicTrackMusicVideoError::RandomnessUnavailable
        | QqMusicTrackMusicVideoError::Serialize(_)
        | QqMusicTrackMusicVideoError::InvalidJson(_)
        | QqMusicTrackMusicVideoError::InvalidResponse { .. } => MusicVideoError::InvalidResponse,
    }
}

fn map_media_error<E>(error: &QqMusicMediaError<E>) -> MediaResolutionError {
    match error {
        QqMusicMediaError::Transport { .. } => MediaResolutionError::Network,
        QqMusicMediaError::HttpStatus { .. } | QqMusicMediaError::Upstream { .. } => {
            MediaResolutionError::ServiceUnavailable
        }
        QqMusicMediaError::Rejected { .. } => MediaResolutionError::CredentialRejected,
        QqMusicMediaError::Unavailable { .. } => MediaResolutionError::Unavailable,
        QqMusicMediaError::RandomnessUnavailable | QqMusicMediaError::Serialize(_) => {
            MediaResolutionError::CoreUnavailable
        }
        QqMusicMediaError::InvalidSongMid
        | QqMusicMediaError::InvalidFileMediaMid
        | QqMusicMediaError::InvalidJson(_)
        | QqMusicMediaError::InvalidResponse { .. } => MediaResolutionError::InvalidResponse,
    }
}

fn map_lyrics_error<E>(error: &QqMusicLyricsError<E>) -> LyricsError {
    match error {
        QqMusicLyricsError::Transport(_) => LyricsError::Network,
        QqMusicLyricsError::HttpStatus(_) | QqMusicLyricsError::Upstream { .. } => {
            LyricsError::ServiceUnavailable
        }
        QqMusicLyricsError::Rejected { .. } => LyricsError::CredentialRejected,
        QqMusicLyricsError::Unavailable => LyricsError::Unavailable,
        QqMusicLyricsError::InvalidSongMid
        | QqMusicLyricsError::Serialize
        | QqMusicLyricsError::InvalidJson
        | QqMusicLyricsError::MissingGlobalCode
        | QqMusicLyricsError::MissingResult
        | QqMusicLyricsError::MissingResultCode
        | QqMusicLyricsError::MissingData
        | QqMusicLyricsError::MissingLyrics
        | QqMusicLyricsError::InvalidDocument { .. } => LyricsError::InvalidResponse,
    }
}

fn map_login_error<E>(error: WechatQrLoginError<E>) -> AuthenticationError {
    match error {
        WechatQrLoginError::Protocol(error) => map_qr_error(&error),
        WechatQrLoginError::QqProtocol(error) => map_qq_qr_error(&error),
        WechatQrLoginError::CredentialExchange(error) => map_exchange_error(&error),
        WechatQrLoginError::Cancelled => AuthenticationError::Cancelled,
        WechatQrLoginError::Superseded => AuthenticationError::Replaced,
        WechatQrLoginError::CoordinatorClosed => AuthenticationError::SessionClosed,
        WechatQrLoginError::SessionFinished => AuthenticationError::SessionFinished,
        WechatQrLoginError::SessionTimedOut => AuthenticationError::TimedOut,
        WechatQrLoginError::TransportFailureLimitReached { .. } => {
            AuthenticationError::TooManyNetworkFailures
        }
    }
}

fn map_desktop_quick_login_error<E>(
    error: QqDesktopQuickLoginError<E>,
) -> DesktopQuickAuthenticationError {
    match error {
        QqDesktopQuickLoginError::ClientUnavailable => {
            DesktopQuickAuthenticationError::ClientUnavailable
        }
        QqDesktopQuickLoginError::Transport(_) => DesktopQuickAuthenticationError::Network,
        QqDesktopQuickLoginError::HttpStatus { .. } => {
            DesktopQuickAuthenticationError::ServiceUnavailable
        }
        QqDesktopQuickLoginError::InvalidSelection => {
            DesktopQuickAuthenticationError::InvalidSelection
        }
        QqDesktopQuickLoginError::Rejected => DesktopQuickAuthenticationError::Rejected,
        QqDesktopQuickLoginError::QqConnect(error) => match map_qq_qr_error(&error) {
            AuthenticationError::Network => DesktopQuickAuthenticationError::Network,
            AuthenticationError::ServiceUnavailable => {
                DesktopQuickAuthenticationError::ServiceUnavailable
            }
            AuthenticationError::Rejected => DesktopQuickAuthenticationError::Rejected,
            _ => DesktopQuickAuthenticationError::InvalidResponse,
        },
        QqDesktopQuickLoginError::InvalidResponse
        | QqDesktopQuickLoginError::MissingClientKey
        | QqDesktopQuickLoginError::RandomnessUnavailable
        | QqDesktopQuickLoginError::ClockBeforeUnixEpoch => {
            DesktopQuickAuthenticationError::InvalidResponse
        }
    }
}

fn map_qq_qr_error<E>(error: &QqQrError<E>) -> AuthenticationError {
    match error {
        QqQrError::Transport(_) => AuthenticationError::Network,
        QqQrError::HttpStatus { .. } => AuthenticationError::ServiceUnavailable,
        QqQrError::Credential(qqmusic_client::LoginCredentialError::Upstream { .. }) => {
            AuthenticationError::Rejected
        }
        QqQrError::InvalidImage
        | QqQrError::MissingQrsig
        | QqQrError::InvalidCookie
        | QqQrError::ClockBeforeUnixEpoch
        | QqQrError::RandomnessUnavailable
        | QqQrError::ResponseNotUtf8
        | QqQrError::InvalidPollResponse
        | QqQrError::UnrecognizedPollStatus(_)
        | QqQrError::MissingAuthorization
        | QqQrError::MissingPSkey
        | QqQrError::MissingRedirect
        | QqQrError::MissingAuthorizationCode
        | QqQrError::Serialize
        | QqQrError::Credential(_) => AuthenticationError::InvalidResponse,
    }
}

fn map_qr_error<E>(error: &WechatQrError<E>) -> AuthenticationError {
    match error {
        WechatQrError::Transport(_) => AuthenticationError::Network,
        WechatQrError::HttpStatus { .. } => AuthenticationError::ServiceUnavailable,
        WechatQrError::ConnectPageTooLarge
        | WechatQrError::ConnectPageNotUtf8
        | WechatQrError::MissingIdentifier
        | WechatQrError::InvalidIdentifier
        | WechatQrError::ImageTooLarge
        | WechatQrError::InvalidImage
        | WechatQrError::ClockBeforeUnixEpoch
        | WechatQrError::PollResponseTooLarge
        | WechatQrError::PollResponseNotUtf8
        | WechatQrError::MissingPollStatus
        | WechatQrError::InvalidPollStatus
        | WechatQrError::MissingAuthorizationCode
        | WechatQrError::UnrecognizedPollStatus { .. } => AuthenticationError::InvalidResponse,
    }
}

fn map_exchange_error<E>(error: &WechatCredentialExchangeError<E>) -> AuthenticationError {
    match error {
        WechatCredentialExchangeError::Transport(_) => AuthenticationError::Network,
        WechatCredentialExchangeError::HttpStatus(_) => AuthenticationError::ServiceUnavailable,
        WechatCredentialExchangeError::Upstream { .. } => AuthenticationError::Rejected,
        WechatCredentialExchangeError::Serialize
        | WechatCredentialExchangeError::InvalidJson
        | WechatCredentialExchangeError::MissingGlobalCode
        | WechatCredentialExchangeError::MissingLoginResult
        | WechatCredentialExchangeError::MissingCredentialData
        | WechatCredentialExchangeError::InvalidCredential(_)
        | WechatCredentialExchangeError::InvalidExpiry(_)
        | WechatCredentialExchangeError::UnexpectedLoginType(_) => {
            AuthenticationError::InvalidResponse
        }
    }
}

fn map_verification_error<E>(error: &CredentialVerificationError<E>) -> AuthenticationError {
    match error {
        CredentialVerificationError::Transport(_) => AuthenticationError::Network,
        CredentialVerificationError::HttpStatus(_)
        | CredentialVerificationError::Upstream { .. } => AuthenticationError::ServiceUnavailable,
        CredentialVerificationError::Rejected { .. } => AuthenticationError::Rejected,
        CredentialVerificationError::Serialize
        | CredentialVerificationError::InvalidJson
        | CredentialVerificationError::MissingGlobalCode
        | CredentialVerificationError::MissingVerificationResult
        | CredentialVerificationError::MissingVerificationCode => {
            AuthenticationError::InvalidResponse
        }
    }
}

fn map_account_summary_error<E>(error: &CredentialVerificationError<E>) -> AccountSummaryError {
    match error {
        CredentialVerificationError::Transport(_) => AccountSummaryError::Network,
        CredentialVerificationError::HttpStatus(_)
        | CredentialVerificationError::Upstream { .. } => AccountSummaryError::ServiceUnavailable,
        CredentialVerificationError::Rejected { .. } => AccountSummaryError::CredentialRejected,
        CredentialVerificationError::Serialize
        | CredentialVerificationError::InvalidJson
        | CredentialVerificationError::MissingGlobalCode
        | CredentialVerificationError::MissingVerificationResult
        | CredentialVerificationError::MissingVerificationCode => {
            AccountSummaryError::InvalidResponse
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::{
        QqMusicCredentialRestoreState, QqMusicCredentialTransferError, QqMusicProvider,
        QqMusicRefreshFailure, QqMusicRefreshPrepareState, QqMusicRefreshTrigger,
        QqMusicStagedRecoveryAction,
    };
    use music_domain::{
        AlbumId, ArtistId, AudioFormat, AudioQuality, NewAlbumRegion, NewSongCategory, PlaylistId,
        PlaylistOwnership, PlaylistPurpose, ProviderId, RankingId, TrackId, TrackSummary,
    };
    use provider_api::{
        AccountSummaryError, AccountSummaryProvider, AlbumDetailsProvider,
        AlbumFavoriteMutationProvider, AlbumSearchProvider, AlbumTracksProvider,
        ArtistAlbumsProvider, ArtistSearchProvider, ArtistTracksProvider, CatalogError,
        CommentsError, DailyRecommendationError, DailyRecommendationProvider,
        FavoriteAlbumsProvider, FavoriteArtistsProvider, LibraryMutationError, LyricsError,
        LyricsProvider, MediaResolutionError, MediaSourceResolver, MusicProvider, MusicVideoError,
        NewAlbumReleasesProvider, NewSongsProvider, OfficialPlaylistsProvider,
        OwnedPlaylistsProvider, PersonalizedPlaylistsError, PersonalizedPlaylistsProvider,
        PersonalizedTracksError, PersonalizedTracksProvider, PlaylistCreationProvider,
        PlaylistDeletionProvider, PlaylistDetailsProvider, PlaylistSearchProvider,
        PlaylistTrackMutationProvider, ProviderCapability, QrAuthenticationChannel,
        QrAuthenticationProgress, QrAuthenticationProvider, QrAuthenticationSession, QrImageFormat,
        RadarRecommendationError, RadarRecommendationsProvider, RankingsProvider,
        RecentHistoryProvider, RecommendationError, RecommendedPlaylistsProvider,
        RelatedTracksError, RelatedTracksProvider, SearchError, TrackCommentsProvider,
        TrackLikeMutationProvider, TrackMusicVideoProvider, TrackSearchProvider, UserLibraryError,
        UserPlaylistsProvider,
    };
    use qqmusic_client::{
        Credential, CredentialExpiry, CredentialRefreshExpiry, CredentialSessionSecrets,
        HttpMethod, HttpRequest, HttpResponse, HttpTransport, LoginType, QqMusicAlbumDetailsError,
        QqMusicAlbumSearchError, QqMusicAlbumTracksError, QqMusicArtistAlbumsError,
        QqMusicArtistSearchError, QqMusicArtistTracksError, QqMusicClient,
        QqMusicDailyRecommendationError, QqMusicFavoriteAlbumsError, QqMusicFavoriteArtistsError,
        QqMusicNewAlbumsError, QqMusicNewSongsError, QqMusicPersonalizedPlaylistsError,
        QqMusicPersonalizedTracksError, QqMusicPlaylistSearchError, QqMusicRadarError,
        QqMusicRankingsError, QqMusicRecommendedPlaylistsError, QqMusicSearchError,
        QqMusicTrackCommentsError, QqMusicTrackMusicVideoError,
    };
    use serde_json::{Value, json};
    use tokio::sync::{Barrier, Notify};

    struct SuccessfulAuthenticationTransport;

    struct VerificationTransport {
        response: HttpResponse,
    }

    struct RefreshAndVerifyTransport {
        refresh_calls: AtomicUsize,
        verification_calls: AtomicUsize,
    }

    struct QqTypeTwoRefreshAndVerifyTransport {
        refresh_calls: AtomicUsize,
        verification_calls: AtomicUsize,
    }

    struct RejectingReadsThenRefreshTransport {
        account_calls: AtomicUsize,
        refresh_calls: AtomicUsize,
        first_reads: Barrier,
    }

    struct RefreshTerminalTransport {
        calls: AtomicUsize,
        status: u16,
        body: Vec<u8>,
    }

    struct OwnedPlaylistsTransport {
        response: HttpResponse,
    }

    struct UserPlaylistsTransport {
        responses: Mutex<VecDeque<HttpResponse>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    struct PlaylistDetailTransport {
        responses: Mutex<VecDeque<HttpResponse>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    struct SearchTransport {
        response: HttpResponse,
    }

    struct TrackLikeTransport {
        response: HttpResponse,
        requests: Mutex<Vec<HttpRequest>>,
    }

    fn assert_mutation_capable_track(track: &TrackSummary) {
        let identity = super::parse_track_identity(track.id())
            .expect("QQ presentation Track must retain Provider mutation identity");
        let song_id = identity
            .song_id
            .expect("QQ presentation Track must retain numeric song ID");
        let song_type = identity
            .primary_song_type
            .expect("QQ presentation Track must retain primary song type");
        assert_eq!(
            track.membership_opaque_id(),
            super::track_membership_opaque_id(song_id, song_type)
        );
    }

    struct MediaTransport {
        responses: Mutex<VecDeque<HttpResponse>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    struct CachedDispatchMediaTransport {
        dispatch_calls: AtomicUsize,
        vkey_calls: AtomicUsize,
        dispatch_started: Notify,
        release_dispatch: Notify,
    }

    struct LyricsTransport {
        response: Mutex<Option<HttpResponse>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    const SYNTHETIC_ORIGINAL_LYRIC: &str = "6447440FA5912BEC47EBDC0F7AB9DBF847898BC76ABCB709C0C54D9D6978ECB97215F4B28B51CCAE8B4EB4770A40E946F617E688A35972D20678A27250A2CC7A27B47B4F03BC55A3A2C612D6BB5D5E1F84A193DD1300931765FDCE14968B9672AC39037736BFCF7477FFB1FC1A30262A2642D946938797373D17F93807532D4521F920DE15943C1C159ECE086BD712BBD41B53DB6F9B3611440AD23536818A61FCDEA679DAB19A08";
    const SYNTHETIC_TRANSLATION_LYRIC: &str = "32DABB4C5E9846FA45D76834744321F1D6DEBD05CD29B5D704D95053C04BB7107871D3901D3239B44E462C5D14EF95C3";
    const SYNTHETIC_ROMANIZATION_LYRIC: &str =
        "32DABB4C5E9846FAF51AD82250F0023B114969FFF15F2E8D0463E1D98F0635733405C33283708F7F";

    impl OwnedPlaylistsTransport {
        fn new(code: i64) -> Self {
            Self {
                response: HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.musicasset.PlaylistBaseRead": {
                            "code": code,
                            "data": {
                                "v_playlist": [{
                                    "tid": 7001,
                                    "dirId": 201,
                                    "dirName": "Synthetic liked songs",
                                    "picUrl": "https://example.invalid/liked.jpg",
                                    "songNum": 42
                                }]
                            }
                        }
                    }))
                    .expect("fixture JSON"),
                ),
            }
        }
    }

    impl UserPlaylistsTransport {
        fn new(favorite_responses: impl IntoIterator<Item = Value>) -> Self {
            let owned = json!({
                "code": 0,
                "music.musicasset.PlaylistBaseRead": {
                    "code": 0,
                    "data": {
                        "v_playlist": [
                            {
                                "tid": 7001,
                                "dirId": 201,
                                "dirName": "Synthetic liked songs",
                                "songNum": 42
                            },
                            {
                                "tid": 7002,
                                "dirId": 202,
                                "dirName": "Synthetic owned list"
                            }
                        ]
                    }
                }
            });
            Self::from_responses(std::iter::once(owned).chain(favorite_responses))
        }

        fn from_responses(responses: impl IntoIterator<Item = Value>) -> Self {
            let responses = responses
                .into_iter()
                .map(|response| {
                    HttpResponse::new(200, serde_json::to_vec(&response).expect("fixture JSON"))
                })
                .collect();
            Self {
                responses: Mutex::new(responses),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl PlaylistDetailTransport {
        fn new(responses: impl IntoIterator<Item = Value>) -> Self {
            Self {
                responses: Mutex::new(
                    responses
                        .into_iter()
                        .map(|response| {
                            HttpResponse::new(
                                200,
                                serde_json::to_vec(&response).expect("fixture JSON"),
                            )
                        })
                        .collect(),
                ),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl SearchTransport {
        fn new(response: &Value) -> Self {
            Self {
                response: HttpResponse::new(
                    200,
                    serde_json::to_vec(&response).expect("fixture JSON"),
                ),
            }
        }
    }

    impl MediaTransport {
        fn new<const N: usize>(responses: [Value; N]) -> Self {
            Self {
                responses: Mutex::new(
                    responses
                        .into_iter()
                        .map(|response| {
                            HttpResponse::new(
                                200,
                                serde_json::to_vec(&response).expect("fixture JSON"),
                            )
                        })
                        .collect(),
                ),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl LyricsTransport {
        fn new(response: &Value) -> Self {
            Self {
                response: Mutex::new(Some(HttpResponse::new(
                    200,
                    serde_json::to_vec(response).expect("fixture JSON"),
                ))),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl HttpTransport for OwnedPlaylistsTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            Ok(self.response.clone())
        }
    }

    impl HttpTransport for UserPlaylistsTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self
                .responses
                .lock()
                .expect("response lock")
                .pop_front()
                .expect("fixture response"))
        }
    }

    impl HttpTransport for PlaylistDetailTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self
                .responses
                .lock()
                .expect("response lock")
                .pop_front()
                .expect("fixture response"))
        }
    }

    impl HttpTransport for SearchTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            Ok(self.response.clone())
        }
    }

    fn encode_ag1_response(response: &Value) -> Vec<u8> {
        const RESPONSE_KEY: [u8; 21] = [
            122, 63, 140, 29, 94, 155, 47, 10, 108, 77, 126, 139, 31, 58, 92, 157, 14, 43, 111, 74,
            129,
        ];
        serde_json::to_vec(response)
            .expect("fixture JSON")
            .into_iter()
            .enumerate()
            .map(|(index, byte)| byte ^ RESPONSE_KEY[index % RESPONSE_KEY.len()])
            .collect()
    }

    impl TrackLikeTransport {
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
            Self {
                response: HttpResponse::new(200, encode_ag1_response(response)),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("request lock").clone()
        }
    }

    impl HttpTransport for TrackLikeTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self.response.clone())
        }
    }

    impl HttpTransport for MediaTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self
                .responses
                .lock()
                .expect("response lock")
                .pop_front()
                .expect("fixture response"))
        }
    }

    impl HttpTransport for CachedDispatchMediaTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let body = std::str::from_utf8(request.body_bytes().expect("media request body"))
                .expect("media request UTF-8");
            let response = if body.contains("music.audioCdnDispatch.cdnDispatch") {
                let call = self.dispatch_calls.fetch_add(1, Ordering::SeqCst);
                if call == 0 {
                    self.dispatch_started.notify_one();
                    self.release_dispatch.notified().await;
                }
                media_dispatch_json()
            } else {
                self.vkey_calls.fetch_add(1, Ordering::SeqCst);
                media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-source")
            };
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&response).expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for LyricsTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("request lock").push(request);
            Ok(self
                .response
                .lock()
                .expect("response lock")
                .take()
                .expect("fixture response"))
        }
    }

    impl VerificationTransport {
        fn new(code: i64) -> Self {
            Self {
                response: HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.UserInfo.userInfoServer": {
                            "code": code,
                            "data": {
                                "info": {
                                    "nick": "Synthetic listener",
                                    "logo": "https://example.invalid/avatar.jpg"
                                }
                            }
                        }
                    }))
                    .expect("fixture JSON"),
                ),
            }
        }
    }

    impl HttpTransport for VerificationTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            Ok(self.response.clone())
        }
    }

    impl HttpTransport for RefreshAndVerifyTransport {
        type Error = Infallible;

        fn execute(
            &self,
            request: HttpRequest,
        ) -> impl std::future::Future<Output = Result<HttpResponse, Self::Error>> + Send {
            let body: Value =
                serde_json::from_slice(request.body_bytes().expect("authenticated request body"))
                    .expect("request JSON");
            let response = if body.get("music.login.LoginServer.Login").is_some() {
                self.refresh_calls.fetch_add(1, Ordering::SeqCst);
                HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.login.LoginServer.Login": {
                            "code": 0,
                            "data": {
                                "musickey": "rotated-key",
                                "loginType": 1
                            }
                        }
                    }))
                    .expect("refresh response"),
                )
            } else {
                self.verification_calls.fetch_add(1, Ordering::SeqCst);
                VerificationTransport::new(0).response
            };
            std::future::ready(Ok(response))
        }
    }

    impl HttpTransport for QqTypeTwoRefreshAndVerifyTransport {
        type Error = Infallible;

        fn execute(
            &self,
            request: HttpRequest,
        ) -> impl std::future::Future<Output = Result<HttpResponse, Self::Error>> + Send {
            let body: Value =
                serde_json::from_slice(request.body_bytes().expect("authenticated request body"))
                    .expect("request JSON");
            let response = if body.get("music.login.LoginServer.Login").is_some() {
                self.refresh_calls.fetch_add(1, Ordering::SeqCst);
                assert_eq!(body["comm"]["tmeLoginType"], 2);
                HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.login.LoginServer.Login": {
                            "code": 0,
                            "data": {
                                "str_musicid": "123456",
                                "musickey": "rotated-qq-key",
                                "loginType": 2,
                                "openid": "synthetic-qq-open",
                                "access_token": "rotated-qq-access",
                                "refresh_token": "rotated-qq-refresh",
                                "refresh_key": "rotated-qq-refresh-key",
                                "expired_at": 2_100_000_000_u64
                            }
                        }
                    }))
                    .expect("QQ refresh response"),
                )
            } else {
                self.verification_calls.fetch_add(1, Ordering::SeqCst);
                VerificationTransport::new(0).response
            };
            std::future::ready(Ok(response))
        }
    }

    impl HttpTransport for RejectingReadsThenRefreshTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let body: Value =
                serde_json::from_slice(request.body_bytes().expect("authenticated request body"))
                    .expect("request JSON");
            if body.get("music.login.LoginServer.Login").is_some() {
                self.refresh_calls.fetch_add(1, Ordering::SeqCst);
                return Ok(HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.login.LoginServer.Login": {"code": 0, "data": {
                            "str_musicid": "123456", "musickey": "rotated-key",
                            "loginType": 1, "openid": "synthetic-open",
                            "unionid": "synthetic-union", "refresh_token": "rotated-refresh",
                            "refresh_key": "rotated-refresh-key"
                        }}
                    }))
                    .expect("refresh response"),
                ));
            }
            let call = self.account_calls.fetch_add(1, Ordering::SeqCst);
            if call < 10 {
                self.first_reads.wait().await;
                return Ok(VerificationTransport::new(1000).response);
            }
            Ok(VerificationTransport::new(0).response)
        }
    }

    impl HttpTransport for RefreshTerminalTransport {
        type Error = Infallible;

        fn execute(
            &self,
            _: HttpRequest,
        ) -> impl std::future::Future<Output = Result<HttpResponse, Self::Error>> + Send {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Ok(HttpResponse::new(self.status, self.body.clone())))
        }
    }

    #[derive(Clone)]
    struct GatedVerificationTransport {
        verification_started: Arc<Notify>,
        release_verification: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedOwnedPlaylistsTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedFavoritePlaylistsTransport {
        favorite_started: Arc<Notify>,
        release_favorite: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedFavoriteAlbumsTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedFavoriteArtistsTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedPlaylistDetailTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedTrackLikeTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedMediaTransport {
        gate_call: usize,
        calls: Arc<AtomicUsize>,
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedCompatibilityMediaTransport {
        gate_call: usize,
        calls: Arc<AtomicUsize>,
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedLyricsTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedRadarTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    #[derive(Clone)]
    struct GatedDailyTransport {
        request_started: Arc<Notify>,
        release_request: Arc<Notify>,
    }

    impl HttpTransport for GatedOwnedPlaylistsTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(OwnedPlaylistsTransport::new(0).response)
        }
    }

    impl HttpTransport for GatedFavoritePlaylistsTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let body: Value =
                serde_json::from_slice(request.body_bytes().expect("library request body"))
                    .expect("request JSON");
            if body.get("music.musicasset.PlaylistFavRead").is_some() {
                self.favorite_started.notify_one();
                self.release_favorite.notified().await;
                return Ok(favorite_page_response(
                    &json!([{"id": 8001, "title": "Late favorite"}]),
                    1,
                    false,
                ));
            }
            Ok(OwnedPlaylistsTransport::new(0).response)
        }
    }

    impl HttpTransport for GatedFavoriteAlbumsTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&favorite_album_page_json(
                    &json!([{
                        "albumid": 43001,
                        "albummid": "fixtureAlbumMid",
                        "albumname": "Late favorite Album"
                    }]),
                    1,
                    false,
                ))
                .expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedFavoriteArtistsTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&favorite_artist_page_json(
                    &json!([{
                        "MID": "fixtureArtistMid",
                        "Name": "Late favorite Artist"
                    }]),
                    1,
                    false,
                ))
                .expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedPlaylistDetailTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&playlist_detail_page_json(
                    &playlist_track_fixture(),
                    1,
                    false,
                ))
                .expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedTrackLikeTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            if request.url() == "https://u6.y.qq.com/cgi-bin/musics.fcg" {
                return Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 0, "data": {"retCode": 0}}
                    })),
                ));
            }
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&json!({
                    "code": 0,
                    "req_0": {"code": 0, "data": {"retCode": 0}}
                }))
                .expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedMediaTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if call == self.gate_call {
                self.request_started.notify_one();
                self.release_request.notified().await;
            }
            let response = match call {
                1 => media_dispatch_json(),
                2 => high_media_vkey_json(101_404, ""),
                _ => media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private"),
            };
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&response).expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedCompatibilityMediaTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if call == self.gate_call {
                self.request_started.notify_one();
                self.release_request.notified().await;
            }
            let response = match call {
                1 => media_dispatch_json(),
                2 => media_vkey_json(104_003, ""),
                _ => media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-compatible-source"),
            };
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&response).expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedLyricsTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&lyrics_success_json()).expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedRadarTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&radar_response(0, false)).expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedDailyTransport {
        type Error = Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.request_started.notify_one();
            self.release_request.notified().await;
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&daily_response(&[daily_card(
                    "7251579717",
                    "Late Daily 30",
                )]))
                .expect("fixture JSON"),
            ))
        }
    }

    impl HttpTransport for GatedVerificationTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            if request.method() == HttpMethod::Post {
                self.verification_started.notify_one();
                self.release_verification.notified().await;
                return Ok(VerificationTransport::new(0).response);
            }
            if request.url() == "https://open.weixin.qq.com/connect/qrconnect" {
                return Ok(HttpResponse::new(
                    200,
                    br#"<a href="?uuid=replacement-fixture">login</a>"#.to_vec(),
                ));
            }
            Ok(HttpResponse::new(
                200,
                b"\xff\xd8\xffreplacement-qr".to_vec(),
            ))
        }
    }

    impl HttpTransport for SuccessfulAuthenticationTransport {
        type Error = Infallible;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            if request.url() == "https://open.weixin.qq.com/connect/qrconnect" {
                return Ok(HttpResponse::new(
                    200,
                    br#"<a href="?uuid=provider-fixture">login</a>"#.to_vec(),
                ));
            }
            if request
                .url()
                .starts_with("https://open.weixin.qq.com/connect/qrcode/")
            {
                return Ok(HttpResponse::new(
                    200,
                    b"\xff\xd8\xffprivate-qr-fixture".to_vec(),
                ));
            }
            if request.method() == HttpMethod::Get {
                return Ok(HttpResponse::new(
                    200,
                    b"window.wx_errcode=405;window.wx_code='private-oauth-code';".to_vec(),
                ));
            }

            Ok(HttpResponse::new(
                200,
                br#"{
                    "code": 0,
                    "music.login.LoginServer.Login": {
                        "code": 0,
                        "data": {
                            "str_musicid": "123456",
                            "musickey": "private-music-key",
                            "refresh_token": "private-refresh-token"
                        }
                    }
                }"#
                .to_vec(),
            ))
        }
    }

    #[test]
    fn descriptor_claims_only_implemented_capabilities() {
        fn assert_mutation_contracts<P>()
        where
            P: TrackLikeMutationProvider
                + AlbumFavoriteMutationProvider
                + PlaylistTrackMutationProvider
                + PlaylistCreationProvider
                + PlaylistDeletionProvider,
        {
        }
        assert_mutation_contracts::<QqMusicProvider<SearchTransport>>();

        let provider = QqMusicProvider::new(QqMusicClient::new(()));
        let descriptor = provider.descriptor();

        assert_eq!(descriptor.id.as_str(), "qq-music");
        assert_eq!(descriptor.display_name, "QQ Music");
        assert_eq!(
            descriptor.capabilities,
            [
                ProviderCapability::Search,
                ProviderCapability::Catalog,
                ProviderCapability::Recommendations,
                ProviderCapability::Authentication,
                ProviderCapability::UserLibrary,
                ProviderCapability::RecentHistoryRead,
                ProviderCapability::TrackLikeMutation,
                ProviderCapability::AlbumFavoriteMutation,
                ProviderCapability::PlaylistTrackMutation,
                ProviderCapability::PlaylistCreation,
                ProviderCapability::PlaylistDeletion,
                ProviderCapability::PlaylistMutation,
                ProviderCapability::Lyrics,
                ProviderCapability::Comments,
                ProviderCapability::MusicVideo,
            ]
        );
    }

    #[tokio::test]
    async fn maps_opaque_track_to_provider_neutral_read_only_comments() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "hot_comment": {"commentlist": [{
                "commentid": "91001",
                "nick": "Synthetic hot author",
                "avatarurl": "http://thirdqq.qlogo.cn/g?b=qq&nk=fixture",
                "rootcommentcontent": "Synthetic hot comment",
                "praisenum": 41,
                "time": 1_700_000_001
            }]},
            "comment": {
                "commenttotal": 21,
                "commentlist": [{
                    "commentid": 92001,
                    "nick": "Synthetic latest author",
                    "avatarurl": "http://thirdqq.qlogo.cn/g?b=qq&nk=fixture",
                    "rootcommentcontent": "Synthetic latest comment",
                    "praisenum": 7,
                    "time": 1_700_000_002
                }]
            }
        }))));

        let page = provider
            .track_comments(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                0,
                1,
            )
            .await
            .expect("provider comments");

        assert_eq!(page.total(), 21);
        assert!(page.has_more());
        assert_eq!(page.hot_comments()[0].id().provider().as_str(), "qq-music");
        assert_eq!(page.hot_comments()[0].id().opaque(), "comment:91001");
        assert_eq!(
            page.latest_comments()[0].author_display_name(),
            "Synthetic latest author"
        );
        assert_eq!(
            page.latest_comments()[0].author_avatar_uri(),
            Some("https://thirdqq.qlogo.cn/g?b=qq&nk=fixture")
        );
        let debug = format!("{page:?} {:?}", page.latest_comments()[0]);
        assert!(!debug.contains("Synthetic latest"));
        assert!(!debug.contains("92001"));
        assert!(!debug.contains("thirdqq.qlogo.cn"));
    }

    #[tokio::test]
    async fn comment_pages_preserve_cursor_when_all_raw_rows_are_unavailable() {
        let unavailable_rows = (0..20)
            .map(|index| {
                json!({
                    "commentid": 93_000 + index,
                    "nick": "Unavailable author",
                    "rootcommentcontent": "   ",
                    "praisenum": 0,
                    "time": 1_700_000_100 + index
                })
            })
            .collect::<Vec<_>>();
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "comment": {
                "commenttotal": 1,
                "commentlist": unavailable_rows
            }
        }))));

        let page = provider
            .track_comments(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                0,
                20,
            )
            .await
            .expect("provider preserves an omitted raw page");

        assert_eq!(page.offset(), 0);
        assert_eq!(page.total(), 21);
        assert!(page.has_more());
        assert!(page.latest_comments().is_empty());
    }

    #[tokio::test]
    async fn rejects_foreign_comment_identity_and_maps_comment_failures() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([])));
        let foreign = TrackId::new(
            ProviderId::new("local").expect("provider"),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1",
        )
        .expect("track ID");
        assert_eq!(
            provider.track_comments(foreign, 0, 20).await,
            Err(CommentsError::InvalidResponse)
        );
        let mid_only = qq_track_id("track:-:-:recentTrackMid:-");
        assert_eq!(
            provider.track_comments(mid_only, 0, 20).await,
            Err(CommentsError::InvalidResponse)
        );
        assert!(provider.client().transport().requests().is_empty());
        assert_eq!(
            super::map_comments_error(&QqMusicTrackCommentsError::<Infallible>::HttpStatus(503)),
            CommentsError::ServiceUnavailable
        );
        assert_eq!(
            super::map_comments_error(&QqMusicTrackCommentsError::<Infallible>::InvalidJson),
            CommentsError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn maps_exact_track_associated_mv_without_exposing_qq_shapes() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            json!({
                "code": 0,
                "songinfo": {
                    "code": 0,
                    "data": {"track_info": {
                        "mid": "fixtureTrackMid1",
                        "mv": {"vid": "fixtureMvVid"}
                    }}
                }
            }),
            json!({
                "code": 0,
                "mvinfo": {"code": 0, "data": {"fixtureMvVid": {
                    "vid": "fixtureMvVid",
                    "name": "Synthetic MV",
                    "cover_pic": "https://example.invalid/synthetic-cover.jpg",
                    "duration": 181,
                    "singers": [{"name": "Synthetic Artist"}]
                }}},
                "mvurl": {"code": 0, "data": {"fixtureMvVid": {"mp4": [{
                    "code": 0,
                    "filetype": 30,
                    "freeflow_url": ["https://example.invalid/private-mv.mp4"],
                    "url": [],
                    "comm_url": []
                }]}}}
            }),
        ])));

        let video = provider
            .track_music_video(qq_track_id(
                "track:41001:0:fixtureTrackMid1:fixtureFileMid1",
            ))
            .await
            .expect("provider MV")
            .expect("associated MV");
        assert_eq!(video.id().provider().as_str(), "qq-music");
        assert_eq!(video.id().opaque(), "mv:fixtureMvVid");
        assert_eq!(video.title(), "Synthetic MV");
        assert_eq!(video.artist_names(), &["Synthetic Artist"]);
        assert_eq!(video.duration_seconds(), Some(181));
        assert_eq!(
            video.source().quality(),
            music_domain::MusicVideoQuality::Hd
        );
        assert_eq!(
            video.source().uri(),
            "https://example.invalid/private-mv.mp4"
        );
        let debug = format!("{video:?}");
        for private in [
            "fixtureMvVid",
            "Synthetic MV",
            "Synthetic Artist",
            "private-mv",
        ] {
            assert!(!debug.contains(private));
        }
    }

    #[tokio::test]
    async fn preserves_no_mv_and_maps_mv_failures() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([json!({
            "code": 0,
            "songinfo": {"code": 0, "data": {"track_info": {
                "mid": "fixtureTrackMid1",
                "mv": {"vid": ""}
            }}}
        })])));
        assert!(
            provider
                .track_music_video(qq_track_id(
                    "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
                ))
                .await
                .expect("no MV")
                .is_none()
        );

        let foreign = TrackId::new(
            ProviderId::new("local").expect("provider"),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1",
        )
        .expect("track ID");
        assert_eq!(
            provider.track_music_video(foreign).await,
            Err(MusicVideoError::InvalidResponse)
        );
        assert_eq!(
            super::map_music_video_error(
                &QqMusicTrackMusicVideoError::<Infallible>::SourceUnavailable
            ),
            MusicVideoError::SourceUnavailable
        );
    }

    #[tokio::test]
    async fn maps_public_track_search_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "search": {
                "code": 0,
                "data": {
                    "body": {"song": {"list": [{
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic track",
                        "subtitle": "Synthetic subtitle",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [
                            {"id": 42001, "mid": "artistOneMid", "name": "Artist one"},
                            {"id": 42002, "mid": "artistTwoMid", "name": "Artist two"}
                        ],
                        "album": {"id": 43001, "mid": "fixtureAlbumMid", "name": "Synthetic album"}
                    }]}},
                    "meta": {"curpage": 1, "nextpage": -1, "sum": 1}
                }
            }
        }))));

        let page = provider
            .search_tracks("synthetic query".into(), 1, 30)
            .await
            .expect("search page");

        assert_eq!(page.page(), 1);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.items().len(), 1);
        let item = &page.items()[0];
        let track = item.track();
        assert_mutation_capable_track(track);
        assert_eq!(track.id().provider().as_str(), "qq-music");
        assert_eq!(
            track.id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert_eq!(track.title(), "Synthetic track");
        assert_eq!(track.artist_names(), ["Artist one", "Artist two"]);
        assert_eq!(track.artists().len(), 2);
        assert_eq!(
            track.artists()[0].id().opaque(),
            "artist:42001:artistOneMid"
        );
        assert_eq!(
            track.artists()[1].id().opaque(),
            "artist:42002:artistTwoMid"
        );
        assert_eq!(track.album_title(), Some("Synthetic album"));
        let album = track.album().expect("Album context");
        assert_eq!(album.id().opaque(), "album:43001:fixtureAlbumMid");
        assert_eq!(album.title(), "Synthetic album");
        assert_eq!(
            track.artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T002R300x300M000fixtureAlbumMid.jpg")
        );
        let album = item.album().expect("Album transition");
        assert_eq!(album.id().opaque(), "album:43001:fixtureAlbumMid");
        assert_eq!(track.album(), Some(album));
        assert_eq!(album.title(), "Synthetic album");
        assert_eq!(item.artists().len(), 2);
        assert_eq!(track.artists(), item.artists());
        assert_eq!(item.artists()[0].id().opaque(), "artist:42001:artistOneMid");
        assert_eq!(item.artists()[0].name(), "Artist one");
        assert_eq!(item.artists()[1].id().opaque(), "artist:42002:artistTwoMid");
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?} {item:?}");
        assert!(!debug.contains("Synthetic track"));
        assert!(!debug.contains("41001"));
    }

    #[tokio::test]
    async fn maps_public_artist_search_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "music.search.SearchCgiService": {
                "code": 0,
                "data": {
                    "body": {"singer": {"list": [{
                        "singerID": 42001,
                        "singerMID": "fixtureArtistMid",
                        "singerName": "Synthetic Artist",
                        "singerPic": "https://example.invalid/private.jpg",
                        "songNum": 12,
                        "albumNum": 3
                    }]}},
                    "meta": {"curpage": 1, "nextpage": -1, "sum": 1, "perpage": 30}
                }
            }
        }))));

        let page = provider
            .search_artists("synthetic query".into(), 1, 30)
            .await
            .expect("Artist search page");

        assert_eq!(page.page(), 1);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.artists().len(), 1);
        assert_eq!(
            page.artists()[0].id().opaque(),
            "artist:42001:fixtureArtistMid"
        );
        assert_eq!(page.artists()[0].name(), "Synthetic Artist");
        assert_eq!(
            page.artists()[0].artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T001R300x300M000fixtureArtistMid.jpg")
        );
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic Artist"));
        assert!(!debug.contains("42001"));
        assert!(!debug.contains("private.jpg"));
    }

    #[tokio::test]
    async fn maps_public_album_search_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "music.search.SearchCgiService": {
                "code": 0,
                "data": {
                    "body": {"album": {"list": [{
                        "albumID": 43001,
                        "albumMID": "fixtureAlbumMid",
                        "albumName": "Synthetic Album",
                        "albumPic": "https://example.invalid/private.jpg",
                        "publicTime": "2026-08-26",
                        "song_count": 12,
                        "singer_list": []
                    }]}},
                    "meta": {"curpage": 1, "nextpage": -1, "sum": 1, "perpage": 30}
                }
            }
        }))));

        let page = provider
            .search_albums("synthetic query".into(), 1, 30)
            .await
            .expect("Album search page");

        assert_eq!(page.page(), 1);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.albums().len(), 1);
        assert_eq!(
            page.albums()[0].id().opaque(),
            "album:43001:fixtureAlbumMid"
        );
        assert_eq!(page.albums()[0].title(), "Synthetic Album");
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic Album"));
        assert!(!debug.contains("43001"));
        assert!(!debug.contains("private.jpg"));
    }

    #[tokio::test]
    async fn maps_public_playlist_search_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "music.search.SearchCgiService": {
                "code": 0,
                "data": {
                    "body": {"songlist": {"list": [{
                        "dissid": "81001",
                        "dissname": "Synthetic Playlist",
                        "imgurl": "https://example.invalid/private.jpg",
                        "song_count": 12
                    }]}},
                    "meta": {"curpage": 1, "nextpage": -1, "sum": 1, "perpage": 30}
                }
            }
        }))));

        let page = provider
            .search_playlists("synthetic query".into(), 1, 30)
            .await
            .expect("Playlist search page");

        assert_eq!(page.page(), 1);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.playlists().len(), 1);
        assert_eq!(page.playlists()[0].id().opaque(), "catalog:81001");
        assert_eq!(page.playlists()[0].title(), "Synthetic Playlist");
        assert_eq!(page.playlists()[0].track_count(), Some(12));
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic Playlist"));
        assert!(!debug.contains("81001"));
        assert!(!debug.contains("private.jpg"));
    }

    #[test]
    fn maps_search_failures_without_guessing_account_state() {
        assert_eq!(
            super::map_search_error(&QqMusicSearchError::<Infallible>::HttpStatus(503)),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_search_error(&QqMusicSearchError::<Infallible>::RateLimited {
                global_code: 0,
                result_code: Some(2001),
            }),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_search_error(&QqMusicSearchError::<Infallible>::InvalidPagination),
            SearchError::InvalidResponse
        );
        assert_eq!(
            super::map_artist_search_error(&QqMusicArtistSearchError::<Infallible>::HttpStatus(
                503
            )),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_artist_search_error(&QqMusicArtistSearchError::<Infallible>::RateLimited {
                global_code: 0,
                result_code: Some(2001),
            }),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_artist_search_error(
                &QqMusicArtistSearchError::<Infallible>::InvalidPagination
            ),
            SearchError::InvalidResponse
        );
        assert_eq!(
            super::map_album_search_error(&QqMusicAlbumSearchError::<Infallible>::HttpStatus(503)),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_album_search_error(&QqMusicAlbumSearchError::<Infallible>::RateLimited {
                global_code: 0,
                result_code: Some(2001),
            }),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_album_search_error(
                &QqMusicAlbumSearchError::<Infallible>::InvalidPagination
            ),
            SearchError::InvalidResponse
        );
        assert_eq!(
            super::map_playlist_search_error(
                &QqMusicPlaylistSearchError::<Infallible>::HttpStatus(503)
            ),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_playlist_search_error(
                &QqMusicPlaylistSearchError::<Infallible>::RateLimited {
                    global_code: 0,
                    result_code: Some(2001),
                }
            ),
            SearchError::ServiceUnavailable
        );
        assert_eq!(
            super::map_playlist_search_error(
                &QqMusicPlaylistSearchError::<Infallible>::InvalidPagination
            ),
            SearchError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn maps_public_album_tracks_and_rejects_foreign_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "albumSongs": {
                "code": 0,
                "data": {
                    "albumMid": "fixtureAlbumMid",
                    "curBegin": 0,
                    "totalNum": 1,
                    "songList": [{"songInfo": {
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic track",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [{"name": "Artist one"}],
                        "album": {"mid": "fixtureAlbumMid", "name": "Synthetic album"}
                    }}]
                }
            }
        }))));
        let album_id = AlbumId::new(
            ProviderId::new("qq-music").expect("provider"),
            "album:43001:fixtureAlbumMid",
        )
        .expect("Album ID");
        let page = provider
            .album_tracks(album_id, 0, 30)
            .await
            .expect("Album Tracks");

        assert_eq!(page.offset(), 0);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.tracks().len(), 1);
        assert_mutation_capable_track(&page.tracks()[0]);
        assert_eq!(
            page.tracks()[0].id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert!(!provider.has_authenticated_credential());

        let foreign = AlbumId::new(
            ProviderId::new("local").expect("provider"),
            "album:43001:fixtureAlbumMid",
        )
        .expect("foreign Album ID");
        assert_eq!(
            provider.album_tracks(foreign, 0, 30).await,
            Err(CatalogError::InvalidResponse)
        );
    }

    #[tokio::test]
    async fn maps_public_album_details_and_rejects_foreign_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "album": {
                "code": 0,
                "data": {
                    "basicInfo": {
                        "albumID": 43001,
                        "albumMid": "fixtureAlbumMid",
                        "albumName": "Synthetic Album",
                        "tranName": "Synthetic Subtitle",
                        "publishDate": "2026-08-26",
                        "desc": "Synthetic Description",
                        "language": "Synthetic Language",
                        "albumType": "Synthetic Type",
                        "genre": "Synthetic Genre"
                    },
                    "company": {"name": "Synthetic Company"},
                    "singer": {"singerList": [{
                        "singerID": 42001,
                        "mid": "fixtureArtistMid",
                        "name": "Synthetic Artist"
                    }]}
                }
            }
        }))));
        let album_id = AlbumId::new(
            ProviderId::new("qq-music").expect("provider"),
            "album:43001:fixtureAlbumMid",
        )
        .expect("Album ID");

        let details = provider
            .album_details(album_id)
            .await
            .expect("Album details");

        assert_eq!(details.album().id().opaque(), "album:43001:fixtureAlbumMid");
        assert_eq!(details.artists().len(), 1);
        assert_eq!(details.subtitle(), Some("Synthetic Subtitle"));
        assert_eq!(details.release_date(), Some("2026-08-26"));
        assert_eq!(details.description(), Some("Synthetic Description"));
        assert_eq!(details.language(), Some("Synthetic Language"));
        assert_eq!(details.album_type(), Some("Synthetic Type"));
        assert_eq!(details.genre(), Some("Synthetic Genre"));
        assert_eq!(details.company(), Some("Synthetic Company"));
        assert!(!provider.has_authenticated_credential());

        let foreign = AlbumId::new(
            ProviderId::new("local").expect("provider"),
            "album:43001:fixtureAlbumMid",
        )
        .expect("foreign Album ID");
        assert_eq!(
            provider.album_details(foreign).await,
            Err(CatalogError::InvalidResponse)
        );
    }

    #[test]
    fn maps_album_protocol_failures_coarsely() {
        assert_eq!(
            super::map_album_tracks_error(&QqMusicAlbumTracksError::<Infallible>::HttpStatus(503)),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_album_tracks_error(
                &QqMusicAlbumTracksError::<Infallible>::InvalidPagination
            ),
            CatalogError::InvalidResponse
        );
        assert_eq!(
            super::map_album_details_error(&QqMusicAlbumDetailsError::<Infallible>::HttpStatus(
                503
            )),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_album_details_error(
                &QqMusicAlbumDetailsError::<Infallible>::MismatchedAlbumMid
            ),
            CatalogError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn maps_public_artist_tracks_and_rejects_foreign_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "artistSongs": {
                "code": 0,
                "data": {
                    "singerMid": "fixtureArtistMid",
                    "totalNum": 1,
                    "songList": [{"songInfo": {
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic track",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [{"name": "Artist one"}],
                        "album": {"mid": "fixtureAlbumMid", "name": "Synthetic album"}
                    }}]
                }
            }
        }))));
        let artist_id = ArtistId::new(
            ProviderId::new("qq-music").expect("provider"),
            "artist:42001:fixtureArtistMid",
        )
        .expect("Artist ID");
        let page = provider
            .artist_tracks(artist_id, 0, 30)
            .await
            .expect("Artist Tracks");

        assert_eq!(page.offset(), 0);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.tracks().len(), 1);
        assert_mutation_capable_track(&page.tracks()[0]);
        assert_eq!(
            page.tracks()[0].id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert!(!provider.has_authenticated_credential());

        let mid_only_artist_id = ArtistId::new(
            ProviderId::new("qq-music").expect("provider"),
            "artist:-:fixtureArtistMid",
        )
        .expect("MID-only Artist ID");
        let mid_only_page = provider
            .artist_tracks(mid_only_artist_id, 0, 30)
            .await
            .expect("MID-only Artist Tracks");
        assert_eq!(mid_only_page.tracks().len(), 1);

        let foreign = ArtistId::new(
            ProviderId::new("local").expect("provider"),
            "artist:42001:fixtureArtistMid",
        )
        .expect("foreign Artist ID");
        assert_eq!(
            provider.artist_tracks(foreign, 0, 30).await,
            Err(CatalogError::InvalidResponse)
        );
    }

    #[tokio::test]
    async fn maps_public_artist_albums_and_rejects_foreign_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "artistAlbums": {
                "code": 0,
                "data": {
                    "singerMid": "fixtureArtistMid",
                    "total": 1,
                    "albumList": [{
                        "albumID": 43001,
                        "albumMid": "fixtureAlbumMid",
                        "albumName": "Synthetic album"
                    }]
                }
            }
        }))));
        let artist_id = ArtistId::new(
            ProviderId::new("qq-music").expect("provider"),
            "artist:42001:fixtureArtistMid",
        )
        .expect("Artist ID");
        let page = provider
            .artist_albums(artist_id, 0, 30)
            .await
            .expect("Artist Albums");

        assert_eq!(page.offset(), 0);
        assert_eq!(page.total(), 1);
        assert!(!page.has_more());
        assert_eq!(page.albums().len(), 1);
        assert_eq!(
            page.albums()[0].id().opaque(),
            "album:43001:fixtureAlbumMid"
        );
        assert_eq!(page.albums()[0].title(), "Synthetic album");
        assert_eq!(
            page.albums()[0].artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T002R300x300M000fixtureAlbumMid.jpg")
        );
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?} {:?}", page.albums()[0]);
        assert!(!debug.contains("Synthetic album"));
        assert!(!debug.contains("fixtureAlbumMid"));

        let mid_only_artist_id = ArtistId::new(
            ProviderId::new("qq-music").expect("provider"),
            "artist:-:fixtureArtistMid",
        )
        .expect("MID-only Artist ID");
        assert_eq!(
            provider
                .artist_albums(mid_only_artist_id, 0, 30)
                .await
                .expect("MID-only Artist Albums")
                .albums()
                .len(),
            1
        );

        let foreign = ArtistId::new(
            ProviderId::new("local").expect("provider"),
            "artist:42001:fixtureArtistMid",
        )
        .expect("foreign Artist ID");
        assert_eq!(
            provider.artist_albums(foreign, 0, 30).await,
            Err(CatalogError::InvalidResponse)
        );
    }

    #[tokio::test]
    async fn maps_public_regional_new_albums_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "newAlbum": {
                "code": 0,
                "data": {
                    "total": 6,
                    "albums": [{
                        "id": 43001,
                        "mid": "fixtureAlbumMid",
                        "name": "Synthetic new Album",
                        "release_time": "2026-08-26",
                        "singers": [{
                            "id": 42001,
                            "mid": "fixtureArtistMid",
                            "name": "Synthetic Artist"
                        }]
                    }]
                }
            }
        }))));

        let page = provider
            .new_album_releases(NewAlbumRegion::Japan, 5, 1)
            .await
            .expect("new Album releases");

        assert_eq!(page.region(), NewAlbumRegion::Japan);
        assert_eq!(page.offset(), 5);
        assert_eq!(page.total(), 6);
        assert!(!page.has_more());
        assert_eq!(page.releases().len(), 1);
        let release = &page.releases()[0];
        assert_eq!(release.album().id().opaque(), "album:43001:fixtureAlbumMid");
        assert_eq!(
            release.album().artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T002R300x300M000fixtureAlbumMid.jpg")
        );
        assert_eq!(
            release.artists()[0].id().opaque(),
            "artist:42001:fixtureArtistMid"
        );
        assert_eq!(release.release_date(), Some("2026-08-26"));
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic new Album"));
        assert!(!debug.contains("Synthetic Artist"));
        assert!(!debug.contains("fixtureAlbumMid"));
        assert!(!debug.contains("2026-08-26"));
    }

    #[tokio::test]
    async fn maps_public_new_songs_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "new_song": {
                "code": 0,
                "data": {
                    "type": 5,
                    "songlist": [{
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic new track",
                        "subtitle": "Synthetic subtitle",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [{
                            "id": 42001,
                            "mid": "fixtureArtistMid",
                            "name": "Synthetic Artist"
                        }],
                        "album": {
                            "id": 43001,
                            "mid": "fixtureAlbumMid",
                            "name": "Synthetic Album"
                        }
                    }]
                }
            }
        }))));

        let collection = provider
            .new_songs(NewSongCategory::Latest)
            .await
            .expect("new-song collection");

        assert_eq!(collection.category(), NewSongCategory::Latest);
        assert_eq!(collection.tracks().len(), 1);
        let track = &collection.tracks()[0];
        assert_mutation_capable_track(track);
        assert_eq!(
            track.id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert_eq!(
            track.artists()[0].id().opaque(),
            "artist:42001:fixtureArtistMid"
        );
        assert_eq!(
            track.album().expect("Album context").id().opaque(),
            "album:43001:fixtureAlbumMid"
        );
        assert!(!provider.has_authenticated_credential());
        let debug = format!("{collection:?}");
        assert!(!debug.contains("Synthetic new track"));
        assert!(!debug.contains("fixtureTrackMid1"));
    }

    #[test]
    fn maps_artist_protocol_failures_coarsely() {
        assert_eq!(
            super::map_artist_tracks_error(&QqMusicArtistTracksError::<Infallible>::HttpStatus(
                503
            )),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_artist_tracks_error(
                &QqMusicArtistTracksError::<Infallible>::InvalidPagination
            ),
            CatalogError::InvalidResponse
        );
        assert_eq!(
            super::map_artist_albums_error(&QqMusicArtistAlbumsError::<Infallible>::HttpStatus(
                503
            )),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_artist_albums_error(
                &QqMusicArtistAlbumsError::<Infallible>::InvalidPagination
            ),
            CatalogError::InvalidResponse
        );
        assert_eq!(
            super::map_new_albums_error(&QqMusicNewAlbumsError::<Infallible>::HttpStatus(503)),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_new_albums_error(&QqMusicNewAlbumsError::<Infallible>::InvalidPagination),
            CatalogError::InvalidResponse
        );
        assert_eq!(
            super::map_new_songs_error(&QqMusicNewSongsError::<Infallible>::HttpStatus(503)),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_new_songs_error(&QqMusicNewSongsError::<Infallible>::MismatchedCategory),
            CatalogError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn maps_public_recommended_playlists_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "recommend": {
                "code": 0,
                "data": {
                    "List": [{
                        "Playlist": {"basic": {
                            "tid": 81001,
                            "title": "Synthetic discovery",
                            "cover": {"medium_url": "https://example.invalid/discovery.jpg"},
                            "song_cnt": 27
                        }}
                    }],
                    "HasMore": true
                }
            }
        }))));

        let page = provider
            .recommended_playlists(20, 20)
            .await
            .expect("recommended playlists");

        assert_eq!(page.offset(), 20);
        assert!(page.has_more());
        assert_eq!(page.playlists().len(), 1);
        let playlist = &page.playlists()[0];
        assert_eq!(playlist.id().provider().as_str(), "qq-music");
        assert_eq!(playlist.id().opaque(), "catalog:81001");
        assert_eq!(playlist.title(), "Synthetic discovery");
        assert_eq!(
            playlist.artwork_uri(),
            Some("https://example.invalid/discovery.jpg")
        );
        assert_eq!(playlist.track_count(), Some(27));
        assert!(!provider.has_authenticated_credential());
        assert!(!format!("{page:?}").contains("Synthetic discovery"));
        assert!(!format!("{page:?}").contains("81001"));
    }

    #[tokio::test]
    async fn maps_official_playlists_through_a_distinct_anonymous_capability() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "playlist": {
                "code": 0,
                "data": {
                    "total": 736,
                    "v_playlist": [{
                        "tid": 82001,
                        "title": "Synthetic official playlist",
                        "cover_url_medium": "https://example.invalid/official.jpg",
                        "creator_info": {"nick": "Synthetic editor"},
                        "access_num": 4567,
                        "tag_names": ["Synthetic category"]
                    }]
                }
            }
        }))));

        let page = provider
            .official_playlists(1, 8)
            .await
            .expect("official playlists");

        assert_eq!(page.page(), 1);
        assert_eq!(page.next_page(), 2);
        assert_eq!(page.total(), 736);
        assert!(page.has_more());
        let item = &page.playlists()[0];
        assert_eq!(item.playlist().id().provider().as_str(), "qq-music");
        assert_eq!(item.playlist().id().opaque(), "catalog:82001");
        assert_eq!(item.playlist().title(), "Synthetic official playlist");
        assert_eq!(item.creator(), Some("Synthetic editor"));
        assert_eq!(item.play_count(), Some(4567));
        assert_eq!(item.categories(), ["Synthetic category"]);
        assert!(!provider.has_authenticated_credential());
        assert!(!format!("{page:?}").contains("Synthetic official playlist"));
        assert!(!format!("{page:?}").contains("82001"));
    }

    fn radar_response(code: i64, has_more: bool) -> Value {
        json!({
            "code": 0,
            "radar": {
                "code": code,
                "data": {
                    "VecSongs": [{"Track": {
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic Radar track",
                        "subtitle": "Synthetic subtitle",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [{
                            "id": 42001,
                            "mid": "fixtureArtistMid",
                            "name": "Synthetic artist"
                        }],
                        "album": {
                            "id": 43001,
                            "mid": "fixtureAlbumMid",
                            "name": "Synthetic album"
                        }
                    }}],
                    "HasMore": has_more
                }
            }
        })
    }

    #[tokio::test]
    async fn authenticated_radar_maps_tracks_and_clears_only_explicit_rejection() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &radar_response(0, false),
        )));
        assert_eq!(
            signed_out.radar_tracks(1).await,
            Err(RadarRecommendationError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &radar_response(0, true),
        )));
        set_authenticated(&provider, "123456");
        let page = provider.radar_tracks(2).await.expect("Radar Track page");
        assert_eq!(page.page(), 2);
        assert!(page.has_more());
        assert_eq!(page.tracks().len(), 1);
        assert_mutation_capable_track(&page.tracks()[0]);
        assert_eq!(page.tracks()[0].id().provider().as_str(), "qq-music");
        assert_eq!(
            page.tracks()[0].id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert_eq!(page.tracks()[0].title(), "Synthetic Radar track");
        assert!(provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic Radar track"));
        assert!(!debug.contains("41001"));

        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "radar": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.radar_tracks(1).await,
            Err(RadarRecommendationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &radar_response(50_006, false),
        )));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.radar_tracks(1).await,
            Err(RadarRecommendationError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_radar_result_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedRadarTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.radar_tracks(1);
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(RadarRecommendationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    fn daily_response(cards: &[Value]) -> Value {
        json!({
            "code": 0,
            "feed": {"code": 0, "data": {
                "retcode": 0,
                "v_shelf": [{"v_niche": [{"v_card": cards}]}]
            }}
        })
    }

    fn daily_card(id: &str, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "cover": "https://example.invalid/daily.jpg",
            "jumptype": 10014,
            "trace": "fixture#daily30:8#private",
            "extra_info": {"moduleID": "recforyou@0@0"}
        })
    }

    fn personalized_playlists_response(code: i64, cards: &[Value]) -> Value {
        json!({
            "code": 0,
            "feed": {"code": code, "data": {
                "retcode": 0,
                "v_shelf": [{
                    "extra_info": {"moduleID": "playlist@135@0"},
                    "v_niche": [{"v_card": cards}]
                }]
            }}
        })
    }

    fn personalized_playlist_card(id: &str, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "cover": "https://example.invalid/personalized.jpg",
            "jumptype": 10014
        })
    }

    fn personalized_tracks_response(code: i64, tracks: &[Value]) -> Value {
        json!({
            "code": 0,
            "radio": {"code": code, "data": {"tracks": tracks}}
        })
    }

    fn related_tracks_response(code: i64, tracks: &[Value]) -> Value {
        json!({
            "code": 0,
            "simsongs": {"code": code, "data": {
                "songInfoList": tracks
            }}
        })
    }

    fn personalized_track(id: u64, mid: &str, title: &str) -> Value {
        json!({
            "id": id,
            "mid": mid,
            "title": title,
            "subtitle": "",
            "type": 0,
            "interval": 245,
            "file": {"media_mid": mid},
            "singer": [{"id": 42001, "mid": "fixtureArtistMid", "name": "Artist"}],
            "album": {"id": 43001, "mid": "fixtureAlbumMid", "name": "Album"}
        })
    }

    #[tokio::test]
    async fn authenticated_daily_recommendation_maps_only_evidenced_playlist() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &daily_response(&[]),
        )));
        assert_eq!(
            signed_out.daily_recommendation().await,
            Err(DailyRecommendationError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &daily_response(&[daily_card("7251579717", "Synthetic Daily 30")]),
        )));
        set_authenticated(&provider, "123456");
        let daily = provider
            .daily_recommendation()
            .await
            .expect("Daily 30 load")
            .expect("Daily 30 playlist");
        assert_eq!(daily.id().provider().as_str(), "qq-music");
        assert_eq!(daily.id().opaque(), "catalog:7251579717");
        assert_eq!(daily.title(), "Synthetic Daily 30");
        assert_eq!(
            daily.artwork_uri(),
            Some("https://example.invalid/daily.jpg")
        );
        assert!(daily.track_count().is_none());
        assert!(provider.has_authenticated_credential());
        let debug = format!("{daily:?}");
        assert!(!debug.contains("Synthetic Daily 30"));
        assert!(!debug.contains("7251579717"));

        let absent = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &daily_response(&[]),
        )));
        set_authenticated(&absent, "123456");
        assert!(
            absent
                .daily_recommendation()
                .await
                .expect("valid feed without Daily 30")
                .is_none()
        );
        assert!(absent.has_authenticated_credential());
    }

    #[tokio::test]
    async fn daily_recommendation_clears_only_rejection_and_rejects_late_account_result() {
        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "feed": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.daily_recommendation().await,
            Err(DailyRecommendationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "feed": {"code": 50_006}
        }))));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.daily_recommendation().await,
            Err(DailyRecommendationError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let replaced = QqMusicProvider::new(QqMusicClient::new(GatedDailyTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&replaced, "123456");
        let request = replaced.daily_recommendation();
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&replaced, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);
        assert_eq!(result, Err(DailyRecommendationError::Replaced));
        assert!(replaced.has_authenticated_credential());
    }

    #[tokio::test]
    async fn authenticated_personalized_playlists_map_only_evidenced_shelf() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_playlists_response(0, &[]),
        )));
        assert_eq!(
            signed_out.personalized_playlists().await,
            Err(PersonalizedPlaylistsError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_playlists_response(
                0,
                &[personalized_playlist_card(
                    "91001",
                    "Synthetic personalized playlist",
                )],
            ),
        )));
        set_authenticated(&provider, "123456");
        let playlists = provider
            .personalized_playlists()
            .await
            .expect("personalized playlists");
        assert_eq!(playlists.len(), 1);
        assert_eq!(playlists[0].id().provider().as_str(), "qq-music");
        assert_eq!(playlists[0].id().opaque(), "catalog:91001");
        assert_eq!(playlists[0].title(), "Synthetic personalized playlist");
        assert_eq!(
            playlists[0].artwork_uri(),
            Some("https://example.invalid/personalized.jpg")
        );
        assert!(provider.has_authenticated_credential());
        let debug = format!("{playlists:?}");
        assert!(!debug.contains("Synthetic personalized playlist"));
        assert!(!debug.contains("91001"));
    }

    #[tokio::test]
    async fn personalized_playlists_clear_only_rejection_and_reject_late_account_result() {
        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "feed": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.personalized_playlists().await,
            Err(PersonalizedPlaylistsError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_playlists_response(50_006, &[]),
        )));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.personalized_playlists().await,
            Err(PersonalizedPlaylistsError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let replaced = QqMusicProvider::new(QqMusicClient::new(GatedDailyTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&replaced, "123456");
        let request = replaced.personalized_playlists();
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&replaced, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);
        assert_eq!(result, Err(PersonalizedPlaylistsError::Replaced));
        assert!(replaced.has_authenticated_credential());
    }

    #[tokio::test]
    async fn authenticated_personalized_tracks_map_existing_track_domain() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_tracks_response(0, &[]),
        )));
        assert_eq!(
            signed_out.personalized_tracks().await,
            Err(PersonalizedTracksError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_tracks_response(
                0,
                &[personalized_track(
                    41_001,
                    "fixtureTrackMid",
                    "Synthetic personalized Track",
                )],
            ),
        )));
        set_authenticated(&provider, "123456");
        let tracks = provider
            .personalized_tracks()
            .await
            .expect("personalized Tracks");
        assert_eq!(tracks.len(), 1);
        assert_mutation_capable_track(&tracks[0]);
        assert_eq!(tracks[0].id().provider().as_str(), "qq-music");
        assert_eq!(
            tracks[0].id().opaque(),
            "track:41001:0:fixtureTrackMid:fixtureTrackMid"
        );
        assert_eq!(tracks[0].title(), "Synthetic personalized Track");
        assert_eq!(tracks[0].artist_names(), &["Artist"]);
        assert_eq!(tracks[0].album_title(), Some("Album"));
        assert!(provider.has_authenticated_credential());
        let debug = format!("{tracks:?}");
        assert!(!debug.contains("Synthetic personalized Track"));
        assert!(!debug.contains("fixtureTrackMid"));
    }

    #[tokio::test]
    async fn related_tracks_parse_only_the_provider_owned_seed_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &related_tracks_response(
                0,
                &[personalized_track(
                    51_001,
                    "relatedFixtureMid",
                    "Synthetic related Track",
                )],
            ),
        )));
        let seed = TrackId::new(
            ProviderId::new("qq-music").expect("Provider"),
            "track:41001:0:seedFixtureMid:-",
        )
        .expect("seed Track");

        let tracks = provider.related_tracks(seed).await.expect("related Tracks");
        assert_eq!(tracks.len(), 1);
        assert_mutation_capable_track(&tracks[0]);
        assert_eq!(tracks[0].title(), "Synthetic related Track");
        assert_eq!(
            tracks[0].id().opaque(),
            "track:51001:0:relatedFixtureMid:relatedFixtureMid"
        );
        let debug = format!("{tracks:?}");
        assert!(!debug.contains("Synthetic related Track"));
        assert!(!debug.contains("relatedFixtureMid"));

        let foreign_seed = TrackId::new(
            ProviderId::new("local").expect("Provider"),
            "track:41001:0:seedFixtureMid:-",
        )
        .expect("foreign seed");
        assert_eq!(
            provider.related_tracks(foreign_seed).await,
            Err(RelatedTracksError::InvalidTrack)
        );
    }

    #[tokio::test]
    async fn personalized_tracks_clear_only_rejection_and_reject_late_account_result() {
        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "radio": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.personalized_tracks().await,
            Err(PersonalizedTracksError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &personalized_tracks_response(50_006, &[]),
        )));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.personalized_tracks().await,
            Err(PersonalizedTracksError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let replaced = QqMusicProvider::new(QqMusicClient::new(GatedDailyTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&replaced, "123456");
        let request = replaced.personalized_tracks();
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&replaced, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);
        assert_eq!(result, Err(PersonalizedTracksError::Replaced));
        assert!(replaced.has_authenticated_credential());
    }

    #[test]
    fn maps_recommendation_failures_coarsely() {
        assert_eq!(
            super::map_recommendations_error(
                &QqMusicRecommendedPlaylistsError::<Infallible>::HttpStatus(503)
            ),
            RecommendationError::ServiceUnavailable
        );
        assert_eq!(
            super::map_recommendations_error(
                &QqMusicRecommendedPlaylistsError::<Infallible>::InvalidPagination
            ),
            RecommendationError::InvalidResponse
        );
        assert_eq!(
            super::map_radar_error(&QqMusicRadarError::<Infallible>::HttpStatus(503)),
            RadarRecommendationError::ServiceUnavailable
        );
        assert_eq!(
            super::map_radar_error(&QqMusicRadarError::<Infallible>::InvalidPagination),
            RadarRecommendationError::InvalidResponse
        );
        assert_eq!(
            super::map_daily_recommendation_error(
                &QqMusicDailyRecommendationError::<Infallible>::HttpStatus(503)
            ),
            DailyRecommendationError::ServiceUnavailable
        );
        assert_eq!(
            super::map_daily_recommendation_error(
                &QqMusicDailyRecommendationError::<Infallible>::MultipleDailyPlaylists
            ),
            DailyRecommendationError::InvalidResponse
        );
        assert_eq!(
            super::map_personalized_playlists_error(
                &QqMusicPersonalizedPlaylistsError::<Infallible>::HttpStatus(503)
            ),
            PersonalizedPlaylistsError::ServiceUnavailable
        );
        assert_eq!(
            super::map_personalized_playlists_error(
                &QqMusicPersonalizedPlaylistsError::<Infallible>::MultiplePlaylistShelves
            ),
            PersonalizedPlaylistsError::InvalidResponse
        );
        assert_eq!(
            super::map_personalized_tracks_error(
                &QqMusicPersonalizedTracksError::<Infallible>::HttpStatus(503)
            ),
            PersonalizedTracksError::ServiceUnavailable
        );
        assert_eq!(
            super::map_personalized_tracks_error(
                &QqMusicPersonalizedTracksError::<Infallible>::DuplicateTrackIdentity
            ),
            PersonalizedTracksError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn maps_public_ranking_groups_and_tracks_without_account_state() {
        let list_provider =
            QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
                "code": 0,
                "music.musicToplist.Toplist.GetAll": {"code": 0, "data": {"group": [{
                    "groupName": "Synthetic rankings",
                    "toplist": [{
                        "topId": 62001,
                        "title": "Synthetic chart",
                        "period": "fixture-period",
                        "frontPicUrl": "https://example.invalid/chart.jpg",
                        "totalNum": 31
                    }]
                }]}}
            }))));
        let groups = list_provider
            .ranking_groups()
            .await
            .expect("ranking groups");

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title(), "Synthetic rankings");
        assert_eq!(groups[0].rankings().len(), 1);
        let ranking = &groups[0].rankings()[0];
        assert_eq!(ranking.id().provider().as_str(), "qq-music");
        assert_eq!(ranking.id().opaque(), "ranking:62001");
        assert_eq!(ranking.period(), Some("fixture-period"));
        assert_eq!(ranking.track_count(), Some(31));
        assert!(!list_provider.has_authenticated_credential());
        assert!(!format!("{groups:?}").contains("Synthetic chart"));
        assert!(!format!("{groups:?}").contains("62001"));

        let detail_provider =
            QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
                "code": 0,
                "music.musicToplist.Toplist.GetDetail": {"code": 0, "data": {
                    "data": {
                        "topId": 62001,
                        "title": "Synthetic chart",
                        "period": "fixture-period",
                        "frontPicUrl": "https://example.invalid/chart.jpg",
                        "totalNum": 31
                    },
                    "songInfoList": [{
                        "id": 41001,
                        "mid": "fixtureTrackMid1",
                        "title": "Synthetic Track",
                        "type": 0,
                        "interval": 245,
                        "file": {"media_mid": "fixtureFileMid1"},
                        "singer": [{"id": 42001, "mid": "artistMid", "name": "Artist"}],
                        "album": {"id": 43001, "mid": "albumMid", "name": "Album"}
                    }]
                }}
            }))));
        let page = detail_provider
            .ranking_tracks(
                RankingId::new(
                    ProviderId::new("qq-music").expect("provider"),
                    "ranking:62001",
                )
                .expect("ranking ID"),
                30,
                5,
            )
            .await
            .expect("ranking Tracks");

        assert_eq!(page.ranking().id().opaque(), "ranking:62001");
        assert_eq!(page.offset(), 30);
        assert_eq!(page.total(), 31);
        assert!(!page.has_more());
        assert_eq!(page.tracks().len(), 1);
        assert_mutation_capable_track(&page.tracks()[0]);
        assert_eq!(page.tracks()[0].title(), "Synthetic Track");
        assert!(!detail_provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic Track"));
        assert!(!debug.contains("62001"));
    }

    #[test]
    fn maps_ranking_failures_coarsely_and_rejects_invalid_opaque_identity() {
        assert_eq!(
            super::map_rankings_error(&QqMusicRankingsError::<Infallible>::HttpStatus(503)),
            CatalogError::ServiceUnavailable
        );
        assert_eq!(
            super::map_rankings_error(&QqMusicRankingsError::<Infallible>::InvalidPagination),
            CatalogError::InvalidResponse
        );
        for opaque in ["ranking:0", "ranking:not-a-number", "ranking:1:extra"] {
            let id = RankingId::new(ProviderId::new("qq-music").expect("provider"), opaque)
                .expect("structural identity");
            assert_eq!(
                super::parse_ranking_id(&id),
                Err(CatalogError::InvalidResponse)
            );
        }
    }

    fn set_authenticated<T>(provider: &QqMusicProvider<T>, music_id: &str) {
        let credential = Credential::new(music_id, "W_X_private-key", LoginType::WECHAT)
            .expect("fixture credential")
            .with_session_secrets(CredentialSessionSecrets::new(
                None,
                None,
                None,
                None,
                None,
                Some(format!("encrypted-{music_id}")),
            ));
        super::credential_guard(&provider.credential)
            .replace(super::QqMusicCredentialState::authenticated(credential));
    }

    fn set_refreshable_authenticated<T>(provider: &QqMusicProvider<T>) {
        let credential = Credential::new("123456", "old-key", LoginType::WECHAT)
            .expect("fixture credential")
            .with_session_secrets(CredentialSessionSecrets::new(
                Some("synthetic-open".into()),
                None,
                Some("synthetic-refresh".into()),
                Some("synthetic-refresh-key".into()),
                Some("synthetic-union".into()),
                None,
            ));
        let mut owner = super::credential_guard(&provider.credential);
        owner.replace(super::QqMusicCredentialState::authenticated(
            credential.clone(),
        ));
    }

    fn set_refreshable_continuation<T>(provider: &QqMusicProvider<T>) {
        set_refreshable_authenticated(provider);
        let mut owner = super::credential_guard(&provider.credential);
        let snapshot = owner.snapshot().expect("authenticated snapshot");
        owner.mark_continuation_required(&snapshot);
    }

    fn set_qq_type_two_continuation<T>(provider: &QqMusicProvider<T>) {
        let credential = Credential::new("123456", "old-qq-key", LoginType::QQ)
            .expect("QQ fixture credential")
            .with_expiry(CredentialExpiry::new(1_900_000_000, 100_000_000).expect("key expiry"))
            .with_refresh_expiry(
                CredentialRefreshExpiry::new(2_000_000_000).expect("refresh expiry"),
            )
            .with_session_secrets(CredentialSessionSecrets::new(
                Some("synthetic-qq-open".into()),
                Some("synthetic-qq-access".into()),
                Some("synthetic-qq-refresh".into()),
                Some("synthetic-qq-refresh-key".into()),
                None,
                None,
            ));
        let mut owner = super::credential_guard(&provider.credential);
        owner.replace(super::QqMusicCredentialState::authenticated(credential));
        let snapshot = owner.snapshot().expect("QQ authenticated snapshot");
        owner.mark_continuation_required(&snapshot);
    }

    #[tokio::test]
    async fn production_wechat_activation_does_not_enable_qq_type_two() {
        let provider = QqMusicProvider::new_with_refresh_activation(
            QqMusicClient::new(QqTypeTwoRefreshAndVerifyTransport {
                refresh_calls: AtomicUsize::new(0),
                verification_calls: AtomicUsize::new(0),
            }),
            true,
        );
        set_qq_type_two_continuation(&provider);

        assert_eq!(
            provider
                .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                .await,
            Err(QqMusicRefreshFailure::ProductionGateDisabled)
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .refresh_calls
                .load(Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn qq_type_two_uses_the_existing_single_flight_stage_verify_commit_owner() {
        let provider = Arc::new(QqMusicProvider::new_with_refresh_activations(
            QqMusicClient::new(QqTypeTwoRefreshAndVerifyTransport {
                refresh_calls: AtomicUsize::new(0),
                verification_calls: AtomicUsize::new(0),
            }),
            false,
            true,
        ));
        set_qq_type_two_continuation(&provider);

        let leader = provider
            .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
            .await
            .expect("QQ leader candidate")
            .preparation
            .expect("QQ stage document");
        let mut waiters = Vec::new();
        for _ in 0..9 {
            let provider = Arc::clone(&provider);
            waiters.push(tokio::spawn(async move {
                provider
                    .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                    .await
            }));
        }
        tokio::task::yield_now().await;
        provider
            .verify_staged_refresh_candidate(leader.reservation_id)
            .await
            .expect("QQ candidate verification");
        provider
            .commit_staged_refresh_candidate(leader.reservation_id)
            .expect("QQ candidate commit");

        for waiter in waiters {
            let result = waiter.await.expect("QQ waiter").expect("shared QQ result");
            assert_eq!(
                result.state,
                QqMusicRefreshPrepareState::ReusedNewGeneration
            );
        }
        assert_eq!(
            provider
                .client()
                .transport()
                .refresh_calls
                .load(Ordering::SeqCst),
            1
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .verification_calls
                .load(Ordering::SeqCst),
            1
        );
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn qq_type_two_late_commit_cannot_cross_an_identical_account_relogin() {
        let provider = QqMusicProvider::new_with_refresh_activations(
            QqMusicClient::new(QqTypeTwoRefreshAndVerifyTransport {
                refresh_calls: AtomicUsize::new(0),
                verification_calls: AtomicUsize::new(0),
            }),
            false,
            true,
        );
        set_qq_type_two_continuation(&provider);

        let preparation = provider
            .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
            .await
            .expect("QQ candidate")
            .preparation
            .expect("QQ reservation");
        provider
            .verify_staged_refresh_candidate(preparation.reservation_id)
            .await
            .expect("verified QQ candidate");

        set_authenticated(&provider, "123456");
        assert_eq!(
            provider.commit_staged_refresh_candidate(preparation.reservation_id),
            Err(QqMusicRefreshFailure::Replaced)
        );
        assert!(provider.has_authenticated_credential());
        assert_eq!(
            provider
                .client()
                .transport()
                .refresh_calls
                .load(Ordering::SeqCst),
            1
        );
    }

    #[tokio::test]
    async fn partial_wechat_rotation_is_one_complete_flight_and_waiters_reuse_new_generation() {
        let provider = Arc::new(QqMusicProvider::new_with_refresh_activation(
            QqMusicClient::new(RefreshAndVerifyTransport {
                refresh_calls: AtomicUsize::new(0),
                verification_calls: AtomicUsize::new(0),
            }),
            true,
        ));
        set_refreshable_continuation(&provider);
        let initial_generation = super::credential_guard(&provider.credential).generation();

        let leader = provider
            .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
            .await
            .expect("leader candidate");
        assert_eq!(leader.state, QqMusicRefreshPrepareState::Candidate);
        let preparation = leader.preparation.expect("stage document");
        assert!(!format!("{preparation:?}").contains("synthetic-refresh"));

        let mut waiters = Vec::new();
        for _ in 0..9 {
            let provider = Arc::clone(&provider);
            waiters.push(tokio::spawn(async move {
                provider
                    .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                    .await
            }));
        }
        tokio::task::yield_now().await;
        let current = provider
            .verify_staged_refresh_candidate(preparation.reservation_id)
            .await
            .expect("candidate verification");
        assert!(!current.is_empty());
        provider
            .commit_staged_refresh_candidate(preparation.reservation_id)
            .expect("durable publication acknowledged");

        for waiter in waiters {
            let result = waiter.await.expect("waiter task").expect("shared result");
            assert_eq!(
                result.state,
                QqMusicRefreshPrepareState::ReusedNewGeneration
            );
            assert!(result.preparation.is_none());
        }
        assert_eq!(
            provider
                .client()
                .transport()
                .refresh_calls
                .load(Ordering::SeqCst),
            1
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .verification_calls
                .load(Ordering::SeqCst),
            1
        );
        assert!(super::credential_guard(&provider.credential).generation() > initial_generation);
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn completed_refresh_does_not_mask_a_later_identical_account_relogin() {
        let provider = QqMusicProvider::new_with_refresh_activation(
            QqMusicClient::new(RefreshAndVerifyTransport {
                refresh_calls: AtomicUsize::new(0),
                verification_calls: AtomicUsize::new(0),
            }),
            true,
        );
        set_refreshable_authenticated(&provider);
        let slow_read = provider
            .authenticated_account_credential()
            .expect("authenticated read snapshot");
        {
            let mut owner = super::credential_guard(&provider.credential);
            owner.mark_continuation_required(&slow_read);
        }

        let preparation = provider
            .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
            .await
            .expect("refresh candidate")
            .preparation
            .expect("refresh reservation");
        provider
            .verify_staged_refresh_candidate(preparation.reservation_id)
            .await
            .expect("candidate verification");
        provider
            .commit_staged_refresh_candidate(preparation.reservation_id)
            .expect("candidate commit");

        assert_eq!(
            provider.finish_account_await(&slow_read, true),
            Err(AccountSummaryError::CredentialRejected),
            "the exact installed refresh may release its own slow read"
        );

        set_authenticated(&provider, "123456");
        assert_eq!(
            provider.finish_account_await(&slow_read, true),
            Err(AccountSummaryError::Replaced),
            "a later same-account login must not inherit the completed refresh"
        );
    }

    #[tokio::test]
    async fn ten_rejected_reads_share_one_refresh_and_retry_each_once() {
        let provider = Arc::new(QqMusicProvider::new_with_refresh_activation(
            QqMusicClient::new(RejectingReadsThenRefreshTransport {
                account_calls: AtomicUsize::new(0),
                refresh_calls: AtomicUsize::new(0),
                first_reads: Barrier::new(10),
            }),
            true,
        ));
        set_refreshable_authenticated(&provider);

        let mut tasks = Vec::new();
        for _ in 0..10 {
            let provider = Arc::clone(&provider);
            tasks.push(tokio::spawn(async move {
                assert_eq!(
                    provider.account_summary().await,
                    Err(AccountSummaryError::CredentialRejected)
                );
                let prepared = provider
                    .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                    .await
                    .expect("shared refresh result");
                if let Some(candidate) = prepared.preparation {
                    provider
                        .verify_staged_refresh_candidate(candidate.reservation_id)
                        .await
                        .expect("candidate verification");
                    provider
                        .commit_staged_refresh_candidate(candidate.reservation_id)
                        .expect("candidate commit");
                } else {
                    assert_eq!(
                        prepared.state,
                        QqMusicRefreshPrepareState::ReusedNewGeneration
                    );
                }
                provider.account_summary().await.expect("one bounded retry")
            }));
        }
        for task in tasks {
            assert_eq!(
                task.await.expect("read task").display_name(),
                "Synthetic listener"
            );
        }
        assert_eq!(
            provider
                .client()
                .transport()
                .refresh_calls
                .load(Ordering::SeqCst),
            1
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .account_calls
                .load(Ordering::SeqCst),
            21
        );
    }

    #[tokio::test]
    async fn rate_limit_and_definitive_rejection_do_not_restart_refresh() {
        for (status, body, first, second) in [
            (
                429,
                Vec::new(),
                QqMusicRefreshFailure::RateLimited,
                QqMusicRefreshFailure::RateLimited,
            ),
            (
                200,
                serde_json::to_vec(&json!({
                    "code": 0,
                    "music.login.LoginServer.Login": {"code": 104_401}
                }))
                .expect("rejection response"),
                QqMusicRefreshFailure::ReauthenticationRequired,
                QqMusicRefreshFailure::NoCredential,
            ),
        ] {
            let provider = QqMusicProvider::new_with_refresh_activation(
                QqMusicClient::new(RefreshTerminalTransport {
                    calls: AtomicUsize::new(0),
                    status,
                    body,
                }),
                true,
            );
            set_refreshable_continuation(&provider);

            assert_eq!(
                provider
                    .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection,)
                    .await,
                Err(first)
            );
            assert_eq!(
                provider
                    .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection,)
                    .await,
                Err(second)
            );
            assert_eq!(
                provider.client().transport().calls.load(Ordering::SeqCst),
                1
            );
        }
    }

    #[tokio::test]
    async fn disabled_production_gate_invalidates_only_an_owning_read_rejection() {
        let provider = QqMusicProvider::new(QqMusicClient::new(RefreshTerminalTransport {
            calls: AtomicUsize::new(0),
            status: 200,
            body: Vec::new(),
        }));
        set_refreshable_authenticated(&provider);

        assert_eq!(
            provider
                .prepare_credential_refresh(QqMusicRefreshTrigger::Checkpoint {
                    now_unix_seconds: 0,
                })
                .await,
            Err(QqMusicRefreshFailure::ProductionGateDisabled)
        );
        assert!(provider.has_authenticated_credential());

        set_refreshable_continuation(&provider);
        assert_eq!(
            provider
                .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                .await,
            Err(QqMusicRefreshFailure::ProductionGateDisabled)
        );
        assert!(!provider.has_authenticated_credential());
        assert_eq!(
            provider.client().transport().calls.load(Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn late_refresh_commit_cannot_cross_logout_or_identical_relogin() {
        for replacement in [false, true] {
            let provider = QqMusicProvider::new_with_refresh_activation(
                QqMusicClient::new(RefreshAndVerifyTransport {
                    refresh_calls: AtomicUsize::new(0),
                    verification_calls: AtomicUsize::new(0),
                }),
                true,
            );
            set_refreshable_continuation(&provider);
            let preparation = provider
                .prepare_credential_refresh(QqMusicRefreshTrigger::AuthenticatedReadRejection)
                .await
                .expect("candidate")
                .preparation
                .expect("reservation");
            provider
                .verify_staged_refresh_candidate(preparation.reservation_id)
                .await
                .expect("verified candidate");
            if replacement {
                set_authenticated(&provider, "123456");
            } else {
                provider.sign_out();
            }
            assert_eq!(
                provider.commit_staged_refresh_candidate(preparation.reservation_id),
                Err(QqMusicRefreshFailure::Replaced)
            );
            assert_eq!(provider.has_authenticated_credential(), replacement);
        }
    }

    #[test]
    fn staged_recovery_is_bound_to_exact_current_document() {
        let provider = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(0)));
        let source = Credential::new("123456", "old-key", LoginType::WECHAT).expect("source");
        let candidate = Credential::new("123456", "new-key", LoginType::WECHAT).expect("candidate");
        let stage = qqmusic_client::CredentialRotation::new(source.clone(), candidate.clone())
            .expect("rotation")
            .encode_for_secure_storage()
            .expect("stage");
        let source_bytes = source.encode_for_secure_storage().expect("source bytes");
        let candidate_bytes = candidate
            .encode_for_secure_storage()
            .expect("candidate bytes");
        let other_bytes = Credential::new("654321", "other-key", LoginType::WECHAT)
            .expect("other")
            .encode_for_secure_storage()
            .expect("other bytes");

        assert_eq!(
            provider
                .restore_staged_credential_rotation(Some(&source_bytes), &stage, 1)
                .expect("source-bound stage"),
            QqMusicStagedRecoveryAction::VerifyCandidate
        );
        assert_eq!(
            provider
                .restore_staged_credential_rotation(Some(&candidate_bytes), &stage, 1)
                .expect("committed stage"),
            QqMusicStagedRecoveryAction::VerifyCommittedCurrent
        );
        assert_eq!(
            provider
                .restore_staged_credential_rotation(Some(&other_bytes), &stage, 1)
                .expect("different current"),
            QqMusicStagedRecoveryAction::Stale
        );
        assert_eq!(
            provider
                .restore_staged_credential_rotation(None, &stage, 1)
                .expect("orphan stage"),
            QqMusicStagedRecoveryAction::Stale
        );
        assert!(
            provider
                .restore_staged_credential_rotation(Some(&source_bytes), b"not-json", 1)
                .is_err()
        );
    }

    fn favorite_page_response(playlists: &Value, total: u32, has_more: bool) -> HttpResponse {
        HttpResponse::new(
            200,
            serde_json::to_vec(&json!({
                "code": 0,
                "music.musicasset.PlaylistFavRead": {
                    "code": 0,
                    "data": {
                        "v_list": playlists,
                        "total": total,
                        "hasmore": has_more
                    }
                }
            }))
            .expect("fixture JSON"),
        )
    }

    fn favorite_page_json(playlists: &Value, total: u32, has_more: bool) -> Value {
        json!({
            "code": 0,
            "music.musicasset.PlaylistFavRead": {
                "code": 0,
                "data": {
                    "v_list": playlists,
                    "total": total,
                    "hasmore": has_more
                }
            }
        })
    }

    fn favorite_album_page_json(albums: &Value, total: u32, has_more: bool) -> Value {
        json!({
            "code": 0,
            "subcode": 0,
            "data": {
                "albumlist": albums,
                "totalalbum": total,
                "has_more": has_more
            }
        })
    }

    fn favorite_artist_page_json(artists: &Value, total: u32, has_more: bool) -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "Total": total,
                    "List": artists,
                    "HasMore": has_more
                }
            }
        })
    }

    fn playlist_track_fixture() -> Value {
        json!([{
            "id": 41001,
            "mid": "fixtureTrackMid1",
            "name": "Fallback fixture title",
            "title": "Synthetic track",
            "subtitle": "Synthetic subtitle",
            "type": 0,
            "songtype": 13,
            "interval": 245,
            "file": {"media_mid": "fixtureFileMid1"},
            "singer": [
                {"id": 42001, "mid": "artist-one-mid", "name": "Artist one"},
                {"id": 42002, "mid": "artist-two-mid", "name": "Artist two"}
            ],
            "album": {
                "id": 43001,
                "mid": "fixtureAlbumMid",
                "name": "Fallback album",
                "title": "Synthetic album"
            }
        }])
    }

    fn playlist_detail_page_json(tracks: &Value, total: u32, has_more: bool) -> Value {
        json!({
            "code": 0,
            "music.srfDissInfo.DissInfo": {
                "code": 0,
                "data": {
                    "code": 0,
                    "songlist": tracks,
                    "total_song_num": total,
                    "hasmore": has_more
                }
            }
        })
    }

    fn qq_playlist_id(value: &str) -> PlaylistId {
        PlaylistId::new(ProviderId::new("qq-music").expect("provider"), value).expect("playlist ID")
    }

    fn qq_album_id(value: &str) -> AlbumId {
        AlbumId::new(ProviderId::new("qq-music").expect("provider"), value)
            .expect("structural Album ID")
    }

    fn qq_track_id(value: &str) -> TrackId {
        TrackId::new(ProviderId::new("qq-music").expect("provider"), value).expect("track ID")
    }

    fn media_dispatch_json() -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "retcode": 0,
                    "sip": ["http://aqqmusic.tc.qq.com/"],
                    "expiration": 86400,
                    "refreshTime": 1800,
                    "cacheTime": 86400
                }
            }
        })
    }

    fn media_vkey_json(result: i64, path: &str) -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "retcode": 0,
                    "expiration": 7200,
                    "midurlinfo": [{
                        "songmid": "fixtureTrackMid1",
                        "filename": "M500fixtureFileMid1.mp3",
                        "purl": path,
                        "result": result
                    }]
                }
            }
        })
    }

    fn high_media_vkey_json(result: i64, path: &str) -> Value {
        let mut response = media_vkey_json(result, path);
        response["req_0"]["data"]["midurlinfo"][0]["filename"] = json!("M800fixtureFileMid1.mp3");
        response
    }

    fn low_m4a_vkey_json(result: i64, path: &str) -> Value {
        let mut response = media_vkey_json(result, path);
        response["req_0"]["data"]["midurlinfo"][0]["filename"] = json!("C200fixtureFileMid1.m4a");
        response
    }

    fn lossless_vkey_json(result: i64, path: &str) -> Value {
        let mut response = media_vkey_json(result, path);
        response["req_0"]["data"]["midurlinfo"][0]["filename"] = json!("F000fixtureFileMid1.flac");
        response
    }

    fn lyrics_success_json() -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "crypt": 1,
                    "qrc": 1,
                    "lyric": SYNTHETIC_ORIGINAL_LYRIC,
                    "trans": SYNTHETIC_TRANSLATION_LYRIC,
                    "roma": SYNTHETIC_ROMANIZATION_LYRIC
                }
            }
        })
    }

    fn line_timed_lyrics_success_json() -> Value {
        json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "crypt": 1,
                    "qrc": 0,
                    "lyric": SYNTHETIC_TRANSLATION_LYRIC,
                    "trans": "",
                    "roma": ""
                }
            }
        })
    }

    #[tokio::test]
    async fn maps_owned_playlists_to_provider_independent_summaries() {
        let provider = QqMusicProvider::new(QqMusicClient::new(OwnedPlaylistsTransport::new(0)));
        set_authenticated(&provider, "123456");

        let playlists = provider.owned_playlists().await.expect("owned playlists");

        assert_eq!(playlists.len(), 1);
        assert_eq!(playlists[0].id().provider().as_str(), "qq-music");
        assert_eq!(playlists[0].id().opaque(), "owned:7001:201");
        assert_eq!(playlists[0].title(), "Synthetic liked songs");
        assert_eq!(playlists[0].track_count(), Some(42));
        assert_eq!(playlists[0].purpose(), PlaylistPurpose::LikedSongs);
        assert_eq!(playlists[0].ownership(), PlaylistOwnership::Owned);
        assert!(!format!("{playlists:?}").contains("Synthetic liked songs"));
    }

    #[tokio::test]
    async fn owned_playlists_require_authentication_and_clear_only_rejection() {
        let provider = QqMusicProvider::new(QqMusicClient::new(OwnedPlaylistsTransport::new(0)));
        assert_eq!(
            provider.owned_playlists().await,
            Err(UserLibraryError::AuthenticationRequired)
        );

        let rejected = QqMusicProvider::new(QqMusicClient::new(OwnedPlaylistsTransport::new(1000)));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.owned_playlists().await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream =
            QqMusicProvider::new(QqMusicClient::new(OwnedPlaylistsTransport::new(50_006)));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.owned_playlists().await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_owned_playlist_result_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedOwnedPlaylistsTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.owned_playlists();
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(UserLibraryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn aggregates_pages_and_deduplicates_by_qq_playlist_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([
            favorite_page_json(
                &json!([
                    {"id": 7002, "title": "Duplicate owned list"},
                    {"id": 8001, "title": "Synthetic favorite one", "songnum": 9}
                ]),
                3,
                true,
            ),
            favorite_page_json(
                &json!([{"id": 8002, "title": "Synthetic favorite two"}]),
                3,
                false,
            ),
        ])));
        set_authenticated(&provider, "123456");

        let playlists = provider.user_playlists().await.expect("user playlists");

        assert_eq!(playlists.len(), 4);
        assert_eq!(playlists[0].id().opaque(), "owned:7001:201");
        assert_eq!(playlists[1].id().opaque(), "owned:7002:202");
        assert_eq!(playlists[2].id().opaque(), "favorite:8001");
        assert_eq!(playlists[0].ownership(), PlaylistOwnership::Owned);
        assert_eq!(playlists[1].ownership(), PlaylistOwnership::Owned);
        assert_eq!(playlists[2].ownership(), PlaylistOwnership::Saved);
        assert_eq!(playlists[2].track_count(), Some(9));
        assert_eq!(playlists[3].id().opaque(), "favorite:8002");
        assert_eq!(playlists[3].ownership(), PlaylistOwnership::Saved);

        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 3);
        let first_favorite: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("first favorite request"))
                .expect("request JSON");
        let second_favorite: Value =
            serde_json::from_slice(requests[2].body_bytes().expect("second favorite request"))
                .expect("request JSON");
        assert_eq!(
            first_favorite["music.musicasset.PlaylistFavRead"]["param"]["offset"],
            0
        );
        assert_eq!(
            second_favorite["music.musicasset.PlaylistFavRead"]["param"]["offset"],
            2
        );
        assert_eq!(
            second_favorite["music.musicasset.PlaylistFavRead"]["param"]["size"],
            100
        );
    }

    #[tokio::test]
    async fn complete_library_requires_encrypted_identity_before_transport() {
        let provider = QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([
            favorite_page_json(&json!([]), 0, false),
        ])));
        assert_eq!(
            provider.user_playlists().await,
            Err(UserLibraryError::AuthenticationRequired)
        );

        let credential = Credential::new("123456", "W_X_private-key", LoginType::WECHAT)
            .expect("fixture credential without encrypted UIN");
        super::credential_guard(&provider.credential)
            .replace(super::QqMusicCredentialState::authenticated(credential));
        assert_eq!(
            provider.user_playlists().await,
            Err(UserLibraryError::InvalidResponse)
        );
        assert!(provider.client().transport().requests().is_empty());
        assert!(provider.has_authenticated_credential());

        let owned = provider
            .owned_playlists()
            .await
            .expect("independent owned read");
        assert_eq!(provider.client().transport().requests().len(), 1);
        assert_eq!(owned[0].purpose(), PlaylistPurpose::LikedSongs);
    }

    #[tokio::test]
    async fn aggregate_library_preserves_owned_and_favorite_failure_classification() {
        let cases = [
            (1000, UserLibraryError::CredentialRejected),
            (50_006, UserLibraryError::ServiceUnavailable),
            (0, UserLibraryError::InvalidResponse),
        ];
        for (code, expected) in cases {
            let malformed_or_refused = |key: &str| {
                json!({
                    "code": 0,
                    key: {"code": code, "data": {}}
                })
            };
            let owned_failure =
                QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::from_responses(
                    [malformed_or_refused("music.musicasset.PlaylistBaseRead")],
                )));
            let favorite_failure =
                QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([
                    malformed_or_refused("music.musicasset.PlaylistFavRead"),
                ])));
            for (provider, requests) in [(owned_failure, 1), (favorite_failure, 2)] {
                set_authenticated(&provider, "123456");
                assert_eq!(provider.user_playlists().await, Err(expected));
                assert_eq!(provider.client().transport().requests().len(), requests);
                assert_eq!(
                    provider.has_authenticated_credential(),
                    expected != UserLibraryError::CredentialRejected
                );
            }
        }
    }

    #[tokio::test]
    async fn rejects_non_advancing_and_overlong_favorite_pagination() {
        let non_advancing =
            QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([
                favorite_page_json(&json!([]), 1, true),
            ])));
        set_authenticated(&non_advancing, "123456");
        assert_eq!(
            non_advancing.user_playlists().await,
            Err(UserLibraryError::InvalidResponse)
        );
        assert!(non_advancing.has_authenticated_credential());

        let repeated_page = favorite_page_json(
            &json!([{"id": 8100, "title": "Synthetic repeating page"}]),
            20,
            true,
        );
        let pages = std::iter::repeat_n(repeated_page, super::MAX_FAVORITE_PLAYLIST_PAGES);
        let overlong = QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new(pages)));
        set_authenticated(&overlong, "123456");
        assert_eq!(
            overlong.user_playlists().await,
            Err(UserLibraryError::InvalidResponse)
        );
        assert_eq!(
            overlong.client().transport().requests().len(),
            1 + super::MAX_FAVORITE_PLAYLIST_PAGES
        );
        assert!(overlong.has_authenticated_credential());
    }

    #[tokio::test]
    async fn favorite_failure_clears_only_explicit_rejection() {
        let rejected =
            QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([json!({
                "code": 0,
                "music.musicasset.PlaylistFavRead": {"code": 1000, "data": {}}
            })])));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.user_playlists().await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream =
            QqMusicProvider::new(QqMusicClient::new(UserPlaylistsTransport::new([json!({
                "code": 0,
                "music.musicasset.PlaylistFavRead": {"code": 50006, "data": {}}
            })])));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.user_playlists().await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_favorite_page_cannot_cross_account_replacement() {
        let favorite_started = Arc::new(Notify::new());
        let release_favorite = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedFavoritePlaylistsTransport {
            favorite_started: Arc::clone(&favorite_started),
            release_favorite: Arc::clone(&release_favorite),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.user_playlists();
        let replacement = async {
            favorite_started.notified().await;
            set_authenticated(&provider, "654321");
            release_favorite.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(UserLibraryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn favorite_albums_map_existing_domain_and_clear_only_evidenced_rejection() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &favorite_album_page_json(&json!([]), 0, false),
        )));
        assert_eq!(
            signed_out.favorite_albums(0, 20).await,
            Err(UserLibraryError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &favorite_album_page_json(
                &json!([{
                    "albumid": 43001,
                    "albummid": "fixtureAlbumMid",
                    "albumname": "Synthetic favorite Album"
                }]),
                21,
                false,
            ),
        )));
        set_authenticated(&provider, "123456");
        let page = provider
            .favorite_albums(20, 20)
            .await
            .expect("favorite Albums");
        assert_eq!(page.offset(), 20);
        assert_eq!(page.total(), 21);
        assert!(!page.has_more());
        assert_eq!(page.albums().len(), 1);
        assert!(page.membership_is_exact());
        assert_eq!(page.membership_album_ids().len(), 1);
        assert_eq!(
            page.membership_album_ids()[0].opaque(),
            "album:43001:fixtureAlbumMid"
        );
        assert_eq!(
            page.albums()[0].id().opaque(),
            "album:43001:fixtureAlbumMid"
        );
        assert_eq!(page.albums()[0].title(), "Synthetic favorite Album");
        assert_eq!(
            page.albums()[0].artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T002R300x300M000fixtureAlbumMid.jpg")
        );
        assert!(provider.has_authenticated_credential());
        let debug = format!("{page:?}");
        assert!(!debug.contains("Synthetic favorite Album"));
        assert!(!debug.contains("fixtureAlbumMid"));

        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 4000,
            "subcode": 4000,
            "data": {}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.favorite_albums(0, 20).await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": -1,
            "subcode": -2,
            "data": {}
        }))));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.favorite_albums(0, 20).await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        assert_eq!(
            super::map_favorite_albums_error(
                &QqMusicFavoriteAlbumsError::<Infallible>::InvalidPagination
            ),
            UserLibraryError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn late_favorite_album_page_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedFavoriteAlbumsTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.favorite_albums(0, 20);
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(UserLibraryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn favorite_artists_map_mid_only_domain_and_clear_only_rejection() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &favorite_artist_page_json(&json!([]), 0, false),
        )));
        assert_eq!(
            signed_out.favorite_artists(0, 20).await,
            Err(UserLibraryError::AuthenticationRequired)
        );

        let provider = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(
            &favorite_artist_page_json(
                &json!([{"MID": "fixtureArtistMid", "Name": "Synthetic favorite Artist"}]),
                21,
                false,
            ),
        )));
        set_authenticated(&provider, "123456");
        let page = provider
            .favorite_artists(20, 20)
            .await
            .expect("favorite Artists");
        assert_eq!(page.offset(), 20);
        assert_eq!(page.total(), 21);
        assert!(!page.has_more());
        assert_eq!(page.artists().len(), 1);
        assert_eq!(page.artists()[0].id().opaque(), "artist:-:fixtureArtistMid");
        assert_eq!(page.artists()[0].name(), "Synthetic favorite Artist");
        assert_eq!(
            page.artists()[0].artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T001R300x300M000fixtureArtistMid.jpg")
        );
        assert!(provider.has_authenticated_credential());
        let debug = format!("{page:?} {:?}", page.artists()[0]);
        assert!(!debug.contains("Synthetic favorite Artist"));
        assert!(!debug.contains("fixtureArtistMid"));
        assert!(!debug.contains("y.gtimg.cn"));
        assert!(super::artist_artwork_uri("unsafe/path").is_none());

        let rejected = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.favorite_artists(0, 20).await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(SearchTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 50_006}
        }))));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream.favorite_artists(0, 20).await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        assert_eq!(
            super::map_favorite_artists_error(
                &QqMusicFavoriteArtistsError::<Infallible>::InvalidPagination
            ),
            UserLibraryError::InvalidResponse
        );
    }

    #[tokio::test]
    async fn late_favorite_artist_page_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedFavoriteArtistsTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.favorite_artists(0, 20);
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(UserLibraryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn routes_playlist_identities_and_maps_provider_independent_tracks() {
        let tracks = playlist_track_fixture();
        let mut tracks_without_file_media_mid = tracks.clone();
        tracks_without_file_media_mid[0]
            .as_object_mut()
            .expect("fixture track")
            .remove("file");
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
            playlist_detail_page_json(&tracks, 51, true),
            playlist_detail_page_json(&tracks_without_file_media_mid, 1, false),
            playlist_detail_page_json(&tracks, 1, false),
            playlist_detail_page_json(&tracks, 1, false),
        ])));
        set_authenticated(&provider, "123456");

        let page = provider
            .playlist_tracks_page(qq_playlist_id("favorite:8001"), 50, 1)
            .await
            .expect("favorite playlist detail");
        assert_eq!(page.offset(), 50);
        assert_eq!(page.total(), 51);
        assert!(page.has_more());
        let track = &page.tracks()[0];
        assert_mutation_capable_track(track);
        assert_eq!(page.membership_track_opaque_ids().len(), 1);
        assert!(page.membership_is_exact());
        assert_eq!(
            page.membership_track_opaque_ids()[0],
            "track-membership:41001:0"
        );
        assert_eq!(track.id().provider().as_str(), "qq-music");
        assert_eq!(track.membership_opaque_id(), "track-membership:41001:0");
        assert_eq!(
            track.id().opaque(),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1"
        );
        assert_eq!(track.title(), "Synthetic track");
        assert_eq!(track.artist_names(), ["Artist one", "Artist two"]);
        assert_eq!(track.album_title(), Some("Synthetic album"));
        assert_eq!(
            track.artwork_uri(),
            Some("https://y.gtimg.cn/music/photo_new/T002R300x300M000fixtureAlbumMid.jpg")
        );
        assert_eq!(track.duration_seconds(), Some(245));
        assert!(!format!("{page:?}").contains("Synthetic track"));
        assert!(super::album_artwork_uri("unsafe/path").is_none());

        let fallback_page = provider
            .playlist_tracks_page(qq_playlist_id("owned:7002:202"), 0, 100)
            .await
            .expect("ordinary owned playlist detail");
        assert_eq!(
            fallback_page.tracks()[0].id().opaque(),
            "track:41001:0:fixtureTrackMid1:-"
        );
        provider
            .playlist_tracks_page(qq_playlist_id("owned:7001:201"), 0, 100)
            .await
            .expect("liked-songs detail");
        provider
            .playlist_tracks_page(qq_playlist_id("catalog:81001"), 0, 100)
            .await
            .expect("recommended catalog playlist detail");

        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 4);
        let params = requests
            .iter()
            .map(|request| {
                let body: Value = serde_json::from_slice(
                    request.body_bytes().expect("playlist-detail request body"),
                )
                .expect("request JSON");
                body["music.srfDissInfo.DissInfo"]["param"].clone()
            })
            .collect::<Vec<_>>();
        assert_eq!(params[0]["disstid"], 8001);
        assert_eq!(params[0]["song_begin"], 50);
        assert_eq!(params[1]["disstid"], 7002);
        assert_eq!(params[1]["dirid"], 0);
        assert_eq!(params[2]["disstid"], 0);
        assert_eq!(params[2]["dirid"], 201);
        assert_eq!(params[2]["enc_host_uin"], "encrypted-123456");
        assert_eq!(params[3]["disstid"], 81001);
        assert!(
            requests[3]
                .headers()
                .iter()
                .all(|(name, _)| name != "Cookie")
        );
        let public_body: Value = serde_json::from_slice(
            requests[3]
                .body_bytes()
                .expect("public playlist-detail request body"),
        )
        .expect("request JSON");
        assert!(public_body["comm"].get("authst").is_none());
    }

    #[tokio::test]
    async fn playlist_row_without_playback_mid_still_maps_exact_membership() {
        let mut tracks = playlist_track_fixture();
        tracks[0]
            .as_object_mut()
            .expect("fixture track")
            .remove("mid");
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
            playlist_detail_page_json(&tracks, 1, false),
        ])));
        set_authenticated(&provider, "123456");

        let page = provider
            .playlist_tracks_page(qq_playlist_id("owned:7003:203"), 0, 100)
            .await
            .expect("membership identity must not require a playback mid");

        assert!(page.tracks().is_empty());
        assert_eq!(page.omitted_track_count(), 1);
        assert_eq!(page.membership_track_opaque_ids().len(), 1);
        assert!(page.membership_is_exact());
        assert_eq!(
            page.membership_track_opaque_ids()[0],
            "track-membership:41001:0"
        );
    }

    fn recent_response(mids: &[&str]) -> Value {
        json!({"code":0,"req_0":{"code":0,"data":{"code":0,"type":2,
            "updateTime":1_700_000_000_u64,"data":{"songList":mids.iter().enumerate().map(|(index, mid)| json!({
                "lastTime":1_700_000_000_u64,"track":{"id":index + 1,"type":0,"mid":mid,"name":"Synthetic recent track",
                    "interval":203,"singer":[{"name":"Recent artist"}],
                    "album":{"mid":"recentAlbumMid","name":"Recent album"}}
            })).collect::<Vec<_>>()}}}})
    }

    #[tokio::test]
    async fn recent_history_maps_exact_identity_and_rejects_expired_credentials() {
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
            recent_response(&["recentTrackMid"]),
            json!({"code":0,"req_0":{"code":1000}}),
        ])));
        set_authenticated(&provider, "123456");
        let page = provider
            .recent_tracks_page(0, 100)
            .await
            .expect("recent history");
        assert_eq!((page.offset(), page.next_offset(), page.total()), (0, 1, 1));
        assert!(page.total_is_exact());
        assert!(!page.has_more());
        let track = &page.tracks()[0];
        assert_mutation_capable_track(track);
        assert_eq!(track.id().opaque(), "track:1:0:recentTrackMid:-");
        assert_eq!(track.membership_opaque_id(), "track-membership:1:0");
        let mutation_identity = super::parse_track_identity(track.id())
            .expect("displayed recent Track must carry mutation identity");
        assert_eq!(mutation_identity.song_id, Some(1));
        assert_eq!(mutation_identity.primary_song_type, Some(0));
        assert_eq!(track.id().provider(), &super::qq_music_provider_id());
        assert_eq!(track.artist_names(), ["Recent artist"]);
        assert_eq!(track.album_title(), Some("Recent album"));
        assert_eq!(track.duration_seconds(), Some(203));
        assert!(provider.has_authenticated_credential());
        assert_eq!(
            provider.recent_tracks_page(0, 100).await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!provider.has_authenticated_credential());
        assert_eq!(
            provider.recent_tracks_page(1, 100).await,
            Err(UserLibraryError::AuthenticationRequired)
        );
        assert_eq!(provider.client().transport().requests().len(), 2);
    }

    #[tokio::test]
    async fn recent_history_omits_rows_without_mutation_identity() {
        let response = json!({"code":0,"req_0":{"code":0,"data":{"code":0,"type":2,
        "updateTime":1_700_000_000_u64,"data":{"songList":[{
            "lastTime":1_700_000_000_u64,"track":{"mid":"midOnly",
                "name":"Synthetic recent track","interval":203,
                "singer":[{"name":"Recent artist"}]}
        }]}}}});
        let provider =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([response])));
        set_authenticated(&provider, "123456");

        let page = provider
            .recent_tracks_page(0, 100)
            .await
            .expect("identity-incomplete row is isolated");

        assert!(page.tracks().is_empty());
        assert_eq!(page.omitted_track_count(), 1);
        assert_eq!(page.next_offset(), 1);
    }

    #[tokio::test]
    async fn recent_history_500003_preserves_both_login_channels_without_retry() {
        for login in [LoginType::QQ, LoginType::WECHAT] {
            let provider =
                QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
                    json!({"code":0,"req_0":{"code":500_003}}),
                ])));
            let credential = Credential::new("123456", "synthetic-key", login).expect("credential");
            super::credential_guard(&provider.credential)
                .replace(super::QqMusicCredentialState::authenticated(credential));
            assert_eq!(
                provider.recent_tracks_page(0, 100).await,
                Err(UserLibraryError::ServiceUnavailable)
            );
            assert!(provider.has_authenticated_credential());
            assert_eq!(provider.client().transport().requests().len(), 1);
        }
    }

    #[tokio::test]
    async fn recent_history_uses_one_snapshot_until_refresh_and_drops_it_on_sign_out() {
        let mids: Vec<_> = (0..205).map(|i| format!("mid{i:03}")).collect();
        let refs: Vec<_> = mids.iter().map(String::as_str).collect();
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
            recent_response(&refs),
            recent_response(&["refreshMid"]),
            recent_response(&["afterLoginMid"]),
        ])));
        set_authenticated(&provider, "123456");
        for (offset, count) in [(0, 100), (100, 100), (200, 5)] {
            let page = provider
                .recent_tracks_page(offset, 100)
                .await
                .expect("page");
            assert_eq!(page.total(), 205);
            assert_eq!(page.tracks().len(), count);
        }
        assert_eq!(provider.client().transport().requests().len(), 1);
        let refreshed = provider.recent_tracks_page(0, 100).await.expect("refresh");
        assert_eq!(refreshed.total(), 1);
        assert_eq!(
            refreshed.tracks()[0].id().opaque(),
            "track:1:0:refreshMid:-"
        );
        provider.sign_out();
        assert_eq!(
            provider.recent_tracks_page(0, 100).await,
            Err(UserLibraryError::AuthenticationRequired)
        );
        set_authenticated(&provider, "123456");
        let after_login = provider
            .recent_tracks_page(0, 100)
            .await
            .expect("fresh session");
        assert_eq!(
            after_login.tracks()[0].id().opaque(),
            "track:1:0:afterLoginMid:-"
        );
        assert_eq!(provider.client().transport().requests().len(), 3);
    }

    struct GatedRecentTransport {
        first_response: Value,
        started: Notify,
        release: Notify,
        calls: AtomicUsize,
    }

    impl HttpTransport for GatedRecentTransport {
        type Error = Infallible;
        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let response = if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                self.started.notify_one();
                self.release.notified().await;
                self.first_response.clone()
            } else {
                recent_response(&["freshOne", "freshTwo"])
            };
            Ok(HttpResponse::new(
                200,
                serde_json::to_vec(&response).expect("fixture"),
            ))
        }
    }

    fn gated_recent_provider(first_response: Value) -> Arc<QqMusicProvider<GatedRecentTransport>> {
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            GatedRecentTransport {
                first_response,
                started: Notify::new(),
                release: Notify::new(),
                calls: AtomicUsize::new(0),
            },
        )));
        set_authenticated(&provider, "123456");
        provider
    }

    #[tokio::test]
    async fn recent_history_late_success_or_rejection_cannot_replace_a_new_refresh() {
        for old in [
            recent_response(&["obsolete"]),
            json!({"code":0,"req_0":{"code":1000}}),
        ] {
            let provider = gated_recent_provider(old);
            let task_provider = Arc::clone(&provider);
            let task = tokio::spawn(async move { task_provider.recent_tracks_page(0, 1).await });
            provider.client().transport().started.notified().await;
            let first = provider
                .recent_tracks_page(0, 1)
                .await
                .expect("new refresh");
            assert_eq!(first.tracks()[0].id().opaque(), "track:1:0:freshOne:-");
            provider.client().transport().release.notify_one();
            assert_eq!(task.await.expect("task"), Err(UserLibraryError::Replaced));
            let second = provider
                .recent_tracks_page(1, 1)
                .await
                .expect("same new snapshot");
            assert_eq!(second.tracks()[0].id().opaque(), "track:2:0:freshTwo:-");
            assert!(provider.has_authenticated_credential());
            assert_eq!(
                provider.client().transport().calls.load(Ordering::SeqCst),
                2
            );
        }
    }

    #[tokio::test]
    async fn recent_history_same_credential_relogin_still_replaces_inflight_request() {
        let provider = gated_recent_provider(recent_response(&["obsolete"]));
        let task_provider = Arc::clone(&provider);
        let task = tokio::spawn(async move { task_provider.recent_tracks_page(0, 1).await });
        provider.client().transport().started.notified().await;
        provider.sign_out();
        set_authenticated(&provider, "123456");
        provider.client().transport().release.notify_one();
        assert_eq!(task.await.expect("task"), Err(UserLibraryError::Replaced));
        let page = provider
            .recent_tracks_page(0, 1)
            .await
            .expect("new session");
        assert_eq!(page.tracks()[0].id().opaque(), "track:1:0:freshOne:-");
    }

    #[tokio::test]
    async fn recent_history_cancelled_load_does_not_block_a_new_refresh() {
        let provider = gated_recent_provider(recent_response(&["obsolete"]));
        let task_provider = Arc::clone(&provider);
        let task = tokio::spawn(async move { task_provider.recent_tracks_page(0, 1).await });
        provider.client().transport().started.notified().await;
        task.abort();
        assert!(task.await.expect_err("cancelled").is_cancelled());
        let page = provider.recent_tracks_page(0, 1).await.expect("new load");
        assert_eq!(page.tracks()[0].id().opaque(), "track:1:0:freshOne:-");
    }

    #[tokio::test]
    async fn recent_history_invalid_bounds_send_no_request() {
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([])));
        set_authenticated(&provider, "123456");
        for size in [0, 101, u32::MAX] {
            assert_eq!(
                provider.recent_tracks_page(0, size).await,
                Err(UserLibraryError::InvalidResponse)
            );
        }
        assert!(provider.client().transport().requests().is_empty());
    }

    #[tokio::test]
    async fn loads_public_catalog_playlist_without_account_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
            playlist_detail_page_json(&playlist_track_fixture(), 1, false),
        ])));

        let page = provider
            .playlist_tracks_page(qq_playlist_id("catalog:81001"), 0, 100)
            .await
            .expect("anonymous public playlist detail");

        assert_eq!(page.total(), 1);
        assert_eq!(page.tracks().len(), 1);
        assert!(!provider.has_authenticated_credential());
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0]
                .headers()
                .iter()
                .all(|(name, _)| name != "Cookie")
        );
    }

    #[tokio::test]
    async fn omitted_playlist_row_keeps_the_provider_cursor_moving() {
        let provider =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([json!({
                "code": 0,
                "music.srfDissInfo.DissInfo": {
                    "code": 0,
                    "data": {
                        "code": 0,
                        "songlist": [{
                            "id": 0,
                            "mid": "mustNotLeakMid",
                            "title": "must-not-leak-title",
                            "type": 0,
                            "singer": []
                        }],
                        "total_song_num": 302,
                        "hasmore": 1
                    }
                }
            })])));
        set_authenticated(&provider, "123456");

        let page = provider
            .playlist_tracks_page(qq_playlist_id("favorite:8001"), 300, 1)
            .await
            .expect("an unavailable row remains a consumed server position");

        assert_eq!(page.offset(), 300);
        assert_eq!(page.next_offset(), 301);
        assert_eq!(page.omitted_track_count(), 1);
        assert!(page.has_more());
        assert!(page.tracks().is_empty());
        assert!(!format!("{page:?}").contains("must-not-leak"));
    }

    #[tokio::test]
    async fn rejects_foreign_malformed_and_non_advancing_detail_pages() {
        let provider = QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([])));
        set_authenticated(&provider, "123456");
        let foreign = PlaylistId::new(ProviderId::new("local").expect("provider"), "favorite:8001")
            .expect("playlist ID");
        for id in [
            foreign,
            qq_playlist_id("favorite:0"),
            qq_playlist_id("favorite:not-a-number"),
            qq_playlist_id("catalog:0"),
            qq_playlist_id("catalog:not-a-number"),
            qq_playlist_id("owned:7001"),
            qq_playlist_id("owned:7001:201:extra"),
        ] {
            assert_eq!(
                provider.playlist_tracks_page(id, 0, 100).await,
                Err(UserLibraryError::InvalidResponse)
            );
        }
        assert_eq!(
            provider
                .playlist_tracks_page(qq_playlist_id("favorite:8001"), 0, 0)
                .await,
            Err(UserLibraryError::InvalidResponse)
        );
        assert!(provider.client().transport().requests().is_empty());

        let non_advancing =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([
                playlist_detail_page_json(&json!([]), 1, true),
            ])));
        set_authenticated(&non_advancing, "123456");
        assert_eq!(
            non_advancing
                .playlist_tracks_page(qq_playlist_id("favorite:8001"), 0, 100)
                .await,
            Err(UserLibraryError::InvalidResponse)
        );
        assert!(non_advancing.has_authenticated_credential());
    }

    #[tokio::test]
    async fn detail_failure_clears_only_explicit_rejection() {
        let rejected =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([json!({
                "code": 0,
                "music.srfDissInfo.DissInfo": {"code": 1000, "data": {"code": 0}}
            })])));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected
                .playlist_tracks_page(qq_playlist_id("favorite:8001"), 0, 100)
                .await,
            Err(UserLibraryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([json!({
                "code": 0,
                "music.srfDissInfo.DissInfo": {"code": 50_006, "data": {"code": 0}}
            })])));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream
                .playlist_tracks_page(qq_playlist_id("favorite:8001"), 0, 100)
                .await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());

        let public =
            QqMusicProvider::new(QqMusicClient::new(PlaylistDetailTransport::new([json!({
                "code": 0,
                "music.srfDissInfo.DissInfo": {"code": 1000, "data": {"code": 0}}
            })])));
        set_authenticated(&public, "123456");
        assert_eq!(
            public
                .playlist_tracks_page(qq_playlist_id("catalog:8001"), 0, 100)
                .await,
            Err(UserLibraryError::ServiceUnavailable)
        );
        assert!(public.has_authenticated_credential());
        assert_eq!(public.client().transport().requests().len(), 1);
    }

    #[tokio::test]
    async fn late_playlist_detail_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedPlaylistDetailTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.playlist_tracks_page(qq_playlist_id("favorite:8001"), 0, 100);
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(UserLibraryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn sets_liked_track_state_from_opaque_identity() {
        let mut signs = std::collections::BTreeSet::new();
        for (opaque, liked) in [
            ("track:41001:7:fixtureTrackMid1:fixtureFileMid1", true),
            ("track:41001:7:fixtureTrackMid1:fixtureFileMid1", false),
            ("track:41001:0:fixtureTrackMid1:fixtureFileMid1", true),
            ("track:41002:7:fixtureTrackMid1:fixtureFileMid1", true),
        ] {
            let provider =
                QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                    Ok(direct_like_status_http_response(&[(
                        "fixtureTrackMid1",
                        Value::Bool(!liked),
                    )])),
                    Ok(HttpResponse::new(
                        200,
                        encode_ag1_response(&json!({
                            "code": 0,
                            "playlist": {"code": 0, "data": {"retCode": 0}}
                        })),
                    )),
                    Ok(direct_like_status_http_response(&[(
                        "fixtureTrackMid1",
                        Value::Bool(liked),
                    )])),
                ])));
            set_authenticated(&provider, "123456");

            provider
                .set_track_liked(qq_track_id(opaque), liked)
                .await
                .expect("confirmed desired like state");

            let requests = provider.client().transport().requests();
            assert_eq!(requests.len(), 3);
            assert_eq!(requests[0].url(), "https://u.y.qq.com/cgi-bin/musicu.fcg");
            assert_eq!(requests[1].url(), "https://u6.y.qq.com/cgi-bin/musics.fcg");
            assert_eq!(requests[2].url(), "https://u.y.qq.com/cgi-bin/musicu.fcg");
            let query = requests[1]
                .query_pairs()
                .iter()
                .cloned()
                .collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(query.get("encoding").map(String::as_str), Some("ag-1"));
            let sign = query.get("sign").expect("signed request").clone();
            assert!(sign.starts_with("zzc"));
            assert!(signs.insert(sign));
        }
    }

    #[tokio::test]
    async fn sets_album_favorite_state_from_numeric_opaque_identity() {
        for (favorite, method) in [(true, "FavAlbum"), (false, "CancelFavAlbum")] {
            let provider =
                QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
                    "code": 0,
                    "req_0": {
                        "code": 0,
                        "data": {"result": 0, "v_failedAlbumId": []}
                    }
                }))));
            set_authenticated(&provider, "123456");

            provider
                .set_album_favorite(qq_album_id("album:43001:fixtureAlbumMid"), favorite)
                .await
                .expect("confirmed desired Album favorite state");

            let requests = provider.client().transport().requests();
            assert_eq!(requests.len(), 1);
            let body: Value =
                serde_json::from_slice(requests[0].body_bytes().expect("mutation body"))
                    .expect("mutation JSON");
            assert_eq!(body["req_0"]["method"], method);
            assert_eq!(body["req_0"]["param"], json!({"v_albumId": [43_001]}));
        }
    }

    #[tokio::test]
    async fn album_favorite_rejects_unsupported_identity_and_clears_only_rejected_credential() {
        let invalid = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 0, "data": {"result": 0, "v_failedAlbumId": []}}
        }))));
        set_authenticated(&invalid, "123456");
        for album_id in [
            qq_album_id("album:-:fixtureAlbumMid"),
            qq_album_id("album:0:fixtureAlbumMid"),
            qq_album_id("album:43001:unsafe-mid"),
            qq_album_id("album:43001:fixtureAlbumMid:extra"),
            AlbumId::new(
                ProviderId::new("local").expect("provider"),
                "album:43001:fixtureAlbumMid",
            )
            .expect("structural Album ID"),
        ] {
            assert_eq!(
                invalid.set_album_favorite(album_id, true).await,
                Err(LibraryMutationError::InvalidRequest)
            );
        }
        assert!(invalid.client().transport().requests().is_empty());
        assert!(invalid.has_authenticated_credential());

        let rejected = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected
                .set_album_favorite(qq_album_id("album:43001:fixtureAlbumMid"), true)
                .await,
            Err(LibraryMutationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());
    }

    #[tokio::test]
    async fn sets_owned_playlist_track_membership_from_opaque_identities() {
        for (present, method) in [(true, "AddSonglist"), (false, "DelSonglist")] {
            let provider =
                QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
                    "code": 0,
                    "req_0": {"code": 0, "data": {"retCode": 0}}
                }))));
            set_authenticated(&provider, "123456");

            provider
                .set_playlist_track_membership(
                    qq_playlist_id("owned:7002:902"),
                    qq_track_id("track:41001:7:fixtureTrackMid1:fixtureFileMid1"),
                    present,
                )
                .await
                .expect("confirmed desired playlist membership");

            let requests = provider.client().transport().requests();
            assert_eq!(requests.len(), 1);
            let body: Value =
                serde_json::from_slice(requests[0].body_bytes().expect("mutation body"))
                    .expect("mutation JSON");
            assert_eq!(body["req_0"]["method"], method);
            assert_eq!(body["req_0"]["param"]["dirId"], 902);
            assert_eq!(
                body["req_0"]["param"]["v_songInfo"],
                json!([{"songId": 41001, "songType": 7}])
            );
        }
    }

    #[tokio::test]
    async fn playlist_track_mutation_rejects_non_owned_targets_before_transport() {
        let provider = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 0, "data": {"retCode": 0}}
        }))));
        set_authenticated(&provider, "123456");
        let track = || qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1");

        for playlist_id in [
            qq_playlist_id("favorite:8001"),
            qq_playlist_id("catalog:81001"),
            qq_playlist_id("owned:7002:0"),
            qq_playlist_id("owned:7002:902:extra"),
            PlaylistId::new(
                ProviderId::new("local").expect("provider"),
                "owned:7002:902",
            )
            .expect("structural playlist ID"),
        ] {
            assert_eq!(
                provider
                    .set_playlist_track_membership(playlist_id, track(), true)
                    .await,
                Err(LibraryMutationError::InvalidRequest)
            );
        }
        assert!(provider.client().transport().requests().is_empty());
    }

    #[tokio::test]
    async fn creates_provider_neutral_owned_playlist_from_confirmed_result() {
        let provider = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "retCode": 0,
                    "result": {
                        "tid": 7002,
                        "dirId": 902,
                        "dirName": "Server playlist"
                    }
                }
            }
        }))));
        set_authenticated(&provider, "123456");

        let created = provider
            .create_playlist("Requested playlist".into())
            .await
            .expect("confirmed playlist creation");

        assert_eq!(created.id().opaque(), "owned:7002:902");
        assert_eq!(created.title(), "Server playlist");
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        let body: Value = serde_json::from_slice(
            requests[0]
                .body_bytes()
                .expect("create-playlist request body"),
        )
        .expect("create-playlist request JSON");
        assert_eq!(body["req_0"]["method"], "AddPlaylist");
        assert_eq!(
            body["req_0"]["param"],
            json!({"dirName": "Requested playlist"})
        );
    }

    #[tokio::test]
    async fn create_playlist_rejects_invalid_name_and_clears_only_rejected_credential() {
        let invalid = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 0}
        }))));
        set_authenticated(&invalid, "123456");
        assert_eq!(
            invalid.create_playlist("   ".into()).await,
            Err(LibraryMutationError::InvalidRequest)
        );
        assert!(invalid.client().transport().requests().is_empty());
        assert!(invalid.has_authenticated_credential());

        let rejected = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.create_playlist("Requested playlist".into()).await,
            Err(LibraryMutationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());
    }

    #[tokio::test]
    async fn deletes_only_confirmed_owned_playlist_target() {
        let provider = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {
                    "retCode": 0,
                    "result": {"tid": 7002, "dirId": 902}
                }
            }
        }))));
        set_authenticated(&provider, "123456");

        provider
            .delete_playlist(qq_playlist_id("owned:7002:902"))
            .await
            .expect("confirmed playlist deletion");

        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        let body: Value = serde_json::from_slice(
            requests[0]
                .body_bytes()
                .expect("delete-playlist request body"),
        )
        .expect("delete-playlist request JSON");
        assert_eq!(body["req_0"]["method"], "DelPlaylist");
        assert_eq!(body["req_0"]["param"], json!({"dirId": 902}));
    }

    #[tokio::test]
    async fn delete_playlist_rejects_non_owned_targets_before_transport() {
        for playlist_id in [
            PlaylistId::new(
                ProviderId::new("local").expect("provider"),
                "owned:7002:902",
            )
            .expect("structural playlist ID"),
            qq_playlist_id("catalog:7002"),
            qq_playlist_id("favorite:7002"),
            qq_playlist_id("liked:7002:201"),
            qq_playlist_id("owned:7002:0"),
            qq_playlist_id("owned:0:902"),
            qq_playlist_id("owned:not-a-number:902"),
            qq_playlist_id("owned:7002:902:extra"),
        ] {
            let provider = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(
                &json!({"code": 0}),
            )));
            set_authenticated(&provider, "123456");
            assert_eq!(
                provider.delete_playlist(playlist_id).await,
                Err(LibraryMutationError::InvalidRequest)
            );
            assert!(provider.client().transport().requests().is_empty());
            assert!(provider.has_authenticated_credential());
        }
    }

    #[tokio::test]
    async fn delete_playlist_clears_only_explicitly_rejected_credential() {
        let rejected = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 104_401}
        }))));
        set_authenticated(&rejected, "123456");

        assert_eq!(
            rejected
                .delete_playlist(qq_playlist_id("owned:7002:902"))
                .await,
            Err(LibraryMutationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let unknown = QqMusicProvider::new(QqMusicClient::new(TrackLikeTransport::new(&json!({
            "code": 0,
            "req_0": {
                "code": 0,
                "data": {"retCode": 0, "result": {"dirId": 0}}
            }
        }))));
        set_authenticated(&unknown, "123456");
        assert_eq!(
            unknown
                .delete_playlist(qq_playlist_id("owned:7002:902"))
                .await,
            Err(LibraryMutationError::InvalidResponseOutcomeUnknown)
        );
        assert!(unknown.has_authenticated_credential());
    }

    #[tokio::test]
    async fn like_mutation_rejects_invalid_identity_and_clears_only_rejected_credential() {
        let invalid =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![])));
        set_authenticated(&invalid, "123456");
        assert_eq!(
            invalid
                .set_track_liked(
                    TrackId::new(
                        ProviderId::new("local").expect("provider"),
                        "track:41001:0:fixtureTrackMid1:fixtureFileMid1",
                    )
                    .expect("structural track ID"),
                    true,
                )
                .await,
            Err(LibraryMutationError::InvalidRequest)
        );
        assert!(invalid.client().transport().requests().is_empty());

        let rejected =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "fixtureTrackMid1",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 104_401}
                    })),
                )),
            ])));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected
                .set_track_liked(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                    true,
                )
                .await,
            Err(LibraryMutationError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let service =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "fixtureTrackMid1",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 50006}
                    })),
                )),
                Ok(direct_like_status_http_response(&[(
                    "fixtureTrackMid1",
                    Value::Bool(false),
                )])),
            ])));
        set_authenticated(&service, "123456");
        assert_eq!(
            service
                .set_track_liked(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                    true,
                )
                .await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert!(service.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_like_mutation_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedTrackLikeTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.set_track_liked(
            qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
            true,
        );
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LibraryMutationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_album_favorite_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedTrackLikeTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.set_album_favorite(qq_album_id("album:43001:fixtureAlbumMid"), true);
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LibraryMutationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_playlist_track_mutation_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedTrackLikeTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.set_playlist_track_membership(
            qq_playlist_id("owned:7002:902"),
            qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
            true,
        );
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LibraryMutationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_create_playlist_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedTrackLikeTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.create_playlist("Requested playlist".into());
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LibraryMutationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_delete_playlist_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedTrackLikeTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.delete_playlist(qq_playlist_id("owned:7002:902"));
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LibraryMutationError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn resolves_opaque_track_to_provider_independent_standard_media() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-source"),
        ])));
        set_authenticated(&provider, "123456");
        let track_id = qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1");

        let source = provider
            .media_source_resolver()
            .resolve_media(track_id.clone(), AudioQuality::Standard)
            .await
            .expect("standard media");
        assert_eq!(source.track_id(), &track_id);
        assert_eq!(source.format(), AudioFormat::Mp3);
        assert_eq!(source.quality(), AudioQuality::Standard);
        assert_eq!(source.valid_for_seconds(), 7_200);
        assert_eq!(
            source.uri(),
            "https://aqqmusic.tc.qq.com/M500fixtureFileMid1.mp3?vkey=private-source"
        );
        assert!(!format!("{source:?}").contains("private-source"));

        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 2);
        let vkey: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("vkey request body"))
                .expect("vkey request JSON");
        assert_eq!(vkey["req_0"]["param"]["songtype"], json!([0]));
        assert_eq!(
            vkey["req_0"]["param"]["songmid"],
            json!(["fixtureTrackMid1"])
        );
        assert_eq!(
            vkey["req_0"]["param"]["filename"],
            json!(["M500fixtureFileMid1.mp3"])
        );
    }

    #[tokio::test]
    async fn ten_media_resolves_share_one_server_ttl_cdn_dispatch() {
        let provider = QqMusicProvider::new(QqMusicClient::new(CachedDispatchMediaTransport {
            dispatch_calls: AtomicUsize::new(0),
            vkey_calls: AtomicUsize::new(0),
            dispatch_started: Notify::new(),
            release_dispatch: Notify::new(),
        }));
        provider.client().transport().release_dispatch.notify_one();

        for index in 0..10 {
            provider
                .media_source_resolver()
                .resolve_media(
                    qq_track_id(&format!(
                        "track:{}:0:fixtureTrackMid1:fixtureFileMid1",
                        41001 + index
                    )),
                    AudioQuality::Standard,
                )
                .await
                .expect("cached-dispatch media source");
        }

        assert_eq!(
            provider
                .client()
                .transport()
                .dispatch_calls
                .load(Ordering::SeqCst),
            1
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .vkey_calls
                .load(Ordering::SeqCst),
            10
        );
    }

    #[test]
    fn identical_relogin_invalidates_every_authenticated_read_snapshot() {
        let provider = QqMusicProvider::new(QqMusicClient::new(OwnedPlaylistsTransport::new(0)));
        set_authenticated(&provider, "123456");
        let old = provider.authenticated_credential().unwrap();
        set_authenticated(&provider, "123456");
        assert_eq!(
            provider.finish_account_await(&old, false),
            Err(AccountSummaryError::Replaced)
        );
        assert_eq!(
            provider.finish_library_await(&old, true),
            Err(UserLibraryError::Replaced)
        );
        assert_eq!(
            provider.finish_media_await(&old, false),
            Err(MediaResolutionError::Replaced)
        );
        assert_eq!(
            provider.finish_lyrics_await(Some(&old), false),
            Err(LyricsError::Replaced)
        );
        assert_eq!(
            provider.finish_daily_await(&old, false),
            Err(DailyRecommendationError::Replaced)
        );
        assert_eq!(
            provider.finish_radar_await(&old, false),
            Err(RadarRecommendationError::Replaced)
        );
        assert_eq!(
            provider.finish_personalized_tracks_await(&old, false),
            Err(PersonalizedTracksError::Replaced)
        );
        assert_eq!(
            provider.finish_personalized_playlists_await(&old, false),
            Err(PersonalizedPlaylistsError::Replaced)
        );
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn source_cache_is_invalidated_by_logout_and_same_credential_relogin() {
        let provider = QqMusicProvider::new(QqMusicClient::new(CachedDispatchMediaTransport {
            dispatch_calls: AtomicUsize::new(0),
            vkey_calls: AtomicUsize::new(0),
            dispatch_started: Notify::new(),
            release_dispatch: Notify::new(),
        }));
        provider.client().transport().release_dispatch.notify_one();
        let track = || qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1");
        let resolver = provider.media_source_resolver();
        for _ in 0..10 {
            resolver
                .resolve_media(track(), AudioQuality::Standard)
                .await
                .unwrap();
        }
        assert_eq!(
            provider
                .client()
                .transport()
                .vkey_calls
                .load(Ordering::SeqCst),
            1
        );
        provider.sign_out();
        resolver
            .resolve_media(track(), AudioQuality::Standard)
            .await
            .unwrap();
        assert_eq!(
            provider
                .client()
                .transport()
                .vkey_calls
                .load(Ordering::SeqCst),
            2
        );
        set_authenticated(&provider, "123456");
        resolver
            .resolve_media(track(), AudioQuality::Standard)
            .await
            .unwrap();
        set_authenticated(&provider, "123456");
        resolver
            .resolve_media(track(), AudioQuality::Standard)
            .await
            .unwrap();
        assert_eq!(
            provider
                .client()
                .transport()
                .vkey_calls
                .load(Ordering::SeqCst),
            4
        );
    }

    #[tokio::test]
    async fn media_same_credential_relogin_replaces_inflight_resolution() {
        let provider = QqMusicProvider::new(QqMusicClient::new(CachedDispatchMediaTransport {
            dispatch_calls: AtomicUsize::new(0),
            vkey_calls: AtomicUsize::new(0),
            dispatch_started: Notify::new(),
            release_dispatch: Notify::new(),
        }));
        set_authenticated(&provider, "123456");
        let resolver = provider.media_source_resolver();
        let request = resolver.resolve_media(
            qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
            AudioQuality::Standard,
        );
        let replacement = async {
            provider
                .client()
                .transport()
                .dispatch_started
                .notified()
                .await;
            set_authenticated(&provider, "123456");
            provider.client().transport().release_dispatch.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);
        assert_eq!(result, Err(MediaResolutionError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn concurrent_same_track_resolves_single_flight_dispatch_and_source() {
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            CachedDispatchMediaTransport {
                dispatch_calls: AtomicUsize::new(0),
                vkey_calls: AtomicUsize::new(0),
                dispatch_started: Notify::new(),
                release_dispatch: Notify::new(),
            },
        )));
        let mut reads = tokio::task::JoinSet::new();
        for _ in 0..10 {
            let provider = Arc::clone(&provider);
            reads.spawn(async move {
                provider
                    .media_source_resolver()
                    .resolve_media(
                        qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                        AudioQuality::Standard,
                    )
                    .await
            });
        }
        provider
            .client()
            .transport()
            .dispatch_started
            .notified()
            .await;
        provider.client().transport().release_dispatch.notify_one();
        while let Some(result) = reads.join_next().await {
            result.unwrap().expect("single-flight source");
        }
        assert_eq!(
            provider
                .client()
                .transport()
                .dispatch_calls
                .load(Ordering::SeqCst),
            1
        );
        assert_eq!(
            provider
                .client()
                .transport()
                .vkey_calls
                .load(Ordering::SeqCst),
            1
        );
    }

    #[tokio::test(start_paused = true)]
    async fn cdn_dispatch_refreshes_at_the_earliest_server_ttl() {
        let provider = QqMusicProvider::new(QqMusicClient::new(CachedDispatchMediaTransport {
            dispatch_calls: AtomicUsize::new(0),
            vkey_calls: AtomicUsize::new(0),
            dispatch_started: Notify::new(),
            release_dispatch: Notify::new(),
        }));
        provider.client().transport().release_dispatch.notify_one();
        provider
            .cached_cdn_dispatch()
            .await
            .expect("initial media source");
        tokio::time::advance(std::time::Duration::from_secs(1_799)).await;
        provider
            .cached_cdn_dispatch()
            .await
            .expect("source before refresh time");
        assert_eq!(
            provider
                .client()
                .transport()
                .dispatch_calls
                .load(Ordering::SeqCst),
            1
        );

        tokio::time::advance(std::time::Duration::from_secs(1)).await;
        provider
            .cached_cdn_dispatch()
            .await
            .expect("source after refresh time");
        assert_eq!(
            provider
                .client()
                .transport()
                .dispatch_calls
                .load(Ordering::SeqCst),
            2
        );
    }

    #[tokio::test]
    async fn failed_cdn_dispatch_is_not_cached() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            json!({"code": 0, "req_0": {"code": 50_006}}),
            media_dispatch_json(),
            media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-source"),
        ])));
        let track = || qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1");

        assert_eq!(
            provider
                .media_source_resolver()
                .resolve_media(track(), AudioQuality::Standard)
                .await,
            Err(MediaResolutionError::ServiceUnavailable)
        );
        provider
            .media_source_resolver()
            .resolve_media(track(), AudioQuality::Standard)
            .await
            .expect("retry uses a new dispatch request");
        assert_eq!(provider.client().transport().requests().len(), 3);
    }

    #[tokio::test]
    async fn authenticated_media_uses_desktop_compatibility_route_only_after_104003() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(104_003, ""),
            media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-compatible-source"),
        ])));
        set_authenticated(&provider, "123456");

        let source = provider
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::Standard,
            )
            .await
            .expect("desktop-compatible authenticated source");

        assert_eq!(source.quality(), AudioQuality::Standard);
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 3);
        let primary: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("primary request body"))
                .expect("primary request JSON");
        let compatible: Value = serde_json::from_slice(
            requests[2]
                .body_bytes()
                .expect("compatibility request body"),
        )
        .expect("compatibility request JSON");
        assert_eq!(primary["req_0"]["method"], json!("UrlGetVkey"));
        assert_eq!(compatible["req_0"]["method"], json!("CgiGetVkey"));
        assert_eq!(compatible["comm"]["ct"], json!(19));
        assert_eq!(compatible["comm"]["cv"], json!(0));
        assert_eq!(compatible["req_0"]["param"]["loginflag"], json!(1));
        assert_eq!(compatible["req_0"]["param"]["platform"], json!("20"));
        assert!(
            requests[2]
                .headers()
                .iter()
                .any(|(name, _)| name == "Cookie")
        );
        assert!(!format!("{:?}", requests[2]).contains("private-key"));
    }

    #[tokio::test]
    async fn authenticated_media_stops_when_compatibility_route_has_service_failure() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(104_003, ""),
            json!({"code": 0, "req_0": {"code": 50_006}}),
        ])));
        set_authenticated(&provider, "123456");

        assert_eq!(
            provider
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                    AudioQuality::Standard,
                )
                .await,
            Err(MediaResolutionError::ServiceUnavailable)
        );
        assert_eq!(provider.client().transport().requests().len(), 3);
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn signed_out_media_uses_anonymous_standard_quality_without_cookie() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=public-source"),
        ])));
        let track_id = qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1");

        let source = provider
            .media_source_resolver()
            .resolve_media(track_id, AudioQuality::High)
            .await
            .expect("anonymous standard source");

        assert_eq!(source.quality(), AudioQuality::Standard);
        assert!(!provider.has_authenticated_credential());
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 2);
        assert!(
            !requests[1]
                .headers()
                .iter()
                .any(|(name, _)| name == "Cookie")
        );
        let body: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("vkey request body"))
                .expect("vkey request JSON");
        assert_eq!(body["comm"]["uid"], json!("0"));
        assert!(body["comm"].get("authst").is_none());
        assert_eq!(
            body["req_0"]["param"]["filename"],
            json!(["M500fixtureFileMid1.mp3"])
        );
    }

    #[tokio::test]
    async fn signed_out_media_falls_back_to_low_m4a_only_after_mp3_is_unavailable() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(104_003, ""),
            low_m4a_vkey_json(0, "C200fixtureFileMid1.m4a?vkey=public-low-source"),
        ])));

        let source = provider
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::Standard,
            )
            .await
            .expect("anonymous low M4A fallback");

        assert_eq!(source.format(), AudioFormat::M4a);
        assert_eq!(source.quality(), AudioQuality::Low);
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 3);
        assert!(
            requests[1..]
                .iter()
                .all(|request| { !request.headers().iter().any(|(name, _)| name == "Cookie") })
        );
        let fallback: Value =
            serde_json::from_slice(requests[2].body_bytes().expect("fallback request body"))
                .expect("fallback request JSON");
        assert_eq!(
            fallback["req_0"]["param"]["filename"],
            json!(["C200fixtureFileMid1.m4a"])
        );
    }

    #[tokio::test]
    async fn signed_out_unavailable_media_invites_authentication_without_claiming_why() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(104_003, ""),
            low_m4a_vkey_json(104_003, ""),
        ])));

        assert_eq!(
            provider
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                    AudioQuality::Standard,
                )
                .await,
            Err(MediaResolutionError::AuthenticationRequired)
        );
        assert!(!provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn high_quality_reports_actual_source_and_falls_back_only_when_unavailable() {
        let high = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            high_media_vkey_json(0, "M800fixtureFileMid1.mp3?vkey=private-high-source"),
        ])));
        set_authenticated(&high, "123456");
        let high_source = high
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::High,
            )
            .await
            .expect("high media");
        assert_eq!(high_source.quality(), AudioQuality::High);

        let fallback = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            high_media_vkey_json(101_404, ""),
            media_vkey_json(0, "M500fixtureFileMid1.mp3?vkey=private-standard-source"),
        ])));
        set_authenticated(&fallback, "123456");
        let fallback_source = fallback
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::High,
            )
            .await
            .expect("standard fallback");
        assert_eq!(fallback_source.quality(), AudioQuality::Standard);
        let requests = fallback.client().transport().requests();
        assert_eq!(requests.len(), 3);
        let high_request: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("high request body"))
                .expect("high request JSON");
        let standard_request: Value =
            serde_json::from_slice(requests[2].body_bytes().expect("standard request body"))
                .expect("standard request JSON");
        assert_eq!(
            high_request["req_0"]["param"]["filename"],
            json!(["M800fixtureFileMid1.mp3"])
        );
        assert_eq!(
            standard_request["req_0"]["param"]["filename"],
            json!(["M500fixtureFileMid1.mp3"])
        );

        let low_fallback = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            high_media_vkey_json(101_404, ""),
            media_vkey_json(101_404, ""),
            low_m4a_vkey_json(0, "C200fixtureFileMid1.m4a?vkey=private-low-source"),
        ])));
        set_authenticated(&low_fallback, "123456");
        let low_source = low_fallback
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::High,
            )
            .await
            .expect("low M4A fallback");
        assert_eq!(low_source.format(), AudioFormat::M4a);
        assert_eq!(low_source.quality(), AudioQuality::Low);
        let requests = low_fallback.client().transport().requests();
        assert_eq!(requests.len(), 4);
        let low_request: Value =
            serde_json::from_slice(requests[3].body_bytes().expect("low request body"))
                .expect("low request JSON");
        assert_eq!(
            low_request["req_0"]["param"]["filename"],
            json!(["C200fixtureFileMid1.m4a"])
        );

        let service_failure = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            json!({"code": 0, "req_0": {"code": 50_006}}),
        ])));
        set_authenticated(&service_failure, "123456");
        assert_eq!(
            service_failure
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                    AudioQuality::High,
                )
                .await,
            Err(MediaResolutionError::ServiceUnavailable)
        );
        assert_eq!(service_failure.client().transport().requests().len(), 2);
    }

    #[tokio::test]
    async fn lossless_quality_reports_flac_and_falls_back_in_quality_order() {
        let lossless = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            lossless_vkey_json(0, "F000fixtureFileMid1.flac?vkey=private-lossless-source"),
        ])));
        set_authenticated(&lossless, "123456");
        let source = lossless
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::Lossless,
            )
            .await
            .expect("lossless media");
        assert_eq!(source.format(), AudioFormat::Flac);
        assert_eq!(source.quality(), AudioQuality::Lossless);

        let fallback = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            lossless_vkey_json(101_404, ""),
            high_media_vkey_json(0, "M800fixtureFileMid1.mp3?vkey=private-high-source"),
        ])));
        set_authenticated(&fallback, "123456");
        let source = fallback
            .media_source_resolver()
            .resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::Lossless,
            )
            .await
            .expect("high fallback");
        assert_eq!(source.format(), AudioFormat::Mp3);
        assert_eq!(source.quality(), AudioQuality::High);
        let requests = fallback.client().transport().requests();
        assert_eq!(requests.len(), 3);
        let lossless_request: Value =
            serde_json::from_slice(requests[1].body_bytes().expect("lossless request body"))
                .expect("lossless request JSON");
        let high_request: Value =
            serde_json::from_slice(requests[2].body_bytes().expect("high request body"))
                .expect("high request JSON");
        assert_eq!(
            lossless_request["req_0"]["param"]["filename"],
            json!(["F000fixtureFileMid1.flac"])
        );
        assert_eq!(
            high_request["req_0"]["param"]["filename"],
            json!(["M800fixtureFileMid1.mp3"])
        );
    }

    #[tokio::test]
    async fn rejects_foreign_and_malformed_media_identity_before_transport() {
        let provider = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([])));
        set_authenticated(&provider, "123456");
        let foreign = TrackId::new(
            ProviderId::new("local").expect("provider"),
            "track:41001:0:fixtureTrackMid1:fixtureFileMid1",
        )
        .expect("track ID");
        let invalid = [
            foreign,
            qq_track_id("track:0:0:fixtureTrackMid1:fixtureFileMid1"),
            qq_track_id("track:41001:not-a-type:fixtureTrackMid1:fixtureFileMid1"),
            qq_track_id("track:41001:0:unsafe-mid:fixtureFileMid1"),
            qq_track_id("track:41001:0:fixtureTrackMid1:unsafe-file-mid"),
            qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1:extra"),
            qq_track_id("wrong:41001:0:fixtureTrackMid1:fixtureFileMid1"),
        ];
        for track_id in invalid {
            assert_eq!(
                provider
                    .media_source_resolver()
                    .resolve_media(track_id, AudioQuality::Standard)
                    .await,
                Err(MediaResolutionError::InvalidResponse)
            );
        }
        assert!(provider.client().transport().requests().is_empty());

        let fallback_id = qq_track_id("track:41001:0:fixtureTrackMid1:-");
        let fallback = super::parse_media_track(&fallback_id)
            .expect("missing file-media MID keeps the documented fallback");
        assert_eq!(fallback.song_mid, "fixtureTrackMid1");
        assert_eq!(fallback.file_media_mid, None);

        let recent_mid_only = qq_track_id("track:-:-:recentTrackMid:-");
        let playable = super::parse_media_track(&recent_mid_only)
            .expect("recent history can resolve media from song MID alone");
        assert_eq!(playable.song_mid, "recentTrackMid");
        assert_eq!(playable.file_media_mid, None);
        assert_eq!(
            super::parse_lyrics_track(&recent_mid_only),
            Err(LyricsError::InvalidResponse)
        );
    }

    #[tokio::test]
    async fn media_failure_clears_only_explicit_rejection() {
        let unavailable = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            media_vkey_json(101_404, ""),
            low_m4a_vkey_json(101_404, ""),
        ])));
        set_authenticated(&unavailable, "123456");
        assert_eq!(
            unavailable
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1",),
                    AudioQuality::Standard
                )
                .await,
            Err(MediaResolutionError::Unavailable)
        );
        assert!(unavailable.has_authenticated_credential());

        let rejected = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            json!({"code": 0, "req_0": {"code": 1000}}),
        ])));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1",),
                    AudioQuality::Standard
                )
                .await,
            Err(MediaResolutionError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(MediaTransport::new([
            media_dispatch_json(),
            json!({"code": 0, "req_0": {"code": 50_006}}),
        ])));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream
                .media_source_resolver()
                .resolve_media(
                    qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1",),
                    AudioQuality::Standard
                )
                .await,
            Err(MediaResolutionError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());
    }

    #[tokio::test]
    async fn quality_fallback_rechecks_account_after_every_network_await() {
        for gate_call in [1, 2, 3] {
            let request_started = Arc::new(Notify::new());
            let release_request = Arc::new(Notify::new());
            let calls = Arc::new(AtomicUsize::new(0));
            let provider = QqMusicProvider::new(QqMusicClient::new(GatedMediaTransport {
                gate_call,
                calls: Arc::clone(&calls),
                request_started: Arc::clone(&request_started),
                release_request: Arc::clone(&release_request),
            }));
            set_authenticated(&provider, "123456");

            let resolver = provider.media_source_resolver();
            let request = resolver.resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::High,
            );
            let replacement = async {
                request_started.notified().await;
                set_authenticated(&provider, "654321");
                release_request.notify_one();
            };
            let (result, ()) = tokio::join!(request, replacement);

            assert_eq!(result, Err(MediaResolutionError::Replaced));
            assert_eq!(calls.load(Ordering::SeqCst), gate_call);
            assert!(provider.has_authenticated_credential());
        }
    }

    #[tokio::test]
    async fn compatibility_route_rechecks_account_after_every_network_await() {
        for gate_call in [1, 2, 3] {
            let request_started = Arc::new(Notify::new());
            let release_request = Arc::new(Notify::new());
            let calls = Arc::new(AtomicUsize::new(0));
            let provider =
                QqMusicProvider::new(QqMusicClient::new(GatedCompatibilityMediaTransport {
                    gate_call,
                    calls: Arc::clone(&calls),
                    request_started: Arc::clone(&request_started),
                    release_request: Arc::clone(&release_request),
                }));
            set_authenticated(&provider, "123456");

            let resolver = provider.media_source_resolver();
            let request = resolver.resolve_media(
                qq_track_id("track:41001:0:fixtureTrackMid1:fixtureFileMid1"),
                AudioQuality::Standard,
            );
            let replacement = async {
                request_started.notified().await;
                set_authenticated(&provider, "654321");
                release_request.notify_one();
            };
            let (result, ()) = tokio::join!(request, replacement);

            assert_eq!(result, Err(MediaResolutionError::Replaced));
            assert_eq!(calls.load(Ordering::SeqCst), gate_call);
            assert!(provider.has_authenticated_credential());
        }
    }

    #[tokio::test]
    async fn maps_cloud_qrc_to_provider_neutral_synchronized_lyrics() {
        let provider = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(
            &lyrics_success_json(),
        )));
        set_authenticated(&provider, "123456");
        let track_id = qq_track_id("track:41001:7:fixtureMID01:fixtureFileMID01");

        let lyrics = provider
            .lyrics(track_id.clone())
            .await
            .expect("synchronized lyrics");

        assert_eq!(lyrics.track_id(), &track_id);
        assert!(lyrics.has_word_timing());
        assert_eq!(lyrics.lines().len(), 2);
        let first = &lyrics.lines()[0];
        assert_eq!(first.text(), "Synthetic");
        assert_eq!(first.start_ms(), 1_000);
        assert_eq!(first.duration_ms(), 800);
        assert_eq!(first.translation(), Some("Translated fixture"));
        assert_eq!(first.romanization(), Some("Romanized fixture"));
        assert_eq!(first.segments().len(), 2);
        assert_eq!(first.segments()[0].text(), "Syn");
        assert_eq!(first.segments()[0].start_ms(), 1_000);
        assert_eq!(first.segments()[1].start_ms(), 1_400);
        assert_eq!(lyrics.lines()[1].translation(), None);
        assert_eq!(lyrics.lines()[1].romanization(), None);
        assert!(!format!("{lyrics:?}").contains("Synthetic"));

        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        let body: Value =
            serde_json::from_slice(requests[0].body_bytes().expect("lyric request body"))
                .expect("lyric request JSON");
        assert_eq!(body["req_0"]["param"]["songMid"], "fixtureMID01");
        assert_eq!(body["req_0"]["param"]["type"], 7);
    }

    #[tokio::test]
    async fn maps_line_timed_qq_lyrics_without_fabricating_word_segments() {
        let provider = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(
            &line_timed_lyrics_success_json(),
        )));
        let track_id = qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01");

        let lyrics = provider
            .lyrics(track_id.clone())
            .await
            .expect("line-timed synchronized lyrics");

        assert_eq!(lyrics.track_id(), &track_id);
        assert_eq!(lyrics.lines().len(), 2);
        assert_eq!(lyrics.lines()[0].text(), "Translated fixture");
        assert_eq!(lyrics.lines()[0].start_ms(), 1_000);
        assert_eq!(lyrics.lines()[0].duration_ms(), 0);
        assert!(lyrics.lines()[0].segments().is_empty());
        assert!(!lyrics.has_word_timing());
    }

    #[test]
    fn qq_auxiliary_normalization_is_track_scoped_and_placeholder_exact() {
        let translation = super::normalize_qq_auxiliary(
            [
                (1_000, "//"),
                (2_000, " // "),
                (3_000, "/"),
                (4_000, "///"),
                (5_000, "I // you"),
                (6_000, "  Translation fixture  "),
                (7_000, "   "),
            ],
            super::QqAuxiliaryTrack::Translation,
        );
        assert_eq!(translation.raw_line_count, 7);
        assert_eq!(translation.placeholder_omitted, 2);
        assert_eq!(
            translation.lines,
            vec![
                (3_000, "/".to_owned()),
                (4_000, "///".to_owned()),
                (5_000, "I // you".to_owned()),
                (6_000, "Translation fixture".to_owned()),
            ]
        );

        let romanization = super::normalize_qq_auxiliary(
            [(1_000, "//"), (2_000, "Roma fixture")],
            super::QqAuxiliaryTrack::Romanization,
        );
        assert_eq!(romanization.placeholder_omitted, 0);
        assert_eq!(romanization.lines[0].1, "//");
        assert_eq!(romanization.lines[1].1, "Roma fixture");

        let rows = translation
            .lines
            .iter()
            .map(|(start_ms, text)| provider_api::AuxiliaryLyricLine::new(*start_ms, text))
            .collect::<Vec<_>>();
        let alignment =
            provider_api::align_auxiliary_lyric_track(&[2_990, 4_000, 5_000, 6_000], &rows, 10);
        assert_eq!(alignment.auxiliary_index_for_original(0), Some(0));
        assert_eq!(alignment.auxiliary_index_for_original(1), Some(1));
        assert_eq!(alignment.stats().near_matches, 1);
        assert_eq!(alignment.stats().exact_matches, 3);
    }

    #[tokio::test]
    async fn signed_out_lyrics_use_anonymous_request_and_reject_malformed_identity() {
        let provider = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(
            &lyrics_success_json(),
        )));
        let lyrics = provider
            .lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"))
            .await
            .expect("anonymous lyrics");
        assert_eq!(lyrics.lines().len(), 2);
        let requests = provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0]
                .headers()
                .iter()
                .all(|(name, _)| name != "Cookie")
        );
        let foreign = TrackId::new(
            ProviderId::new("local").expect("provider"),
            "track:41001:0:fixtureMID01:fixtureFileMID01",
        )
        .expect("track ID");
        let invalid = [
            foreign,
            qq_track_id("track:0:0:fixtureMID01:fixtureFileMID01"),
            qq_track_id("track:41001:not-a-type:fixtureMID01:fixtureFileMID01"),
            qq_track_id("track:41001:0:unsafe-mid:fixtureFileMID01"),
            qq_track_id("track:41001:0:fixtureMID01:unsafe-file-mid"),
            qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01:extra"),
            qq_track_id("wrong:41001:0:fixtureMID01:fixtureFileMID01"),
        ];
        for track_id in invalid {
            assert_eq!(
                provider.lyrics(track_id).await,
                Err(LyricsError::InvalidResponse)
            );
        }
        assert_eq!(provider.client().transport().requests().len(), 1);
    }

    #[tokio::test]
    async fn lyric_failure_clears_only_explicit_rejection() {
        let anonymous_rejected =
            QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(&json!({
                "code": 0,
                "req_0": {"code": 1000}
            }))));
        assert_eq!(
            anonymous_rejected
                .lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"))
                .await,
            Err(LyricsError::AuthenticationRequired)
        );
        assert!(!anonymous_rejected.has_authenticated_credential());

        let unavailable = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 0, "data": {"crypt": 1, "qrc": 1, "lyric": ""}}
        }))));
        set_authenticated(&unavailable, "123456");
        assert_eq!(
            unavailable
                .lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"))
                .await,
            Err(LyricsError::Unavailable)
        );
        assert!(unavailable.has_authenticated_credential());

        let rejected = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 1000}
        }))));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected
                .lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"))
                .await,
            Err(LyricsError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let upstream = QqMusicProvider::new(QqMusicClient::new(LyricsTransport::new(&json!({
            "code": 0,
            "req_0": {"code": 50_006}
        }))));
        set_authenticated(&upstream, "123456");
        assert_eq!(
            upstream
                .lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"))
                .await,
            Err(LyricsError::ServiceUnavailable)
        );
        assert!(upstream.has_authenticated_credential());
    }

    #[tokio::test]
    async fn late_lyric_result_cannot_cross_account_replacement() {
        let request_started = Arc::new(Notify::new());
        let release_request = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedLyricsTransport {
            request_started: Arc::clone(&request_started),
            release_request: Arc::clone(&release_request),
        }));
        set_authenticated(&provider, "123456");

        let request = provider.lyrics(qq_track_id("track:41001:0:fixtureMID01:fixtureFileMID01"));
        let replacement = async {
            request_started.notified().await;
            set_authenticated(&provider, "654321");
            release_request.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(LyricsError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    fn restore_candidate<T>(provider: &QqMusicProvider<T>) {
        let encoded = Credential::new("123456", "W_X_private-key", LoginType::WECHAT)
            .expect("fixture credential")
            .encode_for_secure_storage()
            .expect("encode fixture");
        assert_eq!(
            provider
                .restore_credential_from_secure_storage(Some(&encoded), 2_000)
                .expect("restore candidate"),
            QqMusicCredentialRestoreState::VerificationRequired,
        );
    }

    #[tokio::test]
    async fn account_summary_maps_only_public_identity_for_current_credential() {
        let provider = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(0)));
        set_authenticated(&provider, "123456");

        let summary = provider.account_summary().await.expect("account summary");

        assert_eq!(summary.provider().as_str(), "qq-music");
        assert_eq!(summary.display_name(), "Synthetic listener");
        assert_eq!(
            summary.avatar_uri(),
            Some("https://example.invalid/avatar.jpg")
        );
        let debug = format!("{summary:?}");
        assert!(!debug.contains("Synthetic listener"));
        assert!(!debug.contains("avatar.jpg"));
        assert!(!debug.contains("123456"));
    }

    #[tokio::test]
    async fn account_summary_requires_authentication_and_rejects_missing_identity() {
        let signed_out = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(0)));
        assert_eq!(
            signed_out.account_summary().await,
            Err(AccountSummaryError::AuthenticationRequired)
        );

        let missing = QqMusicProvider::new(QqMusicClient::new(VerificationTransport {
            response: HttpResponse::new(
                200,
                serde_json::to_vec(&json!({
                    "code": 0,
                    "music.UserInfo.userInfoServer": {
                        "code": 0,
                        "data": {"info": {}}
                    }
                }))
                .expect("fixture JSON"),
            ),
        }));
        set_authenticated(&missing, "123456");
        assert_eq!(
            missing.account_summary().await,
            Err(AccountSummaryError::InvalidResponse)
        );
        assert!(missing.has_authenticated_credential());
    }

    #[tokio::test]
    async fn account_summary_rejection_clears_credential_and_late_result_cannot_cross_accounts() {
        let rejected = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(1000)));
        set_authenticated(&rejected, "123456");
        assert_eq!(
            rejected.account_summary().await,
            Err(AccountSummaryError::CredentialRejected)
        );
        assert!(!rejected.has_authenticated_credential());

        let verification_started = Arc::new(Notify::new());
        let release_verification = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedVerificationTransport {
            verification_started: Arc::clone(&verification_started),
            release_verification: Arc::clone(&release_verification),
        }));
        set_authenticated(&provider, "123456");
        let request = provider.account_summary();
        let replacement = async {
            verification_started.notified().await;
            set_authenticated(&provider, "654321");
            release_verification.notify_one();
        };
        let (result, ()) = tokio::join!(request, replacement);

        assert_eq!(result, Err(AccountSummaryError::Replaced));
        assert!(provider.has_authenticated_credential());
    }

    #[tokio::test]
    async fn server_verification_promotes_only_success_and_clears_rejection() {
        let accepted = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(0)));
        restore_candidate(&accepted);
        let accepted_attempt = accepted
            .reserve_restored_credential_verification()
            .expect("verification attempt");
        accepted
            .verify_restored_credential(accepted_attempt)
            .await
            .expect("accepted credential");
        assert!(accepted.has_authenticated_credential());
        assert!(accepted.restored_credential().is_none());

        let rejected = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(1000)));
        restore_candidate(&rejected);
        let rejected_attempt = rejected
            .reserve_restored_credential_verification()
            .expect("verification attempt");
        assert_eq!(
            rejected.verify_restored_credential(rejected_attempt).await,
            Err(provider_api::AuthenticationError::Rejected),
        );
        assert!(!rejected.has_authenticated_credential());
        assert!(rejected.restored_credential().is_none());
    }

    #[tokio::test]
    async fn transferred_credential_is_single_use_and_requires_server_verification() {
        let source = QqMusicProvider::new(QqMusicClient::new(()));
        set_authenticated(&source, "123456");
        let package = source
            .encode_authenticated_credential_transfer(10_000)
            .expect("authenticated source can export");

        let destination = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(0)));
        assert_eq!(
            destination
                .restore_credential_from_transfer(
                    package.encrypted_bundle(),
                    package.transfer_secret(),
                    10_020,
                )
                .expect("valid transfer"),
            QqMusicCredentialRestoreState::VerificationRequired,
        );
        assert!(!destination.has_authenticated_credential());
        assert_eq!(
            destination.restore_credential_from_transfer(
                package.encrypted_bundle(),
                package.transfer_secret(),
                10_021,
            ),
            Err(QqMusicCredentialTransferError::AlreadyConsumed),
        );

        let attempt_id = destination
            .reserve_restored_credential_verification()
            .expect("candidate can be verified");
        destination
            .verify_restored_credential(attempt_id)
            .await
            .expect("server accepts candidate");
        assert!(destination.has_authenticated_credential());
        assert!(
            destination
                .encode_authenticated_credential()
                .expect("verified transfer can be committed to the vault")
                .is_some()
        );
        assert!(source.has_authenticated_credential());
        destination.sign_out();
        assert!(!destination.has_authenticated_credential());
        assert!(destination.restored_credential().is_none());
        assert!(
            destination
                .encode_authenticated_credential()
                .expect("signed-out provider has no vault material")
                .is_none()
        );

        let rejected_package = source
            .encode_authenticated_credential_transfer(10_100)
            .expect("source remains authenticated");
        let rejected = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(1000)));
        rejected
            .restore_credential_from_transfer(
                rejected_package.encrypted_bundle(),
                rejected_package.transfer_secret(),
                10_120,
            )
            .expect("valid transfer candidate");
        let rejected_attempt = rejected
            .reserve_restored_credential_verification()
            .expect("candidate can be verified");
        assert_eq!(
            rejected.verify_restored_credential(rejected_attempt).await,
            Err(provider_api::AuthenticationError::Rejected),
        );
        assert!(!rejected.has_authenticated_credential());
        assert!(rejected.restored_credential().is_none());
    }

    #[test]
    fn rejected_transfer_does_not_replace_existing_candidate() {
        let source = QqMusicProvider::new(QqMusicClient::new(()));
        set_authenticated(&source, "123456");
        let package = source
            .encode_authenticated_credential_transfer(10_000)
            .expect("authenticated source can export");
        let destination = QqMusicProvider::new(QqMusicClient::new(()));
        restore_candidate(&destination);

        let mut tampered = package.encrypted_bundle().to_vec();
        let index = tampered.len() - 2;
        tampered[index] ^= 1;
        assert!(
            destination
                .restore_credential_from_transfer(&tampered, package.transfer_secret(), 10_020,)
                .is_err()
        );
        assert!(matches!(
            &*super::credential_guard(&destination.credential),
            super::QqMusicCredentialState::PendingVerification(_)
        ));
    }

    #[tokio::test]
    async fn non_rejection_upstream_failure_retains_candidate_for_retry() {
        let provider = QqMusicProvider::new(QqMusicClient::new(VerificationTransport::new(50_006)));
        restore_candidate(&provider);
        let attempt_id = provider
            .reserve_restored_credential_verification()
            .expect("verification attempt");

        assert_eq!(
            provider.verify_restored_credential(attempt_id).await,
            Err(provider_api::AuthenticationError::ServiceUnavailable),
        );
        assert!(!provider.has_authenticated_credential());
        assert!(provider.restored_credential().is_some());
    }

    #[tokio::test]
    async fn new_qr_login_supersedes_late_server_verification() {
        let verification_started = Arc::new(Notify::new());
        let release_verification = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedVerificationTransport {
            verification_started: Arc::clone(&verification_started),
            release_verification: Arc::clone(&release_verification),
        }));
        restore_candidate(&provider);
        let attempt_id = provider
            .reserve_restored_credential_verification()
            .expect("verification attempt");

        let verification = provider.verify_restored_credential(attempt_id);
        let replacement = async {
            verification_started.notified().await;
            let session = provider
                .begin_qr_authentication(QrAuthenticationChannel::Wechat)
                .await
                .expect("replacement QR session");
            release_verification.notify_one();
            drop(session);
        };
        let (result, ()) = tokio::join!(verification, replacement);

        assert_eq!(result, Err(provider_api::AuthenticationError::Replaced));
        assert!(!provider.has_authenticated_credential());
        assert!(provider.restored_credential().is_none());
    }

    #[tokio::test]
    async fn sign_out_supersedes_late_server_verification() {
        let verification_started = Arc::new(Notify::new());
        let release_verification = Arc::new(Notify::new());
        let provider = QqMusicProvider::new(QqMusicClient::new(GatedVerificationTransport {
            verification_started: Arc::clone(&verification_started),
            release_verification: Arc::clone(&release_verification),
        }));
        restore_candidate(&provider);
        let attempt_id = provider
            .reserve_restored_credential_verification()
            .expect("verification attempt");

        let verification = provider.verify_restored_credential(attempt_id);
        let sign_out = async {
            verification_started.notified().await;
            provider.sign_out();
            release_verification.notify_one();
        };
        let (result, ()) = tokio::join!(verification, sign_out);

        assert_eq!(result, Err(provider_api::AuthenticationError::Replaced));
        assert!(!provider.has_authenticated_credential());
        assert!(provider.restored_credential().is_none());
    }

    #[test]
    fn stale_verification_attempt_cannot_cancel_its_replacement() {
        let provider = QqMusicProvider::new(QqMusicClient::new(()));
        restore_candidate(&provider);
        let first = provider
            .reserve_restored_credential_verification()
            .expect("first attempt");
        let second = provider
            .reserve_restored_credential_verification()
            .expect("replacement attempt");

        assert_ne!(first, second);
        assert!(!provider.cancel_restored_credential_verification(first));
        assert!(provider.cancel_restored_credential_verification(second));
        assert!(provider.restored_credential().is_some());
    }

    #[test]
    fn restore_keeps_unverified_and_expired_credentials_unauthenticated() {
        let provider = QqMusicProvider::new(QqMusicClient::new(()));
        assert_eq!(
            provider
                .restore_credential_from_secure_storage(None, 2_000)
                .expect("absent storage is valid"),
            QqMusicCredentialRestoreState::SignedOut,
        );

        let unverified = Credential::new("123456", "private-key", LoginType::WECHAT)
            .expect("fixture credential")
            .encode_for_secure_storage()
            .expect("encode fixture");
        assert_eq!(
            provider
                .restore_credential_from_secure_storage(Some(&unverified), 2_000)
                .expect("valid stored credential"),
            QqMusicCredentialRestoreState::VerificationRequired,
        );
        assert!(!provider.has_authenticated_credential());
        let (state, restored) = provider
            .restored_credential()
            .expect("unverified credential is retained in Rust");
        assert_eq!(state, QqMusicCredentialRestoreState::VerificationRequired);
        assert_eq!(restored.music_id(), "123456");
        assert!(
            provider
                .encode_authenticated_credential()
                .expect("unverified credential must not export")
                .is_none()
        );

        let expired = Credential::new("123456", "private-key", LoginType::WECHAT)
            .expect("fixture credential")
            .with_expiry(CredentialExpiry::new(1_000, 300).expect("fixture expiry"))
            .encode_for_secure_storage()
            .expect("encode fixture");
        assert_eq!(
            provider
                .restore_credential_from_secure_storage(Some(&expired), 2_000)
                .expect("valid expired credential"),
            QqMusicCredentialRestoreState::LocallyExpired,
        );
        assert!(!provider.has_authenticated_credential());
        let (state, _) = provider
            .restored_credential()
            .expect("expired credential is retained for a future decision");
        assert_eq!(state, QqMusicCredentialRestoreState::LocallyExpired);
    }

    #[tokio::test]
    async fn sign_out_clears_authenticated_restore_and_active_qr_state() {
        let authenticated =
            QqMusicProvider::new(QqMusicClient::new(SuccessfulAuthenticationTransport));
        set_authenticated(&authenticated, "123456");
        assert!(authenticated.has_authenticated_credential());
        authenticated.sign_out();
        assert!(!authenticated.has_authenticated_credential());
        assert!(authenticated.restored_credential().is_none());

        let restored = QqMusicProvider::new(QqMusicClient::new(()));
        restore_candidate(&restored);
        let verification = restored
            .reserve_restored_credential_verification()
            .expect("verification attempt");
        restored.sign_out();
        assert!(restored.restored_credential().is_none());
        assert!(!restored.cancel_restored_credential_verification(verification));

        let qr = QqMusicProvider::new(QqMusicClient::new(SuccessfulAuthenticationTransport));
        let session = qr
            .begin_qr_authentication(QrAuthenticationChannel::Wechat)
            .await
            .expect("active QR session");
        assert!(session.is_active());
        qr.sign_out();
        assert!(!session.is_active());
        assert!(!qr.has_authenticated_credential());
    }

    #[test]
    fn malformed_restore_does_not_replace_an_existing_restore_state() {
        let provider = QqMusicProvider::new(QqMusicClient::new(()));
        let unverified = Credential::new("123456", "private-key", LoginType::WECHAT)
            .expect("fixture credential")
            .encode_for_secure_storage()
            .expect("encode fixture");
        provider
            .restore_credential_from_secure_storage(Some(&unverified), 2_000)
            .expect("valid stored credential");

        assert!(
            provider
                .restore_credential_from_secure_storage(Some(b"not-json"), 2_000)
                .is_err()
        );
        assert!(matches!(
            &*super::credential_guard(&provider.credential),
            super::QqMusicCredentialState::PendingVerification(_)
        ));
    }

    #[tokio::test]
    async fn provider_maps_qr_flow_and_retains_credential_inside_the_provider() {
        let provider = QqMusicProvider::new(QqMusicClient::new(SuccessfulAuthenticationTransport));
        let mut session = provider
            .begin_qr_authentication(QrAuthenticationChannel::Wechat)
            .await
            .expect("provider QR session");
        let challenge = session.challenge();

        assert_eq!(challenge.image_format(), QrImageFormat::Jpeg);
        assert_eq!(challenge.image_bytes(), b"\xff\xd8\xffprivate-qr-fixture");
        assert!(!format!("{challenge:?}").contains("private"));
        assert!(!provider.has_authenticated_credential());

        let progress = session.advance().await.expect("provider auth mapping");

        assert_eq!(progress, QrAuthenticationProgress::Authenticated);
        assert!(provider.has_authenticated_credential());
        assert!(!session.is_active());
        assert!(!format!("{session:?}").contains("private"));
        let encoded = provider
            .encode_authenticated_credential()
            .expect("encode credential")
            .expect("authenticated credential");
        let decoded = Credential::decode_from_secure_storage(&encoded)
            .expect("provider emits a valid credential document");
        assert_eq!(decoded.music_id(), "123456");
    }

    struct OmittedRecoveryTestTransport {
        calls: std::sync::atomic::AtomicUsize,
        gate: Arc<tokio::sync::Notify>,
        started: Arc<tokio::sync::Notify>,
        responses: Mutex<std::collections::VecDeque<HttpResponse>>,
    }

    impl HttpTransport for OmittedRecoveryTestTransport {
        type Error = std::convert::Infallible;

        async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            let count = self.calls.fetch_add(1, Ordering::SeqCst);
            if count == 0 {
                self.started.notify_one();
                self.gate.notified().await;
            }
            Ok(self
                .responses
                .lock()
                .expect("responses lock")
                .pop_front()
                .expect("fixture response"))
        }
    }

    fn omitted_detail_ok_response(id: u64, song_type: u32, mid: &str, title: &str) -> HttpResponse {
        HttpResponse::new(
            200,
            serde_json::to_vec(&serde_json::json!({
                "code": 0,
                "songinfo": {
                    "code": 0,
                    "data": {
                        "track_info": {
                            "id": id,
                            "mid": mid,
                            "type": song_type,
                            "title": title,
                            "interval": 200,
                            "singer": [{"id": 10, "mid": "001SingerMid", "name": "Artist"}]
                        }
                    }
                }
            }))
            .expect("json"),
        )
    }

    #[tokio::test]
    async fn omitted_track_recovery_is_exact_single_flight_budgeted_and_generation_scoped() {
        use std::sync::atomic::AtomicUsize;

        use qqmusic_client::{QqMusicOmittedTrackCandidate, SongMidFailureReason};
        use serde_json::json;

        let gate = Arc::new(tokio::sync::Notify::new());
        let started = Arc::new(tokio::sync::Notify::new());
        let transport = OmittedRecoveryTestTransport {
            calls: AtomicUsize::new(0),
            gate: Arc::clone(&gate),
            started: Arc::clone(&started),
            responses: Mutex::new(std::collections::VecDeque::from([
                omitted_detail_ok_response(501, 0, "003ExactMid501", "Recovered 501"),
                omitted_detail_ok_response(502, 13, "003WrongType502", "Wrong Type"),
                HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "songinfo": {"code": 0, "data": {"track_info": {}}}
                    }))
                    .expect("json"),
                ),
            ])),
        };
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(transport)));
        let candidate_501 =
            QqMusicOmittedTrackCandidate::new(4, 501, 0, SongMidFailureReason::Missing);

        let p1 = Arc::clone(&provider);
        let p2 = Arc::clone(&provider);
        let first =
            tokio::spawn(async move { p1.recover_omitted_tracks(&[candidate_501], 3).await });
        started.notified().await;
        let second =
            tokio::spawn(async move { p2.recover_omitted_tracks(&[candidate_501], 3).await });
        tokio::task::yield_now().await;
        gate.notify_one();

        let (r1, r2) = tokio::join!(first, second);
        let r1 = r1.expect("first join");
        let r2 = r2.expect("second join");
        assert_eq!(r1.len(), 1);
        assert_eq!(r2.len(), 1);
        assert_eq!(r1[0].0, 4);
        assert_eq!(r1[0].1.title(), "Recovered 501");
        assert_eq!(r2[0].1.id(), r1[0].1.id());
        assert_eq!(
            provider.client().transport().calls.load(Ordering::SeqCst),
            1
        );

        let batch = provider
            .recover_omitted_tracks(
                &[
                    candidate_501,
                    QqMusicOmittedTrackCandidate::new(5, 502, 0, SongMidFailureReason::Blank),
                    QqMusicOmittedTrackCandidate::new(6, 503, 0, SongMidFailureReason::Null),
                    QqMusicOmittedTrackCandidate::new(
                        7,
                        504,
                        0,
                        SongMidFailureReason::InvalidCharacters,
                    ),
                ],
                2,
            )
            .await;
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].0, 4);
        assert_eq!(
            provider.client().transport().calls.load(Ordering::SeqCst),
            3
        );

        provider.sign_out();
        let next_generation = super::credential_guard(&provider.credential).generation();
        let mut state = provider
            .omitted_track_recovery
            .lock()
            .expect("recovery lock");
        state.reset_if_generation_changed(next_generation);
        assert!(state.resolved.is_empty());
    }

    #[tokio::test]
    async fn omitted_track_recovery_cleans_up_in_flight_entry_when_cancelled() {
        use std::sync::atomic::AtomicUsize;

        use qqmusic_client::{QqMusicOmittedTrackCandidate, SongMidFailureReason};

        let gate = Arc::new(tokio::sync::Notify::new());
        let started = Arc::new(tokio::sync::Notify::new());
        let transport = OmittedRecoveryTestTransport {
            calls: AtomicUsize::new(0),
            gate: Arc::clone(&gate),
            started: Arc::clone(&started),
            responses: Mutex::new(std::collections::VecDeque::from([
                omitted_detail_ok_response(601, 0, "003ExactMid601", "Recovered After Cancel"),
            ])),
        };
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(transport)));
        let candidate = QqMusicOmittedTrackCandidate::new(2, 601, 0, SongMidFailureReason::Missing);

        // Start recovery and drop/cancel the future while suspended on transport.
        let p1 = Arc::clone(&provider);
        let handle = tokio::spawn(async move { p1.recover_omitted_tracks(&[candidate], 3).await });
        started.notified().await;
        handle.abort();
        let _ = handle.await;

        // A later recovery call in the SAME session generation must not be poisoned by the
        // cancelled in_flight entry; it must re-attempt and succeed.
        let recovered = provider.recover_omitted_tracks(&[candidate], 3).await;
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].0, 2);
        assert_eq!(recovered[0].1.title(), "Recovered After Cancel");
    }

    #[tokio::test]
    async fn capability_identity_boundaries_stay_distinct_across_comments_lyrics_likes_and_media() {
        struct PanicTransport;
        impl HttpTransport for PanicTransport {
            type Error = std::convert::Infallible;
            async fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, Self::Error> {
                panic!("identity preflight must reject before transport");
            }
        }
        let provider = QqMusicProvider::new(QqMusicClient::new(PanicTransport));
        *super::credential_guard(&provider.credential) =
            super::QqMusicCredentialState::authenticated(
                Credential::new("123456", "private-key", LoginType::WECHAT)
                    .expect("fixture credential"),
            );
        let mid_only = TrackId::new(super::qq_music_provider_id(), "track:-:-:003ValidMidOnly:-")
            .expect("mid-only track id");
        let missing_mid = TrackId::new(super::qq_music_provider_id(), "track:12345:0:-:-")
            .expect("missing-mid track id");

        assert!(matches!(
            provider.track_comments(mid_only.clone(), 0, 20).await,
            Err(CommentsError::InvalidResponse)
        ));
        assert!(matches!(
            provider.lyrics(mid_only.clone()).await,
            Err(LyricsError::InvalidResponse)
        ));
        assert!(matches!(
            provider.set_track_liked(mid_only.clone(), true).await,
            Err(LibraryMutationError::InvalidRequest)
        ));
        assert!(super::parse_media_track(&mid_only).is_ok());

        assert!(super::parse_track_identity(&missing_mid).is_err());
        assert!(super::parse_media_track(&missing_mid).is_err());
        assert!(super::parse_lyrics_track(&missing_mid).is_err());
        assert!(matches!(
            provider.track_comments(missing_mid, 0, 20).await,
            Err(CommentsError::InvalidResponse)
        ));
    }

    #[derive(Clone, Copy, Debug)]
    struct SyntheticTrackLikeTransportError;

    impl std::fmt::Display for SyntheticTrackLikeTransportError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("synthetic transport failure")
        }
    }

    impl std::error::Error for SyntheticTrackLikeTransportError {}

    struct SequenceTrackLikeTransport {
        responses: Mutex<
            std::collections::VecDeque<Result<HttpResponse, SyntheticTrackLikeTransportError>>,
        >,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl SequenceTrackLikeTransport {
        fn new(responses: Vec<Result<HttpResponse, SyntheticTrackLikeTransportError>>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("requests lock").clone()
        }
    }

    impl HttpTransport for SequenceTrackLikeTransport {
        type Error = SyntheticTrackLikeTransportError;

        fn execute(
            &self,
            request: HttpRequest,
        ) -> impl std::future::Future<Output = Result<HttpResponse, Self::Error>> {
            self.requests.lock().expect("requests lock").push(request);
            let next = self
                .responses
                .lock()
                .expect("responses lock")
                .pop_front()
                .expect("queued fixture response");
            std::future::ready(next)
        }
    }

    struct GatedSequenceTrackLikeTransport {
        gate_call: usize,
        calls: AtomicUsize,
        started: Arc<Notify>,
        release: Arc<Notify>,
        responses: Mutex<
            std::collections::VecDeque<Result<HttpResponse, SyntheticTrackLikeTransportError>>,
        >,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl GatedSequenceTrackLikeTransport {
        fn new(
            gate_call: usize,
            started: Arc<Notify>,
            release: Arc<Notify>,
            responses: Vec<Result<HttpResponse, SyntheticTrackLikeTransportError>>,
        ) -> Self {
            Self {
                gate_call,
                calls: AtomicUsize::new(0),
                started,
                release,
                responses: Mutex::new(responses.into()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().expect("requests lock").clone()
        }
    }

    impl HttpTransport for GatedSequenceTrackLikeTransport {
        type Error = SyntheticTrackLikeTransportError;

        async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, Self::Error> {
            self.requests.lock().expect("requests lock").push(request);
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            let response = self
                .responses
                .lock()
                .expect("responses lock")
                .pop_front()
                .expect("queued gated fixture response");
            if call == self.gate_call {
                self.started.notify_one();
                self.release.notified().await;
            }
            response
        }
    }

    fn direct_like_status_http_response(entries: &[(&str, Value)]) -> HttpResponse {
        let mut fan_map = serde_json::Map::new();
        for (mid, value) in entries {
            fan_map.insert((*mid).to_owned(), value.clone());
        }
        HttpResponse::new(
            200,
            serde_json::to_vec(&json!({
                "code": 0,
                "music.musicasset.SongFavRead": {
                    "code": 0,
                    "data": {
                        "m_fan": Value::Object(fan_map)
                    }
                }
            }))
            .expect("status fixture json"),
        )
    }

    #[tokio::test]
    async fn direct_track_like_status_single_batch_unknown_and_validation() {
        let track_a = qq_track_id("track:41001:0:DirectMidA:FileMidA");
        let track_b = qq_track_id("track:41002:0:DirectMidB:FileMidB");
        let track_missing = qq_track_id("track:41003:0:DirectMidMissing:FileMidC");
        let track_non_bool = qq_track_id("track:41004:0:DirectMidNonBool:FileMidD");

        let provider =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "DirectMidA",
                    Value::Bool(true),
                )])),
                Ok(direct_like_status_http_response(&[
                    ("DirectMidB", Value::Bool(false)),
                    ("DirectMidNonBool", json!("false")),
                ])),
                Ok(direct_like_status_http_response(&[(
                    "DirectMidMissing",
                    Value::Bool(true),
                )])),
            ])));
        set_authenticated(&provider, "123456");

        // Single query populates cache.
        assert_eq!(
            provider.direct_track_like_status(&track_a, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        // Repeated read hits cache with 0 extra network calls.
        assert_eq!(
            provider.direct_track_like_status(&track_a, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(provider.client().transport().requests().len(), 1);

        // Batch query reuses cached DirectMidA and fetches only B, Missing, NonBool.
        let batch = provider
            .direct_track_like_statuses(
                &[
                    track_a.clone(),
                    track_b.clone(),
                    track_missing.clone(),
                    track_non_bool.clone(),
                ],
                false,
            )
            .await
            .expect("batch statuses");
        assert_eq!(
            batch,
            vec![
                super::QqMusicTrackLikeStatus::Liked,
                super::QqMusicTrackLikeStatus::NotLiked,
                super::QqMusicTrackLikeStatus::Unknown,
                super::QqMusicTrackLikeStatus::Unknown,
            ]
        );
        assert_eq!(provider.client().transport().requests().len(), 2);

        // Unknown results are NEVER cached, so querying Missing again hits network.
        assert_eq!(
            provider
                .direct_track_like_status(&track_missing, false)
                .await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(provider.client().transport().requests().len(), 3);

        // Validation rejects empty, duplicate, non-QQ, and invalid identities before transport.
        assert_eq!(
            provider.direct_track_like_statuses(&[], false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::InvalidTrack)
        );
        assert_eq!(
            provider
                .direct_track_like_statuses(&[track_a.clone(), track_a.clone()], false)
                .await,
            Err(super::QqMusicDirectTrackLikeStatusError::InvalidTrack)
        );
        let non_qq = TrackId::new(
            ProviderId::new("netease-cloud-music").expect("provider"),
            "track:41001:0:DirectMidA:FileMidA",
        )
        .expect("track");
        assert_eq!(
            provider.direct_track_like_status(&non_qq, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::InvalidTrack)
        );
        assert_eq!(provider.client().transport().requests().len(), 3);
    }

    #[tokio::test]
    async fn direct_track_like_status_handles_rate_limit_rejection_malformed_and_replacement() {
        let track = qq_track_id("track:41001:0:DirectErrorMid:FileMid");

        // HTTP 429 and musicu 2001 map to RateLimited and NEVER clear credential.
        let rate_limited =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(HttpResponse::new(429, Vec::new())),
                Ok(HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.musicasset.SongFavRead": {"code": 2001}
                    }))
                    .expect("json"),
                )),
                Ok(HttpResponse::new(200, b"not-json".to_vec())),
                Ok(HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.musicasset.SongFavRead": {"code": 50006}
                    }))
                    .expect("json"),
                )),
                Ok(HttpResponse::new(
                    200,
                    serde_json::to_vec(&json!({
                        "code": 0,
                        "music.musicasset.SongFavRead": {"code": 104_401}
                    }))
                    .expect("json"),
                )),
            ])));
        set_authenticated(&rate_limited, "123456");

        assert_eq!(
            rate_limited.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::RateLimited)
        );
        assert!(rate_limited.has_authenticated_credential());

        assert_eq!(
            rate_limited.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::RateLimited)
        );
        assert!(rate_limited.has_authenticated_credential());

        assert_eq!(
            rate_limited.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::InvalidResponse)
        );
        assert!(rate_limited.has_authenticated_credential());

        assert_eq!(
            rate_limited.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::ServiceUnavailable)
        );
        assert!(rate_limited.has_authenticated_credential());

        // Explicit credential rejection marks continuation required (no longer Authenticated).
        assert_eq!(
            rate_limited.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::CredentialRejected)
        );
        assert!(!rate_limited.has_authenticated_credential());
    }

    #[tokio::test]
    async fn direct_track_like_status_single_flight_and_leader_cancellation_recovery() {
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            GatedSequenceTrackLikeTransport::new(
                1,
                Arc::clone(&started),
                Arc::clone(&release),
                vec![
                    Ok(direct_like_status_http_response(&[(
                        "SingleFlightMid",
                        Value::Bool(true),
                    )])),
                    Ok(direct_like_status_http_response(&[(
                        "LeaderDropMid",
                        Value::Bool(false),
                    )])),
                    Ok(direct_like_status_http_response(&[(
                        "LeaderDropMid",
                        Value::Bool(true),
                    )])),
                ],
            ),
        )));
        set_authenticated(&provider, "123456");

        // Concurrent queries for the same MID share 1 network request.
        let track = qq_track_id("track:41001:0:SingleFlightMid:FileMid");
        let p1 = Arc::clone(&provider);
        let p2 = Arc::clone(&provider);
        let t1 = track.clone();
        let t2 = track.clone();
        let leader = tokio::spawn(async move { p1.direct_track_like_status(&t1, false).await });
        started.notified().await;
        let waiter = tokio::spawn(async move { p2.direct_track_like_status(&t2, false).await });
        tokio::task::yield_now().await;
        release.notify_one();
        let (r1, r2) = tokio::join!(leader, waiter);
        assert_eq!(
            r1.expect("leader"),
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(
            r2.expect("waiter"),
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(provider.client().transport().requests().len(), 1);

        // If a leader is cancelled/aborted while suspended, a waiter retries and succeeds cleanly.
        let started2 = Arc::new(Notify::new());
        let release2 = Arc::new(Notify::new());
        let provider2 = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            GatedSequenceTrackLikeTransport::new(
                1,
                Arc::clone(&started2),
                Arc::clone(&release2),
                vec![
                    Ok(direct_like_status_http_response(&[(
                        "LeaderDropMid",
                        Value::Bool(false),
                    )])),
                    Ok(direct_like_status_http_response(&[(
                        "LeaderDropMid",
                        Value::Bool(true),
                    )])),
                ],
            ),
        )));
        set_authenticated(&provider2, "123456");
        let drop_track = qq_track_id("track:41002:0:LeaderDropMid:FileMid");
        let p_lead = Arc::clone(&provider2);
        let p_wait = Arc::clone(&provider2);
        let td1 = drop_track.clone();
        let td2 = drop_track.clone();
        let cancelled_leader =
            tokio::spawn(async move { p_lead.direct_track_like_status(&td1, false).await });
        started2.notified().await;
        let recovering_waiter =
            tokio::spawn(async move { p_wait.direct_track_like_status(&td2, false).await });
        tokio::task::yield_now().await;
        cancelled_leader.abort();
        let _ = cancelled_leader.await;
        assert_eq!(
            recovering_waiter.await.expect("recovered waiter"),
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
    }

    #[tokio::test]
    async fn direct_track_like_cache_respects_ttl_generation_replacement_and_sign_out() {
        tokio::time::pause();
        let track = qq_track_id("track:41001:0:TtlMid:FileMid");
        let provider =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "TtlMid",
                    Value::Bool(true),
                )])),
                Ok(direct_like_status_http_response(&[(
                    "TtlMid",
                    Value::Bool(false),
                )])),
                Ok(direct_like_status_http_response(&[(
                    "TtlMid",
                    Value::Bool(true),
                )])),
                Ok(direct_like_status_http_response(&[(
                    "TtlMid",
                    Value::Bool(false),
                )])),
            ])));
        set_authenticated(&provider, "123456");

        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        // Before TTL expires -> cache hit.
        tokio::time::advance(std::time::Duration::from_secs(60)).await;
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(provider.client().transport().requests().len(), 1);

        // After TTL expires -> refetches.
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::NotLiked)
        );
        assert_eq!(provider.client().transport().requests().len(), 2);

        // Account replacement clears cache immediately.
        set_authenticated(&provider, "654321");
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(provider.client().transport().requests().len(), 3);

        // Sign out clears cache immediately; re-authenticating same UIN cannot reuse old generation.
        provider.sign_out();
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Err(super::QqMusicDirectTrackLikeStatusError::AuthenticationRequired)
        );
        set_authenticated(&provider, "654321");
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::NotLiked)
        );
        assert_eq!(provider.client().transport().requests().len(), 4);
    }

    #[tokio::test]
    async fn track_like_mutation_preflight_noop_and_abort_never_send_write() {
        let track = qq_track_id("track:41001:0:PreflightMid:FileMid");

        // Already liked -> 0 writes, returns Ok and caches confirmed override.
        let noop_provider =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "PreflightMid",
                    Value::Bool(true),
                )])),
            ])));
        set_authenticated(&noop_provider, "123456");
        noop_provider
            .set_track_liked(track.clone(), true)
            .await
            .expect("noop success");
        let requests = noop_provider.client().transport().requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url(), "https://u.y.qq.com/cgi-bin/musicu.fcg");
        assert_eq!(
            noop_provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
        assert_eq!(noop_provider.client().transport().requests().len(), 1);

        // Unknown preflight -> abort before write (0 writes).
        let unknown_preflight =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[])),
            ])));
        set_authenticated(&unknown_preflight, "123456");
        assert_eq!(
            unknown_preflight.set_track_liked(track.clone(), true).await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert_eq!(unknown_preflight.client().transport().requests().len(), 1);

        // Transport failure during preflight -> definitive ServiceUnavailable (0 writes sent).
        let failed_preflight =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Err(SyntheticTrackLikeTransportError),
            ])));
        set_authenticated(&failed_preflight, "123456");
        assert_eq!(
            failed_preflight.set_track_liked(track, true).await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert_eq!(failed_preflight.client().transport().requests().len(), 1);
    }

    #[tokio::test]
    async fn track_like_mutation_enforces_readback_truth_and_80105_semantics() {
        let track = qq_track_id("track:41001:0:ReadbackMid:FileMid");

        // Apparent write success (retCode == 0) + unchanged readback MUST fail (never claim success).
        let lied_success =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 0, "data": {"retCode": 0}}
                    })),
                )),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
            ])));
        set_authenticated(&lied_success, "123456");
        assert_eq!(
            lied_success.set_track_liked(track.clone(), true).await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert!(lied_success.has_authenticated_credential());
        assert_eq!(lied_success.client().transport().requests().len(), 3);

        // 80105 + unchanged readback -> ServiceUnavailable, 1 write (never retried), keeps login!
        let rejected_80105 =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 80_105, "data": {"retCode": 0}}
                    })),
                )),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
            ])));
        set_authenticated(&rejected_80105, "123456");
        assert_eq!(
            rejected_80105.set_track_liked(track.clone(), true).await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert!(rejected_80105.has_authenticated_credential());
        let reqs = rejected_80105.client().transport().requests();
        assert_eq!(reqs.len(), 3);
        assert_eq!(
            reqs.iter()
                .filter(|r| r.url() == "https://u6.y.qq.com/cgi-bin/musics.fcg")
                .count(),
            1
        );

        // 80105 + changed readback -> confirmed_by_readback -> Ok(()) and keeps login!
        let confirmed_80105 =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({
                        "code": 0,
                        "playlist": {"code": 80_105, "data": {"retCode": 0}}
                    })),
                )),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(true),
                )])),
            ])));
        set_authenticated(&confirmed_80105, "123456");
        confirmed_80105
            .set_track_liked(track.clone(), true)
            .await
            .expect("80105 confirmed by readback");
        assert!(confirmed_80105.has_authenticated_credential());

        // Malformed write response + confirming readback -> Ok(())!
        let ambiguous_confirmed =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(200, b"corrupted-ag1".to_vec())),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(true),
                )])),
            ])));
        set_authenticated(&ambiguous_confirmed, "123456");
        ambiguous_confirmed
            .set_track_liked(track.clone(), true)
            .await
            .expect("ambiguous write confirmed by readback");

        // Transport failure after write + confirming readback -> Ok(())!
        let transport_confirmed =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Err(SyntheticTrackLikeTransportError),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(true),
                )])),
            ])));
        set_authenticated(&transport_confirmed, "123456");
        transport_confirmed
            .set_track_liked(track.clone(), true)
            .await
            .expect("transport failure confirmed by readback");

        // Transport failure after write + failed readback -> NetworkOutcomeUnknown!
        let transport_unknown =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Err(SyntheticTrackLikeTransportError),
                Err(SyntheticTrackLikeTransportError),
            ])));
        set_authenticated(&transport_unknown, "123456");
        assert_eq!(
            transport_unknown.set_track_liked(track.clone(), true).await,
            Err(LibraryMutationError::NetworkOutcomeUnknown)
        );
        assert!(transport_unknown.has_authenticated_credential());

        // Code 2000 (signature required) + unchanged readback keeps login!
        let sig_required =
            QqMusicProvider::new(QqMusicClient::new(SequenceTrackLikeTransport::new(vec![
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
                Ok(HttpResponse::new(
                    200,
                    encode_ag1_response(&json!({"code": 2000})),
                )),
                Ok(direct_like_status_http_response(&[(
                    "ReadbackMid",
                    Value::Bool(false),
                )])),
            ])));
        set_authenticated(&sig_required, "123456");
        assert_eq!(
            sig_required.set_track_liked(track, true).await,
            Err(LibraryMutationError::ServiceUnavailable)
        );
        assert!(sig_required.has_authenticated_credential());
    }

    #[tokio::test]
    async fn cancelled_mutation_evicts_pre_write_cache_and_replacement_blocks_post_write_readback()
    {
        let track = qq_track_id("track:41001:0:CancelWriteMid:FileMid");

        // Pre-warm cache with NotLiked, then abort mid-write: subsequent direct read MUST NOT serve stale NotLiked.
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            GatedSequenceTrackLikeTransport::new(
                3, // 1=initial cache warm, 2=preflight, 3=write (gated)
                Arc::clone(&started),
                Arc::clone(&release),
                vec![
                    Ok(direct_like_status_http_response(&[(
                        "CancelWriteMid",
                        Value::Bool(false),
                    )])),
                    Ok(direct_like_status_http_response(&[(
                        "CancelWriteMid",
                        Value::Bool(false),
                    )])),
                    Ok(HttpResponse::new(
                        200,
                        encode_ag1_response(&json!({
                            "code": 0,
                            "playlist": {"code": 0, "data": {"retCode": 0}}
                        })),
                    )),
                    Ok(direct_like_status_http_response(&[(
                        "CancelWriteMid",
                        Value::Bool(true),
                    )])),
                ],
            ),
        )));
        set_authenticated(&provider, "123456");
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::NotLiked)
        );

        let p_write = Arc::clone(&provider);
        let t_write = track.clone();
        let write_task = tokio::spawn(async move { p_write.set_track_liked(t_write, true).await });
        started.notified().await;
        write_task.abort();
        let _ = write_task.await;

        // Cache was evicted before write, so a non-bypass read fetches fresh cloud state (Liked).
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );

        // Account replacement during post-write readback returns Replaced.
        let started_rb = Arc::new(Notify::new());
        let release_rb = Arc::new(Notify::new());
        let provider_rb =
            QqMusicProvider::new(QqMusicClient::new(GatedSequenceTrackLikeTransport::new(
                3, // 1=preflight, 2=write, 3=readback (gated)
                Arc::clone(&started_rb),
                Arc::clone(&release_rb),
                vec![
                    Ok(direct_like_status_http_response(&[(
                        "CancelWriteMid",
                        Value::Bool(false),
                    )])),
                    Ok(HttpResponse::new(
                        200,
                        encode_ag1_response(&json!({
                            "code": 0,
                            "playlist": {"code": 0, "data": {"retCode": 0}}
                        })),
                    )),
                    Ok(direct_like_status_http_response(&[(
                        "CancelWriteMid",
                        Value::Bool(true),
                    )])),
                ],
            )));
        set_authenticated(&provider_rb, "123456");
        let req = provider_rb.set_track_liked(track, true);
        let replace = async {
            started_rb.notified().await;
            set_authenticated(&provider_rb, "654321");
            release_rb.notify_one();
        };
        let (result, ()) = tokio::join!(req, replace);
        assert_eq!(result, Err(LibraryMutationError::Replaced));
    }

    #[tokio::test]
    async fn stale_pre_write_direct_read_cannot_overwrite_confirmed_mutation_cache() {
        let track = qq_track_id("track:41002:0:FenceMid:FileMid");
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let provider = Arc::new(QqMusicProvider::new(QqMusicClient::new(
            GatedSequenceTrackLikeTransport::new(
                1, // 1=pre-write bypass read (gated), 2=preflight, 3=write, 4=readback
                Arc::clone(&started),
                Arc::clone(&release),
                vec![
                    Ok(direct_like_status_http_response(&[(
                        "FenceMid",
                        Value::Bool(false),
                    )])),
                    Ok(direct_like_status_http_response(&[(
                        "FenceMid",
                        Value::Bool(false),
                    )])),
                    Ok(HttpResponse::new(
                        200,
                        encode_ag1_response(&json!({
                            "code": 0,
                            "playlist": {"code": 0, "data": {"retCode": 0}}
                        })),
                    )),
                    Ok(direct_like_status_http_response(&[(
                        "FenceMid",
                        Value::Bool(true),
                    )])),
                ],
            ),
        )));
        set_authenticated(&provider, "123456");

        let stale_provider = Arc::clone(&provider);
        let stale_track = track.clone();
        let stale_read = tokio::spawn(async move {
            stale_provider
                .direct_track_like_status(&stale_track, true)
                .await
        });
        started.notified().await;

        assert_eq!(provider.set_track_liked(track.clone(), true).await, Ok(()));
        release.notify_one();
        assert_eq!(
            stale_read.await.unwrap(),
            Ok(super::QqMusicTrackLikeStatus::NotLiked)
        );

        // Zero-request cache hit must still reflect the post-mutation confirmed
        // Liked state (transport queue is now empty, so a cache miss would fail).
        assert_eq!(
            provider.direct_track_like_status(&track, false).await,
            Ok(super::QqMusicTrackLikeStatus::Liked)
        );
    }
}
