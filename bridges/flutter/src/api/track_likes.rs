use std::fmt;

use provider_api::{BuiltInProvider, LibraryMutationError, TrackLikeMutationProvider};
use provider_qqmusic::{QqMusicDirectTrackLikeStatusError, QqMusicTrackLikeStatus};

use super::authentication::native_qq_music_provider;
use super::remote_mutation::{RemoteMutationLifecycle, RemoteMutationStart};
use super::{built_in_provider, domain_track_id, with_native_provider};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackLikeState {
    Liked,
    NotLiked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackLikeStatusValue {
    Liked,
    NotLiked,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackLikeStatusFailure {
    CoreUnavailable,
    Unsupported,
    AuthenticationRequired,
    CredentialRejected,
    RateLimited,
    Network,
    ServiceUnavailable,
    InvalidRequest,
    InvalidResponse,
    Replaced,
    Cancelled,
    AlreadyRunning,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackLikeStatusResult {
    pub status: Option<TrackLikeStatusValue>,
    pub failure: Option<TrackLikeStatusFailure>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackLikeMutationFailure {
    CoreUnavailable,
    AuthenticationRequired,
    CredentialRejected,
    NetworkOutcomeUnknown,
    ServiceUnavailable,
    InvalidRequest,
    InvalidResponseOutcomeUnknown,
    ReplacedOutcomeUnknown,
    /// Cancelling the local wait cannot recall a write already sent to the
    /// Provider, so presentation must refresh instead of assuming failure.
    CancelledOutcomeUnknown,
    AlreadyRunning,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackLikeMutationResult {
    pub confirmed_state: Option<TrackLikeState>,
    pub failure: Option<TrackLikeMutationFailure>,
}

/// One cancellable, single-use direct Track-like status lookup. Track identity
/// is retained only for Provider routing and redacted from diagnostics.
#[flutter_rust_bridge::frb(opaque)]
pub struct TrackLikeStatusHandle {
    provider_id: String,
    opaque_track_id: String,
    bypass_cache: bool,
    lifecycle: RemoteMutationLifecycle,
}

impl fmt::Debug for TrackLikeStatusHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrackLikeStatusHandle")
            .field("provider_id", &self.provider_id)
            .field("opaque_track_id", &"[REDACTED]")
            .field("bypass_cache", &self.bypass_cache)
            .field("active", &self.is_active())
            .field("running", &self.lifecycle.is_running())
            .finish()
    }
}

impl TrackLikeStatusHandle {
    pub async fn run(&self) -> TrackLikeStatusResult {
        match self.lifecycle.try_start() {
            RemoteMutationStart::Started => {}
            RemoteMutationStart::Cancelled => {
                return failed_status(TrackLikeStatusFailure::Cancelled);
            }
            RemoteMutationStart::AlreadyRunning => {
                return failed_status(TrackLikeStatusFailure::AlreadyRunning);
            }
        }
        let outcome = match domain_track_id(&self.provider_id, &self.opaque_track_id) {
            Ok(track_id) => match built_in_provider(&self.provider_id) {
                Ok(BuiltInProvider::QQMusic) => match native_qq_music_provider() {
                    Ok(provider) => tokio::select! {
                        () = self.lifecycle.cancelled() => {
                            failed_status(TrackLikeStatusFailure::Cancelled)
                        }
                        result = provider.direct_track_like_status(&track_id, self.bypass_cache) => {
                            if self.lifecycle.is_active() {
                                map_status(result)
                            } else {
                                failed_status(TrackLikeStatusFailure::Cancelled)
                            }
                        }
                    },
                    Err(()) => failed_status(TrackLikeStatusFailure::CoreUnavailable),
                },
                Ok(BuiltInProvider::NetEaseCloudMusic) => {
                    failed_status(TrackLikeStatusFailure::Unsupported)
                }
                Err(()) => failed_status(TrackLikeStatusFailure::CoreUnavailable),
            },
            Err(()) => failed_status(TrackLikeStatusFailure::InvalidRequest),
        };
        self.lifecycle.finish();
        outcome
    }

    #[flutter_rust_bridge::frb(sync)]
    pub fn cancel(&self) -> bool {
        self.lifecycle.cancel()
    }

    #[flutter_rust_bridge::frb(sync, getter)]
    pub fn is_active(&self) -> bool {
        self.lifecycle.is_active()
    }
}

#[flutter_rust_bridge::frb(sync)]
pub fn begin_track_like_status_lookup(
    provider_id: String,
    opaque_track_id: String,
    bypass_cache: bool,
) -> TrackLikeStatusHandle {
    TrackLikeStatusHandle {
        provider_id,
        opaque_track_id,
        bypass_cache,
        lifecycle: RemoteMutationLifecycle::new(),
    }
}

/// One cancellable, single-use desired liked-Track mutation. Track identity is
/// retained only for Provider routing and redacted from diagnostics.
#[flutter_rust_bridge::frb(opaque)]
pub struct TrackLikeMutationHandle {
    provider_id: String,
    opaque_track_id: String,
    desired_state: TrackLikeState,
    lifecycle: RemoteMutationLifecycle,
}

impl fmt::Debug for TrackLikeMutationHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrackLikeMutationHandle")
            .field("provider_id", &self.provider_id)
            .field("opaque_track_id", &"[REDACTED]")
            .field("desired_state", &self.desired_state)
            .field("active", &self.is_active())
            .field("running", &self.lifecycle.is_running())
            .finish()
    }
}

impl TrackLikeMutationHandle {
    pub async fn run(&self) -> TrackLikeMutationResult {
        match self.lifecycle.try_start() {
            RemoteMutationStart::Started => {}
            RemoteMutationStart::Cancelled => {
                return failed_mutation(TrackLikeMutationFailure::CancelledOutcomeUnknown);
            }
            RemoteMutationStart::AlreadyRunning => {
                return failed_mutation(TrackLikeMutationFailure::AlreadyRunning);
            }
        }
        let outcome = match domain_track_id(&self.provider_id, &self.opaque_track_id) {
            Ok(track_id) => with_native_provider!(
                &self.provider_id,
                |provider| {
                    let liked = self.desired_state == TrackLikeState::Liked;
                    tokio::select! {
                        () = self.lifecycle.cancelled() => {
                            failed_mutation(
                                TrackLikeMutationFailure::CancelledOutcomeUnknown,
                            )
                        }
                        result = provider.set_track_liked(track_id, liked) => {
                            if self.lifecycle.is_active() {
                                map_mutation(result, self.desired_state)
                            } else {
                                failed_mutation(
                                    TrackLikeMutationFailure::CancelledOutcomeUnknown,
                                )
                            }
                        }
                    }
                },
                failed_mutation(TrackLikeMutationFailure::CoreUnavailable)
            ),
            Err(()) => failed_mutation(TrackLikeMutationFailure::InvalidRequest),
        };
        self.lifecycle.finish();
        outcome
    }

    #[flutter_rust_bridge::frb(sync)]
    pub fn cancel(&self) -> bool {
        self.lifecycle.cancel()
    }

    #[flutter_rust_bridge::frb(sync, getter)]
    pub fn is_active(&self) -> bool {
        self.lifecycle.is_active()
    }
}

#[flutter_rust_bridge::frb(sync)]
pub fn begin_track_like_mutation(
    provider_id: String,
    opaque_track_id: String,
    desired_state: TrackLikeState,
) -> TrackLikeMutationHandle {
    TrackLikeMutationHandle {
        provider_id,
        opaque_track_id,
        desired_state,
        lifecycle: RemoteMutationLifecycle::new(),
    }
}

fn map_status(
    result: Result<QqMusicTrackLikeStatus, QqMusicDirectTrackLikeStatusError>,
) -> TrackLikeStatusResult {
    match result {
        Ok(status) => TrackLikeStatusResult {
            status: Some(match status {
                QqMusicTrackLikeStatus::Liked => TrackLikeStatusValue::Liked,
                QqMusicTrackLikeStatus::NotLiked => TrackLikeStatusValue::NotLiked,
                QqMusicTrackLikeStatus::Unknown => TrackLikeStatusValue::Unknown,
            }),
            failure: None,
        },
        Err(error) => failed_status(map_status_error(error)),
    }
}

const fn failed_status(failure: TrackLikeStatusFailure) -> TrackLikeStatusResult {
    TrackLikeStatusResult {
        status: None,
        failure: Some(failure),
    }
}

const fn map_status_error(error: QqMusicDirectTrackLikeStatusError) -> TrackLikeStatusFailure {
    match error {
        QqMusicDirectTrackLikeStatusError::InvalidTrack => TrackLikeStatusFailure::InvalidRequest,
        QqMusicDirectTrackLikeStatusError::AuthenticationRequired => {
            TrackLikeStatusFailure::AuthenticationRequired
        }
        QqMusicDirectTrackLikeStatusError::CredentialRejected => {
            TrackLikeStatusFailure::CredentialRejected
        }
        QqMusicDirectTrackLikeStatusError::RateLimited => TrackLikeStatusFailure::RateLimited,
        QqMusicDirectTrackLikeStatusError::Network => TrackLikeStatusFailure::Network,
        QqMusicDirectTrackLikeStatusError::ServiceUnavailable => {
            TrackLikeStatusFailure::ServiceUnavailable
        }
        QqMusicDirectTrackLikeStatusError::InvalidResponse => {
            TrackLikeStatusFailure::InvalidResponse
        }
        QqMusicDirectTrackLikeStatusError::Replaced => TrackLikeStatusFailure::Replaced,
    }
}

fn map_mutation(
    result: Result<(), LibraryMutationError>,
    desired_state: TrackLikeState,
) -> TrackLikeMutationResult {
    match result {
        Ok(()) => TrackLikeMutationResult {
            confirmed_state: Some(desired_state),
            failure: None,
        },
        Err(error) => failed_mutation(map_error(error)),
    }
}

const fn failed_mutation(failure: TrackLikeMutationFailure) -> TrackLikeMutationResult {
    TrackLikeMutationResult {
        confirmed_state: None,
        failure: Some(failure),
    }
}

const fn map_error(error: LibraryMutationError) -> TrackLikeMutationFailure {
    match error {
        LibraryMutationError::AuthenticationRequired => {
            TrackLikeMutationFailure::AuthenticationRequired
        }
        LibraryMutationError::CredentialRejected => TrackLikeMutationFailure::CredentialRejected,
        LibraryMutationError::NetworkOutcomeUnknown => {
            TrackLikeMutationFailure::NetworkOutcomeUnknown
        }
        LibraryMutationError::ServiceUnavailable => TrackLikeMutationFailure::ServiceUnavailable,
        LibraryMutationError::InvalidRequest => TrackLikeMutationFailure::InvalidRequest,
        LibraryMutationError::InvalidResponseOutcomeUnknown => {
            TrackLikeMutationFailure::InvalidResponseOutcomeUnknown
        }
        LibraryMutationError::Replaced => TrackLikeMutationFailure::ReplacedOutcomeUnknown,
    }
}

#[cfg(test)]
mod tests {
    use provider_api::LibraryMutationError;
    use provider_qqmusic::{QqMusicDirectTrackLikeStatusError, QqMusicTrackLikeStatus};

    use super::{
        TrackLikeMutationFailure, TrackLikeState, TrackLikeStatusFailure, TrackLikeStatusValue,
        begin_track_like_mutation, begin_track_like_status_lookup, map_error, map_mutation,
        map_status, map_status_error,
    };

    #[test]
    fn maps_confirmed_state_and_all_failures() {
        let success = map_mutation(Ok(()), TrackLikeState::Liked);
        assert_eq!(success.confirmed_state, Some(TrackLikeState::Liked));
        assert_eq!(success.failure, None);

        let cases = [
            (
                LibraryMutationError::AuthenticationRequired,
                TrackLikeMutationFailure::AuthenticationRequired,
            ),
            (
                LibraryMutationError::CredentialRejected,
                TrackLikeMutationFailure::CredentialRejected,
            ),
            (
                LibraryMutationError::NetworkOutcomeUnknown,
                TrackLikeMutationFailure::NetworkOutcomeUnknown,
            ),
            (
                LibraryMutationError::ServiceUnavailable,
                TrackLikeMutationFailure::ServiceUnavailable,
            ),
            (
                LibraryMutationError::InvalidRequest,
                TrackLikeMutationFailure::InvalidRequest,
            ),
            (
                LibraryMutationError::InvalidResponseOutcomeUnknown,
                TrackLikeMutationFailure::InvalidResponseOutcomeUnknown,
            ),
            (
                LibraryMutationError::Replaced,
                TrackLikeMutationFailure::ReplacedOutcomeUnknown,
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(map_error(input), expected);
        }
    }

    #[test]
    fn maps_direct_status_and_all_failures() {
        for (input, expected) in [
            (QqMusicTrackLikeStatus::Liked, TrackLikeStatusValue::Liked),
            (
                QqMusicTrackLikeStatus::NotLiked,
                TrackLikeStatusValue::NotLiked,
            ),
            (
                QqMusicTrackLikeStatus::Unknown,
                TrackLikeStatusValue::Unknown,
            ),
        ] {
            let mapped = map_status(Ok(input));
            assert_eq!(mapped.status, Some(expected));
            assert_eq!(mapped.failure, None);
        }

        let cases = [
            (
                QqMusicDirectTrackLikeStatusError::InvalidTrack,
                TrackLikeStatusFailure::InvalidRequest,
            ),
            (
                QqMusicDirectTrackLikeStatusError::AuthenticationRequired,
                TrackLikeStatusFailure::AuthenticationRequired,
            ),
            (
                QqMusicDirectTrackLikeStatusError::CredentialRejected,
                TrackLikeStatusFailure::CredentialRejected,
            ),
            (
                QqMusicDirectTrackLikeStatusError::RateLimited,
                TrackLikeStatusFailure::RateLimited,
            ),
            (
                QqMusicDirectTrackLikeStatusError::Network,
                TrackLikeStatusFailure::Network,
            ),
            (
                QqMusicDirectTrackLikeStatusError::ServiceUnavailable,
                TrackLikeStatusFailure::ServiceUnavailable,
            ),
            (
                QqMusicDirectTrackLikeStatusError::InvalidResponse,
                TrackLikeStatusFailure::InvalidResponse,
            ),
            (
                QqMusicDirectTrackLikeStatusError::Replaced,
                TrackLikeStatusFailure::Replaced,
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(map_status_error(input), expected);
        }
    }

    #[tokio::test]
    async fn cancellation_is_terminal_and_identity_is_redacted() {
        let handle = begin_track_like_mutation(
            "qq-music".into(),
            "track:41001:0:privateTrackMid:privateFileMid".into(),
            TrackLikeState::NotLiked,
        );
        let debug = format!("{handle:?}");
        assert!(!debug.contains("41001"));
        assert!(!debug.contains("privateTrackMid"));
        assert!(handle.cancel());
        assert!(!handle.cancel());

        let result = handle.run().await;
        assert_eq!(result.confirmed_state, None);
        assert_eq!(
            result.failure,
            Some(TrackLikeMutationFailure::CancelledOutcomeUnknown)
        );
    }

    #[tokio::test]
    async fn direct_status_cancellation_is_terminal_redacted_and_netease_is_unsupported() {
        let handle = begin_track_like_status_lookup(
            "qq-music".into(),
            "track:41001:0:privateStatusMid:privateFileMid".into(),
            true,
        );
        let debug = format!("{handle:?}");
        assert!(!debug.contains("41001"));
        assert!(!debug.contains("privateStatusMid"));
        assert!(handle.cancel());
        assert!(!handle.cancel());

        let cancelled = handle.run().await;
        assert_eq!(cancelled.status, None);
        assert_eq!(cancelled.failure, Some(TrackLikeStatusFailure::Cancelled));

        let netease = begin_track_like_status_lookup(
            "netease-cloud-music".into(),
            "track:12345".into(),
            false,
        );
        let unsupported = netease.run().await;
        assert_eq!(unsupported.status, None);
        assert_eq!(
            unsupported.failure,
            Some(TrackLikeStatusFailure::Unsupported)
        );
    }
}
