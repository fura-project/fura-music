use qqmusic_client::{
    Credential, HttpTransport, QqMusicClient, QqMusicTrackLikeState, QqMusicTrackLikeStatus,
    QqTrackLikeWriteDiagnostic, QqTrackLikeWriteProfile,
};

#[derive(Clone, Copy)]
struct ReversiblePublicTarget {
    track_id: u64,
    song_type: u32,
    song_mid: &'static str,
}

// Public catalog identity from upstream fixture, never logged and never
// account-derived. The gate verifies it starts `notLiked` before sending any
// write and restores it to `notLiked` after AddSonglist is confirmed.
const PUBLIC_REVERSIBLE_TARGET: ReversiblePublicTarget = ReversiblePublicTarget {
    track_id: 214_982_607,
    song_type: 0,
    song_mid: "0010JX7W3lWmvS",
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoundtripSummary {
    pub live_add: &'static str,
    pub live_add_readback: &'static str,
    pub live_remove: &'static str,
    pub live_remove_readback: &'static str,
    pub initial_state_restored: &'static str,
}

impl RoundtripSummary {
    pub const fn passed(self) -> bool {
        matches!(
            (
                self.live_add.as_bytes(),
                self.live_add_readback.as_bytes(),
                self.live_remove.as_bytes(),
                self.live_remove_readback.as_bytes(),
                self.initial_state_restored.as_bytes(),
            ),
            (b"PASS", b"PASS", b"PASS", b"PASS", b"PASS")
        )
    }
}

const fn status_label(status: QqMusicTrackLikeStatus) -> &'static str {
    match status {
        QqMusicTrackLikeStatus::Liked => "liked",
        QqMusicTrackLikeStatus::NotLiked => "notLiked",
        QqMusicTrackLikeStatus::Unknown => "unknown",
    }
}

fn format_opt_i64(value: Option<i64>) -> String {
    value.map_or_else(|| "none".to_owned(), |code| code.to_string())
}

fn format_write_line(
    phase: &str,
    diagnostic: &QqTrackLikeWriteDiagnostic,
    pre_state: QqMusicTrackLikeStatus,
    post_state: QqMusicTrackLikeStatus,
    outcome: &str,
) -> String {
    format!(
        "FURA_QQ_TRACK_FAVORITE_GATE phase={phase} profile={} login_family={} http={} \
         global_code={} module_code={} data_code={} data_subcode={} ret_code={} \
         is_80105={} uses_browser_ua={} uses_ag1={} includes_tid_and_utf8={} \
         uses_extended_cookie={} gtk_source={} pre_state={} post_state={} outcome={outcome}",
        diagnostic.profile_id,
        diagnostic.login_family,
        diagnostic.http_status_bucket,
        format_opt_i64(diagnostic.global_code),
        format_opt_i64(diagnostic.module_code),
        format_opt_i64(diagnostic.data_code),
        format_opt_i64(diagnostic.data_subcode),
        format_opt_i64(diagnostic.ret_code),
        diagnostic.is_80105,
        diagnostic.uses_browser_ua,
        diagnostic.uses_ag1,
        diagnostic.includes_tid_and_utf8,
        diagnostic.uses_extended_cookie,
        diagnostic.gtk_source,
        status_label(pre_state),
        status_label(post_state),
    )
}

/// Runs the strictly bounded reversible favorite roundtrip gate:
/// L1 preflight (`notLiked` required) -> L2 single AddSonglist -> L3 readback (`liked`) ->
/// L4 single DelSonglist -> L5 readback (`notLiked` restored).
///
/// Never retries a write, never rotates profiles automatically, and never logs
/// account or Track identifiers.
pub async fn run_reversible_roundtrip<T>(
    client: &QqMusicClient<T>,
    credential: &Credential,
    profile: QqTrackLikeWriteProfile,
) -> RoundtripSummary
where
    T: HttpTransport,
{
    let target = PUBLIC_REVERSIBLE_TARGET;
    let pre_state = match client
        .track_like_statuses(credential, &[target.song_mid])
        .await
    {
        Ok(batch) => batch
            .statuses()
            .first()
            .copied()
            .unwrap_or(QqMusicTrackLikeStatus::Unknown),
        Err(_) => {
            eprintln!(
                "FURA_QQ_TRACK_FAVORITE_GATE phase=L1_preflight profile={} pre_state=unknown outcome=aborted_preflight_error writes=0",
                profile.id()
            );
            return RoundtripSummary {
                live_add: "BLOCKED",
                live_add_readback: "NOT_RUN",
                live_remove: "NOT_RUN",
                live_remove_readback: "NOT_RUN",
                initial_state_restored: "NOT_RUN",
            };
        }
    };

    if pre_state != QqMusicTrackLikeStatus::NotLiked {
        eprintln!(
            "FURA_QQ_TRACK_FAVORITE_GATE phase=L1_preflight profile={} pre_state={} outcome=aborted_not_unliked writes=0",
            profile.id(),
            status_label(pre_state),
        );
        return RoundtripSummary {
            live_add: "BLOCKED",
            live_add_readback: "NOT_RUN",
            live_remove: "NOT_RUN",
            live_remove_readback: "NOT_RUN",
            initial_state_restored: "NOT_RUN",
        };
    }
    eprintln!(
        "FURA_QQ_TRACK_FAVORITE_GATE phase=L1_preflight profile={} pre_state=notLiked outcome=ready writes=0",
        profile.id()
    );

    // L2: Single AddSonglist write (no retry, no profile rotation).
    let (add_result, add_diag) = client
        .set_track_liked_with_profile_detailed(
            credential,
            target.track_id,
            target.song_type,
            QqMusicTrackLikeState::Liked,
            profile,
        )
        .await;

    // L3: Independent direct status readback.
    let add_post = match client
        .track_like_statuses(credential, &[target.song_mid])
        .await
    {
        Ok(batch) => batch
            .statuses()
            .first()
            .copied()
            .unwrap_or(QqMusicTrackLikeStatus::Unknown),
        Err(_) => {
            eprintln!(
                "{}",
                format_write_line(
                    "L2_L3_add",
                    &add_diag,
                    pre_state,
                    QqMusicTrackLikeStatus::Unknown,
                    "add_readback_failed",
                )
            );
            return RoundtripSummary {
                live_add: "BLOCKED",
                live_add_readback: "FAIL",
                live_remove: "NOT_RUN",
                live_remove_readback: "NOT_RUN",
                initial_state_restored: "BLOCKED",
            };
        }
    };

    if add_post != QqMusicTrackLikeStatus::Liked {
        let outcome = if add_diag.is_80105 {
            "add_rejected_80105_unchanged"
        } else if add_post == QqMusicTrackLikeStatus::NotLiked {
            "add_unchanged"
        } else {
            "add_readback_unknown"
        };
        eprintln!(
            "{}",
            format_write_line("L2_L3_add", &add_diag, pre_state, add_post, outcome)
        );
        return RoundtripSummary {
            live_add: "FAIL",
            live_add_readback: if add_post == QqMusicTrackLikeStatus::NotLiked {
                "FAIL"
            } else {
                "BLOCKED"
            },
            live_remove: "NOT_RUN",
            live_remove_readback: "NOT_RUN",
            initial_state_restored: if add_post == QqMusicTrackLikeStatus::NotLiked {
                "PASS"
            } else {
                "BLOCKED"
            },
        };
    }

    let add_outcome = if add_result.is_ok() {
        "confirmed"
    } else {
        "confirmed_by_readback"
    };
    eprintln!(
        "{}",
        format_write_line("L2_L3_add", &add_diag, pre_state, add_post, add_outcome)
    );

    // L4: Single DelSonglist write to restore original state (no retry).
    let (remove_result, remove_diag) = client
        .set_track_liked_with_profile_detailed(
            credential,
            target.track_id,
            target.song_type,
            QqMusicTrackLikeState::NotLiked,
            profile,
        )
        .await;

    // L5: Independent direct status readback confirming initial state restored.
    let remove_post = match client
        .track_like_statuses(credential, &[target.song_mid])
        .await
    {
        Ok(batch) => batch
            .statuses()
            .first()
            .copied()
            .unwrap_or(QqMusicTrackLikeStatus::Unknown),
        Err(_) => {
            eprintln!(
                "{}",
                format_write_line(
                    "L4_L5_remove",
                    &remove_diag,
                    add_post,
                    QqMusicTrackLikeStatus::Unknown,
                    "remove_readback_failed",
                )
            );
            return RoundtripSummary {
                live_add: "PASS",
                live_add_readback: "PASS",
                live_remove: "BLOCKED",
                live_remove_readback: "FAIL",
                initial_state_restored: "BLOCKED",
            };
        }
    };

    if remove_post == QqMusicTrackLikeStatus::NotLiked {
        let remove_outcome = if remove_result.is_ok() {
            "confirmed"
        } else {
            "confirmed_by_readback"
        };
        eprintln!(
            "{}",
            format_write_line(
                "L4_L5_remove",
                &remove_diag,
                add_post,
                remove_post,
                remove_outcome,
            )
        );
        RoundtripSummary {
            live_add: "PASS",
            live_add_readback: "PASS",
            live_remove: "PASS",
            live_remove_readback: "PASS",
            initial_state_restored: "PASS",
        }
    } else {
        let remove_outcome = if remove_diag.is_80105 {
            "remove_rejected_80105_unchanged"
        } else {
            "remove_not_restored"
        };
        eprintln!(
            "{}",
            format_write_line(
                "L4_L5_remove",
                &remove_diag,
                add_post,
                remove_post,
                remove_outcome,
            )
        );
        RoundtripSummary {
            live_add: "PASS",
            live_add_readback: "PASS",
            live_remove: "FAIL",
            live_remove_readback: "FAIL",
            initial_state_restored: "FAIL",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::sync::Mutex;

    use qqmusic_client::{
        Credential, HttpRequest, HttpResponse, HttpTransport, LoginType, QqMusicClient,
        QqMusicTrackLikeStatus, QqTrackLikeWriteProfile,
    };
    use serde_json::{Value, json};

    use super::{
        PUBLIC_REVERSIBLE_TARGET, RoundtripSummary, format_write_line, run_reversible_roundtrip,
    };

    struct SequenceTransport {
        responses: Mutex<VecDeque<HttpResponse>>,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl SequenceTransport {
        fn new(responses: Vec<HttpResponse>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn request_count(&self) -> usize {
            self.requests.lock().expect("requests").len()
        }
    }

    impl HttpTransport for SequenceTransport {
        type Error = Infallible;

        fn execute(
            &self,
            request: HttpRequest,
        ) -> impl std::future::Future<Output = Result<HttpResponse, Self::Error>> {
            self.requests.lock().expect("requests").push(request);
            let response = self
                .responses
                .lock()
                .expect("responses")
                .pop_front()
                .expect("queued fixture response");
            std::future::ready(Ok(response))
        }
    }

    fn credential() -> Credential {
        Credential::new("123456", "W_X_fixture-key", LoginType::WECHAT).expect("fixture cred")
    }

    fn status_response(liked: bool) -> HttpResponse {
        let mut fan_map = serde_json::Map::new();
        fan_map.insert(
            PUBLIC_REVERSIBLE_TARGET.song_mid.to_owned(),
            Value::Bool(liked),
        );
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
            .expect("status json"),
        )
    }

    fn encode_ag1_response(payload: &Value) -> HttpResponse {
        const KEY: [u8; 21] = [
            122, 63, 140, 29, 94, 155, 47, 10, 108, 77, 126, 139, 31, 58, 92, 157, 14, 43, 111, 74,
            129,
        ];
        let bytes = serde_json::to_vec(payload)
            .expect("write json")
            .into_iter()
            .enumerate()
            .map(|(index, byte)| byte ^ KEY[index % KEY.len()])
            .collect();
        HttpResponse::new(200, bytes)
    }

    #[tokio::test]
    async fn roundtrip_gate_executes_exact_five_requests_and_restores_initial_state() {
        let client = QqMusicClient::new(SequenceTransport::new(vec![
            status_response(false),
            encode_ag1_response(
                &json!({"code": 0, "playlist": {"code": 0, "data": {"retCode": 0}}}),
            ),
            status_response(true),
            encode_ag1_response(
                &json!({"code": 0, "playlist": {"code": 0, "data": {"retCode": 0}}}),
            ),
            status_response(false),
        ]));

        let summary = run_reversible_roundtrip(
            &client,
            &credential(),
            QqTrackLikeWriteProfile::WebSignedBrowser,
        )
        .await;

        assert!(summary.passed());
        assert_eq!(client.transport().request_count(), 5);
    }

    #[tokio::test]
    async fn roundtrip_gate_aborts_before_write_if_preflight_already_liked() {
        let client = QqMusicClient::new(SequenceTransport::new(vec![status_response(true)]));

        let summary = run_reversible_roundtrip(
            &client,
            &credential(),
            QqTrackLikeWriteProfile::WebSignedBaseline,
        )
        .await;

        assert!(!summary.passed());
        assert_eq!(
            summary,
            RoundtripSummary {
                live_add: "BLOCKED",
                live_add_readback: "NOT_RUN",
                live_remove: "NOT_RUN",
                live_remove_readback: "NOT_RUN",
                initial_state_restored: "NOT_RUN",
            }
        );
        assert_eq!(client.transport().request_count(), 1);
    }

    #[tokio::test]
    async fn roundtrip_gate_stops_on_80105_unchanged_without_extra_write_or_secret_leak() {
        let client = QqMusicClient::new(SequenceTransport::new(vec![
            status_response(false),
            encode_ag1_response(
                &json!({"code": 0, "playlist": {"code": 80_105, "data": {"retCode": 0}}}),
            ),
            status_response(false),
        ]));

        let summary = run_reversible_roundtrip(
            &client,
            &credential(),
            QqTrackLikeWriteProfile::WebSignedBaseline,
        )
        .await;

        assert!(!summary.passed());
        assert_eq!(summary.live_add, "FAIL");
        assert_eq!(summary.live_remove, "NOT_RUN");
        assert_eq!(summary.initial_state_restored, "PASS");
        assert_eq!(client.transport().request_count(), 3);

        // Verify diagnostic line contains zero identifiers or secrets.
        let (_, diag) = QqMusicClient::new(SequenceTransport::new(vec![encode_ag1_response(
            &json!({"code": 0, "playlist": {"code": 80_105, "data": {"retCode": 0}}}),
        )]))
        .set_track_liked_with_profile_detailed(
            &credential(),
            PUBLIC_REVERSIBLE_TARGET.track_id,
            PUBLIC_REVERSIBLE_TARGET.song_type,
            qqmusic_client::QqMusicTrackLikeState::Liked,
            QqTrackLikeWriteProfile::WebSignedBaseline,
        )
        .await;
        let line = format_write_line(
            "L2_L3_add",
            &diag,
            QqMusicTrackLikeStatus::NotLiked,
            QqMusicTrackLikeStatus::NotLiked,
            "add_rejected_80105_unchanged",
        );
        for forbidden in [
            "123456",
            "W_X_fixture-key",
            PUBLIC_REVERSIBLE_TARGET.song_mid,
            "214982607",
        ] {
            assert!(!line.contains(forbidden), "leaked {forbidden} in {line}");
        }
        assert!(line.contains("is_80105=true"));
        assert!(line.contains("module_code=80105"));
    }
}
