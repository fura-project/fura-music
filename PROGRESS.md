---
execution:
  mode: HUMAN_DIRECTED
  work_domain: MIXED
  state: HUMAN_REVIEW
  acceptance_milestone: HD_039_QQ_TRACK_FAVORITE_PRODUCTION_PROMOTION
  active_workstream: QQ_TRACK_FAVORITE_PRODUCTION_AND_COMPATIBILITY
  current_task: VERIFY_QQ_TRACK_FAVORITE_LIVE_REVERSIBLE_ROUNDTRIP_AND_UI_SYNC
  next_action: RUN_HUMAN_OPERATED_DISPOSABLE_QQ_FAVORITE_ROUNDTRIP_GATE
---

# Current State

- **2026-12-05 Offline quality gate Rust 1.97.1 baseline & strict clippy fix:**
  Fixed CI `Offline quality gate` failures introduced by `414cf4e` against the pinned `RUST_BASELINE_VERSION: 1.97.1` toolchain and workspace `clippy::pedantic` (`-D warnings`):
  - `crates/qqmusic-client/src/track_likes.rs`: replaced unstable `Option::map_or_default` (`E0658`, `result_option_map_or_default`, stabilized post-1.97.1) with `Option::map_or_else(Vec::new, ...)`.
  - `crates/provider-qqmusic/src/lib.rs`: replaced suboptimal `Duration::from_secs(120)` / `Duration::from_secs(60)` with `Duration::from_mins(2)` / `Duration::from_mins(1)` (stable since Rust 1.91.0), removed unused test helper `TrackLikeTransport::signed`, and annotated `track_like_mutation_enforces_readback_truth_and_80105_semantics` with `#[allow(clippy::too_many_lines)]`.
  - `crates/qqmusic-client/tests/support/track_favorite_roundtrip_gate.rs`, `crates/qqmusic-client/tests/live_qq_type2_refresh_gate.rs`, `crates/qqmusic-client/tests/live_wechat_refresh_gate.rs`: added doc backticks around `AddSonglist` / `DelSonglist`, replaced 3 `single_match_else` `match` blocks with `let Ok(batch) = ... else`, and annotated `run_reversible_roundtrip` with `#[allow(clippy::too_many_lines)]`.
  - **Verification (full `Offline quality gate` mirror):** `scripts/ci/*` & `packaging/linux/test_appimage_tools.sh` (all passed), `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` (0 warnings on `clippy 0.1.97`), `cargo clippy --locked -p qqmusic-client --features track-like-status-research --all-targets -- -D warnings`, `cargo test --locked --workspace --all-targets`, `cargo test --locked -p qqmusic-client --features track-like-status-research --all-targets`, `dart format --output=none --set-exit-if-changed lib test integration_test packages` (318 files, 0 changed), `dart analyze` (0 issues), full `flutter test --no-pub` (**1,212/1,212 passed**).

- **2026-11-30 Global MD3 decorative icon/spinner cushion cleanup:**
  Removed unnecessary circular/box background cushions that were added to shared global widgets and affected all themes (including default Material 3):
  - `MusicLoadingPanel` & `MusicContentStatePanel` (`apps/flutter/lib/catalog/music_content_state.dart`): stripped the `64x64` circular `DecoratedBox` behind `CircularProgressIndicator` (visible as a dark disc in Comments/loading dialogs) and behind empty/error state icons; restored direct native MD3 `32dp` spinner and `44dp` `onSurfaceVariant` icon.
  - `MusicArtworkPlaceholder` (`apps/flutter/lib/catalog/music_artwork_placeholder.dart`): removed the inner circular medallion and concentric outer ring `Container`s on medium/large placeholders while preserving proportional icon scaling, explicit `iconSize` clamping, and Hero `Alignment(0, -0.18)` spotlight positioning.
  - Settings rows & compact category tiles (`apps/flutter/lib/settings/settings_page.dart`): removed the `40x40` rounded-square icon boxes in `_buildSettingsIconBadge` and `_CompactSettingsMenuTile`, restoring clean `24dp` `onSurfaceVariant` icons and adjusting `_fitsInline` chrome allowance (`148 -> 132`).
  - Login/status panel icon (`apps/flutter/lib/app.dart`): simplified `_PanelIcon` from a `56x56` `primaryContainer` box to a clean `32dp` `colors.primary` icon.
  - **Verification:** `dart format --output=none --set-exit-if-changed` (6 files, 0 changed), `dart analyze` (0 issues), `flutter test` across `test/catalog/music_artwork_placeholder_test.dart`, `test/catalog/music_content_state_test.dart`, `test/settings/`, `test/comments/`, `test/theme/editorial_theme_test.dart`, `test/home/home_spotlight_preload_test.dart`, `test/search/track_search_page_test.dart`, and `test/widget_test.dart` (**303/303 passed**).

- **2026-11-29 HD-039 QQ Music Track Favorite production promotion & write compatibility validation:**
  Promoted `music.musicasset.SongFavRead / IsSongFanByMid` into production QQ
  Heart resolution and upgraded single-track favorite mutations (`dirId = 201`)
  to a preflight + single-write + mandatory-readback state machine with
  write-only compatibility profiles (`C0`–`C4`) and opt-in Human-operated
  reversible live acceptance gates:
  1. **Workstream A (Direct Status Production Promotion & Foreground Heart):**
     Promoted `crates/qqmusic-client/src/track_like_status.rs` out of
     research-only with `.follow_redirects(false)` and `429`/`2001` rate-limit
     mapping (while keeping offline `IsSongFanById` strictly behind
     `track-like-status-research`); added generation-scoped, mutation-revision-fenced,
     bounded (`512` entries, `120s` TTL) in-memory caching and per-MID
     single-flight (`tokio::sync::watch` + RAII drop guard) in
     `QqMusicProvider::direct_track_like_status` / `direct_track_like_statuses`;
     exposed one minimal cancellable single-use Bridge handle
     (`TrackLikeStatusHandle` / `begin_track_like_status_lookup`, FRB 2.13.0
     codegen clean with 0 orphaned files); wired `RustTrackLikeStatusGateway`
     (QQ-only, `null` for NetEase) into `TrackLikePresentationController` with
     strict precedence (`confirmed override -> warm exact snapshot -> bounded direct status`),
     same-generation conflict blocking (`unknown` + `outcome=conflict` diagnostic),
     immediate `confirming` readback on `outcomeUnknown`, Heart availability
     decoupled from `UserLibraryStage.error` and 12-page Liked Songs scans, and
     `NowPlayingBar` / `MusicTrackRow` `confirming` + `retryResolve` wiring.
  2. **Workstream B (Favorite Write Compatibility Matrix & 9-Step Mutation Machine):**
     Implemented write-only `QqTrackLikeWriteProfile` (`C0` `WebSignedBaseline`
     frozen as `PRODUCTION_ACTIVE`, `C1` write-only browser UA, `C2` `tid: 0` +
     `bFmtUtf8: true`, `C3` captured `euin` cookie without fabricating browser
     cookies, `C4` modern `ct = "11"` / `cv = 13020508`), deterministic
     `QqWebCsrfTokens` (`QqGtkSource::MusicKey`), secret-free
     `QqTrackLikeWriteDiagnostic` and `inspect_track_like_request_shape`, and
     upgraded `QqMusicProvider::set_track_liked` / `set_track_liked_with_profile`
     to execute preflight `IsSongFanByMid` -> zero-write no-op / preflight abort
     -> generation verification & pre-write cache eviction -> at most **one**
     write (0 retries, 0 auto profile rotation) -> mandatory post-write
     `IsSongFanByMid` readback, preserving login credentials on `80105`, `2000`,
     and `2001`/`429`. Added opt-in Debug-only `#[ignore]`d reversible roundtrip
     gates (`bounded_disposable_qq_track_favorite_roundtrip_gate` and
     `bounded_disposable_wechat_track_favorite_roundtrip_gate`) selectable via
     `FURA_QQ_TRACK_FAVORITE_PROFILE=c0..c4`. Global `QqProtocolProfile::Web`
     User-Agent, playback/MPRIS, Radar, search, and NetEase remain untouched.
  - **Verification:** `cargo fmt --all -- --check`, strict `cargo clippy -D warnings`
    on `qqmusic-client` (default & `track-like-status-research`),
    `provider-qqmusic`, and `rust_lib_flutterustmusic --no-deps` (0 warnings),
    `cargo test --workspace --all-targets` (**853 passed, 0 failed, 39 ignored**
    across 45 suites), `cargo test -p qqmusic-client --features track-like-status-research --all-targets`
    (**281 passed, 0 failed, 28 ignored** across 16 suites), `dart format` clean,
    `dart analyze` (0 errors, 0 warnings, 0 new lints), full `flutter test --no-pub`
    (**1,210/1,210 passed** before final 2 concurrency-fencing tests, followed by
    clean re-run of affected Flutter library/gateway/controller/playback suites
    including both new tests), `python3 scripts/ci/audit_privacy_hygiene.py`,
    `python3 scripts/ci/test_privacy_audits.py` (50 run, 48 ok, 2 skipped), and
    `git diff --check`.
  - **Pending Human Gate (`HUMAN_REVIEW`):** Real QQ cloud reversible write
    acceptance (`LIVE_ADD`, `LIVE_ADD_READBACK`, `LIVE_REMOVE`,
    `LIVE_REMOVE_READBACK`, `INITIAL_STATE_RESTORED`) and real-account live UI
    Heart sync remain `NOT_RUN` because no real signed-in QQ account exists in
    this environment. [Production promotion & write compatibility audit](docs/research/qqmusic-track-like-production-2026-11-29.md).

- **2026-11-25 HD-038 collection search completeness, historical track identity & Radar convergence:**
  Decoupled collection data reading, search coverage, list rendering virtualization,
  and playback Queue continuation inside existing owners without introducing a
  generic `CollectionManager`, second account cache, or external index dependency:
  1. **Workstream A (Collection Search & Shared Cache Hardening):** Added read-only
     `CachedPlaylistTrackPagesGateway` over validated contiguous shared pages in
     `TrackLikePresentationController`, `PagedTracksController.requestSearchCoverage`
     (synchronous zero-HTTP warm-cache drain + bounded progressive remote scan up to
     50 pages without the old 2-page / 20-match cutoff), and active-tab/query-replacement
     lifecycle fixes across `LikedSongsPage`, `RecentPlaysPage`, and `UserLibraryPage`.
     Fixed 4 shared-cache defects in `TrackLikePresentationController` (refresh/mutation
     revision fences against late non-cooperative Futures, unified `isValidRawOffsetPage`
     + provider validation, immediate `_sharedPages` invalidation on every confirmed
     mutation, and accurate `networkRequests` diagnostic accounting). Optimized
     `PlaylistTrackSearchIndex` (`collectionGeneration` O(1) append fast path, single-pass
     normalization, reusable 3-row `Uint8List(65)` Damerau-Levenshtein; 50k incremental
     append 5,667 ms -> 733 ms, 7.7x faster; 1,117-track warm search 4.9 ms / 0 extra HTTP).
  2. **Workstream B (Historical Track Identity & Calm Partial-Result Presentation):**
     Added 6-way `SongMidFailureReason` classification and `QqMusicOmittedTrackCandidate`
     in `crates/qqmusic-client/src/playlist_detail.rs` while preserving numeric
     `(track_id, song_type)` membership independently; built exact
     `music.pf_song_detail_svr/get_song_detail_yqq` (`song_id: u64`) lookup in
     `crates/qqmusic-client/src/track_detail.rs` + opt-in 2-request anonymous gate
     `crates/qqmusic-client/tests/live_track_detail.rs` (not executed automatically) and
     bounded single-flight session-scoped `QqMusicProvider::recover_omitted_tracks`
     (`MAX_OMITTED_TRACK_RECOVERY_BUDGET = 3`, strict `(id, song_type, safe_mid)` check,
     non-blocking on production playlist reads). Replaced reddish `tertiaryContainer`
     styling in `PartialResultsNotice` with calm neutral surface across Material 3 and
     Magazine Editorial, added collection-scoped search copy (`collectionSearchPartialNotice`),
     and prevented repeated live-region announcements on query replacement.
  3. **Workstream C (Radar Fill, Session Sharing & Playback Modes):** Serialized
     `RadarController` initial prefetch into `_appendPump`, raised Discover Radar initial
     fill to `initialPrefetchTarget: 30, maxInitialPrefetchPages: 3` (keeping Home preview
     at 1 page), shared per-refresh pending/resolved pages via ref-counted `_RadarSessionPages`
     across `RadarController` and detached `CollectionPlaybackSource` with exact cross-page
     dedup, decoupled `QueuePlaybackController.replaceAndPlayCollection` initial fill from
     slow first-track media resolution (20/30/50 tracks filled in 33/44/66 ms while 120 ms
     media resolution remained pending), separated bounded initial Queue fill (allowed in
     Shuffle / Repeat One / Repeat All) from ongoing `sequential && repeat-off` continuation
     while preserving `_collectionSource` across mode toggles, and updated Rust
     `PlaybackQueue::extend` to mix appended tracks into the unplayed shuffle tail without
     disturbing the played prefix.
  - **Verification:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
    `cargo test --workspace --all-targets` (**833 passed, 0 failed, 37 ignored** across 45 suites),
    `dart format --output=none --set-exit-if-changed lib test integration_test` (317 files, 0 changed),
    `dart analyze` (0 issues), full `flutter test` (**1,198/1,198 passed**, including S01–S10,
    R01–R10, P01–P06, 7A–7D, Section 13 layout/theme/announcement checks, and adversarial concurrency/mutation/reuse regressions), `flutter build linux --release --no-pub`,
    synthetic Linux runtime `integration_test/linux_playback_reliability_test.dart -d linux`
    (2/2 passed: libmpv + real Rust Queue + direct MPRIS), `python3 scripts/ci/test_privacy_audits.py`
    (49 passed, 1 macOS-only skip), and `git diff --check`. Live QQ track-detail / offset-400
    probes and real-device/UI visual checks remain `HUMAN_REVIEW`.
    [Convergence research archive](docs/research/collection-loading-search-convergence-2026-11-25.md).

- **2026-11-24 QQ real-data and Linux desktop compatibility:** The live
  Liked Songs partial notice came from a display row rejected at SongMid
  validation with exact membership retained. The separate whole-page
  deserialization defect and QQ comment terminal-total mismatch reproduced
  offline and have regressions. Linux direct MPRIS passed live D-Bus with
  MediaKit and the installed Plasma consumer. GTK activation restored the
  same XWayland window. Native GNOME card and protected-CDN artwork evidence
  remains open. [Redacted evidence](docs/research/qq-real-data-linux-mpris-2026-11-24.md).

- **2026-11-24 HD-037 playback stack convergence:** MediaKit is the sole
  production music engine. Android, Windows and macOS use
  `flutter_media_session` 3.2.1. The Linux D-Bus probe confirmed Track-path
  loss, static progress and a Volume-write failure in the upstream candidate.
  Linux retains direct Fura MPRIS and iOS retains AudioService for its existing
  controls pending projection-only AVAudioSession support. Local Linux
  playback, MPRIS and package launch checks and ARM64 Android Debug/Release
  builds passed. Physical Android and Apple and native Windows acceptance
  remain open.
  [Convergence audit](docs/research/playback-stack-convergence-2026-11-24.md).

- **2026-11-20 Human-directed UI / Artwork `gaplessPlayback` continuity, stale `_overlayPageActive` fix, and Expanded Now Playing palette retention + next-track lookahead (`apps/flutter/lib/catalog/music_artwork_network.dart`, `artist_artwork.dart`, `apps/flutter/lib/library/user_library_page.dart`, `apps/flutter/lib/playback/expanded_now_playing_page.dart`, `now_playing_bar.dart`, and continuity/list artwork sites across `lib/`):**
  Fixed the 3 preloading/smooth-loading interaction issues surfaced by the full `f477d05` regression audit without disturbing unrelated logic:
  1. **Restored `gaplessPlayback: true` Continuity in `musicArtworkFrameBuilder` (`lib/catalog/music_artwork_network.dart`):**
     Added opt-in `preservePreviousFrame: true` using `_childHasDecodedFrame(child)` (unwrapping `Semantics` around `RawImage(image != null)`) so single-slot continuity surfaces (`_NowPlayingArtwork`, `_ExpandedArtwork`, `_AlbumArtwork`, `RankingArtwork`, sidebar account avatar, `PlaylistDetailPage` header, and `ArtistPage._ArtistHeader`) retain the previous decoded frame during a source refresh for the same item. Commit `9fb4565` scopes the item-specific image state by identity so a different track or collection gets its own frame, while setting `gaplessPlayback: false` on index-keyed/item-replacing list and grid tiles to prevent stale-cover bleed.
  2. **Fixed Stale `_overlayPageActive` in `UserLibraryPage` (`lib/library/user_library_page.dart`):**
     Computed `HomePage.active` and `RecentPlaysPage.active` from the current frame's `_hasOverlayPage` instead of `_overlayPageActive` (mutated 35 lines later), restoring immediate Home spotlight preloading/auto-rotation and Recent Plays `PlaylistScrollPrefetch` upon returning from detail routes and pausing Home background timers while `ExpandedNowPlayingPage` is open.
  3. **Retained Previous Palette During Uncached Track Switch + 1-Track Lookahead (`lib/playback/expanded_now_playing_page.dart`, `lib/library/user_library_page.dart`):**
     Preserved the previous `_artworkColorScheme` while an uncached track's palette resolves (with clean fallback to `baseTheme.colorScheme` on `null`/blank/failed artwork so stale colors never stick) and added bounded 1-track lookahead artwork/palette prefetch for the next sequential queued track (`_nextQueuedArtworkUri`).
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/` (305 files, 0 changed), `dart analyze` (0 issues), `git diff --check`, and full `flutter test` suite pass. The combined checkout after the `9fb4565` artwork fixes passed **1,152** Flutter tests. State: **HUMAN_REVIEW**.

- **2026-11-20 Human-directed UI / Unified modern artwork placeholder system & Home Hero preload-before-switch fix (`apps/flutter/lib/catalog/music_artwork_placeholder.dart`, `music_artwork_network.dart`, `artist_artwork.dart`, `music_track_tile.dart`, `apps/flutter/lib/home/home_page.dart`, and all artwork/avatar placeholder call sites across `lib/`):**
  1. **Unified Responsive Artwork Placeholder System (`MusicArtworkKind`, `MusicArtworkPlaceholder`, `MusicArtworkPlaceholder.avatar`):**
     Replaced inconsistent legacy Material 2/mixed placeholder icons (`Icons.new_releases_outlined`, `Icons.album_outlined`, `Icons.today_rounded`, `Icons.leaderboard_rounded`) and harsh gradients across 18 artwork/avatar widgets with a single size-responsive placeholder component (direct rounded icon for `< 76px`, framed circular medallion for `76–179px`, concentric archival/tonal medallion rings for `>= 180px` with upward Hero-scrim clearance, `FittedBox`-guarded avatar initials with blank fallback, and clamped icon sizing across collapsing headers) that adapts cleanly to both Material 3 and Magazine Editorial light/dark themes.
  2. **Home Hero Preload-Before-Switch Fix (`startMusicArtworkPreload`, `MusicArtworkPreloadOutcome`, `_HomePageState`):**
     Diagnosed why the Home Hero banner switched first and flashed a placeholder before loading: `_HomePageState` never pre-warmed spotlight candidate covers in `ImageCache`, `_moveSpotlight` mounted a brand-new keyed `AnimatedSwitcher` child immediately (`gaplessPlayback` does not bridge distinct children), and `musicArtworkFrameBuilder` painted the opaque placeholder on frame 1 while downloading. Added `startMusicArtworkPreload` (`loaded` / `failed` / `cancelled` outcomes so cancellations never poison `_failedSpotlightUris`), proactive adjacent-first candidate warming (bounded concurrency `2`), synchronous warm-hit switching with zero placeholder flash, bounded `spotlightPreloadTimeout` (1500ms) deferred switching when decoding is still in flight, timer/progress-bar resynchronization, and memory-pressure / tab-resume / controller-swap cache re-warming.
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/` (304 files, 0 changed), `dart analyze` (0 issues), full `flutter test` suite (**1,153/1,153 passed**, including new `test/catalog/music_artwork_placeholder_test.dart` and `test/home/home_spotlight_preload_test.dart`), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-20 Human-directed UI & CI / Cargo 1.100 privacy audit test fix (`1c5ee54`) + switchable Magazine Editorial ("杂志文艺") theme across Light & Dark modes (`apps/flutter/lib/theme/editorial_theme.dart`, `material_theme.dart`, `apps/flutter/lib/settings/app_settings.dart`, `app_settings_store.dart`, `settings_page.dart`, `apps/flutter/lib/library/user_library_page.dart`, `music_track_row.dart`, `liked_songs_page.dart`, `playlist_detail_page.dart`, `apps/flutter/lib/home/home_page.dart`, `apps/flutter/lib/playback/expanded_now_playing_page.dart`, `now_playing_bar.dart`, `apps/flutter/lib/lyrics/lyric_panel.dart`, `apps/flutter/lib/album/album_page.dart`, `apps/flutter/lib/artist/artist_page.dart`, `apps/flutter/lib/discover/ranking_page.dart`, `recommended_playlists_page.dart`, `apps/flutter/lib/search/track_search_page.dart`, `apps/flutter/lib/adaptive_side_sheet.dart`, `apps/flutter/test/theme/editorial_theme_test.dart`):**
  1. **CI Fix (`1c5ee54` — `scripts/ci/test_privacy_audits.py`):**
     Fixed `test_real_cargo_preserves_encoded_flags_in_target_fingerprint_and_cdylib` for Cargo 1.100's new `build-dir` fingerprint path depth by pinning `CARGO_BUILD_BUILD_DIR=str(target_dir)` and locating both `lib-privacy_probe.json` and the built `cdylib` directly under `target/<host>/release` (`49 tests run, 48 ok, 1 macOS-only skip`).
  2. **Persisted `AppVisualStyle` (`material` / `editorial`) & Settings → Appearance Switcher:**
     Added backwards-compatible `visualStyle` persistence in `AppSettings` / `AppSettingsStore` (defaulting to Material 3 so all existing behavior and tests remain untouched), localized `en`/`zh` strings (`app_en.arb`, `app_zh.arb`), and an interactive visual-style card selector with non-text-scaling miniature previews in `SettingsPage`.
  3. **Magazine Editorial Theme System & Surface Craft (`MusicEditorialTheme`, `buildEditorialTheme`):**
     Designed archival linen paper (`#FAF8F4` / `#171513`) Light and warm espresso charcoal (`#141210` / `#F2EDE4`) Dark palettes, offline cross-platform Latin + CJK serif typography stack, WCAG AA `snackBarTheme`, `segmentedButtonTheme`/`tabBarTheme`/`chipTheme`/`tooltipTheme`, and `4px` foreground-bordered (`DecorationPosition.foreground`) architectural geometry across desktop/compact navigation (`01` Home masthead `今日乐志`/`Daily Editorial`, vertical edge indicator sidebar), collections/track tables (clock duration icon, hairline dividers, gallery covers), Settings cards, and Expanded Now Playing (archival canvas, gallery-shadowed square cover, large pill-free Editorial Serif lyrics, razor-thin `2px` seekbar & solid-ink play/pause control).
  - **Verification:** `python3 scripts/ci/test_privacy_audits.py` (48 ok, 1 skip), `dart format --output=none --set-exit-if-changed lib/ test/` (301 files, 0 changed), `dart analyze` (0 issues), full `flutter test` suite (**1,137/1,137 passed**, including 19 new Editorial theme/layout/contrast tests in `test/theme/editorial_theme_test.dart`), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-19 Human-directed UI / Expanded Now Playing open-page jank & 60–120 FPS rebuild storm fix (`apps/flutter/lib/playback/track_playback_controller.dart`, `queue_playback_controller.dart`, `now_playing_bar.dart`, `expanded_now_playing_page.dart`, `apps/flutter/lib/lyrics/lyric_controller.dart`, `lyric_panel.dart`, `apps/flutter/lib/library/user_library_page.dart`, `playlist_detail_page.dart`, `apps/flutter/lib/discover/recommended_playlists_page.dart`):**
  Diagnosed and fixed the open-page stutter on Expanded Now Playing (`现在打开歌曲详情页面会有卡顿问题 查找一下是不是修改样式把什么逻辑覆盖掉了` -> `请尝试修复`):
  1. **Eliminated 60–120 FPS Rebuild Storm & High-Frequency FFI Calls:**
     Introduced separate non-position `stateListenable` / `positionMsListenable` channels on `TrackPlaybackController`, `QueuePlaybackController`, and `LyricController` (ensuring all controller fields mutate before firing position listeners), coalesced double `notifyListeners()` in `QueuePlaybackController._onPlaybackChanged`, switched `RecommendedPlaylistsPage`, `PlaylistDetailPage`, `_CompactPlayerOverlay`, and `_ExpandedNowPlayingPageState` to `currentTrackListenable`, isolated `NowPlayingBar` position updates strictly to `_PlaybackProgress` and `LyricPanel` word-progress updates to active `_LyricLine`s (precomputing `segmentsComposeLine`), and throttled `UserLibraryPage._onQueuePlaybackChanged` calls to `_homeController.observePlayback(...)` without per-tick heap allocations.
  2. **Added `RepaintBoundary` Isolation & Fixed Frame-0 Transition Clock Starvation:**
     Refactored `_ExpandedNowPlayingRouteTransitionState` (`user_library_page.dart`) to drive `_detailVisible`/`_baseCovered` via `addStatusListener` instead of per-tick `AnimatedBuilder`, wrapped `widget.base` in `TickerMode` + `RepaintBoundary` and `widget.detail` inside `SlideTransition` with `RepaintBoundary`, deferred `_controller.forward()` by 1 frame after mounting `detail` so Frame-0 layout/rasterization does not consume `Easing.emphasizedDecelerate`'s initial displacement, separated `_ExpandedNowPlayingBackdrop`'s static gradient + `CustomPaint(isComplex: true)` into a sibling `RepaintBoundary`, and wrapped `_ExpandedArtwork` in a `RepaintBoundary`.
  3. **Snapped Initial Lyric Positioning & Offloaded Cold-Cache Palette Clustering:**
     Updated `_LyricContentState` (`lyric_panel.dart`) to snap initial mount positioning via `jumpTo` / `ensureVisible(duration: Duration.zero)`, fixed `_estimateLineOffset` to exclude offscreen `cacheExtent` rows and hoist `Scrollable` lookup out of the per-item loop, skipped intro scrolling at offset `0`, offloaded `_extractDualRoleArtworkScheme` Oklab clustering to `Isolate.run` with a 256-entry sRGB-to-linear `Float64List` LUT, cleared failed prefetch markers in `_prefetchExpandedNowPlayingPalette` so failed prefetches retry, and avoided 240ms full-subtree `AnimatedTheme` rebuilds on initial cold-cache palette arrival while keeping `AnimatedTheme` for track switches.
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/` (299 files, 0 changed), `dart analyze` (0 issues), full `flutter test` suite (**1,118/1,118 passed**, including 11 dedicated performance regression tests in `test/playback/now_playing_performance_regression_test.dart`), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-19 Human-directed CORE / Linux embedded WebView dependency:**
  Hosted package runs 35 and 36 on `d10c9565` built the AppImage. Both
  verification environments failed with `USER_NAMESPACE_UID_MAP_DENIED`
  before artifact download or launch. The older runner linked
  `webview_all_linux`, which linked WebKitGTK and JavaScriptCoreGTK.
  AppRun used an outer mount namespace to relocate WebKit process helpers.
  Flutter 3.47.1 now selects the direct Linux-only Dart implementation in
  the local candidate. Its platform interface rejects embedded WebView use.
  Linux official-Web login still takes the installed Chromium route.
  Android, Apple, and Windows retain their prior plugin selection. The
  Linux Release bundle and generated graph exclude the native plugin, and
  the packaging gates reject a return of its ELF dependency chain.
  AppRun executes directly with the existing GTK and media paths. Local
  Ubuntu 24.04, Fedora 43, and Arch native packages passed install, first
  frame, MPRIS, synthetic playback, reinstall, and removal. The candidate
  AppImage is 124,238,328 bytes, down from run 36's 168,376,824. Its extracted
  AppDir is 401,011,199 bytes, down from 539,787,660. The complete AppDir
  audit checked 416 ELFs. Both default-permission Ubuntu and Fedora clean
  rooms passed checksum, extraction, ELF and privacy audit, first frame,
  MPRIS, and local WAV playback through their packaged libmpv. An isolated
  Ubuntu Secret Service accepted synthetic write/read/clear through both
  the system and bundled libsecret. The hosted candidate workflow has not
  been run.
  See [Linux development packages](docs/development/cross-platform-test-packages.md).

- **2026-11-17 Human-directed CORE / NetEase Desktop EAPI session V1:**
  The previous Official-Web/WEAPI production path had no proven refreshable
  credential family, so a definitive authenticated rejection eventually
  required reauthentication. Fura now models Credential V3 with explicit
  `official_web` and `desktop_eapi` families; V1/V2 migrate only to
  `official_web`, and no family is guessed or implicitly converted. Native
  NetEase login now uses the independently evidenced type-3 Desktop/EAPI QR
  contract with one separately persisted Fura-owned installation identity.
  Official Web remains an explicitly labelled compatibility fallback and never
  enters EAPI continuation.

  One disposable Human-operated gate completed with exactly one QR login, one
  EAPI refresh and one same-account verification. Login issued independent
  `MUSIC_U`, `MUSIC_R_U`, `__csrf` and `NMTID`; refresh deliberately omitted R
  from the request, was accepted, rotated U/R/CSRF and produced a locally
  next-refreshable candidate; same-account verification accepted it. There was
  no retry, alternate route, Vault access, profile rotation or secret-bearing
  diagnostic. Production construction now enables the existing continuation
  owner only for `desktop_eapi`. Current/staged durable rotation,
  publish-before-commit, generation dominance, startup/resume recovery,
  safe-read retry-once and mutation no-replay remain unchanged. This proves one
  current disposable session, not months-long soak or universal account/client
  compatibility. Locked all-target NetEase Client, Provider and Bridge suites,
  the feature-gated Bridge binary test, 135 Flutter authentication tests, the
  124-test Shell/Widget suite, Rust/Dart formatting, Dart analysis, production
  NetEase strict Clippy, privacy hygiene and whitespace checks pass. Bridge
  strict Clippy is clean when the already-recorded unrelated QQ
  `doc_markdown` warning is excluded; the unmodified QQ warning remains the
  only strict invocation blocker. See
  [the bounded protocol and production record](docs/research/netease-desktop-eapi-session-v1.md).

- **2026-11-17 Human-directed UI / Settings page MD3 card separation, 3-zone row hierarchy, tonal selector pills, and inner selectable color-source cards (`apps/flutter/lib/settings/settings_page.dart`, `apps/flutter/lib/library/user_library_page.dart`, `apps/flutter/test/settings/settings_material_controls_test.dart`):**
  Addressed the Human visual review directive (`你不觉得现在设置页依然没有md味道吗 像自己拼出来的 也不像常规设置` -> `我觉得这个架构没问题吧 毕竟以后设置多起来就是这样 但是你不觉得各个选项在一起像一大坨吗`):
  1. **Independent Setting Cards with Breathing Room (`_SettingsGroup`, `_SettingsCard`, `_CompactSettingsMenu` in `apps/flutter/lib/settings/settings_page.dart`):**
     Replaced the monolithic multi-row block (`0px` gap + hairline `Divider`) with independent `16dp` rounded `surfaceContainerLow` setting cards separated by `12dp` vertical spacing (and `10dp` vertical spacing between category cards in `_CompactSettingsMenu` and `8dp` in `_SettingsSearchDelegate`).
  2. **3-Zone MD3 Row Hierarchy & Tonal Selector Pill (`_buildSettingsIconBadge`, `_SettingsChoiceTile`, `_SettingsColorDisclosure`, `_buildSettingsSubtitle`):**
     Added a `40x40` (`12dp` radius) tonal icon badge on the left, a `w600` setting title + supporting description subtitle in the center, and a distinct `12dp` rounded tonal selector pill (`surfaceContainerHigh` at rest, `secondaryContainer` when active, anchored cleanly via `Positioned.fill` `PopupMenuButton` and content-hugging `Align` when stacked at narrow/`2.0x` text scales) on the right.
  3. **Separated Inner Radio Cards & Recessed Palette Bar in `_SettingsColorDisclosure` + Section Header De-duplication:**
     Separated `settings-color-source-system` and `settings-color-source-brand` into individual `12dp` rounded selectable cards (`8dp` gap, highlighted `secondaryContainer` fill + `primary` border when selected) above a recessed `surfaceContainer` footer bar pairing availability copy with `settingsPalettePreviewLabel` + `settings-color-palette-preview`. Rendered `.arb` section body descriptions under desktop section titles, fixed Playback section/row title duplication (`播放` / `音频质量` / `歌词辅助内容`), and removed the duplicate `_SidebarSectionLabel` in `_DesktopSettingsSidebar` (`apps/flutter/lib/library/user_library_page.dart`).
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/`, `dart analyze` (0 issues), `flutter test test/settings/` (105/105), `flutter test test/widget_test.dart` (123/123), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-16 Human-directed UI / Global Material Design 3 alignment and UI/UX polish across Phases 1–3 (`apps/flutter/lib/theme/`, `navigation/`, `library/`, `search/`, `catalog/`, `album/`, `artist/`, `discover/`, `home/`, `playback/`, `lyrics/`, `comments/`, `music_video/`, `settings/`, `app.dart`, `fura_toast.dart`):**
  Executed the approved 6-area, 18-item MD3 optimization roadmap (`可以改成二级 正好不像md` / `随后按方案开始执行`):
  1. **Theme Tokens, Search Capsules, Viewport Clearance & Secondary Tabs (`Phase 1`):**
     Scoped custom forest-green dark surfaces in `MusicMaterialTheme.dark` to `effectiveSeed == seedColor` so NetEase (`netEaseSeedColor`) and dynamic seeds retain harmonious `ColorScheme.fromSeed` dark neutrals; added borderless stadium `MusicMaterialTheme.searchDecoration` across `TrackSearchPage`, `RecentPlaysPage`, and `LikedSongsPage` (with `null` `suffixIcon` when empty); removed resting/disabled outline strokes from `dropdownMenuTheme`; introduced `MusicViewportClearance` (`compactPlayerHeight = 80.0`) wired into `_CompactPlayerOverlay`, `furaPlaybackSnackBarMargin`, `MusicTrackLocatorOverlay`, and all 11 scrollable pages; preserved destination `ValueKey`s and `_recommendationsReturnFocusNode` on `selectedIcon`s across `NavigationBar`, `NavigationRail`, and `SettingsSection`; compensated `base` status-bar + toolbar top inset during `_ShellDetailTransition`; and replaced compact `DropdownMenu` in `MusicSectionSelector` with controlled MD3 `TabBar.secondary`.
  2. **Primary Collection CTA, Adaptive Track Context Menus & Unified State Panels (`Phase 2`):**
     Promoted `CollectionDetailActions` and `collectionPlayAction` to `FilledButton.icon` / `IconButton.filled`; unified desktop/tablet/mobile track actions via `showAdaptiveMusicContextMenu` + desktop `more_horiz_rounded` overflow button + wide-touch `onLongPress` across all 9 track-listing surfaces; and added `64dp` circular tonal icon badges to `MusicLoadingPanel` and `MusicContentStatePanel`, migrating `PlaylistDetailPage`, `LikedSongsPage`, `RecentPlaysPage`, `UserLibraryPage`, and `LyricPanel`.
  3. **Home/Discover, Library Subpages, Anchored Volume Popover & Dialog Polish (`Phase 3`):**
     Aligned `HomePage` and `RecommendedPlaylistsPage` card/artwork radii to `MusicRadii`, matched `_StableSegmentedSelector` edge fade to `scaffoldBackgroundColor`, added hover-clear + `MusicTrackLocatorOverlay` to `_NewSongCollection` and `_RadarCollection`, wired `HomePage` `RefreshIndicator` + tonal `homeRefreshWarning` retry banner to `_refresh(manual: true)`; cleaned up `RecentPlaysPage` (`SafeArea`, circular/tonal footer, queue toast, `MusicTrackLocatorOverlay`), migrated desktop `FavoriteAlbumsPage` and `FavoriteArtistsPage` to `CustomScrollView` + `SliverGrid.builder` + full-width `SliverToBoxAdapter` footers with mobile album overflow bottom sheet, added `44x44` cover thumbnails and track counts to `showAddTrackToPlaylist`; replaced desktop scrimmed `AlertDialog` volume control with resize-tracking barrierless `_VolumePopoverPositioner` (`volume_mute_rounded` / `volume_up_rounded` endpoints), refined `PlaybackQueuePanel` capsule tiles, added `FontFeature.tabularFigures()` to `TrackMusicVideoPanel`, guarded empty comment author names in `TrackCommentsPanel`, and un-nested `_AuthenticationPanel` with stretched login buttons in `_AuthenticationDialog`.
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/`, `dart analyze` (0 issues), full `flutter test` suite (**1,098/1,098 passed**), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-16 Human-directed UI / Expanded Now Playing palette refinement, lyric flash removal, soft tonal toggle cushion, shared `ImageInfo` lifecycle fix, outer desktop bar spacing, and Playback Queue active-track auto-scroll (`apps/flutter/lib/playback/expanded_now_playing_page.dart`, `apps/flutter/lib/playback/now_playing_bar.dart`, `apps/flutter/lib/playback/playback_queue_panel.dart`, `apps/flutter/lib/lyrics/lyric_panel.dart`):**
  1. **Dual-Role Artwork Palette Contrast & Clean Neutral Surface Anchor (`apps/flutter/lib/playback/expanded_now_playing_page.dart`):**
     Added `_isOliveYellowHue` dislike filtering on interactive accents so yellow covers do not produce muddy olive-brown controls, enforced `>= 38°` perceptual hue separation for secondary ambient clusters, introduced `_withCleanNeutralSurfaces` (`0xFFFDFDFD` light `surfaceContainerLowest`, deep obsidian `okL = 0.152` dark `surface`), boosted ambient chroma contrast, and gave pure B&W covers a subtle cool steel-cyan + warm taupe micro-tint.
  2. **Lyric Scroll Flash Removal & Option A Soft Tonal Toggle Cushion (`apps/flutter/lib/lyrics/lyric_panel.dart`, `apps/flutter/lib/playback/now_playing_bar.dart`):**
     Removed `220ms` `AnimatedContainer` and `AnimatedDefaultTextStyle` from `_LyricLine` to eliminate discrete `FontWeight.w500 <-> w700` glyph-jump flashing during scroll, and softened `_toggleControlButtonStyle` on Shuffle/Repeat to a borderless `14dp` rounded cushion (`BorderSide.none`, `colors.primary.withValues(alpha: 0.16)` background, `colors.primary` icon).
  3. **Shared `ImageInfo` Lifecycle Fix, Desktop Bar Spacing & Queue Auto-Scroll (`apps/flutter/lib/playback/expanded_now_playing_page.dart`, `apps/flutter/lib/playback/now_playing_bar.dart`, `apps/flutter/lib/playback/playback_queue_panel.dart`):**
     Eliminated double-cloning/premature disposal in `_extractDualRoleArtworkScheme` (fixing `ImageCache` texture poisoning when opening Expanded Now Playing while a song is playing, with zero native `ui.Image` handle leaks and a `_generation` fence on `ArtworkColorSchemeCache.clear()`), restored responsive `8dp`-preferred control spacing in `_DesktopNowPlayingLayout` across transport and utility zones without narrow/large-text overflow, and converted `PlaybackQueuePanel` to anchor `controller.currentIndex` into view on open (`ScrollController(keepScrollOffset: false)` + `RenderAbstractViewport.getOffsetToReveal` refinement, preserving `BoundedViewportPageDemand`).
  - **Verification:** `dart format --output=none --set-exit-if-changed lib/ test/`, `dart analyze`, `flutter test test/playback test/pagination/bounded_viewport_page_demand_test.dart test/lyrics` (337/337), `flutter test test/widget_test.dart test/comments` (141/141), and `git diff --check` pass. State: **HUMAN_REVIEW**.

- **2026-11-16–17 Human-directed CORE / long-lived QQ and NetEase session recovery follow-up:**
  - QQ `loginType=2` production continuation is now enabled after a separately authorized corrected bounded live gate passed. WeChat continuation remains enabled; the two activation bits stay explicit.
  - The subsequent WeChat long-session audit found two deterministic defects despite that production activation: refresh incorrectly required non-empty `openid`, `unionid`, and `refresh_key`, and a successful narrow rotation response was decoded as a complete standalone credential. The WeChat request now requires only the existing Web candidate's refresh token, sends optional fields as bounded empty values when absent, normalizes evidenced `wx*`/`psrf_wx*` login aliases, and merges only response-omitted session fields while preserving explicit deletion. Type 2 retains its full-response behavior. Client and Provider regressions prove a musickey-only rotation can traverse stage/verify/commit and remain locally refreshable for the next continuation; transient failures retain both Vault slots. A separately authorized disposable WeChat gate then passed with one fresh QR login, one refresh and one same-account verification: the initial credential and refresh response both contained open ID/token/union ID/key/expiry categories, the candidate was locally next-refreshable, and the temporary QR was removed. The live response was complete, so the deterministic defects remain a high-confidence contributor to the reported historical drop rather than a reproduction of that exact old session or live proof of partial-response behavior.
  - The first completed Type 2 Human scan exposed a pre-refresh QQ Connect failure. A deterministic regression proved the callback parser converted literal `+` in opaque `ptsigx` to a space; raw bounded extraction now preserves the exact one-time signature through `check_sig`, and the gate emits only fixed secret-safe exchange subcategories.
  - A later completed post-parser-fix scan reached credential decoding and stopped before refresh as `credential_expiry_invalid`. Fura had incorrectly required OAuth `expired_at` to equal `musickeyCreateTime + keyExpiresIn` and then reused that one field for both local key validity and Type 2 `expired_in`. Current direct implementations preserve those as independent fields. The credential model now stores key lifetime and opaque refresh expiry separately, persists them in a version-2 document with version-1 QQ migration, and sends only the OAuth value to refresh. Deterministic regressions use deliberately different values.
  - Post-correction bounded runs first returned fixed `upstream_rejected` while the QR credential was freshly issued. The 2026-11-17 constraint audit found that result was confounded by Fura serializing Type 2 `musicid` as a JSON string: active direct implementations use a number and a resolved upstream issue records the string-shaped request being rejected. Fura now sends a numeric value and tests the exact wire shape. A separately authorized corrected gate then used one disposable login, one refresh and one same-account verification and returned `classification=PASS phase=account_verification detail=accepted`; it used no stored credential, vault mutation, retry or endpoint/profile fallback, and removed its temporary QR material. After auditing the shared startup/resume/expiry/read-rejection owner, single-flight decision, staged verify/publish/commit, generation dominance, safe-read retry-once and mutation no-replay invariants, native production construction enabled Type 2 alongside WeChat. The five-minute checkpoint, endpoint and Web profile remain unchanged. This is one-current-candidate live pass, not optimal-scheduling or long-term-soak proof.
  - NetEase now has a provider-owned, app-lifetime continuation owner with exact generation/source binding, single-flight refresh decisions, opaque current/staged durable rotation, same-account verification before install, publish-before-commit, startup/resume recovery, safe-read retry-once, mutation no-replay, and logout/relogin dominance. Production activation remains explicitly disabled until independently captured `MUSIC_R_U` and a bounded live refresh gate pass.
  - A feature-gated, non-production `netease-refresh-gate` now performs isolated official-Web credential capture followed, only with separate Human approval and independent refresh material, by one refresh and same-account verification. It never reads or writes the application vault and never retries.
  - The bounded NetEase official-Web observation then completed in a fresh isolated Chromium profile. It found music-domain `MUSIC_U` and `__csrf`, but no `MUSIC_R_U` on either the music or parent `163.com` domain. The gate stopped as `BLOCKED_BY_PROTOCOL / MUSIC_R_U_MISSING` before transport: zero refresh requests, zero account verifications and zero retries. It read neither the application Vault nor the daily browser profile. This proves the current official-Web source cannot satisfy the current evidenced WEAPI candidate; it does not prove R can never be issued by another login source. Production refresh remains disabled, U is never copied into R, and no CookieJar/App/device/profile fallback was added. Chromium app presentation had kept the current login interaction unusable without crashing; the gate now uses a normal isolated `--new-window`, retains loopback-only ephemeral CDP and completed the presence-only capture. The capture timeout is bounded at 15 minutes and debug output reports only changing fixed presence/domain classes.
  - QQ Track Like, Album Favorite, Playlist Track, Playlist Creation, and Playlist Deletion rejection paths now invoke session continuation for future work without replaying the write. Expanded Heart can retry a transient membership preload while authoritative state remains `unknown`; it never treats `unknown` as not-liked. Compact outer playback still has no Heart.
  - Verification: the final affected all-target Rust suites pass for QQ Client/Provider (370 tests), NetEase Client/Provider (132 tests), and Bridge (158 tests, four explicit unrelated runtime gates ignored); the focused Flutter authentication/mutation/Heart/player suite passes 210/210. Release-profile construction explicitly proves both verified QQ continuations enabled; the focused QQ continuation/login gateway suite passes 42/42 after activation. Affected production-library strict Clippy, Dart/Rust formatting, Dart analysis, privacy hygiene and `git diff --check` also passed at that stabilized checkpoint. Earlier in the same worktree, the full Flutter suite (1089/1089), full Rust workspace all-target tests and pinned FRB 2.13.0 generation passed. Current Rust 1.99 all-target strict Clippy remains blocked by pre-existing test-only lints and an unrelated QQ documentation Markdown lint; production libraries pass when only that documented Markdown lint is excluded. The audit is recorded in `docs/research/provider-session-constraint-audit-2026-11-17.md`. State: **QQ_TYPE2_PRODUCTION_ACTIVE** for QQ Type 2 and **BLOCKED_BY_PROTOCOL** for the current NetEase official-Web refresh source. No existing stored credential was read.

- **2026-11-15 Human-directed UI / Expanded Now Playing MD3 dual-role perceptual artwork extraction, cover-anchored radial ambient glow, toggle button prominence, synchronized lyric scroll/highlight motion, and Like button placement (`apps/flutter/lib/playback/expanded_now_playing_page.dart`, `apps/flutter/lib/playback/now_playing_bar.dart`, `apps/flutter/lib/lyrics/lyric_panel.dart`):**
  Addressed the 4 Human visual review items on the Expanded Now Playing page (`1.歌曲详情页面现在背景取色 如果遇到极端情况 例如封面背景是极度白或者黑就是一片黑 2.下面随机播放 列表播放 切换按钮启用是颜色不显眼 3.歌曲歌词滚动时 是先渲染后一整个歌词 再向后滚动 看起来有点奇怪 4.优化喜欢按钮放置位置 请在符合md3设计的情况下优化以上`) and the follow-up MD3 color-extraction architecture directive (`除此之外，那你有更好的符合md3,但更合理的取色方式吗，只要不和其他音乐软件一样做单纯封面背景模糊就行` -> `请规划并尝试`):
  1. **MD3 Dual-Role Oklab/Oklch Perceptual Extraction + Tone-Pinned `ArtworkAtmosphere` + Cover-Anchored Radial Ambient Glow (`ArtworkAtmosphere`, `_extractDualRoleArtworkScheme`, `normalizeArtworkColorScheme`, `_ExpandedNowPlayingBackdrop`, and `_ArtworkAmbientGlowPainter` in `apps/flutter/lib/playback/expanded_now_playing_page.dart`):**
     Replaced single-seed `ColorScheme.fromImageProvider` extraction with a dual-track perceptual clustering pipeline (`<=64x64` sample in Oklab/Oklch with greedy $\Delta E_{\text{OK}} < 0.068$ cluster merging and gamut-mapped chroma binary search):
     - **Track A (`Accent` -> `ColorScheme` interactive controls):** Salience-weighted focal chroma selection (`proportion^0.40 * chromaReward * toneSafety`) captures focal accents even at 1%–5% area (e.g., slate-blue calligraphy on *季候风 - 王菲 / 执迷不悔* or electric smoke on *Stray - Feint*) to drive `primary`, `primaryContainer`, `secondaryContainer`, active lyric pills, and transport toggles with contrast-pinned MD3 tones (`DynamicSchemeVariant.neutral` when 100% achromatic).
     - **Track B (`Primary & Secondary Ambient` -> `ArtworkAtmosphere` `ThemeExtension`):** Area-weighted perceptual clustering preserves the cover's true dominant canvas tone (`primaryAmbient`, keeping B&W silver film or ivory white serene rather than dyeing the whole page blue, while infusing dark void covers that have `>=12%` glowing subject chroma) and extracts any genuine distinct second cover color (`secondaryAmbient`, e.g. warm horizon amber against deep ocean blue on *A Moment Apart*, falling back to HCT `TemperatureCache.complement` via `SchemeFidelity` when single-hue). Perceptual lightness (`okL`) is pinned into `0.35..0.43` in dark mode (eliminating `一片黑` on both extreme black and white-with-black-ink covers) and `0.84..0.92` in light mode (turning dark covers like *Stray* into luminous icy mist rather than muddy black-grey water).
     - **Spatial Radial Ambient Glow (`_ArtworkAmbientGlowPainter`):** Without using Gaussian image blur, layers a 4-stop smoothstep radial halo anchored directly behind the album cover hero (`primaryAmbient` + subtle `accentGlow` core) and a secondary counter-glow behind the lyrics panel (`secondaryAmbient`), interpolated smoothly across track switches via `AnimatedTheme` (`ArtworkAtmosphere.lerp`). Added `ArtworkColorSchemeCache.clear()` and `_ExpandedNowPlayingPageState.reassemble()` for instant Hot Reload refresh.
  2. **MD3 Filled Tonal Toggle Prominence for Shuffle & Repeat (`_toggleControlButtonStyle`, `_ShuffleButton`, `_RepeatButton` in `apps/flutter/lib/playback/now_playing_bar.dart`):**
     Upgraded `_ShuffleButton` and `_RepeatButton` from plain icon-tint toggles to MD3 Filled Tonal toggle buttons (`backgroundColor: colors.primaryContainer`, `foregroundColor: colors.onPrimaryContainer`, and a `1.2` dp `colors.primary.withValues(alpha: 0.48)` border ring when enabled; transparent `onSurfaceVariant` when disabled).
  3. **Synchronized Lyric Highlight, Early-Line Scroll & Hot-Reload Safe Listener Re-Attachment (`_LyricContentState`, `_LyricLine`, `_TimedSegment` in `apps/flutter/lib/lyrics/lyric_panel.dart`):**
     Synchronized `_LyricLine` active pill (`AnimatedContainer` `220ms`, `Curves.easeOutCubic`), line text (`AnimatedDefaultTextStyle` `220ms`, `Curves.easeOutCubic`), and `_TimedSegment` unsung word color (`onSurfaceVariant.withValues(alpha: 0.62)`) so incoming active lines do not flash full white before scrolling. Added `_LyricContentState.reassemble()` so Hot Reload re-attaches `_handleControllerChanged`, guarded `_startOrScheduleFollow` on `SchedulerPhase.idle || SchedulerPhase.postFrameCallbacks`, tuned focal alignment (`0.38` immersive) so lines 1–2 scroll visibly, and added multi-step `_estimateLineOffset` convergence for unmounted Sliver lines.
  4. **MD3 Like Button Placement (`_TrackMetadata` in `apps/flutter/lib/playback/expanded_now_playing_page.dart` & `_ExpandedPlaybackControls` in `apps/flutter/lib/playback/now_playing_bar.dart`):**
     Placed a tonal `_ExpandedTrackLikeButton` directly in the hero metadata action row alongside the `MV` and `Comments` pills below the track title/artist/album, and moved the wide-layout bottom-bar `_TrackLikeButton` from the isolated corner above the seekbar into the leading cluster of the main transport row (`expanded-now-playing-wide-controls`).
  - **Verification:** `dart format --output=none --set-exit-if-changed`, `dart analyze`, `flutter test test/playback/expanded_now_playing_page_test.dart test/lyrics/lyric_panel_test.dart test/playback/now_playing_flow_widget_test.dart` (146/146), and `flutter test --plain-name "opens immersive now playing" test/widget_test.dart` pass. State: **HUMAN_REVIEW**.

- **2026-11-09 Human-directed UI / Liked Songs collapsing top bar mobile status-bar SafeArea and shell transition alignment (`apps/flutter/lib/library/liked_songs_page.dart` & `apps/flutter/lib/library/user_library_page.dart`):**
  Addressed the Human mobile layout directive (`优化一下喜欢页的自伸缩顶栏 现在没有安全距离 手机会直接吸到状态栏上`):
  1. **Collapsed top bar status-bar SafeArea (`apps/flutter/lib/library/liked_songs_page.dart`):**
     Previously, `LikedSongsPage.build` used `SafeArea(top: false, ...)`. When `LikedSongsPage` was expanded, `Scaffold.appBar` (`mainAppBar`) consumed the status-bar inset (`MediaQuery.padding.top`), but as soon as the header collapsed (`baseLikedOwnsTopBar == true`, setting `Scaffold.appBar` to `null`), `Scaffold` passed the unconsumed status-bar inset down to `body` and `SafeArea(top: false)` ignored it, causing the collapsed sticky header (`_LikedSongsHeader`) to stick directly to `y = 0` under the mobile status bar. Restoring `SafeArea` (`top: true`) in `LikedSongsPage.build` keeps zero double-padding when expanded under `mainAppBar` while automatically offsetting `_LikedSongsHeader` below the status bar (`dy == MediaQuery.padding.top`) when collapsed. Also wrapped `_LikedSongsHeader._expandedHeader` and `_collapsedHeader` in `LayoutBuilder` so retained `AnimatedSwitcher` children adapt cleanly if resized mid-transition.
  2. **Shell transition & top-bar ownership alignment (`apps/flutter/lib/library/user_library_page.dart`):**
     Updated `_ShellDetailTransition` so `detailTopBar` reserves `topPadding + kToolbarHeight` and strips consumed top padding (`MediaQuery.removePadding(removeTop: true)`) for `_retainedDetail`, updated `base` compensating `Padding` in `_primaryScaffold` to gate on `(settingsUsesOwnToolbar || compactCatalogUsesOwnToolbar) && !baseOwnsTopBar`, and gated `baseLikedOwnsTopBar` on `UserLibraryStage.content || UserLibraryStage.empty`.
  - **Verification:** `dart format --output=none --set-exit-if-changed`, `dart analyze`, and full `flutter test` suite (1,071/1,071 tests including `FakeViewPadding(top: 44, bottom: 34)` mobile/tablet/desktop assertions in `test/widget_test.dart`) pass. State: **HUMAN_REVIEW**.

- **2026-11-08 Human-directed UI / Global UI & network artwork loading architecture, latency optimization, and session cache retention (`musicArtworkFrameBuilder`, `MusicStageTransition`, `MusicRetainedTabTransition`, and `session_catalog_gateways.dart`):**
  Addressed the Human visual polish and caching directives (`整理并规划全局的ui加载样式 现在好多图片和ui都是直接加载出来的 不丝滑`, `是我的错觉吗 你加上了加载动画 但是加载速度变慢了`, and `缓存机制呢 我怎么感觉你把缓存也打没了`):
  1. **Layer 1 — Unified & Lightweight Network Artwork Smooth Reveal + Expanded `ImageCache` (`musicArtworkFrameBuilder` in `apps/flutter/lib/catalog/music_artwork_network.dart` + `MusicMotion.artworkReveal = 120ms`):**
     Applied `musicArtworkFrameBuilder(placeholder)` + `gaplessPlayback: true` across all 18 network artwork call sites in 15 files. Replaced per-image `AnimatedSwitcher` with lightweight `_MusicArtworkFrameReveal` (`120ms`, `0.35 -> 1.0` opacity, unwraps `Stack`/`FadeTransition` to bare `widget.child` once settled, zero `AnimationController` allocation on warm-cache hits). Expanded `PaintingBinding.instance.imageCache` floor to `2,500` entries / `256 MiB`, and added `TickerMode` re-activation suppression (`_suppressRevealThisFrame`) so images inside `Offstage` tabs do not replay fade animations when switching back to a visited tab.
  2. **Layer 2 — Instant-Loading & Crisp Stage Reveal Transition (`MusicStageTransition` & `MusicLoadingPanel` in `apps/flutter/lib/catalog/music_content_state.dart` + `MusicMotion.stageReveal = 140ms`):**
     Wrapped stage switches in `MusicStageTransition`, animating **only** when resolving *out of* a loading stage (`wasLoading && !isLoading`) over `140ms` (`0.58 -> 1.0` opacity, `4px -> 0px` lift) and snapping in `0ms` on frame 1 when entering `loading` or switching between non-loading states.
  3. **Layer 3 — Retained Tab Subtrees & Filter Caches (`MusicRetainedTabTransition` in `apps/flutter/lib/catalog/music_content_state.dart`, `NewAlbumController`, `NewSongController`):**
     Replaced unretained `switch` tab bodies in `RecommendedPlaylistsPage`, `TrackSearchPage`, `LikedSongsPage`, and `ArtistPage` with `MusicRetainedTabTransition` (`Offstage` + `TickerMode` retention) so switching between visited tabs preserves scroll positions, loaded items, and decoded `RawImage`s without unmounting or re-animating. Added per-region / per-category in-memory page caches in `NewAlbumController` and `NewSongController` so switching back to a previously loaded region/category restores instantly without network re-fetch.
  4. **Layer 4 — Session-Scoped Detail & Collection Gateways + Synchronous Frame-1 Warm-Cache Hydration (`apps/flutter/lib/catalog/session_catalog_gateways.dart`, `PlaylistTrackPresentationController`, `TrackLikePresentationController`, `AlbumFavoritePresentationController`):**
     Previously, `PlaylistDetailPage`, `AlbumPage`, `ArtistPage`, and `RankingPage` bypassed session caches or awaited an `async` `_Joined*LoadOperation.run()` microtask, causing reopened detail pages and preloaded `LikedSongsPage` / `FavoriteAlbumsPage` to flash `MusicLoadingPanel` on Frame 1 and replay `MusicStageTransition` on Frame 2. Wired `PlaylistDetailPage` to `PlaylistTrackPresentationController.sessionGateway`, added `SessionAlbumTrackGateway`, `SessionAlbumDetailsGateway`, `SessionArtistTrackGateway`, `SessionArtistAlbumGateway`, and `SessionRankingGateway` (including `beginGroupLoad` caching) in `UserLibraryPage` (cleared on sign-out / provider switch), and returned `SynchronousFuture<T>` for resolved cache entries so all controllers hydrate synchronously in `initState()` and render `content` on Frame 1 with zero loading flash or fade replay.
  5. **Layer 5 — Structured Skeleton Placeholders (`_HomeLoadingShelf` & `_HomeTrackLoading` in `apps/flutter/lib/home/home_page.dart`):**
     Upgraded the Home page's loading shelves into structured card/row anatomy skeletons (`1:1` tonal artwork container + two rounded title/subtitle bars for playlist cards; `44×44` dp thumbnail + two title/artist bars for track rows).
  - **Verification:** `dart format --output=none --set-exit-if-changed`, `dart analyze`, `flutter test test/catalog/ test/album/ test/artist/ test/discover/ test/library/ test/search/` (289/289), and `flutter test test/widget_test.dart` suites pass. State: **HUMAN_REVIEW**.

- **2026-11-04 Human-directed UI / Global floating capsule toast unification and toast/dialog entrance motion refinement:**
  Addressed two concrete Human visual review directives (`继续优化 1.有些提示dialog还不是我们新版的弹窗 全局检查 2.dialog入场动画有些不明显 再调整一下` with screenshot showing `音乐库已更新。` in the legacy rectangular `SnackBar`):
  1. **Global floating capsule toast unification (`apps/flutter/lib/fura_toast.dart` and all 15 `showSnackBar` sites across `apps/flutter/lib/`):**
     Extracted the Android 12+ / Material You floating capsule toast (`StadiumBorder()`, `ConstrainedBox(maxWidth: 360)`, `surfaceContainerHighest`, `elevation: 3`, centered `TextAlign.center` copy, `FuraToastTransition`) into `buildFuraToastSnackBar` / `showFuraToast` with a shell-level `FuraToastScope` in `UserLibraryPage` so every page in the app (`UserLibraryPage` library mutations / lyric save failure / sign-out failure, `library_mutation_feedback.dart`, `SettingsPage`, `HomePage`, `LikedSongsPage`, `PlaylistDetailPage`, `AlbumPage`, `ArtistPage`, `RecommendedPlaylistsPage`, `RankingPage`, `TrackSearchPage`) renders the unified capsule toast with player/navigation-safe margins instead of the legacy wide rectangular `SnackBar`. Also aligned `SnackBarThemeData` in `apps/flutter/lib/theme/material_theme.dart` (`StadiumBorder`, `elevation: 3`).
  2. **Toast & modal Dialog entrance/exit animation refinement (`apps/flutter/lib/fura_toast.dart` and all `showDialog` sites):**
     Diagnosed why the previous toast entrance motion (`_PlaybackToastTransition`) was barely perceptible: Flutter's Material 3 floating `SnackBar` wraps its subtree in `_fadeInM3Animation = Interval(0.4, 0.6, curve: Curves.easeInCirc)`, keeping outer opacity at `0.0` for the first 40% (`0.0..0.4`) of `SnackBar.animation`, during which `Curves.easeOutCubic.transform(raw)` over `[0.0, 1.0]` had already completed 78.4%–93.6% of its `6px` slide and `0.92..1.0` scale before a single pixel became visible. `FuraToastTransition` now maps its entrance over the visible `[0.38, 1.0]` M3 fade window (`22px -> 0px` upward slide via `Curves.easeOutCubic` + `0.80 -> 1.0` scale pop via `Curves.easeOutBack`) and its exit over the visible `[1.0, 0.40]` reverse window (`0px -> 14px` downward slide + `1.0 -> 0.86` scale-down). In addition, all modal `showDialog` calls across the app now use `FuraDialogTransition` + `furaDialogAnimationStyle` (`220ms` entrance / `160ms` exit with `0.88 -> 1.0` `Curves.easeOutBack` scale and `18px -> 0px` upward lift instead of Flutter's default flat 150ms fade-only `DialogRoute`).
  - **Verification:** `dart format --output=none --set-exit-if-changed`, `dart analyze`, `flutter test test/fura_toast_test.dart`, `flutter test test/playback/now_playing_flow_widget_test.dart --plain-name "quality"`, `flutter test test/album/album_page_test.dart test/artist/artist_page_test.dart test/library/music_track_row_test.dart`, and `flutter test test/widget_test.dart` playlist dialog & library mutation suites pass. State: **HUMAN_REVIEW**.

- **2026-11-04 Human decision / KuGou paused and compatibility boundary revised:**
  the latest separately authorized live gate reached a real official-Web Stage 1
  capture and stopped before any Rust upstream request with
  `OFFICIAL_WEB_STAGE1_IDENTITY_UNPROVEN`. Its fixed presence diagnostics were
  `HAS_HASH=0`, `HAS_ALBUM_ID=0`, `HAS_ALBUM_AUDIO_ID=0` and
  `HAS_ENCODE_ALBUM_AUDIO_ID=1`. Browser Stage 1 upstream, Rust Stage 1,
  fulfillment, Stage 2 and Range all remained zero/not reached as applicable;
  cleanup completed with no isolated browser/profile residue. This is retained
  as exact negative evidence and no further KuGou live retry is authorized.

  Human then accepted **HD-036**, correcting the prior engineering boundary.
  Future explicitly authorized Provider work may emulate official Web/App
  client/package profiles, use client-distributed signing/profile material,
  generate and persist Fura-owned installation/device identities, and
  copy/translate/adapt permissively licensed third-party implementations while
  preserving their license/attribution requirements. GPL/AGPL implementation
  code remains evidence-only for the MIT-distributed tree unless a separate
  licensing decision accepts and satisfies its obligations. Real-device or
  stolen attestation identity, CAPTCHA/risk-control evasion, entitlement bypass,
  protected-media cracking and cross-Provider source substitution remain
  excluded.

  This boundary change does **not** resume KuGou. Existing public Core,
  CDP/two-stage experiments and live negative evidence are preserved; production
  resolver, BuiltInProvider/Bridge/Flutter integration and further live gates
  remain disabled until a future explicit Human direction.

- **2026-11-03 Human-directed Core / KuGou real-Chromium target compatibility:**
  the second separately operated maintainer gate retained the fixed result
  `KUGOU_GATE result=BLOCKED reason=BROWSER_CAPTURE_FAILED production_enabled=false`
  and emitted no `KUGOU_IDENTITY_STAGE=SONGINFO_STAGE1`. This remains negative
  evidence: the attempt stopped before a valid Stage 1 capture. The old broad
  category cannot prove which target command failed, so no songinfo identity,
  fulfillment, replay or response conclusion is inferred from that live run.

  Installed Chrome 155 against loopback TLS reproduced the browser lifecycle
  compatibility family before Stage 1: a service-worker target cannot safely
  complete `Runtime.runIfWaitingForDebugger`, dedicated workers reject
  `Fetch.enable`, and OOPIF targets do not consistently expose `Fetch`. The
  fixed primary classification is `CDP_UNAVAILABLE / RESUME_TARGET /
  SERVICE_WORKER`; the adjacent worker and OOPIF incompatibilities were also
  reproduced and fixed instead of being ignored. Only page targets are armed
  with Fetch/Page/Network/nested auto-attach. OOPIFs can resume but never become
  accepted provenance; the browser's exact `wwwapi.kugou.com -> ~NOTFOUND`
  fence blocks their songinfo before network. Dedicated/shared/service workers
  remain debugger-paused for the bounded gate because resuming them can surface
  worker fetches on the official page session. Page target detach races are
  accepted only after a browser-level exact-target query proves the target is
  gone; invalid commands on a live target still fail closed.

  A real installed-Chromium fixture now creates the main page, same-origin
  iframe, cross-origin OOPIF, dedicated/shared/service workers, unrelated popup,
  40 transient OOPIFs and repeated attach/detach. It observed all target classes,
  48 attaches and 41 detaches while at most three eligible page targets were
  active, so the bounded 32-active-target guard remains; total target churn no longer
  consumes that page-provenance map. A cross-origin OOPIF executes a distinct
  songinfo probe, yet browser upstream stays zero under the DNS fence; the main
  page then completes the existing Stage 1 fulfill / JS Stage 2 / abort / cleanup
  / two Rust replay chain with Range zero. The 128-event / 2 MiB CDP queue remains
  bounded and fail-closed. Browser/profile cleanup and synthetic default-profile
  isolation remain required.

  Gate diagnostics now distinguish browser unavailable/launch/profile setup,
  CDP unavailable/protocol invalid/browser closed, and malformed profile-Cookie
  capture. CDP failures include only fixed phase and target enums; raw CDP text,
  URLs, IDs, Cookies, response bodies and account data are never formatted. The
  V2 hash/encoded identity chain, two-request budget, no retry/fallback and
  production fence are unchanged. Installed-Chromium direct, two-stage,
  multi-target and unsupported-target no-leak runtimes pass; deterministic
  feature-enabled Bridge tests pass. NetEase Chromium, affected strict Clippy,
  privacy and final repository gates are recorded in the linked evidence after
  completion. State: **LIVE_HUMAN_GATE_READY_V2_BROWSER_FIXED**.
  **KUGOU_HUMAN_PLAYBACK_GATE=NOT_RUN_AFTER_BROWSER_FIX**; no real Search,
  account, songinfo, media or Range request was made in this follow-up.
  See [the browser compatibility addendum](docs/development/kugou-two-stage-gate-2026-11-02.md#second-human-gate-browser-compatibility-addendum-2026-11-03).

  Final machine evidence: affected KuGou client/provider tests passed 72/72;
  default Bridge tests passed 157/157 with four explicitly ignored runtime
  gates; feature-enabled Bridge tests passed 179/179 with four explicitly
  ignored Human/runtime gates; the four installed
  Chromium direct, two-stage, multi-target and unsupported-target no-leak
  runtimes passed; all six NetEase Chromium regressions passed; the full
  offline locked Rust workspace passed. Both affected strict-Clippy commands,
  Rust formatting, the KuGou research tests, privacy hygiene, application
  identity and `git diff --check` passed.

- **2026-11-02 Human-directed UI / Settings native `ListTile` + `PopupMenuButton` controls, mobile layout polish, and top search bar return transition:**
  Addressed three concrete Human review directives (`现在问题是设置小弹窗像浮上去的一样 同时把手机版优化一下 还有设置返回主页时搜索框过渡没做好 会突然消失` and `改动1不是好不好看的问题 是本来就没有用原生组件 是我们拼接的 而且没有弹出收入动画`):
  1. **Native Settings choice rows & animated popup menu (`apps/flutter/lib/settings/settings_page.dart`):**
     Removed the custom-stitched `_FuraSettingsRow` and un-animated `MenuAnchor`, replacing both `_SettingsChoiceTile` and `_SettingsColorDisclosure` header rows with native Flutter Material `ListTile` (`contentPadding`, `minVerticalPadding`, `shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16))`, `leading`, `title`, optional 2x/long-copy `subtitle`, and `trailing`). `_SettingsChoiceTile` now uses native `PopupMenuButton<T>` (`PopupMenuPosition.under`, `surfaceContainerHigh`, `16` dp rounded shape with subtle `outlineVariant` border) and `PopupMenuItem<T>`, providing Flutter's built-in Material 3 `_PopupMenuRoute` scale (`widthFactor`/`heightFactor`) and fade pop-open and collapse-close animations while preserving all revision-guarded save, rollback, keyboard traversal, Escape/Back dismissal, and deferred lifecycle focus-return guarantees.
  2. **Mobile / compact Settings optimization (`apps/flutter/lib/settings/settings_page.dart`):**
     Removed the redundant category label below the compact `AppBar` in `_SettingsSectionHeading` (rendering `section.description(l10n)` in `bodyMedium` `onSurfaceVariant`), tightened compact `SettingsPage` list padding to `16` dp horizontal / `8` dp top, lowered `_fitsInline`'s width gate to `280` dp so `390` dp mobile rows at `1x` text scale use the inline capsule trigger pill while `2x` / long copy falls back to `ListTile.subtitle` with a tonal circular chevron badge, and upgraded `_CompactSettingsMenuTile` with `40×40` dp tonal rounded icon badges (`secondaryContainer` at `0.55` alpha, `12` dp radius) and `indent: 72` dividers.
  3. **Settings-to-Main top search bar return transition (`apps/flutter/lib/library/user_library_page.dart`):**
     Fixed the root cause where returning from Settings over a destination with a collapsed header (`LikedSongs` with `_likedHeaderCollapsed` or `RecentPlays` with `_recentHeaderCollapsed`) flipped `likedHeaderOwnsTopBar` / `recentHeaderOwnsTopBar` on frame 1 (`embeddedShellRoute == null`), immediately removing `Scaffold.appBar` (`mainAppBar` containing the top search bar) and jumping the outgoing `SettingsPage` up by `56` dp during its `240` ms exit animation. `baseOwnsTopBar` now keeps `Scaffold.appBar` as `null` while `_ShellDetailTransition` retains `detailTopBar: mainAppBar` at the top of the outgoing detail surface throughout the `240` ms reverse transition. `_PrimaryShellTitle` also animates `showSearchShortcut` transitions via `TweenAnimationBuilder<double>` and `_ShellSearchField` preserves a constant `LayoutBuilder -> MenuAnchor` tree depth.
  - **Verification:** `dart format --output=none --set-exit-if-changed`, `dart analyze`, `flutter test test/settings/` (104/104 pass across 40 viewport/locale/brightness/text-scale variants and popup scale/fade motion verification), and `flutter test test/widget_test.dart` Settings and LikedSongs suites pass. See [Settings Shell design contract](docs/design/settings-shell.md). State: **HUMAN_REVIEW**.

- **2026-11-02 Human-directed Core / KuGou two-stage follow-up:** clean starting
  HEAD and `origin/main` match `5add34ef8b435933625faca43bbc76c12b0b6468`.
  Human reports that the first separately operated gate completed Search and
  both approvals but stopped with **OFFICIAL_WEB_TRACK_IDENTITY_UNPROVEN**.
  No challenge/rate/session rejection was reported. The old code aborts the
  browser candidate and rejects identity before Rust replay, so this is negative
  evidence about single-stage binding compatibility, not an upstream rejection
  of a Fura songinfo request. No actual identity/request values were supplied.
  The pinned independent two-hop implementation is the leading explanation,
  still static third-party evidence rather than an observed official wire shape.

  The offline V2 candidate binds an official paused Stage 1 to the exact hash,
  validates any supplied recording/Album identity, spends its one upstream budget
  before await, validates the server-issued encoded ID, and fulfills only the
  unchanged supported representation to the paused page. Website JS must create
  Stage 2. Its encoded bytes and session must match; it is aborted, browser/profile
  cleanup completes, then the separate Stage 2 budget may be spent once. No
  encoded-ID decoding/generation, endpoint/signing fallback, retry, third songinfo,
  account/Vault, FRB, Flutter, BuiltInProvider or production activation is added.
  A fully validated direct response is an independent one-request branch, not a
  failed attempt followed by two-stage fallback. One Search and optional one
  separately approved Range remain distinct from the two-songinfo budget.

  Real installed Chromium with synthetic JavaScript and loopback TLS has already
  demonstrated Stage 1 fulfill → JS-generated Stage 2 → abort → cleanup → replay:
  browser upstream **0**, Rust upstream **2**, Range **0**, profile deleted and
  synthetic default profile untouched. Final validation passes 72 affected KuGou
  crate tests, 157 default Bridge tests, 179 feature-enabled Bridge tests, strict
  affected Clippy, both explicit installed-Chromium synthetic runtimes, all six
  unchanged NetEase Chromium tests, the retired-entry tests, format/privacy/
  identity/whitespace checks and default production fencing. There are 33 new
  deterministic regressions plus one new explicit browser runtime. A cancelled
  declining Range prompt cannot report stale source success; diagnostic pipe
  failures cannot unwind a paused Fetch owner, and terminal hangup retires the
  same owner before awaited cleanup. No existing assertion was weakened.
  [V2 evidence and replay limits](docs/development/kugou-two-stage-gate-2026-11-02.md)
  distinguish that machine proof from the retained first Human failure.
  State: **LIVE_HUMAN_GATE_READY_V2**, offline/synthetic acceptance only.
  **KUGOU_HUMAN_PLAYBACK_GATE=NOT_RUN_AFTER_V2**. No real Search, account,
  songinfo or Range is executed in this task; no commit/push/Actions is performed.

- **2026-11-02 Human-directed Core / bounded KuGou Human harness:** clean
  baseline and `origin/main` match `c0dc0915171d40865275c393d5d68abb76b0e848`.
  The opt-in `kugou-cdp-gate` Rust executable now obtains its selected TrackId
  only through one existing anonymous Public Search and Human ordinal selection.
  Search authority, authenticated-gate authority and optional one-Range approval
  are independent. Search admission is spent before await, never refilled; no
  retry/page/detail/fallback or pasted TrackId/hash/context is accepted. Existing
  Provider mapping/admission and `linux_system_chromium::kugou::run_gate` are
  reused; CDP capture/replay source, Vault, FRB, Flutter, BuiltInProvider and
  production MediaResolver remain unchanged. Public HTTPS transport explicitly
  disables its hidden default protocol retry to preserve the one-request budget.

  All 21 new offline harness regressions pass, including exact Provider identity,
  two-phase authority, rejected foreign/incomplete context, concurrent/dropped
  Search budgets, all-omitted/empty pages, terminal input and diagnostic privacy,
  independent Range approval, feature exclusion and cooperative cancellation.
  Final audit found a synchronous-terminal cancellation risk; feature-only signal
  monitoring and cancellable bounded input now prevent a blocked Range prompt
  from retaining retired authority, while awaiting the existing gate cleanup.
  Locked affected all-target Rust tests, strict Clippy (with the opt-in feature),
  formatting, six unchanged NetEase Chromium tests, three retired-entry tests,
  source privacy/identity checks and whitespace checks pass. Existing installed
  Chromium synthetic loopback still reports browser upstream **0**, Rust replay
  **1**, Range **0**, deleted isolated profile and untouched synthetic default.
  The real compiled harness's default/redirected/manual-input arguments are inert;
  controlling-PTY Phase A rejection returns NOT_RUN before query input. Default
  production dependencies exclude KuGou and a feature-less Release binary build
  is rejected. See [harness evidence and exact future command](docs/development/kugou-authenticated-standard-gate.md).

  State: **LIVE_HUMAN_GATE_READY** for offline/synthetic machine work only.
  **KUGOU_HUMAN_PLAYBACK_GATE=NOT_RUN**. No real Search, login, songinfo or Range
  was executed; the first live Human test requires separate authorization.
  Production stays disabled. The implementation phase performed no protocol
  reinvestigation, commit, push or Actions run. Human subsequently authorized the
  normal Git checkpoint and push; this does not authorize a live gate, production
  activation or manual Actions run. Prior dated checkpoints below remain evidence.

- **2026-10-27 Human-directed Core / KuGou isolated CDP refinement:** clean
  starting HEAD matches `0e1b51ec4cf7bdd8c57ab11f6c9dcc56fb661369`.
  Existing offline candidate/protocol evidence is retained; no new protocol
  investigation, real account, login/songinfo/media service call, production
  Provider, Vault, FRB or Flutter wiring is added. Human clarified **Rust caller
  only**, with the existing current Fura KuGou TrackId; no standalone command
  manufactures current selection from manual opaque context, exports or lookup.
  Old Python/Rust example entries are inert NOT_RUN and accept no secrets.

  The existing Chromium owner provides a fresh `0700` profile, loopback CDP and
  confirmed browser/profile cleanup. KuGou starts blank, arms request-stage Fetch
  before official navigation, accepts only the exact HTTPS songinfo GET from a
  proved official page/frame, acknowledges abort, reads only Storage Cookies,
  and closes the browser before the sole Rust replay. Captures are owner,
  generation and exact-TrackId bound. Optional fields are never generated or
  repaired. Minimal replay preserves captured UA/Origin/Referer/optional Accept;
  unsupported semantic headers or extra captured Cookie context fail closed.
  Presence/fixed-category diagnostics contain no secret values.

  Standard tier and MP3/Ogg/MP4-AAC format validation are independent, with
  bounded signature/container checks and retained rights/full-track/duration/
  filesize guards. Ogg/M4A Standard quality metadata is explicitly a synthetic
  contract, not live-observed service semantics. A response-derived public-DNS
  hostname is ephemeral; separate exact-source approval is required for one
  4-KiB Range. No wildcard, persistence, fallback, redirect, downgrade or retry
  is added. Capture/replay budgets are consumed before awaits; retirement and
  same-account relogin invalidate late results, including optional Range.

  Locked workspace/all-target tests, affected strict Clippy with the opt-in gate
  feature, formatting, all 122 Flutter authentication tests, three Python tests,
  privacy hygiene and whitespace checks pass. All six existing NetEase Chromium
  tests are unchanged and pass. Installed headless Chrome was explicitly tested
  only against synthetic loopback TLS: browser songinfo upstream **0**, Rust
  replay total **1**, Range **0**, profile deleted and synthetic default profile
  untouched. Real-browser testing exposed and resolved unsupported tab-target
  attachment and navigation-pausing deadlock; lifecycle review added rejected-
  close, forced-owned-child reap and stale-Range regressions. Fetch never detaches
  voluntarily before confirmed browser exit. The reserved-host fixture rejection
  remains recorded rather than weakening the public-host validator.

  Status: **HUMAN_GATE_READY** for the disconnected Rust-caller machine contract;
  **KUGOU_HUMAN_PLAYBACK_GATE=NOT_RUN**, production disabled. This is not live
  website/account/playback acceptance or a runnable standalone Human command.
  See the [gate evidence](docs/development/kugou-authenticated-standard-gate.md)
  and [superseding contract](docs/research/kugou-authenticated-standard-v1.md).
  The implementation phase performed no commit, push, production activation or
  Human gate. Human subsequently authorized this local Git checkpoint only;
  no push, live gate or production activation is authorized by that checkpoint.

- **2026-10-27 Human-directed Core / KuGou authenticated Standard V1:** clean
  baseline `6f67814`; current task changes direction from exhausted anonymous
  media probing to offline authenticated-Web evidence. Six exact repositories
  were inspected (the five selected clients plus their MakcRe wire family).
  Echo's server gitlink equals the inspected MakcRe commit, not an independent
  protocol source. Aerome generates persistent mid/dfid and a Web signature;
  it is not Cookie-only. The current authorized-app chain includes explicit
  HTTP stages; .NET v5 still requires profile/session-derived signing, and
  music-lib's Web variant is two-hop rather than Aerome's hash/Album one-hop.

  A disconnected independent Rust candidate validates an already website-
  generated single songinfo request. No signer/device generator, real account
  operation, production resolver/capability, Vault, Bridge or Flutter route is
  added. The existing public Transport and QQ/NetEase/macOS/other platform code
  are preserved. One Rust owner holds Pending material, consumes its experiment
  attempt before await and rejects stale logout/replacement/relogin results.
  Restaging does not refill the budget. Full Standard/HTTPS/rights/identity
  evidence is mandatory; risk/limit stops dominate ordinary error fields.

  The manual tool is default-NOT_RUN, interactive/explicit-budget only, uses
  hidden input without an echoing fallback and retains no private artifact.
  It has no independently proved Web AccountSummary request; Human account
  confirmation and request authorization are not mislabeled Authentication.
  Automatic request generation, official-context provenance and real playback
  remain unproved. The [route report and unaccepted HD-031 draft](docs/research/kugou-authenticated-standard-v1.md)
  and [exact Human gate](docs/development/kugou-authenticated-standard-gate.md)
  preserve these boundaries. Existing macOS native acceptance below remains open.

  Validation: `cargo fmt --all -- --check`; locked all-target tests for
  `kugou-client`/`provider-kugou` (34 pass, 2 default ignores); explicit offline
  loopback TLS regression (1 additional pass, no KuGou DNS/service access);
  strict all-target Clippy for both crates; 4 Python consent/privacy tests;
  default wrapper and compiled Rust example both return NOT_RUN; source privacy,
  application identity and `git diff --check` pass. The TLS fixture initially
  failed certificate validation; its end-entity certificate correction retains
  TLS verification. Prefix tests also reject ID3-only/non-audio data rather than
  calling a label “usable media.” No Provider API/Bridge/Flutter production
  signature changed, so no FRB generation or unrelated platform build is claimed.
  The implementation phase performed no commit/push or Actions run. Human
  subsequently authorized the normal Git checkpoint and push; that does not
  authorize the live gate, production activation or a manual Actions run.

- **2026-10-25 Human-directed Core / macOS Run-30 follow-up:** clean local
  `3d2f4c2` was fast-forwarded to the requested `f238820` baseline after inspecting
  its action-pin-only changes. Run `40188843560` confirms a successful 137.3 MB
  Release build and only `DEBUG_METADATA_REMAINS`; the failed app was not uploaded.
  Apple's pinned cctools source and the independently verified media archive
  prove that its exact dyld compatibility `N_OPT` record is not source debug
  metadata, despite setting `N_STAB` bits. The old predicate misclassifies six
  real marker-only universal binaries, including the pinned Avcodec payload.
  The candidate recognizes only the complete record and valid local/indirect
  context; DWARF, real STABS, altered records and private paths remain rejected.

  Diagnostics now separate per-architecture DWARF/STABS states without filenames,
  symbols or tool output. Existing runtime/upstream fingerprints remain strict;
  an independent indirect-table target guard closes a demonstrated blind spot
  without changing committed upstream hashes. Preparation works on a private
  copy, validates ad-hoc identity, signs inner-to-outer, strictly verifies and
  rechecks runtime contracts before replacement. Failure/interruption rollback
  and retained backup on rollback failure are tested. No stronger strip flags,
  Xcode settings, privacy whitelist or other-platform implementation changed.

  A native-only universal executable/framework compile-strip-sign-load-ZIP test
  is wired into the macOS job before Release build. Linux deterministic gates
  pass, but that test and the real Release app/ZIP remain
  **NATIVE_MACOS_CI_NOT_RUN**. The original first object's exact identity is not
  recoverable from the old ordinal-only log; no native acceptance is inferred.
  See [macOS root cause, regression and exact native commands](docs/development/macos-debug-metadata-2026-10-25.md).
  This is a verified offline code-fix candidate, not **COMPLETE**. The
  implementation phase performed no Git publication or remote Actions run.
  Human subsequently authorized the normal Git checkpoint and push; this does
  not close the native acceptance gate or authorize a manual Actions run.

- **2026-10-25 Human-directed Core / cross-platform CI follow-up:** inspected
  run `40162179664` at `2cec96a` without changing clean local HEAD `f50c987`.
  Fixed the Windows wrapper's missing slash-spelled Rust path maps and added
  crate-scoped clang-cl file-prefix mapping for AWS-LC native C runtime strings
  that Rust flags cannot rewrite. Cargo target/build-script fingerprint checks
  and fixed, non-exempting origin hints verify the selected build inputs.
  Real rustc/Cargo and MSVC-target PE narrow/wide-source regressions pass, but
  the failed Windows DLL was not
  uploaded and native MSVC DLL/ZIP acceptance remains **NOT RUN**.

  macOS strip failures now name independent format/slice, loadable, LINKEDIT/
  dyld, export, CPU, dependency/install-name and remaining-debug categories.
  All runtime guards and pinned upstream fingerprints remain strict. Eight
  upstream Mach-O fingerprints reproduce; LLVM stripping still demonstrates
  rejected indirect-export corruption. The native macOS failure's actual
  invariant and its corrective fix remain **UNFINISHED / NOT RUN**, because
  there is no authorized Xcode host or failed app artifact here.

  AppImage's hosted Docker UID-map denial remains **ENVIRONMENT_BLOCKED**, not
  a failed application-launch result. The bounded ordinary-user preflight now
  reports safe fixed categories and remains fatal when prerequisites fail.
  Local real-window checks on both target userspaces exposed an additional
  nested WebKit sandbox defect in AppRun's temporary symlink library view.
  Real read-only bind mounts fix helper/ELF-loader visibility; the old launcher
  reproduces failure, while sandboxed synthetic local HTML loads on Ubuntu and
  Fedora with observed WebProcess `Seccomp=2`, zero effective capabilities.
  A candidate was locally repacked from the existing CI Release payload; this
  is not a new Flutter/Rust compile or remote CI pass. Further investigation
  traced the MiniBrowser/GTK pixbuf crash to missing MIME data. AppImage now
  stages the standard definitions/cache and package notice, with missing-cache
  audit and generation regressions. The final repack passes actual windows,
  PNG resource decoding, sandboxed HTML and the earlier toolbar case on both
  targets, including AppDir paths with spaces. Pre-fix failures remain recorded.

  See the [per-platform evidence and native-runner plan](docs/development/ci-packaging-2026-10-25.md).
  No auth/Provider/UI/playback/Bridge code changed, no protection was relaxed,
  and the implementation phase performed no commit/push/merge/Actions rerun.
  Human subsequently authorized a local Git checkpoint only. Earlier product and
  Human-review checkpoints below remain historical evidence, not acceptance
  of these packaging changes. Whole-task gate remains **BLOCKED**.

- **2026-10-24 Human-directed Core / NetEase official-Web session V1:** current
  implementation baseline is `7435c5178cb33d8b5114fddf5f7a5d8189435bd0`, with a
  clean worktree at task start. The existing WebView and isolated Linux
  Chromium/CDP adapters now retain required `MUSIC_U`, independent optional
  `MUSIC_R_U` and optional CSRF on the same exact NetEase domains. No R material
  is fabricated; no-R sessions still authenticate normally. Candidate staging,
  account verification and the existing Credential V2/independent vault remain
  the only authentication/storage route. Native browser cleanup, timeout,
  cancellation and Profile isolation were retained.

  NetEase gateway restore now coalesces pending vault reads and checks its
  operation epoch before Rust import. Logout, a new official login and retired
  Controllers cancel late reads before they can stage credentials. Explicit
  saved-credential rejection cleans only its owning vault epoch. A test first
  exposed that applying rejection cleanup to a new unpersisted Web candidate
  would delete the previous saved session; that case now preserves the old
  document. Another failing regression proved that an under-8-KiB Cookie header
  could serialize beyond the existing V2 import bound. Rust now checks the
  actual encoded document bound before accepting the credential; the limit was
  not increased. Both failures are preserved as reproducing regression cases.

  `FURA_NETEASE_WEB_REFRESH_DEBUG=1` emits only path, presence and fixed
  validation/verification/persistence booleans. It never logs values, lengths,
  hashes, identities, authorization URLs, Profile paths or CDP identifiers.
  An adapter not observing R is not a server-level absence claim. The
  [official-Web-first Human observation guide](docs/research/netease-official-web-session-v1.md)
  is ready. On 2026-10-24 Human reported that restarting with `flutter run`
  automatically restored the existing NetEase login. A new Linux Debug app
  process was observed, so this is one Human-reported Linux restart/restore
  PASS, not merely hot reload. Linux capture-presence diagnostics were not
  enabled in that process: independent R capture, document version and real
  refresh remain unobserved/NOT RUN. No credential was inspected or exported
  by the Agent; the maintainer-operated app performed its ordinary restore.
  WEAPI remains the single disconnected refresh candidate;
  there is no production refresh activation, EAPI fallback or invented expiry.

  Final machine checks pass the complete locked Rust workspace/all-target test
  suite, all 122 current Flutter authentication tests and the complete Shell
  regression file (the auth/Shell combined run passed 244 before the final
  diagnostic opt-out test). Dart analysis is clean; formatting checks 304
  files with zero changes; Linux Release build, Rust format, privacy hygiene
  and diff checks pass. All-target strict Clippy passes for `netease-client`,
  `provider-netease` and the Flutter Rust Bridge, including their tests. Whole-workspace
  strict all-target Clippy retains the existing QQ test-only Rust 1.98
  `unused_async_trait_impl` failures; those unrelated fixtures were not changed.
  No Bridge signature/DTO changed, so generated files were not regenerated.

  States: `AUTO_RESTORE_IMPLEMENTED`, `WEB_REFRESH_MATERIAL_CAPTURE_READY`,
  `LIVE_REFRESH_EVIDENCE_PENDING`, `PRODUCTION_AUTO_REFRESH_DISABLED`. Prior
  Settings visual acceptance below remains `HUMAN_REVIEW`; QQ WeChat, QQ Type 2,
  playback and packaging implementation were left untouched. Human subsequently
  authorized a local commit; no push is authorized by this checkpoint.

- **2026-10-23 Human-directed UI / Android 12+ playback quality Toast and
  Android Material You Settings refinement:** Human selected `HUMAN_DIRECTED` /
  `UI` for two bounded tasks: (1) replace the rectangular playback-quality
  switch notice with an Android 12+ system-style floating capsule Toast and
  authentic entrance/exit motion, and (2) refine Settings so simple enum
  preferences use compact anchored dropdown selectors (`MenuAnchor` /
  `MenuItemButton`), detailed Color Source expands inline with smooth
  animation, and the page follows native Android Material You (Material 3)
  visual hierarchy rather than nested bordered web-card containers.

  In `UserLibraryPage`, `_presentPendingPlaybackNotice()` now renders a
  centered bottom-floating `StadiumBorder` pill (`playback-quality-toast-surface`)
  using Android 12+ AOSP `toast_frame.xml` same-brightness
  `colorScheme.surfaceContainerHighest` and `colorScheme.onSurface` text with
  soft elevation (`3`), replacing the rectangular box and inverted
  `inverseSurface` banner. Because Flutter Material 3 floating `SnackBar`
  defaults `clipBehavior` to `Clip.hardEdge` and wraps its child in
  `ClipRect` + `Align(heightFactor: _heightM3Animation)`, large bottom margins
  (`100`–`152` dp) were previously clipped for the first `62.5%` of the
  entrance animation and wiped upward with a hard edge; setting
  `clipBehavior: Clip.none` and wrapping the pill in `_PlaybackToastTransition`
  (full-range opacity fade, `0.92 <-> 1.0` scale, and `6` dp vertical float)
  eliminates the clip wipe while preserving `SnackBar` timer and replacement
  ownership.

  In `SettingsPage`, the five simple enum settings (`Theme`, `Music service`,
  `Language`, `Default playback quality`, and `Lyric auxiliary`) use SDK M3
  `MenuAnchor` / `MenuController` / `MenuItemButton` triggered from a
  borderless tonal stadium capsule (`surfaceContainerHigh`, shifting to
  `secondaryContainer` with a rotating chevron while open) on wide layouts and
  a classic two-line Android `Preference` row on compact layouts. `Color Source`
  expands inline inside the existing borderless `surfaceContainerLow` group via
  `AnimatedSize` and `AnimatedRotation` (`200` ms `Curves.easeInOutCubic`, or
  direct layout under reduced motion), with unboxed Android M3 `Radio` rows,
  inset hairline dividers, and the five effective `ColorScheme` swatches.
  Following Human visual feedback rejecting AI-style nested `Border.all`
  cards, square icon boxes, and redundant top category overview chips, all
  artificial container outlines and overview pills were removed in favor of
  unboxed canvas section typography (`titleLarge` + `bodyMedium` description on
  desktop; `labelLarge` `primary` `PreferenceCategory` heading on compact) and
  unboxed `24` dp preference icons.

  Final machine verification passes `dart format --output=none
  --set-exit-if-changed`, `dart analyze`, all 104 `test/settings/` tests
  (including the 40-variant responsive/locale/theme/text-scale matrix and
  inline motion sequence), all 11 Settings Shell tests in `test/widget_test.dart`,
  and all 5 playback quality notice tests in
  `test/playback/now_playing_flow_widget_test.dart`. Pre-existing uncommitted
  CI/packaging files remain untouched. Gate remains `HUMAN_REVIEW`.

- **2026-10-23 QQ Type 2 refresh foundation + NetEase refresh investigation:**
  QQ `loginType=2` now has one explicit, bounded
  `music.login.LoginServer/Login` candidate using the existing Fura Web outer
  profile. It requires the independently retained open/access/refresh tokens,
  refresh key and absolute expiry before transport; it has no QQConnect or
  profile fallback. QQ QR and desktop quick-login fixtures prove those response
  fields and expiry survive decoding and secure-storage rotation. The existing
  Provider generation, complete-decision single-flight, staged vault recovery,
  startup/resume/read-rejection continuation and mutation no-replay owner are
  reused in offline tests. Activation is now login-type-specific: the Release
  constructor continues to enable only the previously approved WeChat path and
  rejects QQ Type 2 before network. A separate ignored, Debug-only, private-QR
  harness is prepared for one Human-operated QQ Type 2 refresh plus one account
  verification; it was not run and no stored credential was read.

  NetEase is classified **CONDITIONAL**, not production-ready. Version-two
  opaque credentials can retain a distinct optional `MUSIC_R_U`, while legacy
  v1 documents import without inventing it. QR key/poll/body sources now retain
  that field and opt-in diagnostics report only source-level presence booleans.
  The one-shot WEAPI candidate refuses missing `MUSIC_R_U` before network,
  sends only the evidenced U/R/CSRF material plus `os=pc`, requires the
  endpoint-specific `bizCode=201`, requires complete `MUSIC_U` + `MUSIC_R_U`
  response material and rejects an unchanged/no-cookie response; all failure
  paths retain the old credential. It remains disconnected from
  Provider continuation and production. The unresolved evidence is whether
  Fura's current type-1 WEAPI QR actually receives an independent
  `MUSIC_R_U`, followed by a bounded same-account refresh verification. No real
  NetEase request was made.

  Final machine verification passes the complete Rust workspace/all-target
  test suite, all 233 QQ Client unit tests plus the non-live Type 2 gate check,
  124 QQ Provider tests, 49 NetEase Client deterministic tests, 70 NetEase
  Provider deterministic tests and 113 native Bridge tests. The five affected
  production libraries are clean under strict Clippy; workspace/all-target
  strict Clippy retains exactly 46 pre-existing Rust 1.98 test-only
  `unused_async_trait_impl` diagnostics and no other lint. Dart formatting
  checks 302 files with zero changes, `dart analyze` is clean, 100 focused
  Flutter credential/continuation/login tests pass, `git diff --check` and the
  privacy-hygiene audit pass. No FRB contract changed, so generated Bridge code
  was not regenerated. Both real-account gates remain unrun.

- **2026-10-23 Human-directed CORE / QQ self-healing session V1 complete:** the
  published pre-activation baseline is
  `5667e6fb4188d4eef922f2d2f57d15ef12d94dc4`; the pre-existing uncommitted
  cross-platform packaging candidate remains preserved and outside this
  workstream. Human authorized the minimal Release activation after the bounded
  disposable-session gate accepted the exact existing Fura WeChat `ct=11` Web
  envelope. The native QQ Provider constructor now always enables that
  evidence-bounded continuation in Debug and Release; production correctness
  no longer reads `FURA_QQ_WECHAT_REFRESH_EXPERIMENT`. The retained ignored live
  harness still requires its own explicit opt-in and was not run again.
  Credential eligibility remains Provider-owned and WeChat-only: QQ type 2,
  desktop quick login, QQ Music App login, NetEase, KuGou and every other
  Provider cannot enter this route. The same app-lifetime coordinator owns
  startup/local-expiry/resume/read-rejection continuation; Rust retains the
  complete-decision single-flight, exact generation/account reservation and
  candidate validation; the serialized current-plus-stage vault owns durable
  rotation and crash recovery. Safe reads retry at most once, mutations are
  never replayed, and logout, account switch and identical-account re-login
  dominate late work. Post-commit lifecycle corrections remain in force:
  retained stages reconcile on resume, snapshot/fallback cleanup is epoch-aware,
  replacement clears obsolete recovery ownership, and temporary opaque buffers
  are zeroed even when reclassification throws.

  Release-profile tests construct the actual native Provider and reach
  `NoCredential` rather than `ProductionGateDisabled`; the same result holds
  whether the former experiment environment value is absent, `0`, `1` or
  `true`. Pinned FRB 2.13.0 generation, Rust format, all workspace/all-target
  tests, strict Clippy for the three affected production libraries, Dart
  format/analyze, 66 focused credential/continuation/read tests, privacy hygiene
  and 21 privacy regressions pass. Lifecycle soak performs 32 concurrent resume
  checkpoints, 16 restart restores, and 20 repetitions each of complete refresh
  single-flight, ten concurrent rejected reads and logout/re-login dominance;
  no duplicate flight or orphan staged credential remains. Linux Release builds
  successfully and contains no legacy experiment-gate string. The complete
  Flutter suite reaches 1010 passes and retains exactly one unrelated committed
  Settings finder failure. Workspace/all-target strict Clippy remains red only
  on 49 Rust-1.98 test-only `unused_async_trait_impl` diagnostics in pre-existing
  transports; affected production libraries are clean and no allowance or
  unrelated rewrite was added. This completes the machine-verifiable QQ WeChat
  V1 production implementation. It does not complete physical-device or
  long-duration account soak, cross-platform native secure-storage evidence,
  other QQ login types, NetEase refresh or any other Provider. See the
  2026-10-23 activation record in
  [the session audit](docs/research/provider-playback-session-audit-2026-10-06.md).

- **2026-10-09 Human-directed CI / Packaging / Artifact Security:** initial
  HEAD and tracked/live `origin/main` are
  `0d555f8e09dafdd5c7eb0c6d8cc98d6615735b10`, with a clean worktree. The four
  failed jobs in run `37769693045` are investigated from their complete logs;
  failed SHA `7fd3329ab359267d9e90a0a83384a4e8fe6b9624` is evidence, not a reset
  target. Only packaging, build-path privacy, artifact inspection and their
  tests/documentation are in scope. Settings and other product behavior remain
  unchanged; the earlier Settings Human visual gate is not closed by this task.
  Local candidate, negative evidence, precise native-platform gaps and review
  commands are recorded in
  [the packaging investigation](docs/development/ci-packaging-2026-10-09.md).
  Fresh ARM64/x64 Release APK build, complete native/manifest/verifier payload
  checks and final privacy audits pass. The pinned AppImage builds/extracts;
  438-ELF final audit and actual ordinary-user X11-window startup pass in both
  Ubuntu 24.04 and Fedora 43 clean OCI filesystems without preinstalled app
  runtime libraries. Privacy regressions, download failures, relevant packaging
  tests, source identity/privacy, actionlint/ShellCheck and diff checks pass.
  Original Windows/macOS first-party artifacts were not uploaded by the failed
  jobs; their exact section-level origins and fresh MSVC/Xcode final artifacts,
  signatures/loading/startup remain NOT VERIFIED. The Apple-only strip guard
  retains the negative LLVM indirect-export evidence rather than claiming a
  proxy pass. There is no fresh complete hosted workflow success claim.
  No commit, push or new hosted workflow run is authorized.

- **2026-10-09 two official M3 representatives, pending Human review:** initial
  HEAD/tracked origin/main `5a51b73b180e878f529ba011fbd1b0a059535c6c`, clean tree.
  Human explicitly limits this candidate to Theme and Color Source, using
  Flutter 3.47.1 and official samples commit
  `5541c59ab8e9d7e74c1a35ef22bd43a487fc596c`. Theme uses SDK
  showModalBottomSheet/RadioGroup/RadioListTile, stock handle/scrim/motion and
  locally scoped M3 defaults, with the reference's 640dp desktop maximum width.
  Color Source uses select-only DropdownMenu/DropdownMenuEntry with real
  availability/effective palette, replacing its inline radio configuration.
  Other four settings retain their previous anchored interaction; Shell,
  persistence/schema and Core production code are unchanged. Candidate checks:
  34 focused Settings tests, eight actual MusicApp/Shell renders, four adjacent
  Shell/palette/player tests, scoped analysis/format and real Linux Debug
  integration pass. The latter uses a disposable preference key, performs two
  saves/readback and deletes only that key; no real-account access. Current
  selection/dismissal no-write, storage rollback and stale/disposed callbacks
  are covered. The selected-radio no-callback behavior was corrected with SDK
  toggleable selection (dismiss with no write); the render fixture's initial
  dark theme was corrected and verified before handoff. Eight Chinese renders
  (desktop/compact, sheet/dropdown, dark desktop and compact 2x) are outside Git:
  `/tmp/fura-settings-official-representatives-20261009/`. They are widget-render
  evidence of current production composition, not native tests of five OSes.
  Per Human instruction: no agy, no further selector rollout/polish and no
  promotion to `docs/design/settings-shell.md`. Human visual acceptance remains
  open. No commit/push/reset/restore/clean/rebase/force push performed.

- **2026-10-08 Human-directed Settings interaction restoration:** starting
  HEAD/origin/main `9377611976202aed92219085a491258d970aaa73`, worktree clean.
  Latest Human instruction supersedes the BottomSheet/DropdownMenu interaction
  contract only: five short settings use compact M3 MenuAnchor/MenuItemButton
  selectors; Color Source expands detailed configuration inside its existing
  grouped surface. Shell, row composition, grouped surface, effective palette,
  settings owner/schema/persistence/rollback and all Core work remain unchanged.
  agy may only review actual final renders for machine interaction/accessibility
  issues, not choose the model or redesign. No Git publication is authorized.
  Candidate implemented: SDK MenuAnchor/MenuController/MenuItemButton for short
  choices, inline RadioGroup/Radio details with the existing small real palette.
  Superseded modal presentation helper is removed; no DropdownMenu, BottomSheet,
  Color Source popup, second Card or new framework is introduced. Deterministic
  testing reproduced/fixed compact intrinsic-menu clipping, retired callbacks
  writing after reopen, and selected semantics outside the SDK's label owner.
  Current menu selection and labelled Radio states are tested as actual merged
  semantics; shared visual theme and business settings owner remain unchanged.
  Final Settings suite passes 104 tests and whole MusicApp suite passes 123;
  40 responsive/localized/light-dark/1x-2x variants plus motion sampling pass.
  Two actual integrated synthetic-player captures preserve Queue/session,
  one resolution and zero stop while underlying Shell controls remain reachable.
  Final real Linux Debug/GTK storage integration passes three disposable-key
  writes/readback, cancellation/current no-write, 30 repeated popup dismissals,
  inline expand/save/reopen and 2x text; teardown removes only that fixture key.
  Failed GTK focus assertions remain separately recorded. Tracing confirms
  inactive-window cases defer focus until resumed; deterministic resume tests
  and the actual resumed trace pass. Inactive cases are not blanket host-focus
  acceptance. SDK closing-animation timing is not a synchronous reopen promise.
  Analysis/format/privacy/diff checks pass. New remote CI, other native targets
  and Human visual acceptance are not inferred from widget platform variants.
  Actual installed agy final read-only review failed Eligibility with service
  UNAVAILABLE/503 after model readiness; no substantive render review completed.
  No model substitution, preflight/design consultation or further polish follows.
  Exact proof boundaries and retained negative evidence are recorded in
  [Settings Shell](docs/design/settings-shell.md), with screenshots/logs outside
  Git. External agy review and Human visual review remain open; no other WHAT
  is selected. No commit/push/reset/restore/clean/rebase/force push performed.
  Human subsequently authorized publication with `提交git`, under the standing
  commit-and-push instruction. Live remote main was rechecked at
  `7fd3329ab359267d9e90a0a83384a4e8fe6b9624`: its two new commits contain only
  the merged Dependabot Rust toolchain Action SHA update, with no governance
  change or Settings overlap. The local branch fast-forwards to preserve that
  update before this candidate is committed. The production Settings source
  and scoped diff hashes still match the tested/rendered snapshot. Publication
  does not establish Human visual, agy or new remote-CI acceptance; the gate
  remains `HUMAN_REVIEW`.

- **2026-10-08 Human-directed official Settings component correction:** starting
  HEAD and tracked origin/main are `ba4ce107a538d1399dfb353515a4b9295b2335e0`;
  initial worktree clean. Human retains existing Settings layout, grouped
  surfaces and business/persistence owner, but supersedes the prior custom
  choice sheet and anchored Color Source model. Five simple settings now use
  official Flutter M3 BottomSheet/RadioGroup/RadioListTile at full current
  application-window width on all platforms, with stock handle, existing
  theme, top-only rounded corners and content height. Color Source uses actual
  DropdownMenu/DropdownMenuEntry in the row's control area, with small truthful
  availability/effective-palette support below. No project custom MenuAnchor,
  inline disclosure or MD2 dropdown remains. SDK DropdownMenu internally owns
  a MenuAnchor; that is not a project custom popup. The existing route-completed
  focus restoration and stale/disposed/save/rollback guards are retained.
  Machine testing reproduced post-save supplied-node focus revocation and
  unsaved arrow-key preview surviving Escape; only presentation lifecycle
  corrections are made, with negative evidence retained outside Git.
  Actual renders precede any further visual decision. The latest Human
  instruction restricts agy to machine-oriented read-only review, not design.
  Validation and evidence are recorded in
  [Settings Shell](docs/design/settings-shell.md). No Core/Provider/playback,
  governance definition, schema or unrelated dependency changes are authorized.
  Final Settings suite passes 117 tests; whole MusicApp suite passes 123.
  Forty size/language/brightness/scaler variants and the SDK motion capture
  pass, with eight requested states and additional 2x/Shell evidence inspected.
  Real Linux GTK Settings/plugin/preference integration passes exactly three
  disposable-key writes, current/cancel no-write, readback, focus and 2x,
  without account access. Integrated synthetic-player tests retain the same
  Queue/session, one resolution and no stop. Analysis, format and diff checks
  pass. Read-only agy component and fresh integrated audits use the configured
  Gemini 3.8 Flash (Low), restricted to machine checks. Its screenshot-only
  contrast concern is checked against actual active theme roles (AA text tests
  pass); inactive scrim background and decorative swatches are not active text.
  Its COMPLETE/blanket acceptance claims are not adopted. No new native target
  or remote-CI result is inferred from widget platform variants. Human has not
  accepted these renders; no further design/polish iteration is selected.
  No commit/push/reset/restore/clean; candidate awaits Human visual review.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. Live remote main and current rules
  were rechecked at `ba4ce107`; publication does not establish Human visual
  or new remote-CI acceptance. The Settings gate remains `HUMAN_REVIEW`.

- **2026-10-08 Human-directed Settings component correction:** starting HEAD,
  tracked origin/main and live remote main are
  `c2cb5295dab93610eb68e276b7194e6cb4a24fdf`, initial worktree clean. Human
  retains Shell/navigation/search/compact hierarchy/player/grouped surfaces,
  but rejects default RadioListTile sheets and inline Color Source. The locked
  contract is now custom Material/InkWell/Focus/Semantics Settings rows; five
  simple settings use one FuraChoiceSheet/FuraChoiceRow/RadioGroup/Radio route
  on every platform, detailed Color Source uses M3 MenuAnchor/MenuController.
  Theme is content-height with 480 dp desktop maximum; actual palette and
  availability live only in the bounded anchored popup. Business enums, schema,
  save owner and Core/playback/MPRIS are unchanged. Mode is HUMAN_DIRECTED,
  domain UI; governance definitions remain unchanged. Implementation precedes
  actual renders/GPT inspection/bounded agy audit by explicit Human direction.
  Reproduced duplicate-primary-scroll ownership and real Linux outgoing-route
  focus overwrite are fixed by an independent menu scroll owner and waiting
  on real ModalRoute.completed, not timers. Failure logs remain outside Git.
  115 Settings tests and 123 whole-MusicApp regressions pass, including five
  platform variants, stale/disposed results, write rollback, current no-op,
  dismissal, keyboard/focus, idle pixels, real row-wide choice focus, drag and
  320 x 480 / 2x reachability. Two integrated synthetic active-player renders
  retain one resolution/no stop/Queue ownership. Real Linux GTK production
  Settings/preference integration passes three fixture writes/readback and
  removes only its own unique key, without account access or real playback.
  Ten required actual states and broader localization/size/theme captures
  were individually inspected. agy 1.2.2 used the authorized configured model,
  read-only snapshot and separate fresh integrated-page session; unsupported
  current-radio/focus/drag/contrast claims were checked against the Human
  contract, SDK and deterministic pixels/gestures rather than blindly adopted.
  No new concrete page defect was reported. Analysis and format pass; final
  source/diff checks and Android compilation are recorded with their actual
  results in [Settings Shell](docs/design/settings-shell.md). Physical/native
  non-Linux visual/runtime and remote CI are not inferred from platform variants
  or build success. UI feel/density/popup rhythm remain Human-owned;
  `HUMAN_REVIEW`, not COMPLETE. No other WHAT is selected. No commit/push or
  reset/restore/clean/rebase; all current modifications belong to this candidate.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. Actual remote main and current rules
  were rechecked at `c2cb529`; publication does not establish Human visual,
  physical-device or new remote-CI acceptance. The Settings gate remains
  `HUMAN_REVIEW`.

- **2026-10-08 Human-directed Linux playback correction:** starting HEAD and
  tracked/live origin/main are `aea2cf1a8edc879917fc2b48b07255fc5e2671fa`,
  initial worktree clean. Human pauses Settings visual work and selects native
  failure semantics followed by direct Fura-owned MPRIS. Mode stays
  `HUMAN_DIRECTED`, domain changes to `CORE`; Settings acceptance remains a
  separate historical pending claim. No Provider/UI work or Git publication
  is authorized. Pinned media_kit 1.2.6 error data is an uncorrelated mpv log
  stream, not terminal state. Before-fix false-fatal seek reproduction is
  retained; source-generation-owned unexpected unload, channel/operation
  failure and existing deadlines now define failure. Explicit stop/replacement
  and stale/disposed messages cannot kill a new source. Independent native
  runtime passed before MPRIS changes. Follow-through also reproduced/fixed
  concurrent-open source capture, early-returning concurrent host disposal
  and a queued MPRIS SetPosition targeting a UI-replaced Track. Seek now keeps
  its existing MPRIS Track path through dispatch; global modes/volume do not.
  Linux now uses direct FuraMprisSystemMediaEdge -> existing Queue/controller
  -> preserved ProjectMprisPlayer -> DBus, without AudioService init/messages,
  a second engine, Queue or Flutter engine. Real native/session-bus Debug and
  Release passed retained EOF, replacement/Next, pause/resume, seek, genuine
  corrupt-source/unexpected-unload failure, all advertised MPRIS commands,
  advancing position, disposal and same-name restart. Retained gate has
  resolve=1/open=1/seek=33/play=34/stop=0, no fatal/rebuild or extra HTTP reads.
  147 affected tests and 131 application/selector regressions pass; existing
  real MP3/M4A/FLAC, 100-source and 100-cached-EOF suites passed. Only the direct
  audio_service_platform_interface dependency is removed, retaining 0.1.3
  transitively and unchanged other pins/registrants. Analysis, format/privacy,
  final production Release build and diff checks are recorded in the dated
  [native/MPRIS audit](docs/research/linux-playback-failure-mpris-ownership-2026-10-08.md).
  Combined desktop runner failure was traced to the SDK's reused closed log
  reader; isolated native/bus executions pass, no SDK workaround or upgrade.
  TD-018 still needs fresh native traces/upstream settlement or physical-device
  evidence; local Linux cannot establish Android/OEM/real-account acceptance.
  Settings remains a separate Human visual claim; Core candidate awaits Human
  review. No commit/push/reset/restore/clean or further task selection.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. Live remote main and current governance
  were rechecked at `aea2cf1`; publication does not establish original ordinary-
  media, physical-device or new remote-CI acceptance. The Core candidate gate
  remains `HUMAN_REVIEW`.

- **2026-10-07 Human-directed Settings interaction correction:** starting HEAD
  and tracked origin/main were `73da77571e4cb289b178803824d8a7a1cb4867bd`,
  initial worktree clean. Human retained grouped surfaces but rejected the
  Agent's Android-native interpretation and all-enums modal classification.
  Five simple settings now share one content-driven 520 dp Flutter M3 bottom
  sheet on every platform. Detailed Color Source expands inside the retained
  group with actual radios, explanations, availability and effective palette;
  selection stays expanded and the existing save/rollback owner remains.
  Only Settings-exclusive Android channel/styles/tests/direct dependencies
  are removed; Activity/playback registration and diagnostics are unchanged.
  Before-fix failures are retained. Actual reduced-motion testing exposed
  zero-duration AnimatedSize layout mutation; direct reduced-motion layout
  fixes it. Standard idle/hover/focus pixel, stale/duplicate/invalid result,
  large-text and saving rollback tests pass, as do Settings + full MusicApp
  regressions. Actual Linux GTK selection/readback/cancel/focus/2x/inline-color
  ends `UNIFIED_FLUTTER_M3`, exactly three disposable fixture writes; it neither
  accesses accounts nor starts playback. Ordinary Android x64 Debug build,
  ten requested rendered states, integrated desktop/compact and synthetic
  active-player captures, actual motion frame sequences, analyze/format/privacy
  and diff checks pass. Real local read-only agy preflight, rendered component
  review and a separate fresh integrated-page review ran with the configured
  model; no new reproducible defect was identified. GPT rejected unsupported
  image-to-runtime/scrim/blanket-acceptance claims. Initial ADB inventory had no
  device and Waydroid was stopped; privileged shell checks required a password.
  Independent inspection found the container service already active and normal
  user session startup succeeded without sudo or data reset. Authorized ADB
  transport could not execute property reads or 10-second minimal shell probes;
  one reconnect failed before any APK installation/application launch. Android
  interaction remains unverified due to that exact environment blocker, not
  reported as Fura failure or PASS. The task-started session was restored to
  STOPPED, no app data cleared. Other non-Linux native runtimes and new remote
  CI remain unverified, not inferred from five widget platform variants. Current evidence
  and remaining Human acceptance are recorded in
  [Settings Shell](docs/design/settings-shell.md). No unrelated production
  layer, governance definition or historical evidence is rewritten. Candidate
  is not Human-accepted; no commit/push/reset/restore/clean.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. Live remote main remains `73da775`;
  current governance was checked before publication. Publication does not
  establish Human visual acceptance or Android runtime verification; the
  Settings gate remains `HUMAN_REVIEW`.

- **2026-10-07 Human visual rejection and native Settings correction:** starting
  HEAD and tracked origin/main were
  `a68c320f358fe6fcf36bd8c031d28b923f22ae35`, initial worktree clean. Human
  rejected that candidate's transparent groups and all-Flutter sheets, without
  reverting the retained Shell/navigation/search/player structure. Current
  sections share quiet `surfaceContainerLow` / existing 16 dp radius surfaces;
  desktop values and real small palette dots trail, measured compact/long/2x
  values stack. The 880 dp content constraint yields an actual 832 dp desktop
  group. All six real enums use one presentation-only index seam. Android uses
  actual Material Components `BottomSheetDialog`, Activity-owned correlated
  MethodChannel, native radio/text/scroll controls and the already-resolved
  Material 1.7.0 version. Only safe text/index/enabled and minimum brightness/
  accent tokens cross; Flutter retains enum truth/persistence. Pause/config/
  detach/disposal and duplicate/stale completion are bounded; unavailable
  Android fails truthfully rather than opening Flutter fallback. All other
  targets use one stock Flutter bottom sheet with owned-route cancellation.
  Actual investigation exposed post-save and Activity-resume focus loss plus
  native white-on-dark theme replacement. Before-fix negative evidence is
  retained; save completion/resume focus and explicit local Material dialog
  theme fix those defects, verified by deterministic and actual runtime tests.
  Settings + full MusicApp regressions pass (226); Android Debug compilation
  and three JVM result/lifecycle seam tests pass. Waydroid 1.6.3 / Android 13
  API 33 / x86_64 runs actual native Theme/Color, readback/reopen, current/
  cancel/Back/scrim no-write, underlying hit isolation and Activity pause/resume
  with focus return, ending `ANDROID_NATIVE` / exactly three fixture writes.
  Actual Linux GTK selection/readback/cancel/Escape/large-text/focus ends
  `FLUTTER_FALLBACK` / three writes. Tests use a disposable preference key, not
  accounts or playback. Actual 1440/1600/390/2x/light/dark, integrated Shell,
  native and fallback renders are inspected. Interactive read-only agy
  preflight, rendered component review and fresh integrated-page review ran
  using the existing authorized model; GPT rejected unsupported generic
  claims and checked the concrete dark-theme finding against actual pixels.
  The interrupted final desktop capture/page review was not relabelled PASS;
  only those incomplete steps were retried serially after Human's memory
  interruption. Temporary Waydroid display overrides were restored, no data
  reset occurred. Pre-existing Waydroid Flutter glyph corruption remains a
  separate limitation, not a Settings visual pass. Human owns final density,
  whitespace, native tone/physical-phone touch/insets/motion acceptance; new
  remote CI and other non-Android native runtime targets remain unverified.
  No Rust, Provider, playback/focus/Queue, auth, Settings schema, other-page
  production or toolchain upgrade. No commit/push/reset/restore/clean. Current
  fingerprint, actual image/log paths, review records and superseded historical
  design: [Settings Shell](docs/design/settings-shell.md). Gate: `HUMAN_REVIEW`.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. The remote main and current governance
  were checked before publication. Publication does not establish visual or
  physical-phone acceptance. The temporary implementation evidence directory
  is no longer present at publication time; recorded executed results remain
  historical evidence, not a claim that those temporary files are still readable.

- **2026-10-07 Human-directed Settings unification:** starting HEAD and tracked
  origin/main were `65a2be28dd4748238adf407a36e4af78ab66e4ec`, worktree clean.
  Human selected `HUMAN_DIRECTED / UI` and fixed the list + Material modal
  bottom-sheet interaction; no new design/reference decision was requested.
  All six real enum settings now share whole-row title/current-value/chevron
  interaction on compact and desktop. Nested filled Appearance containers,
  dropdowns and the permanent color expansion/radios are removed. The palette
  is a secondary row with actual effective ColorScheme swatches. Dynamic-color
  capability/brand fallback and the existing save owner/schema are retained;
  misleading system-preview availability copy was corrected. Standard route
  motion, selected radio semantics, scrollable 2x text, keyboard/focus,
  Escape/Back/scrim/current-value dismissal, saving state, persistence
  success/failure rollback, real safe-area insets and disposed-caller isolation
  pass. All Settings tests and the existing full MusicApp suite pass; added
  compact/desktop active-player tests prove the modal blocks underlying hits
  without stopping/re-resolving or replacing playback/Queue ownership.
  English/Chinese, light/dark and 1x/2x at 320/390/640/1440 dp are exercised.
  Actual Flutter component, integrated Shell and animation time-sequence
  renders were inspected. Local interactive read-only agy preflight, actual
  component-render review and a separate fresh integrated-page review were
  performed; no concrete new machine defect was identified. Human still owns
  density/spacing/desktop whitespace and final visual/runtime acceptance;
  agy and offline synthetic renders are not acceptance. Analysis, affected
  format, source privacy and diff checks pass. No Rust, Provider, playback,
  auth, Queue, startup helper, dependency or other-page production changes.
  No native-device/remote-CI acceptance is claimed; no commit/push/reset/
  restore/clean. Durable constraints, exact render snapshot/review material
  and temporary evidence paths: [Settings Shell](docs/design/settings-shell.md).
  Human subsequently authorized Git publication with `提交git` and explicitly
  requested care with remote rules. The remote-only `c59c3c6` AGENTS initiative/
  follow-through update was read and fast-forwarded before publication without
  touching the Settings production diff or discarding work. Publication does
  not constitute Human visual acceptance; the Settings gate remains
  `HUMAN_REVIEW`.

- **2026-10-07 Human-directed Linux startup/dependency audit:** Human explicitly
  selected `HUMAN_DIRECTED / CORE`; starting HEAD and tracked origin/main were
  `bd1a6d73db7fce874bf78c7191a2d79b448b3980`, worktree clean. Generated Linux
  Dart-only SharedPreferences registration was present. A controlled private
  registrant URI/shared incremental-kernel transition reproduced the exact
  pre-Rust constructor crash; an independent compiler namespace worked with
  the same packages/SDK. The privacy wrapper now scopes/restores its package
  mapping and separates private kernels by a compile-only define. Settings
  owns a lazy backend factory: the known registration-construction failure
  returns defaults/unavailable with a coarse diagnostic; programmer factory
  errors still propagate. No schema/store duplication or root-isolate manual
  registration. Fixed private Debug, subsequent ordinary Debug, private Release
  and another ordinary Debug all reach first frame; no Settings fallback masks
  those passes. Existing native Settings tests prove save/restart-read/reset in
  isolated processes. MPRIS, both music engines and local MV integrations,
  affected unit/widget suites, analysis/format and source/Release privacy checks
  pass. Ownership audit retains all ten playback dependencies, including the
  explicit Windows AudioService rollback pin and current Linux handler API;
  no dependency versions/entries, lockfile or generated registrants changed.
  Only stale normative ownership/default comments and TD-008 facts were
  corrected. Playback/focus/Queue, Provider, auth, UI and governance definitions
  are unchanged. New remote CI and non-Linux native wrapper builds remain
  unverified; no Windows rollback retirement or physical-device acceptance is
  claimed. Exact controls, ownership/retirement matrix and evidence boundaries:
  [Linux startup/dependency audit](docs/research/linux-startup-playback-dependency-audit-2026-10-07.md).
  Candidate awaits Human review; no new WHAT selected, no commit/push/reset/
  restore/clean.

- **2026-10-07 independent autonomous reliability audit:** starting HEAD,
  tracked and live remote main were
  `b52823e3416bede738ddbabcbc36773821b8224b`, worktree clean. The previous
  exhaustion conclusion was not inherited. Two finite, before-fix failing
  tasks were selected: same-source pause/stop versus newer resume could lose
  focus after successful play, and disposed MediaKit sessions could dispatch
  queued pause/seek/volume/stop. Both engines now await native quiescence plus
  focus release before resume, under the existing focus deadline, with closure
  and revision rechecked before acquisition. Diff review additionally exposed
  and fixed a revoked waiting activation acquiring focus after the barrier.
  MediaKit terminal controls revalidate inside actual native dispatch. Raw
  platform reservations, late compensation, Queue/replay/cache budgets and
  recovery limits remain unchanged. Final candidate passes 285 playback/startup
  tests, whole-app analysis/format, source privacy and identity checks. Debug
  and Release seven-case Waydroid gates each prove resolve=1/open=1, 100 retained
  replays, no repeat stop/rebuild/native errors/extra HTTP, native A/D handoff,
  background EOFs, Activity cycling, cached offline replay, delayed focus and
  incomplete-transfer restoration; terminal focus/MediaSession count is zero.
  Local helper Release registration failure was diagnosed and resolved using
  the normal full Flutter build, without production Gradle changes. Fixture
  APK source-path privacy failures and Waydroid glyph corruption remain local
  diagnostic limitations, not accepted distributions/visual results. Ordinary
  no-define D Release builds and passes artifact privacy; it is restored with
  install-r without launching stored-account flows. The old internal native
  delay still needs fresh in-flight traces, never-acknowledged focus recovery
  still needs settlement/upstream acknowledgement, and physical OEM/lock/
  Bluetooth/cellular/phone-focus/long-quality memory claims remain gated.
  No further independently evidenced executable fix was selected after final
  ownership/failure-path review. Exact before/after logs, final APK checksums,
  memory observations and remaining prerequisites are in the lifecycle audit;
  TD-018 retains those unresolved boundaries. No governance, Provider, Bridge,
  Rust, UI or dependency change; no commit/push/reset/restore/clean.

- **2026-10-06 autonomous playback reliability continuation:** Human authorized
  only the existing Android retained-source/stall workstream. Starting HEAD,
  local and live remote main were `33d27585195eb6a10fab75e9be2ee4a9fba1fcad`,
  worktree clean. The earlier 5.5 s native play timeout plus ~40 s focus release
  was selected as concrete provenance, not dismissed by the baseline rerun.
  Deterministic tests proved unbounded focus cleanup, overlapping replacement
  activation, and play after disposal/late activation. A shared engine-lifetime
  focus arbiter now reserves the raw platform operation across caller timeouts;
  per-source leases forbid stale cleanup and compensate late activation.
  A second finite, failing regression proved that release could invalidate a
  same-source activation result before native play. Lease revisions are checked
  after acquisition and inside MediaKit's actual serialized play closure.
  Queue/replay/source caches, Providers and UI are unchanged. Final Android
  Debug/Release five-case runtime gates pass: resolve=1/open=1, 100 retained
  replays, no repeat stop/rebuild/extra HTTP; real background crosses two EOFs,
  twenty Activity cycles, delayed focus acknowledgement, real audioplayers
  focus and incomplete-transfer restoration pass. Ordinary A Debug starts and
  no-define D Release passes three cold starts with one available system edge.
  All 267 affected offline tests, analysis/format and source privacy pass.
  Ordinary D Release artifact privacy passes; local Debug/test APK source-path
  findings remain failures, not distributable acceptance. The exact old native
  delay cause still needs fresh in-flight native traces; audio_session exposes
  no safe cancellation/settlement reset for a never-acknowledged call (TD-018).
  Physical/OEM/Bluetooth/cellular/phone-focus and long/high-quality memory
  claims remain device-gated. No further independent evidence-backed machine
  task was found in this authorized direction after final failure/diff review;
  these precise blockers are recorded, not generalized as full completion.
  The implementation checkpoint performed no commit/push/reset/restore/clean.
  Human subsequently authorized Git publication with `提交git`, under the
  standing commit-and-push instruction. Publication does not change the
  physical-device gate or close the historical native-delay finding.

- **2026-10-06 Agent governance correction:** Human retained execution modes
  and redefined them by task-selection authority. `HUMAN_DIRECTED` means
  Human selects WHAT and Agent determines HOW and exhausts that task without
  selecting another WHAT afterward. `AUTONOMOUS_DEVELOPMENT` means Human
  authorizes a direction and Agent may select successive finite evidence-backed
  WHATs inside it. Both use identical engineering rigor. The mode-free policy
  in `6b0efc` was incorrect and is superseded by this correction. The current
  persisted mode remains `AUTONOMOUS_DEVELOPMENT`; this governance correction
  is not a mode switch. `HUMAN_GATED_REGRESSION` is no longer a current mode;
  regression is a task type. Acceptance gates block only dependent
  claims/actions, and negative machine evidence must be investigated to a
  precise evidence/authority boundary before asserting exhaustion. Historical
  mode labels and checkpoint results below remain dated evidence, not live
  execution policy. In particular, the prior playback baseline's `NONE` does
  not prove that the observed play timeout / delayed focus release has no
  bounded investigation left. This governance-only task does not reopen or
  resolve that playback investigation, replace its pending physical gate, or
  authorize adjacent product work. Playback scheduling fields are retained.

- **2026-10-06 resumed Waydroid Android acceptance:** starting HEAD/local and
  live remote main were `fa73c90e2a40fad08f526cbdd86d7853d8ad35f4`, worktree
  clean. Existing Waydroid 1.6.3 / Android 13 API 33 / native x86_64 was normally
  started and Human-authorized for ADB without init, image/data reset or host
  policy change. Real Rust Queue/default-D MediaKit/focus/system-edge Debug
  and Release gates passed 101 EOFs/100 replays with resolve=1, open=1,
  seek=100, play=101, stop=0, normal rebuild/nativeErrors/extra HTTP=0.
  Actual Activity background crosses two EOFs; twenty pause/resume cycles,
  twenty cached-offline replays, incomplete-transfer restore and an injected
  seek timeout followed by one explicit bounded native recovery pass. A real
  ownership omission was found: manifest-disabled audio_service still spawned
  an extra cached Dart engine on Activity attachment. Registration is now
  gated before attachment with the existing native stack flag; A rollback is
  retained and D has one entrypoint/MediaSession/focus owner. Startup/stack
  diagnostics now reach logcat without DevTools, including Release. Ordinary
  A Debug starts, and ordinary no-define D Debug/Release each pass three cold
  starts; ordinary D Release is left installed, not the fixture APK. The final
  baseline passes, but a parallel-build/near-full-host-swap Debug trial really
  failed at play timeout and delayed focus release; that negative evidence
  and unconfirmed cause are retained, not relabelled PASS. Physical phone,
  Bluetooth/cellular/OEM/focus acceptance and the original freeze remain
  pending/unverified. Playback Queue/replay/cache, Provider/refresh and UI
  design are unchanged. Exact artifacts, memory, counter evidence and scope
  are in `docs/research/android-repeat-one-lifecycle-regression-2026-10-06.md`.
  Current baseline machine work is exhausted; Human physical review remains.
  No commit, push, reset, restore, clean or account automation occurred.

- **2026-10-06 Android retained-source lifecycle regression:** HEAD and local
  `origin/main` both start at `9098912210289d7bdb504f26d4a0c50dad0767f2`, with
  a clean worktree. `adb devices -l` lists no device: physical acceptance is
  **DEVICE_REQUIRED**, not PASS. Only playback diagnostics, targeted offline
  regressions and their evidence/debt are in scope. Repeat-one follows Rust's
  typed replay action directly into the retained session's seek/play, without
  resolution/open. No playback-state or cache-budget fix has been justified by
  the tests so far. The trace now includes Queue action, replay phases, native
  operation result, retained/released focus and bounded-rebuild category on
  stdout for Android logcat; it contains no source or native-error body. TD-017
  records Provider-wide resolution head-of-line blocking without refactoring it.
  The prior QQ/NetEase refresh, KuGou media and persistent-cache work is not being
  continued. Physical background/lock/network/Bluetooth and mobile memory remain
  unverified; no emulator can replace this gate. Detailed results are recorded
  in `docs/research/android-repeat-one-lifecycle-regression-2026-10-06.md`.
  No commit, push, reset, restore, clean or stored-account automation is allowed
  by this task.

- **2026-10-06 playback/cache, profiles and refresh checkpoint:** starting HEAD
  and local `origin/main` were `ee8dc24697bd506155d3e16f72c4a36209efd347`
  with a clean worktree; all new changes remain uncommitted on that HEAD.
  Rust Queue completion now distinguishes replay, next/wrap and terminal
  actions. Repeat-one seeks and plays the retained source, with no repeated
  Provider resolution/open/focus acquisition. NativePlayer has a bounded
  source-lifetime memory packet cache, phase deadlines and one bounded explicit
  reload recovery; it is not cross-session media storage. QQ/NetEase resolution
  uses a sixteen-entry server-TTL, preferred-quality/generation-scoped memory
  cache with single-flight reads. QQ now guards authenticated read snapshots
  with a monotonic generation, including identical re-login. Provider-private
  Web/Desktop/Public profile modules move constants/headers out of transport
  defaults without intentionally changing existing request payloads. One-shot
  QQ WeChat and NetEase WEAPI refresh Client candidates have synthetic rotation,
  rejection/bounds/redaction tests, but are not installed or scheduled by the
  Providers. Automatic refresh, retry-once and durable vault rotation are
  **not implemented**: QQ's acceptable Web outer refresh profile still lacks
  live corroboration, and current NetEase EAPI evidence requires MUSIC_R_U
  whereas the existing minimal credential holds only MUSIC_U/__csrf. No
  CookieJar/device/profile rotation was used to hide this gap. KuGou Public
  remains intact and `BLOCKED_BY_MEDIA`, without a third production Provider.
  Real Linux tests passed 100 MediaKit source replacements, 100 pause/resume,
  100 EOF replays with no additional HTTP fixture request, separate MV decode/
  controls and default D-request Fura MPRIS registration. Mobile/background/
  Bluetooth, real-account refresh/media and vault restart remain unverified.
  The detailed implementation/evidence/remaining acceptance is in
  `docs/research/provider-playback-session-audit-2026-10-06.md`; the overall
  self-healing session objective is not complete. No commit, push, reset,
  restore, clean or stored-account automation occurred.

- **2026-09-27 application identity/privacy and KuGou Standard-media gate:**
  the public cross-platform application identity is now
  `com.fura.flutterustmusic`, with `Fura Project`/`Fura contributors` public
  metadata and the existing internal `flutterustmusic` compatibility names
  retained. Android namespace, Kotlin packages and Rust JNI export migrated
  atomically; Apple bundle/test identifiers, Linux GTK/desktop/package
  metadata and Windows version metadata use the same project identity. The
  secure-vault account namespace, Android notification channel and Linux MPRIS
  names are also canonicalized without attempting cross-identity credential or
  sandbox migration. First-party source, identity and sensitive-filename
  audits pass. A privacy build wrapper gives Flutter's generated plugin
  registry a stable package URI and remaps Rust build roots; Android native C
  dependencies and Linux plugin `__FILE__` paths receive matching compiler
  prefix maps. Locally built Android ARM64 and x64 Release APKs use the new
  package/JNI identity and pass strict artifact scans. A Linux Release bundle
  passes the same scan, excludes stale Debug kernel payload and uses only
  `$ORIGIN`-relative RUNPATHs. Windows and Apple artifacts still require fresh
  native runners; iOS Simulator remains a Debug-only path and is not claimed
  as path-private Release evidence. Separately, static comparison of the two
  independent KuGou client families found no acceptable proven Standard-media
  contract: `/v5/url` still depends on disputed app/signature and
  device/install-shaped fields, while `/v6/priv_url` remains an unsafe
  HTTP/device/encrypted family. The prior 40/40 live window stayed closed, so
  no resolver, capability, BuiltInProvider, Bridge, Settings or UI integration
  was added. `KUGOU_UI_PRODUCTION_GATE = BLOCKED_BY_MEDIA`; Git-history privacy
  remains a separate Human decision. No commit, push, tag or release occurred.

- **2026-09-24 Provider parity implementation closure candidate:** the existing
  KuGou Core, QQ CDN dispatch cache and NetEase lyric-v1/YRC work remain in
  place. Confirmed Track Like and Album favorite writes now apply only a target
  delta and no longer restart membership scans at offset zero; unknown outcomes
  retain the old account snapshot, isolate the target, and build an atomic
  replacement. NetEase now actually uses its existing `/api/song/like/get`
  client read as a generation-scoped, single-flight account snapshot while the
  Liked Playlist remains the display-order source. Confirmed Like/Unlike
  updates that snapshot without another read, concurrent Hearts share the cold
  request, and replacement-account work returns `Replaced`. Flutter startup
  intersects product policy with the running Rust descriptors, so missing Core
  mutation capabilities fail closed and unaccepted NetEase foundations cannot
  become UI actions. KuGou's separate Search/Catalog/Lyrics descriptor remains
  outside `BuiltInProvider` and Settings. Opt-in
  `FURA_PROVIDER_DIAGNOSTIC=1` tracing reports only coarse operation/cache/
  request/outcome/generation fields. The four cache ownership classes and
  their invalidation rules are recorded in the built-in integration guide and
  parity audit. An explicit Bridge refresh signal now separates genuine manual
  membership refresh from an offset-zero presentation load: NetEase reloads
  `/api/song/like/get` only for that signal or an unknown mutation outcome,
  while confirmed writes and route re-entry retain the generation snapshot.
  Pinned FRB 2.13.0 generation, Rust format, locked workspace/all-target tests,
  affected production-library Clippy with `-D warnings`, `git diff --check`,
  ASCII-path Dart analysis and all 929 Flutter tests pass. The host's broader
  Rust 1.98.1 all-target Clippy remains non-green only on already-present QQ
  test transport `unused_async_trait_impl` diagnostics; no lint suppression or
  unrelated fixture rewrite was added. No live Provider traffic, account write,
  commit or push was performed.

- **2026-09-24 three-Provider parity and improvement audit:** local and remote
  HEAD remained
  `91c31d980d2ecf6a5fdf61b1e7e4a1d84a8fc219`; the existing uncommitted KuGou
  exact public-read slice was preserved. Current exact commits, activity,
  licenses and derivative relationships were recorded for five QQ, six
  NetEase and eight KuGou direct-client/product sources. Ports, forks,
  submodules and products using the same API server were not counted as
  independent wire votes. The QQ resolver now keeps a memory-only,
  single-flight CDN dispatch cache whose lifetime is the earliest server TTL;
  ten deterministic sequential Track resolutions fall from 20 requests (10
  dispatch + 10 VKey) to 11 (1 dispatch + 10 VKey), while VKeys, final URLs,
  credentials and identities remain uncached and unpersisted. NetEase lyrics
  now use current EAPI `/api/song/lyric/v1` and map bounded YRC words,
  translation and romanization into shared `SynchronizedLyrics`; malformed
  word tracks fall back atomically to valid LRC. Independent current evidence
  also supports client-only one-attempt foundations for Album favorite,
  Artist follow and owned Playlist `/remove`; deterministic request/error
  tests exist, but no Provider descriptor, Bridge or UI advertises them before
  a separately authorized real-account gate. QQ Search profile rotation, VKey
  batching/prefetch, external Playlist save, NetEase HiRes/effect/master
  qualities and additional product surfaces remain gated. KuGou received no
  new network traffic: its 40/40 window is still closed, KRC lacks two
  independent word-grammar implementations, modern Catalog remains blocked by
  signing/transport evidence, and media/device inputs remain outside the
  accepted boundary. The complete provenance graph, parity matrices,
  architecture decisions, rejected patterns and fifteen requested answers are
  recorded in
  `docs/research/provider-parity-and-improvement-audit-2026-09-24.md`. Rust
  format, locked workspace/all-target tests, strict production-lib Clippy and
  strict Clippy for the modified NetEase/KuGou test targets pass. The host has
  Arch Rust/Clippy 1.98.1 and no rustup; strict all-target Clippy reaches nine
  pre-existing `provider-qqmusic` test-only `unused_async_trait_impl`
  diagnostics, so it is not reported green and no global/unknown-lint allow
  was added. `git diff --check` passes. No real account write, capability
  advertisement, commit or push occurred.

- **2026-09-24 KuGou public read resumption:** starting local and remote HEAD
  were both `91c31d980d2ecf6a5fdf61b1e7e4a1d84a8fc219` with a clean worktree.
  Human opened one new 40-request anonymous/read-only HTTPS evidence window;
  it used exactly 40 single-attempt, redirect-disabled, byte-bounded requests
  and then closed without a 429, CAPTCHA, SSA or risk-control signal. The old
  strict Track-detail failure is now explained by a flat `text/html` JSON
  document, `albumid` naming, and valid `status=0`/`status=1` variance under
  `errcode=0`. Search and ranking rows matched detail on MixSongID, standard
  hash, Audioid and Album ID. Core now carries a versioned provider-private
  exact context, implements strict Track detail, public Ranking inventory and
  native 30-row paging, plus exact-hash line-timed LRC; malformed list rows are
  counted while duplicate identity, envelope and pagination contradictions
  fail closed. Focused client/Provider tests and focused strict all-target
  Clippy pass; locked workspace/all-target tests also pass. Full-workspace
  Clippy under the host's newer Rust 1.98.1 still stops on the pre-existing QQ
  `unused_async_trait_impl` diagnostics (including the already recorded live
  WeChat fixture), outside this KuGou scope; the CI baseline Rust 1.97.1 was not
  installed on this host and no warning suppression was added.
  Artist/Album/Playlist Search remains blocked by unsigned business code
  `20006`; Playlist detail downgraded to HTTP and was not followed. Legacy
  detail had no source and four representative deterministic standard-source
  probes all returned business `status=2` with no URL. Modern media still uses
  unclassified app signing and device/install-shaped inputs. Consequently no
  media resolver, BuiltInProvider, Bridge, bootstrap, Settings or Flutter
  production wiring was added:
  `KUGOU_UI_PRODUCTION_GATE = BLOCKED_BY_MEDIA`. Authentication and personal
  library remain unsupported. No account, sidecar, private secret, fabricated
  device, cross-Provider fallback, commit or push was used.

- **2026-09-24 current-HEAD Waydroid bisection and AppImage verifier
  follow-up:** the tested source baseline was
  `c865f88ab0fa165a715ff8f85a9d14283c681e4b`, then one preserved local commit
  ahead of `origin/main` at
  `cc59ea3e75ffecbc65f374ee3852b9a21d9ca2bc`; `61a24bf...` and
  `0a5939a6...` remain in history. Four separately checksummed native-x86_64
  Debug APKs from this same HEAD were cold-started in the existing Waydroid
  1.6.3 Android 13/API 33 runtime. A and B reached a real rendered Fura window
  directly. Fresh C and D installs first presented Android 13's notification
  permission UI; after the test permission was granted, both reached a real
  Fura first frame, stayed alive and top/resumed for the observation window,
  kept an empty crash buffer, and exposed exactly one Media3 session. C and D
  also emitted one non-fatal MediaKit `NativeReferenceHolder` number-parse
  exception without process death; it is recorded rather than used to justify
  an unrelated playback rewrite. Native pre-Flutter markers were visible in
  `adb logcat`, but the existing Dart `developer.log` startup lines were not;
  requested/effective stacks were therefore cross-checked through each build's
  defines, the default selector regression, and the merged-manifest ownership
  test. That diagnostic transport gap remains evidence for the physical-device
  follow-up. Waydroid therefore does not reproduce the
  Human's physical-device death, and physical Android startup remains
  `FAILED_ON_PHYSICAL_DEVICE` pending a same-build device retest. The newer
  remote workflow run `35941978035` at `cc59ea3...` passed the AppImage build
  and every native package build/verify, but both AppImage matrix entries
  failed earlier than extraction in the explicit nested-bubblewrap namespace
  probe, so final assembly remained correctly skipped. The verifier candidate
  now confines Docker's official `seccomp=unconfined`, `apparmor=unconfined`,
  and `systempaths=unconfined` exceptions to those two clean-room jobs; it adds
  neither privileged mode nor `SYS_ADMIN`. Shell syntax, ShellCheck 0.11.0,
  actionlint 1.7.7, normalization/helpers/strict-ELF tests, Android selector
  diagnostics, and the default-D merged-manifest ownership check pass. A new
  remote run is still required to prove the Docker correction, execute both
  full AppImage launch gates, and assemble the verified four-format artifact.
  The Human subsequently authorized a local commit of this evidence and
  verifier correction; no push, tag, or release occurred.

- **2026-09-24 personal-library membership lifecycle correction:** starting
  local and remote HEAD were both
  `cc59ea3e75ffecbc65f374ee3852b9a21d9ca2bc`. Track-like and Album-favorite
  membership are now authenticated-session owners rather than page-local
  rescans. QQ reuses the existing dir-201 playlist and favorite-Album page
  responses to expose Provider-owned membership identities plus independent
  membership completeness across Core, generated Bridge and Flutter; a
  malformed presentation row no longer invalidates otherwise exact
  membership, while a row lacking Provider identity cannot fabricate a
  negative. One serial single-flight preload retains its continuation, Liked
  and Favorite pages join the same page futures, normal route/widget rebuilds
  reuse the completed in-memory snapshot, and manual refresh preserves the old
  snapshot until an exact replacement is ready. Confirmed writes apply an
  immediate per-identity delta and reconcile in the background; unknown
  outcomes isolate only the requested identity, and definitive failures retain
  the prior state. Coarse diagnostics distinguish action dispatch, Bridge
  start, typed outcome and failure without logging content or identity. QQ
  Search, Album, Artist, Ranking, Playlist, Recent, personalized, related,
  New-song and Radar mappings retain mutation-capable numeric identity solely
  inside the Provider. The 1,032-Track/11-page fixture, continuation, omitted
  presentation, identity-incomplete, account replacement/logout/credential
  rejection, Like/Unlike, Album favorite/unfavorite, shared-page, atomic
  refresh and Now Playing rebuild/tap regressions pass, as do Dart analysis,
  the complete 924-test Flutter suite, locked Rust checks and 440 affected
  Rust tests.
  The pinned FRB 2.13.0 generation is current. No stored account was accessed:
  reversible QQ Like/Unlike plus fresh read-back remains Human review. Local
  Rust 1.98.1 all-target Clippy still stops only on the pre-existing
  `unused_async_trait_impl` diagnostic in `live_wechat_exchange.rs`; the
  repository CI baseline is Rust 1.97.1 and no lint suppression or unrelated
  live-test rewrite was added. No commit or push occurred.

- **2026-09-24 Waydroid A/B/C/D startup isolation and AppImage follow-up:**
  local and remote HEAD are both
  `61a24bfd3cb50dd3c100e42fca28e16d5fd427f7`; the retained parent
  `0a5939a6...` personal-library mutation work was not reverted or expanded.
  Waydroid 1.6.3 (Android 13/API 33, native x86_64) ran four separately
  checksummed Debug APKs from that exact clean source baseline. A and B reached
  a real first frame; C and D both crashed while creating
  `FlutterMediaSessionService` because Media3 found two enabled
  `MEDIA_BUTTON` receivers. The candidate now selects exactly one Android
  receiver, service, and FlutterEngine owner from the same Dart defines, while
  invalid defines fail closed to rollback A. This exposed and then corrected a
  second default-D startup defect: flutter_media_session 3.0.5 used
  `startForegroundService()` from an idle Queue without entering foreground,
  producing an Android ANR after the apparent first frame. A bounded public
  keep-alive handshake now satisfies the service deadline and immediately
  returns to Queue-owned playback state. Fixed A, C, and default/no-define D
  all remain alive, top/resumed, crash-free and ANR-free after real Waydroid
  windows; D retains exactly one Media3 session. Physical Android startup is
  still `FAILED_ON_PHYSICAL_DEVICE` until the Human retests the rebuilt package.
  Separately, the selected AppImage media closure is proven as
  `libmpv.so.2` → `libavdevice.so.60` → `libdc1394.so.25` →
  `libusb-1.0.so.0`; the last normal userspace SONAME is now private payload,
  not an expanded host-base contract. A current AppImage passed checksum,
  extraction, strict all-ELF audit, ordinary-user nested-bubblewrap AppRun and
  real X11-window verification in local Ubuntu 24.04 and Fedora 43 clean
  roots. Fedora's remote failure is consistent with its Docker AppArmor
  profile despite unconfined seccomp, so only the Fedora AppImage matrix entry
  adds `apparmor=unconfined` and a namespace probe; a new remote run is still
  required to prove that correction and execute the fail-closed four-format
  final assembly. No commit, push, tag, release, or remote run occurred.

- **2026-09-24 AppImage clean-room repair and Android P0 diagnostics:** from
  HEAD `a2d9ce93f82406d244d454c3b2dfb4713331442a`, the AppImage verifier now
  declares the target's Wayland cursor/EGL/server, GL/GLES/EGL, DRM/GBM, and
  ALSA/JACK/PipeWire client interfaces explicitly in both Ubuntu 24.04 and
  Fedora 43 clean rooms. The bundled WebKitGTK to GStreamer GL to Wayland
  dependency chain was proven through `DT_NEEDED`; the ordinary Pango
  dependency `libfribidi.so.0` is now carried by the AppImage instead of being
  moved into the host baseline. Nested bundle auditing classifies libraries
  against the whole AppDir payload, while host `readelf` remains isolated from
  Ubuntu payload OpenSSL. A newly rebuilt 167,143,928-byte AppImage passed
  checksum, extraction, strict all-ELF audit, ordinary-user AppRun, real X11
  window, and media/WebKit/security-store smoke in both clean rooms. A fresh
  GitHub Actions run and the final four-format assembly have not run. Android
  physical startup remains `FAILED_ON_PHYSICAL_DEVICE`; no device is attached,
  so the cause is still unclassified. Coarse native pre-Flutter markers were
  added without changing startup sequencing, and A/B/C/D ARM64 Debug APKs from
  the same detached source baseline compile, contain the marker, have unique
  checksums, and await Human device bisection. Existing personal-library
  production work is preserved but frozen; no further production wiring was
  added. No commit or push is authorized.

- **2026-09-23 personal-library evidence and implementation candidate:** the
  two built-in Providers now expose operation-specific library capabilities
  instead of relying on the legacy aggregate. NetEase implements a bounded
  100-row recent-song snapshot with truthful in-snapshot raw-offset paging and
  `totalIsExact=false`, desired-state Track like/unlike, owned-playlist create,
  and owned non-Liked playlist Track add/remove. Every write is one request,
  has typed unknown-outcome handling, and is never automatically retried.
  Flutter Bridge entry points are provider-neutral, generated with the pinned
  FRB 2.13.0 tool, and a generation-scoped typed mutation coordinator owns
  single-flight/pending/read-after-write refresh without taking Queue or
  Provider protocol ownership. Evidence-backed create/delete, Like, Album
  favorite, add/remove and Recent History behavior is wired through the
  applicable Home, Search, Album, Artist, Ranking, Discover, Playlist, Recent,
  Liked and Now Playing surfaces. Owned-playlist management uses standard
  Material menus/dialogs/bottom sheets, exact-name destructive confirmation,
  capability/ownership gating and pending-disabled actions. Compact mutation
  feedback now shares the persistent-player avoidance calculation; its
  regression first reproduced the message covering the player and then proved
  the corrected geometry without changing Queue state. All 908 Flutter tests,
  full locked Rust workspace/all-target tests, Dart analysis/format, Rust fmt,
  affected strict Clippy and `git diff --check` pass. Agy rendered review
  `71c03d89-ad53-4540-aa7c-92fade066a20` read all supplied desktop/compact
  images, found no remaining blocking visual defect, and retained Human review
  for visual judgment, runtime focus/semantics and live behavior. Real
  QQ/NetEase account reads/writes and reversible restoration remain open;
  Artist follow, external Playlist save, NetEase Album favorite, and NetEase
  playlist deletion remain evidence-blocked. Full workspace Clippy on the
  local Rust 1.98.1 toolchain is separately blocked by the newer
  `unused_async_trait_impl` lint across pre-existing QQ test fixtures; the CI
  baseline remains 1.97.1 and was not available as a locally selectable
  toolchain. No commit or push is authorized.

- **2026-09-23 Android D startup failure and AppImage verify candidate:** the
  Human reports that the default-D ARM64 development APK from source commit
  `ee186db7a48a01eb62a75252ee75ff7aebe0ec6d` exits immediately on a physical
  Android device. `ANDROID_D_STARTUP` is therefore
  `FAILED_ON_PHYSICAL_DEVICE`; successful builds, candidate packaging, and
  fake-backed engine contracts are not Android runtime acceptance. No device
  or emulator is attached to the development host, so the root cause remains
  unclassified. Source-free startup phase diagnostics now bracket Flutter
  binding, global MediaKit initialization, Rust initialization, requested and
  effective stack selection, audio-engine construction, system-edge
  initialization, and `runApp`. A/B/C/D ARM64 Debug APKs from the same worktree
  build, pass ZIP/v2-signature/ABI/native-payload/manifest inspection, and are
  separately checksummed for Human startup bisection; no launch result is
  claimed. Actions run `35831911226` passed every build and native-package
  verification and failed only the Ubuntu/Fedora AppImage extract-run audits.
  A real Ubuntu-chain AppImage shows the failing 0644 `libpangoft2` directly
  needs `libharfbuzz.so.0`, while the AppDir omitted HarfBuzz. The candidate
  now carries that exact Ubuntu runtime library and audits every ELF through
  `readelf` plus explicit bundled/system-base/missing resolution without
  changing library modes or using `ldd` in the AppImage path. The resolver
  regression and a 437-ELF real extracted-AppImage audit pass locally. Fresh
  Ubuntu/Fedora clean-room launch and final four-format assembly remain
  unverified; no commit or push is authorized.

- **2026-09-23 default-D and Linux CI repair candidate:** from clean local and
  remote HEAD `786fbfe04bce59df45259caf1274ed6318d4fc5c`, the separate Linux reusable
  workflow has been removed from the worktree and all nine DEB/RPM/Arch/
  AppImage build, clean-room verification, and fail-closed aggregation jobs are
  ordinary `Linux x64 / ...` jobs in the single cross-platform workflow. The
  AppImage helper is hermetic against ambient `GITHUB_SHA`; DEB discovery is a
  Bash script with 0/1/multiple and space-path coverage; and installed plugin
  verification checks 0644 ELF `DT_NEEDED` entries plus runtime SONAME
  resolution without adding executable bits. The no-define playback request is
  D, with effective D on Android/Windows/macOS, MediaKit plus Fura MPRIS on
  Linux, and MediaKit plus AudioService on iOS; invalid defines fail closed to
  A. All 888 Flutter tests, analysis, targeted scripts, ShellCheck 0.11.0,
  actionlint 1.7.7, a real Linux Release build/window/MPRIS startup, a real Arch
  package build, and default-D Android ARM64 Debug/Release plus explicit-A Debug
  builds pass locally. No Android device is attached; no fresh Actions run,
  Ubuntu/Fedora clean install, AppImage construction/upload, package reinstall/
  removal, Windows/macOS/iOS runtime, or final four-format aggregate has run
  for this uncommitted diff. The gate therefore remains `HUMAN_REVIEW`; no
  commit or push has occurred.

- **2026-09-20 Linux x86_64 packaging candidate:** from clean starting HEAD
  `25588d5de78c9548fe3d7ea6e13605fc6667d502`, the manual cross-platform
  workflow now builds separate Ubuntu 24.04 DEB, Fedora 43 RPM, Arch
  `makepkg`, and Ubuntu-based AppImage candidates, then gates their aggregate
  upload on format-specific clean-container install or extraction, ordinary-user
  window startup, reinstall/removal checks, and all-ELF dependency audits. The
  AppImage path pins linuxdeploy, its GTK plugin, appimagetool, and the type-2
  runtime by checksum; it explicitly carries media/WebKit helpers and modules
  while rejecting bundled glibc and loader copies. On the current Manjaro host,
  a real 16,290,293-byte pacman package was built and its metadata, payload,
  checksum, 11-ELF audit, desktop entry, and icon passed; the optional host-JDK
  JNI helper was omitted only after empty native-asset manifests and no ELF
  dependency were proven. Shell syntax, ShellCheck 0.11.0, workflow YAML,
  actionlint 1.7.7, and `git diff --check` pass. No clean install was performed
  on the maintainer system, and the DEB, RPM, AppImage, Ubuntu/Fedora/Arch
  clean-room launches, and four-format aggregate have not run because the
  changes have been committed locally but remain unpushed; Human authorization
  to push and run the manual workflow is the current blocker.

- **2026-09-19 QQ official-playlist protocol and Home Spotlight candidate:**
  current anonymous musicu observations now directly map category `3317` to
  `官方歌单` through `music.web_category_svr/get_hot_category`, and the separate
  `playlist.PlayListPlazaServer/get_playlist_by_category` request returns a
  bounded `total/v_playlist` page for that category. The implemented
  `OfficialPlaylistsProvider` remains distinct from public
  `RecommendedPlaylistsProvider`; it preserves the evidenced Playlist,
  creator, play-count and tag fields, uses one-based Provider pages, and keeps
  adjacent-page dedupe above the raw Client. Home uses an app-lifetime
  official-first Spotlight source with eight ordered candidates; timer/manual
  rotation is local and only refresh replaces the window. Official failure or
  empty content falls back to a three-item public candidate window with the
  truthful `PUBLIC SPOTLIGHT` label, while Discover remains on PlaylistSquare
  and the treasure shelf remains personalized. The generated Bridge is current;
  Flutter formatting/analyze and all 724 Flutter tests pass, as do Rust format,
  full locked workspace tests, clippy with warnings denied, and `git diff
  --check`. Anonymous bounded probes also reconfirmed category 3317, both list
  pages, total 736 and adjacent-page overlap. QQ runtime population, real
  artwork and desktop/compact visual acceptance remain Human review.

- **2026-09-18 HD-035 UI practicality and wiring candidate:** starting local
  HEAD and the live `origin/main` ref were both
  `37c6cba3e59e3bec75005a4e9591b1fc1fa78886`; the intentional dirty
  frame-phase/Roam correctness work below was retained in place. Home's local
  treasure action now refreshes only its owned shelf and stays disabled and
  visibly pending in place; public Playlist "See all" targets the retained
  Discover/Playlists destination exactly; Playlist, recommendation and Album
  cards have one truthful whole-card primary action. Compact Home gives its
  hero and Daily/Radar actions less fixed prominence, shelf navigation occupies
  the shelf edge rather than another row, player spacing follows actual player
  presence, and preview Track actions reuse Queue, Album, Artist and compact
  context behavior with explicit Queue feedback. Discover now has one shared
  content boundary, adaptive recommendation/New Album/Ranking grids, stable
  square Album art with independent metadata, an all-category compact New Song
  menu with a stable current-category Play action, and one bounded manual Radar
  continuation alongside the existing deferred prefetch. Settings receives the
  single app-owned dynamic-color candidate and labels real system availability
  versus brand fallback. Recent Plays says whether it will play loaded or
  filtered Tracks without loading the Provider total, while retaining exact or
  approximate totals, raw progress and omissions. Shared Track-row semantics
  keep the row as primary Play without excluding independent Queue, More,
  Album or Artist actions; mobile Queue/More targets are 48 dp and keyboard,
  right-click and long-press paths remain intact. Search's existing typed tabs,
  suggestions, states, pagination and catalog routes were audited and did not
  require a speculative redesign. Responsive regressions cover the requested
  320--1440 widths and every named breakpoint edge, long titles, enlarged text,
  loading/empty/content/current-Track states and semantics actions. Canonical
  Home, Discover and Settings desktop/mobile renders show no synthetic-fixture
  overflow or geometry break, but typography, real artwork density, platform
  pointer feel and actual system palette still require Human visual review.
  Dart formatting (269 files), Dart analysis, all 688 Flutter tests, Rust
  formatting, all 588 workspace/all-target tests (27 explicit live/Human tests
  ignored), strict all-target Clippy and `git diff --check` pass. No Provider,
  Rust Queue, typed continuation, bounded Search, cache, commit or push was
  changed.

- **2026-09-18 HD-035 frame-phase and Roam race correctness follow-up:**
  starting local HEAD and `origin/main` were both
  `37c6cba3e59e3bec75005a4e9591b1fc1fa78886`. Every audited scroll/layout
  notification now limits the notification frame to private sampling and
  pending intent: bounded viewport demand, shared Playlist prefetch, Radar
  prefetch, collection header collapse, Track-row hover clearing and lyric
  manual-follow cancellation commit presentation/controller mutation only
  after the frame, with coalescing and the applicable mounted, epoch,
  generation, enabled and controller checks. Existing current-Track locator
  and Home shelf metrics were already post-frame safe and remain unchanged.
  A viewport approach stays disarmed across temporary loading disable/re-enable
  and zero-visible, all-omitted, heavily deduplicated or short appends; only an
  observed retreat, sufficient threshold departure or generation change
  rearms it. Queue-level activate-current and stop commands synchronously
  invalidate pending Roam before any asynchronous playback tail, all UI and
  system media Play/Stop routes use them, and a captured terminal-intent token
  plus completed-stage check rejects late Related Tracks before the existing
  single atomic Rust append-and-advance. Semantics-enabled rapid fling,
  pointer/hover, resize, rebuild/layout, prefetch/append and UI/system
  Play/Stop races are covered alongside the existing Queue mutation
  cancellation matrix. Dart formatting (269 files), Dart analysis, all 682
  Flutter tests, Rust formatting, all 588 workspace/all-target tests (27
  explicit live/Human tests ignored) and strict all-target Clippy pass. No
  framework semantics/layout assertion remained, so an upstream Flutter
  reproduction was not warranted. No live Provider call, build, cache clean,
  Rust Queue redesign, UI polish, feature expansion, commit or push occurred.
  Real Linux rapid-wheel/resize and physical touch/semantics observation remain
  optional Human confidence checks, not substitutes for or blockers to this
  correctness proof; see
  [the continuation audit](docs/research/long-list-continuation-audit.md) and
  [the Roam contract](docs/research/roam-playback-contract.md).

- **2026-09-18 HD-035 long-list continuation and Roam checkpoint:** from
  starting HEAD `7e6b931ebe67fa9ebabfa8e697fa96eca36a6c4f`, every audited
  raw-offset Flutter boundary now consumes the exact Provider/Bridge
  continuation rather than visible row count. A shared invariant validator
  accepts advancing all-omitted windows, rejects backward, non-advancing,
  overflowing and inconsistent exact-total windows, while page-number Search
  and Radar remain native page protocols. Liked Songs and Recent Plays reuse
  loaded indexes and scan no more than two upstream pages per demand; ordinary
  Playlist Detail has no local search field. Comments build lazily and Comments,
  all four global Search types, Favorite Albums/Artists, Album/Artist lists,
  Rankings, Recommended Playlists and New Albums receive bounded viewport
  demand while retaining existing manual retry/load behavior and visual design.
  Session-local Roam is wired to the existing QQ/NetEase Related Tracks
  capability, runs only after natural sequential/repeat-off terminal completion,
  preserves exact Provider identity/order, deduplicates exact identities, and
  uses one validated atomic Rust Queue append-and-select. Queue/current/mode,
  disable, sign-out and disposal invalidate late results; failure or empty data
  leaves the Queue unchanged. The typed enable/effective API intentionally has
  no new UI or persistence in this checkpoint. Pinned FRB 2.13.0 regeneration,
  Rust format, 588/588 workspace/all-target tests (27 live/Human ignored), strict
  all-target Clippy, Dart format/analyze, 671/671 Flutter tests, Linux Release
  and Android ARM64 Release pass; the APK is 45,525,730 bytes. No live Provider
  request, account access, playback-history write, UI redesign, cache clean or
  push occurred. Only long real-collection interaction and any later approved
  Roam control/experience remain `HUMAN_REVIEW`; see
  [the continuation audit](docs/research/long-list-continuation-audit.md) and
  [the Roam contract](docs/research/roam-playback-contract.md).

- **2026-09-18 HD-034 lyric auxiliary-track machine checkpoint:** from starting
  HEAD `18177ecda96c98f306d6596a4f0deb65d64c679f`, QQ translation now omits only
  the exact trimmed `//` placeholder while original, romanization and legitimate
  slash content remain intact. One small provider-neutral helper aligns QQ and
  NetEase translation/romanization independently: unique exact timestamps first,
  then mutually unique nearest pairs inside the Human-observed 10 ms bound,
  preserving one-to-one monotonic order and rejecting ties, conflicts, crossings
  and out-of-window rows. NetEase independently parses optional `romalrc`; any
  missing, malformed or oversized optional document still cannot discard valid
  original lyrics. `FURA_LYRIC_ALIGNMENT_DEBUG` is opt-in and emits only coarse
  counts/delta buckets. Flutter Settings schema 6 persists global
  Auto/Translation/Pronunciation/Off, defaults and migrates to Auto, never
  rewrites the preference for a Track missing that auxiliary, and changes only
  presentation. The localized accessible playback-bar selector fits
  320/mobile/desktop/wide surfaces, produces at most one auxiliary semantic/text
  row, keeps explicit modes from falling back, recenters the same active original
  only while following, and preserves manual scroll, seek and word timing. Rust
  format, 585/585 workspace and all-target tests (27 live/Human ignored), strict
  all-target Clippy, Flutter localization/format/analyze, 652/652 tests, Linux
  Release and Android ARM64 Release all pass; the APK is 45,546,082 bytes. No live
  Provider request, account access, lyric body, copyrighted fixture, cache clean,
  playback-stack change or push occurred. Only Human checks of one QQ Japanese,
  one QQ English small-delta, and one NetEase auxiliary-bearing Track remain
  `HUMAN_REVIEW`; see
  [the alignment evidence](docs/research/lyric-auxiliary-track-alignment.md).

- **2026-09-18 HD-033 playback-stack bake-off:** from starting HEAD
  `a2a0c40532f7c55f58d86ab5ad742c9cac645d44`, Fura now has a developer-only,
  compile-time 2×2 experiment while retaining
  `audioplayers 6.8.1 + audio_service 0.18.19` as the no-define production
  default. `media_kit 1.2.6` uses one engine-lifetime music Player without
  taking Queue authority; exact-pinned `flutter_media_session 3.0.5` is an
  independent metadata/command edge over the same Rust-backed
  `QueuePlaybackController`; and Linux always keeps Fura's custom MPRIS. Shared
  engine contracts, system projection/command delegation, single-selection,
  audio-focus denial, source replacement, completion/error, and independent MV
  ownership regressions pass as part of all 645 Flutter tests. Linux A/B
  playback, real-session MPRIS, and Release builds pass. Android ARM64 Debug
  and Release A/B/C/D all package; all
  four Release APKs are 45,412,046 bytes with identical ARM64 native-size
  inventories because the existing MV stack already ships MediaKit native
  libraries. No Android device was attached, so notification/session/service,
  lock-screen/headset, task/background, focus/noisy, RSS and replacement-soak
  evidence remains Human review. Exact 3.0.5 source audit found unavoidable
  iOS AVAudioSession ownership, so Fura rejects the iOS candidate before
  activation and the overall gate is `HUMAN_DECISION`; A remains production,
  all rollback code/dependencies/tests remain, and no push is authorized. Full
  evidence and the physical matrix are in
  [the playback-stack bake-off](docs/research/playback-stack-bakeoff.md).

- **2026-09-16 HD-032 machine checkpoint:** from starting HEAD
  `6703ac564eb571005fafdb6d3598a89b245bffe2`, all 69 implemented response
  boundaries were classified and repaired at their actual risk boundary: 47
  collection paths isolate malformed rows with explicit omission/raw
  progression, 2 lyric documents are line-local, and 12 security plus 8
  singleton paths remain strict. NetEase Liked/playlist good-bad-good order,
  search, comments, lyrics/translation, optional presentation metadata and
  raw-cursor progression have deterministic regressions. Domain and the
  existing Bridge carry endpoint-specific omission fields; Flutter shows one
  shared localized, semantics-safe inline notice without shifting visible-list
  queue indexes. Six new Rust integrity tests and seven new Flutter tests were
  added. Rust format, 577/577 tests (27 live/Human ignored), all-target Clippy,
  Flutter localization/format/analyze, 625/625 tests, Linux Release and Android
  ARM64 Release all pass. No live provider request or KuGou scope expansion was
  made; its network gate remains closed. Commits are local and no push was
  performed. Only real-account observation of naturally malformed
  Liked/playlist/comment/lyric data remains `HUMAN_REVIEW`; full evidence is in
  [the upstream response integrity audit](docs/research/upstream-response-integrity-audit.md).

- **2026-09-15 KuGou identity evidence gate:** the committed public Track Search
  remains the only implemented KuGou capability. A bounded legacy mobile detail
  observation partially linked Search `FileHash` to equal `MixSongID`, Album and
  true Artist identities, but two strict Search-to-detail live gates failed with
  `ResponseShapeMismatch`, including after removing the separately unproved
  `Audioid` equality. The complete uncommitted detail client, Provider mapping
  and Catalog advertisement were withdrawn; no permissive parser or half-
  implementation remains. The workstream reached exactly 20 HTTPS requests
  plus one 4 KiB HTTP artwork Range comparison, so its network budget is closed.
  Current official public assets did not expose a closed unsigned detail route,
  while the modern family requires still-unclassified signature and
  device/install-shaped material. Per HD-031's identity gate, no additional
  Artist/Album/Playlist/Lyrics/Media endpoints, Bridge surface or Flutter UI are
  being piled onto the unresolved model. Resumption requires a scrubbed
  structural fixture, a separately authorized evidence window, or a Human
  classification of the modern boundary. Existing QQ Music, NetEase, Flutter
  UI and retained build caches are unchanged. No push.

- **2026-09-15 KuGou Track Search Core slice:** independent `kugou-client` and
  `provider-kugou` crates now implement one direct, unsigned, anonymous HTTPS
  Track Search page with strict input/body/content-type/page/identity bounds.
  Provider mapping keeps `MixSongID` opaque under `kugou-music`; quality hashes
  remain private search context, zero Artist IDs remain display-only, absent
  Albums remain absent, and only exact `imge.kugou.com` artwork is upgraded to
  HTTPS after same-path byte-equivalence evidence. No signature, `dfid`, Cookie,
  persistent device identity, QQ credential, QQ identity, TME abstraction,
  sidecar or cross-Provider fallback was added. Five client contracts and two
  Provider contracts pass offline; strict focused Clippy passes; the default
  suite ignores live work; and an explicit one-request anonymous compatibility
  test passed without logging query, body, title or identity. Bridge and Flutter
  are intentionally unchanged because Search alone is not a coherent finished
  KuGou product surface. Canonical identity remains partial until Track detail,
  collection, lyrics and media evidence agree. The later detail gate did not
  pass and is recorded separately above. No push.

- **2026-09-15 HD-031 KuGou workstream activated:** the Human authorizes a
  third static, public/read-first KuGou Provider and restores
  `AUTONOMOUS_DEVELOPMENT / MIXED`. Starting HEAD is
  `83a0b1fb3122cc87e91f1117f4e0e5a276a8cea0` with a clean working tree. Current
  provenance audit confirms MakcRe/KuGouMusicApi at `4504b5d` is the common
  wire implementation embedded by MoeKoeMusic (`a5a9801` gitlink) and
  EchoMusic (`4504b5d` gitlink); the GPL clients count as separate product
  integrations but not independent protocol sources. KugouMusic.NET at
  `334516b` is an independent modern MIT cross-check. An unsigned, anonymous
  HTTPS observation of the legacy public Track Search returned a valid bounded
  page with `MixSongID`, `FileHash` and `Audioid`; the modern unsigned route
  returned a non-success envelope. The next slice is an independently written,
  bounded Rust search client and exact identity mapping. No third-party code or
  service was run, no account/VIP/write action occurred, and no push is
  authorized. Existing UI review candidates remain intact and pending rather
  than accepted or discarded.

- **2026-09-15 M4 interaction-polish checkpoint:** Recent Plays' outgoing
  collapsed header now re-evaluates live width during `AnimatedSwitcher`
  resize, preventing the reported 27 px overflow without changing data,
  paging, Search, Refresh or Shell ownership. Flutter's Linux embedder source
  attributes the accompanying OpenGL message to a 100 ms framebuffer-size
  wait; the reported PID left no coredump, OOM, GPU Xid or journal crash
  evidence, so no renderer/backend override was added.

  Collection Refresh placement, collapse and shared Track rows follow
  [Collection Detail design](docs/design/collection-details.md). The offscreen
  current-Track locator now coalesces scroll/metrics/identity changes after
  layout and keeps one stable, semantics-safe button subtree. Search follows
  the provider-neutral [Search design](docs/design/search.md): raw submission is
  always first, derived candidates are bounded and stale-safe, and both Search
  and Home use field-width anchored popups with shared keyboard, mouse, touch
  and accessibility behavior. Search result state updates now remain inside one
  stable type-owned `AnimatedSwitcher` child, so rapid repeated failures cannot
  retain duplicate keyed error panels while type changes still animate.

  Compact Expanded playback follows [Now Playing design](docs/design/now-playing.md):
  one continuous Shuffle/Previous/Play/Next/Repeat/Quality/Queue strip uses
  40 dp secondary targets, a 48 dp primary action and bounded 2--4 dp gaps. One
  formula centers the primary action when the whole strip fits and otherwise
  shifts the complete strip toward its leading edge; no control clusters or
  `FittedBox` remain. The 320 dp fallback removes only Quality, with RTL and
  reduced-motion coverage. The prior artwork-responsive hero, dynamic-color
  side sheets, comment avatars, tonal top bar and first-play entrance remain
  intact.

  Focused interaction suites, generated localization, 256-file formatting,
  direct Dart analysis, all 617 Flutter tests, Linux Release, the current
  Android ARM64 Debug build, the prior Android ARM64 Release build and
  desktop/compact visual matrices pass without layout
  exceptions. Real Linux rapid resize/disconnect behavior, physical touch
  density, provider suggestion usefulness, IME variation and final visual/
  motion acceptance remain `HUMAN_REVIEW`. Build caches were retained; changes
  are local and no push was performed. The separately reported large-collection
  rapid-load `RawTooltipState` multiple-ticker and
  `semantics.parentDataDirty` failure remains an uninvestigated machine
  regression for a later bounded task; this checkpoint does not claim it fixed.

- **2026-09-15 HD-030 Android system and NetEase playback machine pass:** the
  two failures were diagnosed independently while retaining one root
  `AppPlaybackHost`, one Rust positional Queue, one
  `QueuePlaybackController`, one handler and the existing audioplayers engine.
  `ANDROID_SYSTEM_PLAYBACK` source audit found that
  `audioplayers_android 5.3.0` independently requested
  `AUDIOFOCUS_GAIN`, while `audio_session 0.2.4` was configured but never
  explicitly activated. The player context now disables plugin-owned focus;
  `audio_session` is activated before play and released on pause, stop,
  completion, failure and disposal. `audio_service 0.18.19` still owns the
  Android Service, MediaSession, notification, wake lock and media-button
  callbacks, with a tested initialization success/failure seam and secret-safe
  initialization/state/command/engine diagnostics. For
  `NETEASE_ANDROID_MEDIA_PLAYBACK`, a bounded anonymous observation found an
  upstream HTTP source at exact host `m701.music.126.net`, M4A format and
  1200-second TTL; same-path HTTP/HTTPS 4 KiB Range requests both returned 206
  and an MP4 signature without extra headers. The NetEase Rust boundary now
  upgrades only strict `m` + 1–4 digits + `.music.126.net` HTTP hosts to HTTPS,
  preserves path/query, and rejects user-info, ports, fragments, foreign
  schemes/labels and lookalikes. The post-fix live observation reports HTTPS
  with the same equivalent A/B result. Rust format, 560 tests with 26 explicit
  live-or-Human tests ignored, strict
  workspace/all-target Clippy, Dart formatting of 253 files, direct Dart
  analysis, all 601 Flutter tests, the Linux real-session system-playback
  integration and Linux Release build, plus Android ARM64 Debug/Release and
  Release lint pass. The Release
  APK is 45,033,904 bytes, min 24/target 36, v2 signed with the development
  Debug certificate, contains only `arm64-v8a` including
  `librust_lib_flutterustmusic.so`, and passes 16 KB ZIP/ELF alignment checks.
  Lint reports 0 errors and the existing Gradle-version warning. No Android
  device is attached, so notification, lock screen, media buttons,
  focus/interruption, background/task lifecycle and real-account NetEase audio
  progress remain the explicit
  [Human runtime matrix](docs/research/android-system-playback-runtime-checklist.md).
  Build caches were retained; no new technical debt was opened. No push.

- **2026-09-14 responsive Shell, Settings motion and Artist collapse:** the
  large-screen top bar is now one persistent Shell-owned surface across Home
  and Settings, so its centered search field keeps the same geometry instead
  of entering and leaving with the page transition. Settings peer sections use
  a sequential fade-through that unmounts the outgoing content before mounting
  the incoming content, eliminating the formerly overlapping transparent
  pages. Playlist, Album, Ranking and Artist details suppress the redundant
  Shell title after collapse; Back is overlaid without moving the search field,
  and Playlist Refresh moves to a separate 48 dp target beside that field while
  retaining its real loading/disabled state. Artist Tracks and Albums now use
  the shared collection detail layout, continuously reducing artwork from 156
  to 64 px and tightening metadata as the active list scrolls. An embedded
  Artist surface now owns the Material needed by reusable track-row ink
  interactions. Direct Dart analysis and all 598 Flutter tests pass. Desktop
  Settings, expanded/collapsed Artist and desktop-collapsed/mobile Playlist
  review artifacts were rendered without overflow; final motion feel and
  aesthetics remain `HUMAN_REVIEW`. The earlier uncommitted NetEase
  compatibility work remains intact; build caches were retained. No commit or
  push.

- **2026-09-14 NetEase official-login and catalog compatibility repair:** four
  independent regressions were reproduced at their owning boundaries and fixed
  without replacing the existing compatibility paths. Windows WebView2 did
  clear cookies and persistent website data, but `webview_all 1.4.1` reports
  session storage and service workers as unsupported, so Fura's former
  `isComplete` check always discarded the candidate credential; the Windows
  policy now accepts only that exact unsupported pair while still requiring
  every cookie/persistent-data category to clear and every native operation to
  succeed. Android's mobile user agent causes the official
  `music.163.com/#/login` page to redirect its main frame to the exact official
  `https://y.music.163.com/m/login` host; that host is now allowed without
  admitting subdomains, non-HTTPS URLs, ports or user-info. The public search
  result for `神曼波` contains one otherwise-valid Track whose embedded Album is
  the exact upstream absent-identity placeholder (`id=0`, blank name); Track
  decoding and Provider mapping now retain that Track without inventing an
  Album, while Album-detail decoding and malformed partial identities remain
  strict. `Peace of Mind` by AK / Liam Thomas returns valid lyric metadata rows
  with the current `[00:00.00-1]` marker; the lyric parser now accepts only that
  bounded fractional suffix and keeps every prior timestamp/parser path. The
  account Liked view now obtains its display order from the account's actual
  special-type Liked playlist `trackIds` and reorders song-detail results to
  match, instead of presenting the unordered membership-ID endpoint as list
  order. Focused Windows/Android policy, malformed search, exact lyric and
  ordered-Liked regressions pass; bounded one-request anonymous live probes for
  `神曼波` Search and the exact `Peace of Mind` lyric both pass. Full Rust
  workspace tests, strict all-target Clippy, Rust/Dart formatting, direct Dart
  analysis, all 597 Flutter tests and Android ARM64 Debug pass. The generic
  multi-ABI Android command correctly stops at the repository's system-Cargo
  single-target guard; the supported explicit ARM64 command succeeds. Actual
  Windows credential capture/cleanup, Android visible page/login completion and
  same-account Liked order remain `HUMAN_REVIEW`. `flutter analyze` still exits
  before code diagnostics because its LSP initialization input is truncated;
  direct `dart analyze .` is clean. Build caches were retained. Changes remain
  uncommitted and unpushed.

- **2026-09-14 Monet and brand-impression color candidate:** Appearance now
  separates brightness from the Material 3 palette source. The existing static
  treatment remains the compatibility default, follows the selected music
  service with QQ Music green or a NetEase red impression palette, and is the
  migration result for settings schema versions 1-4. The opt-in system source
  uses Android 12+ wallpaper colors or the supported desktop OS accent through
  exactly pinned `dynamic_color 1.9.0`, retaining its complete light/dark
  `ColorScheme`; unsupported platforms fall back to the current service's
  impression palette. Version 2.x was rejected because it now returns the
  incompatible `material_ui.ColorScheme` rather than Flutter's native type.
  The color provider remains stable above `MaterialApp`, so changing palette
  does not reset navigation, authentication, catalog state or playback.
  Settings schema v5 round-trips and safely migrates old/unknown color values;
  English and Simplified Chinese UI/search copy are generated and covered.
  A pre-existing non-Linux type-inference failure in the official NetEase
  browser bridge was corrected with one explicit `Vec<u8>` result annotation,
  allowing Android validation to finish without changing login behavior.
  Pinned FRB 2.13.0 regeneration produced no API output change. Dart analysis,
  all 595 Flutter tests, native Linux Settings persistence, Linux Release and
  Android ARM64 Debug pass. Desktop and 390 x 844 compact Appearance candidates
  were rendered without overflow; physical Android wallpaper matching,
  OEM-specific Monet behavior and final visual acceptance remain
  `HUMAN_REVIEW`. Changes remain uncommitted and unpushed.

- **2026-09-14 HD-029 isolated system-Chromium candidate:** the explicitly
  authorized repository-external Rust probe selected the root-owned native
  `google-chrome 152.0.7977.82-1`, used only fresh `0700` profiles and
  loopback-only ephemeral CDP, and passed synthetic HttpOnly Cookie capture,
  fresh-profile isolation, an official-page no-login smoke, and 20/20 complete
  launch/CDP/official-target/clean-close/profile-delete cycles with zero force,
  crash, or leftover process. Production Linux now routes the existing
  official-Web action through the same Rust-owned architecture and never falls
  back to rejected WebKitGTK. `Storage.getCookies` retains only exact-domain
  `MUSIC_U` and optional `__csrf`; raw values never enter Dart or logs and are
  overwritten after Provider staging. Browser/profile cleanup completes before
  staging; the existing account endpoint verifies the pending candidate;
  transient failures retain it for explicit retry, while rejection/cleanup
  failure saves nothing. The Linux UI truthfully waits for a separate private
  system-browser window. Direct/external QR, SMS, QQ, vault, Queue and playback
  ownership are unchanged. Pinned FRB 2.13.0 generation, both locked Rust
  workspace modes (554 passed / 23 explicit live-or-Human ignores), strict
  Clippy, Dart analysis, 589 Flutter tests, and Linux Release plus ELF closure
  pass. The Release bundle grew by 888,997 bytes (1.9542%) without bundling a
  browser engine. No real login/account action was performed, so
  final acceptance remains `HUMAN_REVIEW`. See
  [the HD-029 evidence](docs/research/netease-linux-system-chromium-login.md).
  No push.

- **2026-09-14 HD-028 isolated Tauri/Wry comparison complete:** a repository-
  external Tauri 2.11.5 / Wry 0.55.1 probe used the same Wayland session,
  WebKitGTK 2.52.5 and NVIDIA 610.57.04 stack as the rejected Flutter
  `webview_all` candidate. Tauri default rendered the official NetEase page and
  completed an initial 10/10 lifecycle run, then completed 12 cycles in the
  strict 100-cycle run before attempt 13 failed its bounded 45-second
  `PageLoadEvent::Finished` deadline; it logged zero DMA-BUF import errors and
  produced no core. With only `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1`, cycles 1
  and 2 completed and cycle 3 reached `Finished`, then
  `WebKitWebProcess` crashed with SIGSEGV on `SkiaGPUWorker` in
  `libnvidia-eglcore.so.610.57.04`, with `libEGL_nvidia.so.0` in the same core.
  The harness observed the Tauri host still alive and terminated it immediately
  rather than continuing after the crash. This matches the prior Flutter SHM
  crash in process role, signal, thread and NVIDIA EGL libraries, proving that
  Flutter/`webview_all` integration is not required for the fatal failure.
  Tauri default's lack of the Flutter default blank/DMA-BUF symptom remains a
  measured embedding-path difference, not proof that WebKitGTK is stable.
  Per the stop rule, synthetic HttpOnly Cookie/cleanup work was not run and no
  additional renderer workaround was tested. Fura production source, playback,
  credentials and login routes were unchanged; direct and external QR remain
  intact. The isolated source, build and evidence stay under `/tmp`, and no
  real login or account action was attempted. The bounded diagnostic is
  complete; choosing current external QR/no embedded Linux login or authorizing
  a non-WebKit CEF/Chromium trial remains `HUMAN_DECISION`.

- **2026-09-14 HD-027 Linux `webview_all` renderer candidate rejected; Human
  decision required:** the maintainer-reported default failure was reproduced
  in the actual Fura official-login route. The full default run logged 228
  repeated `Failed to create EGL image from DMABuf` errors while the Fura
  toolbar remained usable but the page stayed blank; independent resize runs
  logged 12 and 233 of the same error. A one-variable A/B with
  `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` initially removed the diagnostic and
  rendered the complete official page at full and reduced size. The local
  deterministic Cookie/cleanup and 50-cycle load/interaction/resize/close suite
  also passed. However, the required repeated *actual official-page* soak
  completed only 16 open/load/resize/close cycles: after cycle 17 reached
  `page_finished`, its `WebKitWebProcess` crashed with SIGSEGV on the
  `SkiaGPUWorker` thread inside NVIDIA EGL (`libnvidia-eglcore.so.610.57.04`),
  and Flutter reported one device disconnect. That strict result supersedes the
  shorter visual and synthetic passes. Per the task's Case C rule, no
  compositing-disable or other renderer flag was stacked or tested, and the
  temporary SHM production default was removed. The current Linux runner is
  unchanged from the starting baseline. `webview_all` Linux is not
  production-ready on this measured host; selecting a CEF/non-WebKit route or
  retaining no embedded Linux login is now `HUMAN_DECISION`. Direct QR,
  external official QR confirmation and phone-code compatibility remain intact.
  Screenshots/logs are ephemeral under
  `/tmp/fura-webview-renderer-evidence` and untracked. The Agent performed no
  account login, QR confirmation, SMS or security verification. Final gates
  pass: Rust format, both locked workspace test modes (550 passed and 23
  intentionally ignored in each), strict all-target Clippy, generated
  localization, 253-file Dart format, `dart analyze .`, all 589 Flutter tests,
  Linux Release and Android ARM64 Debug. `flutter analyze` still exits before
  code diagnostics because this SDK's LSP initialization JSON is truncated;
  direct analysis is clean. Build caches remain retained per maintainer
  instruction.

- **2026-09-14 HD-027 machine checkpoint complete; Human review required:**
  the exactly pinned `webview_all 1.4.1` candidate is now connected through one
  visible full-screen official-login route to the existing Rust pending-
  credential staging, Account Summary verification and NetEase-only vault.
  The initial machine run completed the synthetic HttpOnly Cookie/website-data
  cleanup probe and exactly 50 visible create/interact/resize/close cycles with
  zero native crash or Flutter disconnect; a separate opt-in official
  `https://music.163.com/#/login` render-only probe passed without signing in.
  Later Human and production-route evidence supersedes that initial renderer
  confidence; see the correction checkpoint above.
  Rust format, both workspace test modes (550 passed, 23 intentionally ignored),
  strict Clippy, generated localization, formatting of 253 Dart files, direct
  Dart analysis and all 588 Flutter tests pass. Linux Release links
  `libwebview_all_linux_plugin.so`, WebKitGTK 4.1 and the Rust bridge with no
  missing library; the Android ARM64 Debug APK contains the ARM64 Rust library.
  `flutter analyze` still fails before code diagnostics because this SDK's LSP
  initialization JSON is truncated; `dart analyze .` reports no issues. No
  public Rust Bridge signature changed, so FRB regeneration was not performed.
  Real account login/security handling, authenticated reads, restart restore,
  repeated default-renderer stability, sign-out isolation and visual acceptance
  remain strictly Human evidence. Five logical commits are local and unpushed;
  final documentation is the remaining local handoff commit.

- **2026-09-14 HD-027 bounded `webview_all` trial authorized:** the Human
  explicitly switches this bounded NetEase official-Web-login experiment to
  `AUTONOMOUS_DEVELOPMENT / MIXED`. Starting HEAD is
  `a7f4f76284683058888dd17360c9d300e570a9f3` with a clean worktree. The
  selected candidate is exactly pinned `webview_all 1.4.1` (MIT, Dart
  `^3.9.0`, Flutter `>=3.35.0`). Its Android API 24, iOS 13 and macOS 10.15
  floors do not raise Fura's resolved API 24, iOS 15 or macOS 12 baselines;
  Windows requires Windows 10 1809+ and Linux still requires WebKitGTK 4.1.
  This host currently provides WebKitGTK 2.52.5, GTK 3.24.52 and GStreamer
  1.28.6 under Wayland with NVIDIA RTX 2060 Max-Q plus AMD Renoir graphics.
  The next gate is a separate Linux-first visible lifecycle/HttpOnly-cookie/
  cleanup/50-cycle probe. Direct QR, external QR confirmation, SMS, current
  Rust credential staging/verification/vault and playback ownership remain the
  rollback baseline; no successful compile will be treated as runtime or
  real-account acceptance.

- **2026-09-14 NetEase external QR-confirmation handoff checkpoint:** Human
  Linux runtime evidence rejects the previous embedded-WebKit candidate: the
  Web process repeatedly failed EGL/DMABuf and GStreamer range creation before
  Flutter lost the device connection. The Android private WebView Activity,
  Linux `desktop_webview_window` path and CI WebKitGTK dependencies are removed.
  Opening the generic NetEase login page in a system browser is deliberately
  not presented as authentication because Fura has neither access to the
  browser cookie jar nor a provider-issued OAuth redirect back into the app.
  Instead, each active Rust QR session now exposes the exact short-lived
  official `music.163.com/st/platform/scanlogin` URL already encoded in its QR.
  Flutter strictly validates its host, route, five query fields and token
  bounds, then can hand it to the system browser or NetEase app through pinned
  `url_launcher 6.3.2`; the original Rust session remains active and continues
  polling for 803. The URL/key never enters diagnostics. Cancellation/provider
  replacement clears the handoff, and a late launcher result cannot revive it.
  Direct QR and mobile-EAPI SMS compatibility paths remain intact. Pinned FRB
  2.13.0 generation, full Rust workspace/all-target tests, strict workspace
  Clippy, Rust and 244-file Dart format, direct `dart analyze`, all 574 Flutter
  tests, Linux Release and Android ARM64 Debug builds pass. (`flutter analyze`
  itself currently exits before diagnostics because this SDK's analysis-server
  process reads a truncated LSP initialization payload; direct analysis is
  clean.) Actual external-app routing, provider confirmation, account
  verification and restart persistence remain `HUMAN_REVIEW`. This checkpoint
  is included in the current local commit and has not been pushed.

- **2026-09-12 NetEase 8821 diagnosis and phone-code candidate:** two Human
  rebuilt-Linux attempts reached QR 801 waiting and 802 scanned/awaiting
  confirmation, then terminated with typed 8821 security verification. This
  proves QR generation, polling and scan recognition worked and that the
  terminal failure precedes credential/account/vault installation. Current
  upstream evidence identifies the next step as an 易盾 behavioral CAPTCHA
  producing `secureCaptcha`; Fura does not embed, solve or bypass it. As an
  independent login choice, the shared Provider authentication lifecycle now
  exposes a mobile-EAPI phone-code candidate with one device context across
  send and login, strict encrypted-response decoding, typed rejection,
  rate-limit and 8821 outcomes, explicit cancellation and generation-based
  stale-result suppression. Phone and code remain widget-local and never enter
  diagnostics or storage. A returned session stays pending until Account
  Summary verification succeeds; a transient account-check failure retries the
  retained candidate instead of resubmitting the code. Rust request/lifecycle
  tests, pinned FRB 2.13.0 generation, Dart analysis, all 567 Flutter tests,
  the complete Rust workspace/all-target gate, strict Clippy, Linux Release and
  Android ARM64 debug build pass. Closing the form after a completed send now explicitly clears the
  Provider-owned challenge even though no bridge operation remains active. No
  real SMS was sent and no real credential was used. Rebuilt-application SMS
  delivery, login and secure-storage behavior remain `HUMAN_REVIEW`. Changes
  remain uncommitted and unpushed.

- **2026-09-12 NetEase Linux QR/artwork root-cause correction:** Human release-
  runtime diagnostics supersede the previous candidate acceptance. The two
  public NetEase artwork hosts failed with real HTTP 403 because Flutter
  `NetworkImage` appended the supplied browser User-Agent to Dart's existing
  default User-Agent; the CDN rejected the combined value. Fura now installs
  one browser-compatible Dart `HttpClient.userAgent` and sends only the
  host-scoped NetEase Referer per image. A bounded current-public-artwork probe
  returns HTTP 200 with the corrected policy; rebuilt Flutter rendering remains
  `HUMAN_REVIEW`. The old EAPI type-3 QR route is preserved as historical
  evidence: Human logs proved 801 and 802, but confirmation ended in a coarse
  service failure. The current Human-gated candidate uses the evidenced Web
  type-1 key/poll flow, a securely random browser cookie context shared with
  one scan-login `chainId`, and accepts the 803 credential from both response
  Set-Cookie and its bounded body-cookie field. Code 8821 is now an explicit
  typed security-verification terminal state through Client, Provider, Bridge
  and Flutter; Fura neither hides it as downtime nor bypasses it. An opt-in,
  content-free Core diagnostic now distinguishes QR envelope codes from the
  803-following account-verification phase without logging keys, cookies,
  identities or bodies. Offline
  request/response/lifecycle tests, pinned FRB 2.13.0 generation, the anonymous
  two-request challenge/801 probe and the artwork HTTP probe pass. The complete
  Rust workspace/all-target test gate and strict Clippy pass; 241 Dart files
  pass format, `dart analyze` reports no issues, all 562 Flutter tests pass and
  Linux Release builds. Full 803, account correlation, credential persistence
  and visible artwork are still `HUMAN_REVIEW`. Changes remain uncommitted and
  unpushed.

- **2026-09-12 QQ literal-quote QRC compatibility correction:** the two newly
  reported public Tracks (`As It Was` by Harry Styles, 167 seconds, and `whoa
  (mind in awe)` by XXXTentacion, 157 seconds) both completed Search, lyric
  request and cloud-QRC decryption, then failed at the same strict XML
  attribute stage. Content-free diagnostics proved that QQ placed respectively
  two and four literal double quotes inside the `LyricContent="..."` attribute;
  `quick-xml` consequently interpreted lyric text as another attribute and
  returned `ExpectedEq`. The Client retains strict XML as its primary path and
  adds one bounded QQ pseudo-XML recovery: it requires the exact single-track
  `Lyric_1 LyricType="1" LyricContent="` marker, literal inner quotes, expected
  closing hierarchy, and a fully valid XML skeleton after removing only the
  content payload. Wrong lyric types, arbitrary malformed XML and trailing
  markup remain rejected. The exact anonymous four-request live regression now
  parses 68 and 25 original lines without printing or retaining lyric text,
  ciphertext, Track identity or account material. Thirteen focused lyric tests,
  all 538 Rust offline tests, strict QQ Client/Provider/Bridge Clippy, 248-file
  Dart format, `dart analyze`, all 560 Flutter tests and Linux Release pass.
  Workspace-wide strict Clippy remains blocked by two pre-existing lints in the
  concurrently modified NetEase auth test module; no unrelated NetEase code was
  changed for this correction. Visible lyric rendering for both Tracks in the
  rebuilt application remains `HUMAN_REVIEW`. Changes remain uncommitted and
  unpushed.

- **2026-09-12 NetEase Android Human-regression checkpoint:** Human physical-
  device evidence supersedes the earlier machine-only QR/artwork conclusion:
  NetEase QR login and artwork are not yet accepted as working end to end. A
  protocol audit found that the desktop QR `type=3` flow was incorrectly sent
  through WEAPI; both key creation and status polling now use the matching PC
  EAPI channel. An offline request-shape test locks both EAPI endpoints, and the
  bounded two-request anonymous live probe still reaches a valid local PNG plus
  the 801 waiting state. Post-scan 802, confirmation 803, credential validation
  and persistence remain `HUMAN_REVIEW`. Separately, the legacy search endpoint
  was observed returning a Track without Album artwork, while EAPI Cloud Search
  returned it in the same bounded query; production search now uses Cloud
  Search. Every Flutter network-artwork surface retains the host-scoped NetEase
  CDN Referer/User-Agent policy, including expanded-player palette extraction,
  and now emits only redacted host/scheme/status/error-class diagnostics while
  preserving its existing placeholder. A rebuilt Android ARM64 Release APK has
  SHA-256 `0e74acd28f17915335d0f8ba78d4a8c23deabc4dc9cc2ac9dab0591a8e8fcddc`.
  Machine gates pass: 17 NetEase client tests, 48 NetEase Provider tests, 4
  Bridge NetEase tests, both bounded anonymous live probes, 560 Flutter tests,
  241-file Dart format, `dart analyze`, diff whitespace validation and Android
  ARM64 Release. No Agent-operated account authorization was attempted; install,
  scan/approve and physical-device artwork rendering remain `HUMAN_REVIEW`.
  Changes remain uncommitted and unpushed.

- **2026-09-12 mobile navigation and safe-area correction:** compact Home no
  longer presents the unimplemented Recommend/Music/Audiobooks/Podcasts strip;
  the existing Shell now owns one visible Home title and the existing Settings
  and account actions. Playlist, Album and Ranking keep their local Back and
  optional Refresh toolbar reachable while the shared collection artwork and
  metadata continue their scroll-driven collapse; the Shell no longer competes
  with that toolbar below 520 px. Compact rows across Liked, Playlists, Recent
  Plays, Radar, New songs, Albums, Rankings and Artists render Artist/Album as
  non-interactive metadata, leaving catalog navigation to each row's More
  menu, while desktop independent targets remain unchanged. Embedded Settings
  and Artist toolbars plus the Now Playing Album/Artist chooser now honor
  system safe areas. Reduced-motion Shell title changes bypass `AnimatedSize`,
  avoiding the zero-duration self-layout mutation exposed by the newly visible
  compact Home AppBar. Focused interaction/layout tests and all 558 Flutter
  tests pass; 268 Dart files are formatted, `dart analyze` passes, and Android
  ARM64 plus Linux Release builds succeed. Readable 390 x 844 Home,
  collapsed-Playlist and Settings review frames were rendered and inspected;
  physical Android status/navigation-bar behavior remains `HUMAN_REVIEW`.
  Changes remain uncommitted and unpushed.

- **2026-09-12 NetEase QR/artwork regression correction:** the reported blank
  NetEase artwork was reproduced at the HTTP boundary: a current public
  `p*.music.126.net` image returns HTTP 403 to Dart's default user agent and
  HTTP 200 image data with NetEase's public Referer plus a browser user agent.
  One centralized, host-scoped artwork policy now supplies those public headers
  to every visible Flutter artwork path and to expanded-player color extraction;
  QQ and unrelated hosts keep their prior request behavior. The QR key, local
  PNG and first anonymous 801 waiting-state poll all pass against the current
  two-request live protocol. The production failure was a separate pacing bug:
  Flutter immediately repeated NetEase's non-long-poll status request without
  an interval, allowing the service to reject the session. NetEase now declares
  a two-second minimum poll interval while QQ retains its existing behavior;
  cancellation/replacement still suppress delayed work. Machine gates pass:
  64 focused NetEase Rust tests, 2 focused Bridge tests, the two-request live QR
  probe, 248-file Dart format, `dart analyze`, all 556 Flutter tests and Linux
  Release. `flutter analyze` itself currently exits in this SDK before analysis
  with a truncated LSP initialization JSON; direct `dart analyze` passes with no
  issues. End-to-end QR scan/approval, credential persistence and account reads
  remain `HUMAN_REVIEW`; no account authorization was performed by the Agent.
  Changes remain uncommitted and unpushed.

- **2026-09-12 HD-026 localization machine checkpoint:** official Flutter
  `gen_l10n` now owns an 843-message English template and matching Simplified
  Chinese candidate catalog. Settings schema v4 persists Follow system,
  English or Simplified Chinese; versions 1–3 and unknown locale values migrate
  safely to Follow system without discarding other settings. Locale changes
  preserve the selected Provider, authentication, loaded catalog/search state,
  Queue, current Track, playback stage and app-lifetime playback host. The
  first-party Flutter surfaces, failures, dialogs, snackbars, tooltips,
  accessibility labels and announcements use semantic ARB keys, while
  Provider-owned content and protocol values remain untranslated. QQ/NetEase ×
  English/Chinese desktop, compact, authentication, Settings, Search, Library,
  Home and expanded Now Playing candidates were rendered with a real CJK font
  and inspected for overflow; they remain review artifacts, not Human
  acceptance. Final gates pass: `flutter gen-l10n`, formatting of 246 Dart
  files, `dart analyze`, all 552 Flutter tests, the native Settings persistence
  integration test, Linux Release and Android ARM64 Release (44.4 MB APK).
  Native pre-`runApp` AudioService/window strings remain TD-012. Starting HEAD
  was `ca6d33ce3ead07ad6f16f099ce1ad9bbeb6d0964`; all changes remain local and
  unpushed. Simplified Chinese wording, visual rhythm and physical-device
  behavior remain `HUMAN_REVIEW`; no Human acceptance is claimed.

- **2026-09-12 Android system-playback ownership correction:** maintainer
  physical-device evidence showed that the prior registered Android media
  components did not make notification/system controls operate playback. The
  static registration checkpoint had missed a lifecycle defect: the actual
  Queue, Track playback controller and audio engine were created by
  `UserLibraryPage`, temporarily attached to `ProjectSystemAudioHandler`, and
  detached/disposed with that page. One root `AppPlaybackHost` now constructs
  and owns the Rust-backed Queue controller, media resolver, lyric controller
  and `audioplayers` engine for the application lifetime; the same controller
  is permanently held by the handler passed to `AudioService.init` before
  credential restoration. Product pages only observe/command it. Platform
  initialization failure preserves that exact controller as foreground-only
  playback instead of creating a second owner. This keeps `audio_service`
  responsible for Android Service/MediaSession/notification/media buttons and
  keeps the project handler limited to provider-neutral state/command mapping;
  no second playback plugin or Queue was added. A focused regression proves
  system Pause/Play/Next still reach the same session after a page listener is
  removed; all 528 Flutter tests, 237-file format, `dart analyze`, the Linux
  real session-bus system-playback integration, and an ARM64 Release APK build
  pass. The APK is 43,768,152 bytes, contains only `arm64-v8a`, retains the
  media foreground service/receiver and required permissions, and passes 16 KB
  zip alignment. ARM64 Release lint passes with 0 errors and the existing one
  Gradle-version warning. The current host has no Android device, so notification,
  lock-screen, headset, Activity/task removal and background-resume behavior
  remain `HUMAN_REVIEW`; process-death Queue restoration remains out of scope.
  Starting HEAD was `4c0cfad2ba7b694902ed0dc3b87fe36e8c8b96de`;
  the focused correction is retained in local commit `ca6d33c` and remains
  unpushed.

- **2026-09-12 HD-025 built-in Provider UI integration machine checkpoint:**
  the existing Material 3 product surfaces now serve QQ Music and NetEase Cloud
  Music through one persisted, QQ-default Provider selection. Settings schema
  v3 migrates legacy values, safely defaults unknown values and rolls back
  failed serialized writes. Bootstrap exposes both fixed Providers. Shared
  typed Bridge reads dispatch by exact Provider identity; QQ and NetEase have
  isolated vault keys, authentication/session owners and rejection cleanup.
  Startup restores only the selected Provider, while later selection lazily
  restores its stored credential. NetEase uses only Provider-default QR; QQ
  keeps QQ/WeChat QR and supported desktop Quick Login. Provider-scoped Home,
  Discover, Search, Library and detail state is replaced on selection, with
  old completion suppression and non-destructive QR/credential-verification
  cancellation. The Queue and current provider-owned Track remain mounted and
  exact media/lyrics/comments/MV/related routing remains independent of the
  Settings selection. NetEase hides Radar, cloud Recent Plays and remote writes;
  Daily Tracks and Personal FM retain truthful names. Pinned FRB 2.13.0
  generation passes with no deleted/orphaned generated API file. Final machine
  gates pass: Rust format, workspace and all-target tests at 535 passed / 0
  failed / 20 explicitly ignored, strict Clippy, 237-file Dart format, `dart
  analyze`, all 527 Flutter tests, Linux Release and Android ARM64 Release
  (43,768,152-byte APK). Required synthetic desktop/compact Settings, signed-out
  NetEase, Search and signed-in Library frames were rendered and inspected for
  overflow, wrong Provider copy and unsupported actions; aesthetic acceptance
  remains Human-only. Starting HEAD was
  `e1715ee7c5763d2fbcfd3df5d9bb4708f684be76`; logical commits remain local and
  no push is authorized. The exhaustive status is in
  [the HD-025 audit](docs/development/built-in-provider-ui-integration.md).

- **2026-09-11 Android system media and credential-transfer Go/No-Go
  checkpoint:** the QQ login dialog now presents desktop Quick login and QQ QR
  scan as two clearly labelled peer methods in a wide two-column layout, with a
  stacked compact fallback and retained QR live-region/control separation.
  Android did not lack a playback plugin: the existing `audio_service` /
  `audio_session` owner and `audioplayers` engine were already registered with
  the required media foreground service/receiver. The system-playback binding
  now uses an explicit monochrome notification icon, resumable notification
  click behavior and a foreground service that stays available across Pause,
  while the existing Queue controller remains the sole playback truth. A
  second playback plugin was deliberately not introduced. The current QQ
  credential's minimum reusable fields are `music_id`, `music_key` and a
  non-zero `login_type`; expiry and channel-specific identity/token fields
  remain optional but are carried when present. A Debug-only typed Rust Bridge
  harness exports an XChaCha20-Poly1305 encrypted bundle and separate
  single-use secret into new owner-private files, imports them only as an
  unverified candidate, and requires the normal QQ server verification before
  authentication. Dart never receives credential, ciphertext or key bytes;
  transfer files are bounded, time-limited, tamper-detected and cannot be
  overwritten. This completes only the machine-side experiment harness: no
  formal mobile pairing UI, LAN listener, naked credential QR or QQ Connect
  AppID impersonation was added. Real second-device restore and Android
  notification/lock-screen/headset controls remain explicit Human Go/No-Go
  checks. A later physical-device failure exposed the page-owned playback
  lifecycle defect; the 2026-09-12 ownership correction above supersedes this
  checkpoint's static system-control inference. Existing QQ recent-history
  read remains completed independently;
  recent-history write remains evidence-blocked. Final machine gates pass:
  235-file Dart format, `dart analyze`, all 513 Flutter tests, 528 passed / 20
  explicitly ignored Rust workspace/all-target tests, Rust format, strict Clippy, Linux Release,
  Android ARM64 Release (43.0 MB APK), and Android release lint (0 errors / 1
  toolchain-version warning). See
  [credential-transfer Go/No-Go](docs/research/qqmusic-credential-transfer-go-no-go.md)
  and [Android playback diagnosis](docs/research/android-playback-diagnosis.md).
  Included in the maintainer-requested local Git checkpoint; no push.

- **2026-09-11 shared collection detail and interaction pass:** Discover's
  new-Album/new-song filter Shells remain mounted while only their async content
  changes, preserving one compact native `SegmentedButton` and its Material
  selection animation without the prior duplicated/offset loading frame. A new
  scroll-observing collection layout gives Playlist, Album and Ranking the same
  continuous 132 px collapse: artwork contracts to 64 px, metadata tightens,
  and the headline hands off to a `titleLarge` Shell title/Back action. Album,
  Ranking and nested Artist routes now stay inside the retained Shell so the
  desktop sidebar, player, source destination and nested return stack survive
  every direct/nested Album route. The shared dense Track grammar now covers
  Liked, Playlists, Recent Plays, Radar, New songs, Albums, Rankings and Artists:
  pointer Play owns a Material state layer/tooltip, Artist and Album text are
  bounded independent actions, and multiple Artists use one adaptive chooser.
  Blank column space still activates the Track row, compact metadata ellipsizes,
  and existing row-to-row Tab/context-menu behavior is preserved. Shared state
  panels can scroll in unusually short Shell viewports. Targeted interaction,
  focus, navigation, adaptive and visual-fixture tests pass; final complete
  Flutter gates are recorded after this entry. Deterministic Discover,
  Playlist-collapse, Album and Ranking desktop renders remain Human-review
  candidates. Final gates pass: 235-file Dart format, `dart analyze`, all 512
  Flutter tests and Linux Release. See
  [Collection Detail Design](docs/design/collection-details.md) and
  [Discover design](docs/design/discover.md). No commit or push.

- **2026-09-11 Discover component/motion third pass:** the maintainer asked for
  recognizably standard Material 3 filter controls, a stronger animated
  collapsed title, a useful replacement for the Ranking artwork fade, and a
  truthful answer on shared Track lists. New-album and new-song filters remain
  the correct single-choice `SegmentedButton` primitive but now retain the
  standard selected check; peer Discover destinations correctly remain a
  secondary `TabBar`. The page heading and supporting copy continuously
  fade/contract while a bold `titleLarge` Shell title fades/slides into the top
  bar over the same 240 ms interval; search alignment and title spacing animate
  with it, while reduced-motion mode remains immediate. Ranking cards no longer
  bleach half the cover: intact artwork carries a bottom readability scrim and
  Track count, with title/period on the tonal information side. The repeated
  dense Track-row surface is now shared by Liked, ordinary playlists, Recent
  Plays, Radar and New songs; paging, search and page-specific actions remain
  with their existing owners. Targeted Discover, Recent Plays, Liked and
  playlist-detail tests pass, and deterministic desktop/compact plus
  mid-transition renders were regenerated for Human review. Final UI gates
  pass: 232-file Dart format, `dart analyze`, all 508 Flutter tests and Linux
  Release. The full run caught one provisional row-focus regression; the shared
  surface now preserves the prior row-to-row Tab sequence and the isolated
  regression plus the complete rerun pass. No commit or push.

- **2026-09-11 Discover utility-first second pass:** Human review rejected the first candidate's explanatory banners, nested filled surfaces and oversized media cards. The correction removes every section-lead panel, returns the title/tabs to the page canvas like Liked, and matches Home's 136--180 px media density with transparent normal cards. Rankings now use compact half-artwork cards whose cover fades into the period/count side. Radar and New songs reuse the Liked table header, 56/64 px transparent Track rows and contextual actions. New-album and new-song category controls are joined, horizontally scrollable segmented controls. Discover Radar now combines its bounded sparse-first-page fill with Liked's velocity/latency look-ahead: scrolling can request at most two serial service pages, upward movement cancels viewport demand, and append failures retain old rows. The current `newsong.NewSongServer/get_new_song_info` contract has no continuation fields, so New songs uses genuine lazy row construction but does not fake remote pagination. `dart analyze`, the 252-file Dart format gate, all 508 Flutter tests and Linux Release pass. Deterministic 1200x800 and 390x844 renders for all five sections were generated and inspected without overflow. Human aesthetics remain pending. See [Discover design](docs/design/discover.md). No commit or push.

- **2026-09-11 Discover Material 3 redesign candidate:** the maintainer redirected the active task to the five Discover tabs while preserving the existing Shell, player, navigation, data gateways and detail routes. Playlists and new Albums now use responsive filled media cards; Rankings use grouped chart cards; Radar and New songs use rounded continuous Track surfaces; every content tab has a low-emphasis section lead with restrained primary actions, while region/category choice chips remain horizontally scrollable. Home and Discover still own separate Radar controllers. The shared controller defaults to no prefetch, while Discover alone fills an upstream-sparse first page toward ten unique Tracks with at most two serial `hasMore` page requests; cancellation, account replacement, deduplication and append failure behavior are retained. The targeted controller and Discover interaction tests pass, `dart analyze` passes, and deterministic 1200x800 plus 390x844 renders for all five presentation grammars were generated and inspected without overflow. The candidate and its copy remain Human review; synthetic art/data do not establish live QQ density or aesthetic acceptance. See [Discover design](docs/design/discover.md). No commit or push.

- **2026-09-10 QQ Album-order/comment-compatibility regression repair:** the reported Album Track mismatch was reproduced below Flutter: `AlbumSongList/GetAlbumSongList` was relying on QQ's mutable default because it omitted the explicit canonical selector. A bounded public comparison returned Album indexes 13→1 without it and 1→13 with `albumID=0, order=2`; production now sends those parameters, preserves the upstream order, and has an opt-in public live order regression. The comment failure combined three live-observed legacy shapes: stale-low `commenttotal`, replies whose matching body exists only under `middlecommentcontent`, and unavailable rows without displayable content/author. The Rust mapper now selects the nested body by exact opaque comment ID, omits only unavailable display rows while retaining raw cursor progress, and normalizes stale totals with full-page continuation/short-page termination; even a fully omitted raw page remains able to advance. Flutter's typed adapter still rejects impossible bounds but no longer equates display-row count with raw terminal cursor position. The modern `CommentRead/GetNewCommentList` cursor route was investigated but not substituted into the current stateless offset contract. Anonymous live gates pass for one canonical public Album and three legacy comment pages without retaining names, comment text, authors, identities, or response bodies. Final gates pass: 515 offline Rust tests / 19 ignored live-Human tests, strict workspace/all-target Clippy, Rust format, `dart analyze`, 252-file Dart format, all 503 Flutter tests, and Linux Release. Exact maintainer-reported Albums/songs and official-client visual parity remain Human review. See the [specialized investigation](docs/research/qqmusic-album-comments-regression.md). No commit or push.

- **2026-09-09 HD-024 NetEase hardening/read-parity checkpoint:** execution is explicitly restored to `AUTONOMOUS_DEVELOPMENT / CORE`; retained UI candidates and the existing QQ/Flutter working-tree edits were not changed. Workspace metadata now names the canonical `fura-project/fura-music` repository. Native media and every future native NetEase edge share one private process-level Provider owner. QR-confirmed credentials survive transient account verification only as non-exportable/non-authenticated pending candidates, with rejection/sign-out/replacement and late-completion tests. Public Playlist/liked identities and whole Albums now support deterministic windows above 1,000 under 2 MiB-derived memory caps. Comments, exact-seed related Tracks, exact-category new songs/new Albums and Track-associated MV are implemented through existing neutral contracts; one eight-request anonymous parity window and one three-request >1,000 Playlist window passed without a risk STOP. Final Rust workspace and all-target gates each pass 509 tests with 17 explicit live/Human tests ignored; strict Clippy and Rust format pass. The retained Flutter tree passes analysis, all 499 tests and the 252-file format gate; Linux Release and ARM64 Android debug builds pass. The new 72-request-maximum Human account-read matrix is compiled, ignored and intentionally unrun. Windows/macOS/iOS builds, actual account reads and authenticated media remain Human/environment evidence; NetEase recent history remains externally evidence-blocked. See the [final audit](docs/research/netease-remaining-work-audit.md). No push.

- **2026-09-09 Human confirms read recovery and requests three UI corrections:** the maintainer reports “可以了” and supplies a Recent Plays screen with 500 loaded records. This establishes a successful maintainer-operated read in the tested account context; it does not independently verify both login channels, ongoing cross-client ordering, or outbound history reporting. Mode remains `HUMAN_GATED_REGRESSION`; domain is now `UI`. Authorized scope is only monochrome Recent Plays rows, a scroll-collapsing title in the existing top-search slot, and consistent Settings/playlist canvas colors while preserving opaque transition occlusion. The Agent consulted `agy` / Gemini 3.8 Flash (High) in three isolated, sanitized MD3 questions; only abstract component/layout descriptions were sent. No account or screenshot content was shared. The candidate uses one lazy scroll view, measured title handoff, pinned controls, search-focus protection and a 12 px return threshold buffer. Normal rows use the existing canvas; Settings/playlist backing remains opaque using the same canvas. `dart analyze` and changed-file formatting pass; the complete 79-test Shell/widget suite and 38 targeted paging/search/recent regressions pass, including the added boundary and focus checks. Seven canonical render checks pass; desktop/compact, dark/reduced-motion and Settings/playlist entry frames were inspected without overflow or content bleed through the backing. Linux Release builds; the isolated review launcher `/tmp/fura-ui-review-002dr3b6/run.sh` passes syntax and dynamic-library checks. The native bundle includes the corrected cloud-read route. This batch does not change Rust/Bridge behavior, run an account or self-accept aesthetics. Starting HEAD is `c8eb17252a171acb1a37a35a1b7c7681aeaf7353`; the five existing modified QQ/Core/evidence files are preserved.

- **2026-09-09 corrected recent-history candidate:** Human confirms QQ and WeChat both return method code 500003. Agent static inspection of the checksum-verified official Windows 22.22 installer found the real route `music.musicasset.PlayRecentlyRead / GetPlayRecentlyInfo`, integer `type=2 / updateTime=0`, and `data.data.songList[].track/lastTime`. This supersedes the wrapper's `RecentPlayList.GetRecentPlayList` and `begin/num/vecPlayRecord` assumptions. One credential-free request to the real route returned HTTP 200 / outer 0 / method 1000; no account read was automated. Rust now requests and decodes the official snapshot, with 8 MiB / 5,000-record local limits and 1–100-row local pages. The snapshot belongs to the exact authenticated state and is dropped on sign-out/rejection/replacement; later pages reuse it, while refresh and in-flight replacement use an exact request token. Existing UI and provider-neutral boundaries remain unchanged. Nine Client and seven Provider recent-history regressions pass. Final `cargo test --workspace --all-targets`: **491 passed / 0 failed / 14 ignored**; `cargo fmt --all -- --check`, strict workspace/all-target Clippy and native Bridge build pass. The isolated launcher is `/tmp/fura-qq-recent-fixed-lwqdf_gi/run.sh`; its copied native library matches the new build SHA-256 `f320503b3e2d0e00a22ba73e7069956d42f9c261415d8d90bf716193aa072851` and its script passes `bash -n`. The Agent did not launch the app or access an account. Successful real-account reads still require Human retest. Protocol research was performed by the Agent; no Human interception certificates, cookie export or reverse engineering is required. This follow-up began at HEAD `c8eb17252a171acb1a37a35a1b7c7681aeaf7353` with the four prior diagnostic files modified; those changes are retained and the Client export is the only additional modified file. See [direct protocol evidence](docs/research/qqmusic-recent-plays-evidence.md). No push.

- **2026-09-09 Human regression redirection:** the maintainer explicitly selects `HUMAN_GATED_REGRESSION / CORE` and reports that signed-in QQ Recent Plays shows a read failure. Investigate this specific request/decoder/error path and fix only evidenced defects. NetEase Core remains at its previous machine checkpoint with account evidence pending; no continued NetEase development or UI visual iteration is authorized by this regression. Start HEAD `c8eb17252a171acb1a37a35a1b7c7681aeaf7353`, clean working tree. The maintainer confirmed WeChat QR login. Static/FakeTransport checks preserve the correct WeChat channel and account cookie; the reference implementation warns of possible WeChat incompatibility but does not prove a restriction. An explicit opt-in, redacted Client diagnostic and isolated native diagnostic bundle are ready for one Human retry. The Human retry returned outer code 0 / method code 500003. This reproduces upstream-method failure before record mapping; credential expiry, empty history and a WeChat-only restriction are not established. The exact current Windows request is needed for a protocol repair. The 500003 regression preserves the current session and sends no automatic second request. Read acceptance is failed for this WeChat context; sync is not fixed. Nine Client and two Provider targeted regressions pass; full Rust validation is 486 passed / 0 failed / 14 ignored, with fmt, strict Clippy and native library build passing. No public Bridge/Flutter change, commit or push belongs to this regression.

- **2026-09-09 NetEase machine verification complete:** `netease-client` and `provider-netease` implement all four Search types, exact Track detail, bounded public playlist/Album/Artist browsing, line lyrics, rankings/public recommendations and ordinary standard media. Thirteen anonymous capability observations passed under a serial, ignored, 16-request live budget; no account or media download was used. The authenticated Core foundation includes opaque QR/PNG/cancellation, provider-owned versioned credential import/export/verified restore, account summary, bounded user/owned/private/liked/favorite collections, daily Tracks, Personal FM, personalized playlists and authenticated standard media. Synthetic tests cover explicit rejection, deadline, late completion, replacement and between-request cancellation. Ranking pages preserve raw cursor/omissions even for an unavailable window. Provider API adds only exact Track details, daily Track batches, native QR selection and the static QQ/NetEase enum/resolver pair. Private native media composition initializes NetEase only on its exact route; public Bridge APIs, generated Dart and Flutter are unchanged. Final offline Rust gates: 482 passed / 0 failed / 14 ignored, workspace/all-target tests, fmt and strict Clippy; pinned FRB 2.13.0 generation and API orphan audit pass. These machine checks do not establish real-account behavior or audio playback. See the exhaustive [Remaining Work Audit](docs/research/netease-remaining-work-audit.md), [protocol evidence](docs/research/netease-protocol-evidence.md), and [auth evidence](docs/research/netease-auth-evidence.md). All safe authorized implementation is complete; only the listed real-account/entitlement/environment observations remain `HUMAN_EVIDENCE_REQUIRED`. That checkpoint used autonomous CORE; current scheduling is the Human QQ regression above. Current UI candidates remain retained and visually unreviewed. No push.

- The HD-023 implementation commits through `c8eb172` are present on canonical remote `main`. HD-024 hardening/parity commits remain local and unpushed as required.

- **2026-09-09 Human redirection (HD-023):** persist `AUTONOMOUS_DEVELOPMENT / CORE`; implement NetEase as the second built-in formal Provider while QQ remains first-class. Current UI candidates are retained with Human visual review deferred (neither accepted nor rejected). Flutter and visual iteration are frozen. Start: HEAD `317666a9913e91f13df5d8bf0bba10f4aee79a43`, clean working tree; `git status` and 30 commits inspected and captured in `/tmp/fura-netease-evidence/initial-git.txt`. Execute anonymous catalog/lyrics/media first, then evidence-backed authenticated foundations; real account evidence remains Human-operated. Local logical commits only, no push.

- The maintainer reported three exact UI regressions without reopening the accepted Shell, playlist, pagination, or Home composition. The extended sidebar now derives a personal-playlist selection from the active typed `PlaylistLocalRoute`: opening a sidebar playlist removes the stale Liked indicator and applies the existing selected-container grammar to that exact playlist row. The retained Shell transition now gives both Settings and playlist details their own fully opaque moving `surface`, while fading only page contents, so a playlist cannot paint text or artwork over the previous page before its background arrives. Home's Spotlight keeps the Hero Material/card geometry stationary and switches only its internal artwork/text scene; Next sends the outgoing scene left and receives the new scene from the right, while Previous reverses both directions. A 3 px in-card progress indicator follows the same 12-second rotation interval, resets with manual navigation/lifecycle changes, stops while auto-rotation is paused, and remains absent when reduced motion disables auto-rotation. Focus and input ownership remain unchanged. Targeted transition assertions cover selected state, an opaque 120 ms entry frame, stable Hero bounds, paired directions, and paused progress. `dart analyze`, the full 232-file Flutter Dart source format gate, all 498 Flutter tests, and Linux Release pass. Inspected temporary 1440×900 transition, 1440×960 Home, and 390×844 Home/playlist renders show no overflow or background flash; aesthetics and perceived motion remain Human review. The maintainer authorized this candidate for the accumulated Git checkpoint and push; visual acceptance remains separately Human-gated.

- QQ cloud recent-play **read** now has a production path through the existing architecture: the signed `RecentPlayList/GetRecentPlayList(begin,num,uin)` request stays inside `qqmusic-client`, `QqMusicProvider` reuses the sole credential generation and declares only `RecentHistoryRead`, the typed cancellable Bridge reuses the existing Track-page DTO, and production `main.dart` injects `RustRecentPlaysGateway` into the already-complete Recent UI. The evidenced key-derived `g_tk` fields and `zzc` body signature have a fixed known-answer request test. The existing `PagedTracksController` remains the only pagination/search/refresh/prefetch owner. Pages are bounded to 100; an absent upstream total becomes a safe lower bound until a short terminal page, and invalid rows advance the raw cursor as omissions. A `songmid`-only source identity remains playable without fabricating numeric QQ IDs, while numeric-ID-dependent mutations stay rejected. Valid empty, auth rejection, service failure, malformed response and account replacement remain distinct; explicit credential rejection clears the persisted credential, while transient refresh failures retain the UI snapshot. Request, mapping, empty/paging, rejection, malformed/missing-field, Bridge cancellation, Gateway cleanup and unknown-total presentation tests pass. The full gates are 436 offline Rust tests, strict workspace/all-target Clippy, Rust format, `dart analyze`, 252-file Dart format, all 498 Flutter tests and Linux Release. Twelve explicit live/Human Rust tests remain ignored. No stored account was automated, so same-account order, actual multi-page behavior, QQ-versus-WeChat support and real artwork remain Human acceptance. Public-code and official-IoT research still yields no ordinary QQ-session write protocol with a closed host/module/method/parameter/timing contract; `RecentHistoryWrite` is deliberately not advertised, no playback lifecycle hook was added, official-client visibility is unverified, and bidirectional sync remains incomplete. See `docs/research/qqmusic-recent-plays-evidence.md`. No commit or push belongs to this batch.

- The maintainer explicitly requested Human-gated sidebar/recent-plays work (HD-018). Signed-out desktop, rail and compact navigation now hide MY MUSIC/Liked/recent plays/personal playlists while public browsing and sign-in remain available. The new retained Material 3 recent-plays destination uses a shared `PagedTracksController`: the former playlist controller is now an identity adapter over the same serial page pump, retaining bounded scroll prefetch, incremental full search, retry cadence and stale-result suppression. **The recent-plays page is UI foundation only: no production QQ cloud-history read/report adapter exists, same-account cross-client synchronization is not implemented, and production shows an explicit not-connected state with no count or active data actions.** Session-only Home seeds are never substituted. Tests use a synthetic 250-row source only. Cloud evidence and the current blocker are recorded in `docs/research/qqmusic-recent-plays-evidence.md`; design and acceptance are recorded in `docs/design/recent-plays.md`. The new sidebar entry exposed spatial focus interleaving with playlist rows; a sidebar/rail traversal group restores the original consecutive-row keyboard test without relaxing its assertions. Review renders use loaded CJK/icon fonts; compact loading status is placed above the list to clear the floating player. Dart analysis, formatting of all 231 Dart files, all 495 Flutter tests, the original desktop keyboard traversal test, four dedicated recent/guest Widget scenarios and the Linux Release build pass. Inspected 1440×960 and 390×844 synthetic list renders plus 1440/900/390 px unavailable and guest states show no overflow; cloud data, real artwork and Human visual acceptance remain unverified. Prior Home/playlist candidates remain unaccepted. No Rust/Bridge file, stored account, real history response, remote write, commit or push belongs to this batch.

- The maintainer redirected the Human-gated batch to Home recommendations. Research and implementation are recorded in `docs/research/home-recommendation-strategy.md`. Signed-in spotlight now uses the existing authenticated personalized-playlist feed and preserves its initial ranking; guest spotlight remains explicitly public. The personal shelf replaces the incorrect Liked CTA with Refresh and displays its entire bounded result on one lazy horizontal row, including desktop scrollbar/arrows when needed. Home-visible/foreground 15-minute freshness checks and coalesced manual refresh are separate from the 12-second carousel; Discover owns an independent public controller so Home refresh cannot reset its pagination. Transient account-resource failures retain the last snapshot with an explicit warning, while rejected credentials clear the affected private result. Rust Domain now owns a bounded, recency-weighted recommendation seed pool from actual playback observations (30 seconds or half a short Track); selecting, buffering, pausing, and seek jumps do not qualify. Related picks stay stable through current-Track changes, and the first personalized Track is no longer treated as history. The pool is session-only, not persisted/imported/uploaded, and is rebuilt across account/Shell lifetimes. Dart analyze, 492 Flutter tests, 428 offline Rust tests, Rust format/strict workspace Clippy, and Linux Release pass. Inspected synthetic 1440×960, 1000×900 and 390×844 renders cover account spotlight, desktop overflow/last-card reachability, and related-song sections with loaded Latin/icon fonts; CJK fallback/real artwork and device acceptance remain Human evidence. No stored credential, real account response, cloud history, remote mutation, commit or push was part of this batch. The preceding playlist candidate remains available for maintainer scroll/search retest; this Home batch does not self-accept it or the new recommendation quality.
- The maintainer authorized smoother up/down playlist loading. Liked Songs and ordinary playlist detail now share a presentation-only scroll predictor with a 50–200-row lookahead based on scroll speed and successful-page latency, replacing their separate 720 px end triggers. One controller pump owns manual append, bounded one/two-page prefetch, and full-search draining: search adopts an active page, repeated actions cannot skip active cadence/backoff, upward scrolling withdraws pending browse demand without evicting loaded rows, and refresh/disposal suppress stale work. Short/duplicate/omitted pages consume the browse budget, so one scroll cannot drain an entire collection. Existing lazy builders, scroll storage, layout, QQ's 100-row request bound, raw continuation cursor, search index, and account boundaries remain unchanged. Dart format/analyze, all 488 Flutter tests (17 added this pass), and Linux Release pass. Inspected 1440×720 desktop-collapsed and 390×844 compact expanded/collapsed synthetic renders retain the header/list/player geometry without overflow; their default test glyphs do not establish actual typography or visual acceptance. No Rust/Bridge code changed in this pass. No stored credential or real account response was accessed, and no commit/push was made; authenticated latency and perceived scrolling remain Human-review evidence.
- The maintainer's follow-up authenticated Liked search reached all 1,032 reported rows with one coarse omitted-row count, closing the earlier post-300 pagination defect while revealing two narrower issues: ten remaining 100-row requests still felt slow, and a one-character Latin misspelling could not match the intended Track because the UI used only lowercase substring comparison. The updated candidate keeps the QQ-evidenced 100-row request bound but publishes matches after every page, reduces the successful-page cadence from 500 ms to 180 ms, retains a 500 ms recovery cadence plus finite one-second/three-second backoff after transient failure, and never overlaps two page requests. A page-local incremental index normalizes case, full-width forms, punctuation, common Latin accents, and cross-field title/Artist/Album terms; exact matches rank first and Latin tokens of four or more characters receive bounded one- or two-edit typo tolerance, while short/CJK queries remain exact to avoid false positives. The UI labels approximate results and live checked/match counts. Dart formatting/analyze, all 471 Flutter tests, and the Linux Release build pass; the prior 422-test Rust format/Clippy gate remains current because this follow-up changed no Rust or Bridge code. No stored credential or account response was read by the Agent; perceived speed and real result quality remain pending maintainer review.
- The maintainer requested repair of the concrete code and scheduling drift found in the current accumulated candidate. Liked Songs now listens to a distinct current-Track identity signal instead of rebuilding from playback position, state, volume, or lyric ticks; filtered Track results are reused until either the loaded snapshot or query changes. App Settings mutations are serialized at the storage edge, while a focused controller owns optimistic state and rolls consecutive failures back to the last successfully persisted document rather than another unpersisted request. Playback-quality mapping, labels, fallback comparison, tooltip, and feedback copy now have one shared semantic owner. The canonical 1,029-Track fixture retains its truthful total and supplies bounded continuation pages instead of terminating by shrinking the collection to the seven visual rows. Dart formatting/analyze, all 459 Flutter tests, the Linux Release build, all 420 Rust workspace tests, Rust formatting, and strict workspace/all-target Clippy pass. No commit, stored-account access, or live QQ request was part of this repair.
- The earlier pagination candidate changed the 100-row Core bound into a page size, added near-boundary loading and a sequential cancellable Liked-search drain, and proved only that one anonymous public playlist accepted offset 300. Its offline tests and public probe did not establish authenticated Liked behavior; the subsequent Human result recorded above demonstrated that its immediate stop/retry policy and usable-row-derived cursor were insufficient.
- The maintainer reported one exact Track as source-unavailable in Fura and then confirmed that the same account plays its full duration in official QQ Music. A content-bounded public reproduction found that F000/M800/M500/C400/C200, both `UrlGetVkey` and `CgiGetVkey`, and all three previously evaluated filename identities consistently returned per-item `104003`, so the defect is not a missing quality or filename permutation; public metadata separately exposed only a 60-second trial. Because the official signed-in comparison establishes a real authenticated compatibility gap, Fura now retains `UrlGetVkey` first but makes one same-profile desktop-compatible `CgiGetVkey` request with the existing credential only after exact `104003`. Other unavailable codes do not rotate routes; every await rechecks the sole session owner, and credential, replacement, network, service, rate/risk, and malformed outcomes STOP. Offline request-shape, order, redaction, success, service-STOP, and three-await replacement regressions pass, along with all 420 Rust workspace tests, strict workspace/all-target Clippy, formatting, and a fresh Linux Release build. The exact real-account Track still requires a maintainer-operated retest; no stored credential, source URL, or account content was read.
- The maintainer requested a QQ Music-style Standard/HQ/SQ selector directly on the shared playback surface and reported that ordinary authenticated playback now succeeds after the media-identity correction. The compact, desktop, and Expanded Now Playing bars expose one persisted `STD`/`HQ`/`SQ` menu without changing their accepted heights. Active selection re-resolves the exact current Track while retaining approximate position and paused/playing state, then reports the actual quality or fallback through a content-free snackbar/tooltip. The Core adds the independently corroborated F000 FLAC profile ahead of the existing M800→M500→C200 ladder only for explicit SQ preference; every fallback still requires typed per-item unavailability, while network, credential, service, malformed, and replacement outcomes STOP. Generated Bridge types remain provider-neutral and report the actual format/quality. Rust workspace/all-target tests and strict Clippy, Dart analyze, all 447 Flutter tests, 67 focused playback/settings tests, inspected compact/desktop renders, and packaged Linux MP3/M4A/FLAC playback integrations pass. This does not prove which authenticated profile the maintainer's account receives; exact SQ/HQ/fallback selection remains the next Human observation, and no stored credential or media URL was accessed.
- The maintainer reported three Settings Shell regressions in the pending visual candidate. The Settings detail transition now moves an opaque `surface` page layer while fading only its contents, so the retained Home/Discover/Liked body cannot show through during entry or exit. The medium-width music Rail keeps Settings bottom-pinned without the extended-sidebar divider, matching its single compact navigation context. At the extended-sidebar breakpoint, sign-in/sign-out is now the trailing action in the top-left identity row; the duplicate top-right account action is absent, while medium and compact layouts retain their reachable top-bar account action. Settings still hides every account action while open, and sign-out retains its existing confirmation and failure handling. Targeted transition/account/Rail Widget checks, inspected 1440×900 transition/final and 960×800 Rail renders, Dart analyze, all 443 Flutter tests, and Linux Release pass; perceptual transition quality and placement remain Human-review evidence rather than self-accepted UI.
- The maintainer redirected the Human-gated UI candidate to the compact player backdrop and the temporary Discover composition. At widths below 640 px, the shared player now overlays the retained Shell body while the 72 px NavigationBar remains the sole bottom-navigation owner, so the player capsule's outer insets reveal the scrolling page instead of a second solid bottom surface; the Shell wrapper remains structurally stable across resize to avoid remounting active detail routes. Discover retains its five real lazy-loaded sections and their loading/empty/error/pagination behavior, but now uses a Liked-aligned large title, horizontally scrollable Material secondary tabs, a compact tabs-only state whose title moves into the Shell top bar after scrolling, and one generic QQ Music description instead of repeated per-section headings. Recommended Playlists use two whole-card tap targets per row on compact and a bounded responsive desktop grid; other content types retain their appropriate chart, Track, Album, and filter layouts. A bounded local AGY/Gemini MD3 review informed height, touch-target, Surface, and bottom-clearance checks without changing the maintainer-owned composition. Canonical 390×844 expanded/collapsed and 1200×800 renders show no overflow and confirm page content behind the player insets. Dart analyze, all 443 Flutter tests, and Linux Release pass; maintainer visual/runtime acceptance remains pending, and no live account data was accessed.
- The maintainer requested removal of the redundant visible Library root now that Liked owns the supported saved-collection experience. The fourth retained destination now renders as `喜欢`/Liked on compact, rail, and Home entry points and always resets to the Liked root; the extended sidebar keeps one Liked item and direct playlist shortcuts but no Library item. Internal legacy section/controller code remains to avoid destructive data-layer removal, while the old favorite-Artist root is deliberately no longer loaded or exposed by this navigation pass. If QQ Music omits its built-in liked-songs identity, the Liked page retains its truthful tabs, shows Songs as unavailable, and keeps Playlists/Albums reachable. Liked collection scrolling now moves the live compact header into the Shell's topmost application-bar position rather than merely shrinking it inside the page: desktop title/tabs/actions/search/account action share one row, while compact title/search/Shell actions share the first row with tabs/actions below. Explicit return-scroll tracking prevents the Shell relayout from reopening the large header by itself. Medium-width Settings is now a bottom-pinned one-item Material `NavigationRail`, matching the other destinations' icon, label, state-layer, and indicator grammar instead of presenting a bare gear. Reduced motion swaps immediately. A stable Shell base wrapper preserves selected Liked tab, grid position, and focus across compact playlist details. Updated medium-rail and compact/desktop collapsed renders have no overflow. Dart format/analyze, all 442 Flutter tests, and Linux Release pass; maintainer visual/runtime acceptance remains pending. See `docs/design/liked-songs.md` and `docs/design/settings-shell.md`.
- The maintainer requested one coherent persistent playback bar across Home, Discover, Search, Liked, Settings, and retained details. The first current Track reveals the bar through a bounded Material-emphasized size/fade/upward transition on both compact and desktop layouts, with immediate reduced-motion behavior and no reanimation for later Track changes within the retained owner. Following two bounded local AGY/Gemini Material reviews, compact pages now share one 68 px `surfaceContainerHigh` player with 28 px corners, no outline or shadow, 12 px horizontal floating insets, artwork/identity, a filled primary action, and Queue above one fixed 72 px primary NavigationBar; Settings suppresses the primary navigation without recreating the player. Mobile artwork, identity, and remaining card surface open Expanded Now Playing while playback/Queue controls consume their own taps. Desktop artwork and Track information now form one focusable/clickable identity destination into Expanded Now Playing. Album/credited-Artist catalog navigation remains on the Expanded Now Playing Artist line, retaining direct single-destination dispatch, adaptive multi-destination selection, and exact Track/index stale-selection protection. Updated compact Liked and desktop persistent-player renders have no overflow. The 37-test playback flow, full 442-test Flutter suite, and Linux Release pass; maintainer visual/runtime acceptance remains pending. See `docs/design/now-playing.md`.
- GitHub Actions run `33762939140`, job `100673500253`, failed only the Flutter test step at commit `dc309f1`: 434 tests passed and the Home unavailable-Daily test failed. The test hard-coded `Public hero pick` as the daily spotlight even though production intentionally selects one of the two public candidates by calendar day; the 2026-09-03 CI day selected the other candidate, while the same test passed on 2026-09-04. The assertion now verifies that exactly one of the two truthful public candidates occupies the spotlight and retains the independent Daily/Radar geometry checks. No production Home behavior changed.
- The maintainer redirected the Human-gated UI task to make Settings a complete Shell state. At the extended desktop breakpoint, the existing left navigation slot now animates from music identity/destinations/playlists into a Settings-owned Back header plus truthful Appearance and Playback destinations; the rail breakpoint uses the same Settings navigation model. The top QQ Music search animates into live `Search settings`, and all sign-in/sign-out affordances are absent while Settings is open, including for signed-out users. Compact Settings now follows the two-level Stitch reference: a searchable Appearance/Playback category list opens one matching control page, and toolbar/system Back returns to the list before leaving Settings. Only the two settings with real persistence and behavior are exposed; unsupported Stitch account, download, lyric, privacy, gesture, update, and sign-out rows were not copied as placeholders. The retained main content, persistent player, and return focus ownership are unchanged. Main content, sidebar/rail, top bar, desktop section results, and compact hierarchy have symmetric Material-emphasized entry/exit behavior with reduced-motion handling. Targeted extended/rail, signed-out, compact hierarchy/search/back, persistence, mid-transition, 360 px, and reduced-motion Widget checks pass; inspected 1440×900 and 390×844 candidates have no overflow. Dart format/analyze and Linux Release pass. The complete Flutter suite now passes all 441 tests after removing the date-sensitive Home fixture assumption. See `docs/design/settings-shell.md`; Human visual/runtime acceptance remains required.
- The maintainer clarified that desktop QQ authorization means QQ Music-style local quick login: retain the initial QQ/WeChat choice, then on QQ show the QR beside accounts already signed in to desktop QQ and request a one-time ticket only after account selection. The earlier generic HTTPS handoff candidate was removed. A Human test reported no usable authorization after five seconds; the first candidate unnecessarily waited for up to ten serial 30-second avatar lookups before exposing the account list and also started discovery/QR merely by opening the dialog. The corrected candidate performs no work before the explicit QQ choice, returns the local nickname/masked hint immediately after the bounded odd-port probe, uses a non-blocking generic account icon, and defers real-avatar work until it can be made lazy without exposing the raw QQ identifier. The Core pins `localhost.ptlogin2.qq.com` to `127.0.0.1` and reuses the existing QQ Connect → QQ Music exchange after `pt_get_st` and `jump`. Absence of desktop QQ leaves QQ/WeChat QR available. Pinned Bridge generation, 412 Rust offline tests, workspace/all-target strict Clippy, Dart format/analyze, 32 targeted authentication tests, the focused two-stage desktop Widget regression, and Linux Release pass. The complete Flutter suite retains 434 passes plus the independently reproduced pre-existing Home geometry failure. The agent inspected only the current public login script, local listen port, and TLS certificate; it did not call the local account-list endpoint or authorize the maintainer's account. HD-022 and `docs/development/platform-native-authorization-plan.md` record the exact Human test and the separately blocked Android/iOS native-client scope.
- On 2026-09-11, with the maintainer's explicit authorization and desktop QQ already signed in, a content-free Linux live test completed the sole-account local quick-login chain through `pt_get_st`, `jump`, `check_sig`, QQ Connect authorization, and QQ Music credential exchange. The earlier Core candidate had three concrete protocol-drift defects: its 500 ms serial loopback timeout raced the current client's normal response latency; it accepted only legacy direct JSONP rather than the current fixed JavaScript assignment wrappers; and it incorrectly computed `pt_local_tk` with the QQ Connect `g_tk` seed 5381 instead of the current local script's zero seed. The wrong token sent `jump` down a fallback route without `p_skey`, while the current successful route requires a validated `ssl.ptlogin2.graph.qq.com/check_sig` step. Discovery is now staggered/concurrent with a three-second per-probe bound, both current and legacy wrappers are parsed without evaluating JavaScript, the zero-seed token is used, and `check_sig` is accepted only for the selected account plus expected QQ/Connect application identities. Synthetic redaction tests, nine focused quick-login tests, full Rust workspace/all-target tests, strict workspace/all-target Clippy, Rust format, Dart analyze, all 503 Flutter tests, and Linux Release pass. The live test printed and persisted no account identity, nickname, ticket, cookie, signed URL, OAuth code, credential, or response body. Visible Fura dialog completion, secure-vault restore after a clean restart, QR fallbacks, and Windows/macOS behavior remain Human-review evidence; no commit or push was made.
- The maintainer's content-free rerun localized the remaining reported lyrics failure to `original.invalid_xml`. Because the public Track title itself contains an ampersand, this is consistent with QQ's XML-shaped QRC envelope carrying an unescaped reserved character inside `LyricContent`; active independent parser evidence also extracts that field without requiring lyric text to be strict XML. The Client retains structural XML parsing but applies a bounded QQ-specific entity decoder only to the raw content attribute, decoding valid entities while preserving literal/unknown ampersands. Two focused fixtures reproduce the ampersand and unknown-entity behavior without adding a parallel XML parser. Rust format, 406 offline tests, and strict workspace Clippy pass. A maintainer rerun remains required because no real lyric body was captured or persisted; endpoint rotation remains inappropriate while the current Primary successfully returns and decrypts the document.
- The reported QQ lyrics compatibility failure exposed two overly strict decoder assumptions: the Client rejected encrypted line-timed (`qrc=0`) originals even though they remain synchronized lyrics, and any malformed optional translation/romanization payload discarded an otherwise valid original lyric. The bounded fix now preserves line timing without fabricating word segments, parses auxiliary LRC or QRC independently, and omits only a malformed optional track. `FURA_QQ_LYRIC_DEBUG=1` provides content-free stage codes for a maintainer rerun without printing Track identity, lyric text, credentials, ciphertext, response bodies, or media URLs. Rust format, 404 offline tests, and strict workspace Clippy pass; the one-request anonymous QRC live gate also passes. A maintainer rerun of the reported `Up&Up` case remains required because that exact catalog response was not captured, and a numeric-song-ID or alternate-endpoint route will not be added without evidence that the remaining failure occurs before decoding.
- The owned/favorite Playlist artwork regression is fixed and machine-verified. The shared optional-artwork normalizer introduced in `b9de860` accepted existing HTTPS values but upgraded cleartext artwork only for `qpic.y.qq.com`; QQ account Playlist payloads can also use the independently evidenced `p.qpic.cn` and `y.gtimg.cn` image hosts, so those otherwise valid URLs were reduced to absent artwork before reaching Domain/Flutter. The bounded policy now upgrades exact `qpic.y.qq.com`, `p.qpic.cn`, and `y.gtimg.cn` HTTP hosts, accepts protocol-relative URLs only for those exact hosts, and continues rejecting arbitrary cleartext, lookalike, credential-bearing, or malformed URLs. The owned-Playlist decoder regression now uses a real-shape `p.qpic.cn` URL. Rust format, 400 offline tests, and strict workspace Clippy pass; a maintainer refresh/relaunch remains required to confirm real account covers render again.
- The QQ capability-local protocol optimization pass completed its safe machine-verifiable scope under `AUTONOMOUS_DEVELOPMENT`. HD-021 now permits autonomous promotion only when exact static evidence, deterministic fixtures, bounded semantics, and relevant anonymous read-only live evidence agree. The existing `CgiGetDiss` strategy is now the deterministic anonymous `PRIMARY` for public `catalog:*` Playlist Detail: it omits Cookie/account fields even while signed in, while account-owned/favorite/liked contexts retain the sole authenticated credential owner. A two-request serial ignored live gate passed without recording content. Anonymous credential-like codes no longer masquerade as credential rejection, and code `2001` is a rate-limit STOP. Search Mobile/Lite/Adaptor/legacy and `CgiGetVkey` remain `EVIDENCE_ONLY`; Search was not re-probed after the existing `2001`, and the Media candidate was not probed without a demonstrated compatibility gap. No production protocol fallback was added, so there is no rotation path or unused session-guard framework; every current route performs one deterministic protocol request and STOP cannot issue a second endpoint request. Rust format, 400 offline tests, and workspace/all-target strict Clippy pass; 9 opt-in live tests remain ignored by default. provider-api, Bridge, Flutter, Domain, credential ownership, and Media Source separation are unchanged. Remaining strategy promotion evidence is authenticated/VIP/region/device or otherwise Human-operated Level 3 evidence.
- The maintainer-requested Home recommendation consolidation is implemented as a Human-review candidate. The top public recommendation now starts from a date-stable real public Playlist and rotates every 12 seconds with previous/next and pause/resume controls; reduced-motion keeps manual navigation but removes automatic rotation. Daily 30, Radar, personalized Playlists, personalized Tracks, public Playlists, latest new songs, and current-Track related songs remain separate truthful slots. Authenticated Home now loads the existing public `Latest` new-song contract as its own `Fresh releases` section without replacing personalized Tracks; its controller remains independent from Discover's regional new-song state. Synthetic 1440×960 and 390×844 renders show all supported sections without overflow. Dart format/analyze and all 431 Flutter tests pass; real QQ recommendation availability/quality and visual acceptance remain maintainer evidence.
- A bounded audit now distinguishes legitimate empty QQ reads, authorization/service failures, and incompatible response data across lyrics, comments, Track-associated MV, playlist/ranking artwork, related Tracks, Search, guest media, other public catalog, and account/library reads. Signed-out lyrics now use the evidenced anonymous no-Cookie request instead of failing before transport. Optional playlist/ranking artwork shares one bounded HTTPS policy for exact evidenced QQ image hosts, while invalid/other cleartext values become absent without invalidating otherwise usable catalog data. The media live gate no longer depends on independently rate-limited Search. Anonymous live gates for lyrics/QRC, comments, MV, related Tracks, and new-song-backed guest media resolution all pass without persisting returned content. Repeated Search returned QQ result code `2001`, independently classified as rate limiting; it remains a truthful retryable service failure rather than an empty result. Rust format, 388 offline tests, strict Clippy, Dart format/analyze, and 23 targeted lyric/media Flutter tests pass. Exact outcome rules and evidence limits are recorded in `docs/research/qqmusic-read-availability-audit.md`; product runtime observation remains Human evidence.
- Maintainer-operated QQ Web QR debugging now proves the full approval and credential-exchange path succeeds. Redacted phase evidence showed `check_sig` and QQ Connect authorization returning redirects, followed by an HTTP-successful, syntactically valid musicu login envelope. The remaining failure was local: the decoder flattened every top-level musicu value into a login-result map, so scalar metadata such as timestamps and trace IDs made an otherwise valid named `QQLogin` result fail as `InvalidJson`. The decoder now reads only the global code and exact named login result; a synthetic regression includes unrelated scalar metadata, and the maintainer confirmed that the same build signed in after QR approval. The opt-in diagnostic records only phase/status/presence booleans and redacted error categories. Rust format, 388 offline tests, strict Clippy, Dart format/analyze, and 40 targeted authentication tests pass; full-process restore after this specific QQ login remains a separate maintainer observation until confirmed.
- The Android-wide data failure was traced below the QQ protocol layer: `reqwest` uses rustls platform verification, but the Android package neither bundled the verifier's JVM component nor initialized rustls with an Android application context before the first HTTPS request. The bounded fix packages the Cargo-matched local verifier artifact, keeps it through release shrinking, loads the existing Rust Bridge from `FuraApplication`, and initializes the verifier during process startup. Debug x64 and Release ARM64 APKs build; static APK inspection confirms the verifier class, JNI initializer, application class, permissions, signature, and target ABI; Rust format/test/strict Clippy plus Dart analyze and all 430 Flutter tests pass. A gated anonymous Android HTTPS integration regression is available, but physical-device execution remains required before claiming Android QQ data recovery.
- HD-018 formally names the product `fura music`; user-visible Flutter and platform display metadata now use that name while repository/package/binary, application-ID, Settings-key, and signing identifiers remain compatibility-preserving and HD-001 keeps those release choices pending. The wide desktop Sidebar now merges brand/account into one compact identity row, renders every personal Playlist in an independently clipped scroll viewport, keeps Settings pinned below that viewport, and routes into the existing typed theme/quality preferences without changing playback ownership. The clipping regression has a focused structural test, a 14-Playlist fixture proves the former seven-item truncation is gone, and canonical 1440×900 plus 390×844 renders show the candidate without overflow. Dart format/analyze, all 430 Flutter tests, and the Linux Release build pass; the Sidebar/Settings candidate remains pending Human visual review.
- The maintainer redirected the current Human-gated UI candidate to three bounded Shell interactions: retained primary destinations now use a Material-emphasized transition without rebuilding their local state; Playlist detail opens inside the adaptive authenticated Shell with Sidebar/rail, top region, persistent player, compact bottom navigation, and a shared dense Track-row visual grammar; and the desktop top Search field accepts text in place, then submits directly into the existing Track search surface. Canonical 1440×900 and 390×844 candidates render without overflow; Dart format/analyze and all 428 Flutter tests pass. The candidate remains pending maintainer visual/runtime review and does not self-accept the revised Shell behavior.
- HD-017 redirects the current Human-gated UI candidate to signed-out Home. The page now loads the existing anonymous QQ public-playlist feed and public `Latest` new-song collection instead of rendering account-only Daily/Radar/personalized sign-in bars. The hero remains public; a second public Playlist and the new-song collection fill the compact top recommendations; lower shelves are labeled `Popular playlists` and `New songs`, and new-song rows use the existing guest playback Queue path. Authenticated Daily 30, Radar, personalized Playlists/Tracks, and current-Track related listening are unchanged. Synthetic 1440×960 and 390×844 candidates render without overflow; Dart format/analyze, all 426 Flutter tests, and the Linux Release build pass. Live catalog availability and visual acceptance remain maintainer evidence.
- The maintainer explicitly switched execution to `HUMAN_GATED_REGRESSION` for five reproduced Liked-page, persistent-player, Expanded Now Playing, and synchronized-lyric presentation defects. Work is bounded to those regressions; the resulting visual candidate requires Human review and does not reopen unrelated Home, Shell, navigation, or Core architecture work.
- The favorite-Artist placeholder report exposed a missing supported data path rather than an image-cache failure: QQ Artist summaries previously stopped at MID/name, while Domain, Bridge, and Dart had no optional portrait field. The bounded candidate now validates the QQ MID, derives the independently cross-checked HTTPS `T001` singer portrait, preserves it through provider-neutral typed models, and renders it in favorite-Artist, Artist Search, and Artist detail surfaces through one shared fallback-safe component. Offline mapping/UI checks and a bounded public JPEG range request pass; an authenticated favorite-Artist visual rerun remains the Human acceptance evidence.
- The bounded candidate now uses one non-animated Liked-row hover owner that clears on scrolling, official secondary Material tabs with retained animated pages, a stable three-zone desktop player through normal resize, non-blocking artwork-color prefetch with an eight-entry `(artwork, brightness)` cache, a Material-emphasized Expanded Now Playing slide from and back toward the persistent player, truthful `Unavailable` handling for empty instrumental lyrics, and stable in-place lyric/translation rows whose last started line/word remains selected until the next begins. The persistent player restores its compact sequential transport/progress composition while retaining the resize-safe zone widths: 88 px total height, symmetric 8 px top/bottom insets, a 48 px primary action, and a non-overlapping 24 px progress row. Expanded Now Playing no longer hides Track or lyric content while extracting colors and does not repeat extraction after reopening the same cached artwork. Flutter format/analyze and all 424 tests pass; the Rust workspace's 389 offline tests, format, and strict Clippy pass, with eight live tests remaining ignored by default. Canonical desktop/mobile and transition renders remain Human-review evidence rather than visual acceptance. Exact QQ translation alignment beyond already mapped timestamps still requires sanitized live evidence and was not guessed.
- HD-016 Media Source Separation is implemented and machine-verified. Catalog/Account Provider capability ownership is distinct from the provider-neutral `MediaSourceResolver`/`MediaSourceCoordinator` path; production statically assembles only the QQ resolver, while a test-only synthetic resolver proves generic routing is not hardwired to `QQMusicProvider`. The public Bridge uses provider-neutral media names, and the generic Dart gateway no longer owns QQ vault policy; QQ authentication owns explicit QQ-rejection cleanup. This work did not add another service, cross-service matching, a plugin runtime, a marketplace, or a sidecar.
- The first-release Core-capability workstream checkpointed on 2026-08-28. Its audit has no required executable `MISSING` item; every remaining gap is exactly evidence-, environment-, or human-decision-blocked. See `docs/development/first-release-core-capability-checkpoint.md`.
- M2 through M6 are checkpointed. HD-013 redirects the active M7 visual-review surface to a bounded Home data-slot correction; Liked Songs and Expanded Now Playing remain implemented and unaccepted.
- M1 still lacks the maintainer-operated real QQ playback → Queue → synchronized/word-timed lyric observation. The checkpoint does not close or bypass it.
- Home no longer presents Popular Programs. `More from your listening` uses a distinct, cancellable current-Track related read rather than relabeling personalized Tracks. Public Feed evidence showed valid personalized playlists with `http://qpic.y.qq.com` artwork; the Client upgrades that and the other exact QQ image hosts now documented by the read-availability audit while still rejecting arbitrary cleartext artwork. The previous anonymous modern related request returned successful empty envelopes for bounded public seeds; the Client now uses the independently implemented signed route whose ignored live regression returned a non-empty bounded Track set. Offline and live protocol regressions pass; an authenticated Home rerun is still needed to confirm visible production recovery.
- The maintainer redirected the current UI task to keep the normal adaptive product Shell visible while signed out and present authentication in a modal. That modal offers QQ Web QR and the already verified WeChat QR path without collecting a password. Public Home/Discover/Search remain reachable; account-only Home and Library surfaces show explicit sign-in states instead of launching account reads. QQ QR bootstrap, polling, confirmed authorization, and credential exchange now have maintainer-operated live evidence; the signed-out Shell candidate still awaits desktop/mobile visual review.
- Guest media resolution no longer fails before transport. Signed-out playback now requests only anonymous M500 standard quality with `uin=0` and no Cookie or fabricated credential; a bounded live gate found a playable source among ten public Search results. Tracks for which QQ returns no anonymous source still offer sign-in without claiming a restriction reason. Authenticated high-to-standard fallback is unchanged.
- HD-014 now authorizes system playback over the existing single Flutter playback owner. One thin `audio_service` handler publishes provider-neutral current metadata, Queue mode and position, delegates system transport/seek/mode commands to the existing Rust-backed Queue/controller, and configures music audio focus plus interruption/noisy-device pause. A maintainer Linux run reproduced stale/non-seekable system progress plus unavailable shuffle/repeat controls: the pinned generic MPRIS adapter stored only one position sample and left those commands incomplete. Linux now uses a project-owned MPRIS edge with projected position, typed Track identity, absolute/relative seek, truthful capabilities, and bidirectional shuffle/repeat/volume. Unit regressions and a real session-bus integration pass; KDE/GNOME shell retest remains required. Other platform evidence is unchanged.
- HD-015 authorizes a manual GitHub Actions packaging gate for maintainer runtime testing. Run 33465045077 passed the offline quality gate plus Android, Windows, macOS, and iOS Simulator packages, and confirmed that the `ubuntu-24.04` Linux dependency-install step now succeeds. Linux then stopped in the MPRIS integration step before its Release build: that command first builds the complete native app, while the checked-in `media_kit_video` Linux CMake edge requires `pkg-config` libmpv and the resulting executable links `libmpv.so.2`; the workflow had installed GTK, libsecret, and GStreamer but omitted libmpv. The Linux job now installs Ubuntu's `libmpv-dev`, reports the resolved mpv version, and rejects unresolved `ldd` entries before upload. A new remote run and physical Android retest remain required; this local correction does not establish either result.

# Current Capability Boundary

- Desktop QQ quick login is a first-party local-client authorization candidate, not a stored-account import: discovery is user-triggered, raw identifiers and tickets remain Rust-owned, and authentication is not reported until QQ Connect and QQ Music exchange succeed. Android/iOS installed-client QQ/WeChat authorization remains externally blocked by application identity/signature/Universal-Link and QQ Music session-exchange requirements; generic HTTPS dispatch is not counted as that capability.
- Later UI can reuse typed Account, Home recommendation, Library read/mutation, Search, Discover, foreground playback/Queue/mode, Lyrics, Comments, MV, and Settings foundations without raw QQ responses or fabricated semantics.
- Popular Programs is excluded by HD-013. System playback is authorized by HD-014 without changing the single-player/Rust-Queue ownership. Playlist rename and Artist mutation remain protocol-evidence-blocked. Physical Android and Apple/Windows system-playback runtime claims remain environment-blocked.
- Remote-write foundations have independent protocol evidence and strict offline lifecycle coverage, but this repository did not mutate the maintainer's account. Confirmation, refresh, and maintainer-operated live acceptance remain later UI/evidence work.
- Personalized recommendation availability and quality are not authenticated-account verified. The authenticated personalized Track set and anonymous current-Track related set are distinct and may not substitute for each other.

# Current Scheduling

- Current Core task is the 2026-10-06 Provider/playback/profile/session workstream
  recorded above. The playback/cache/profile candidate is retained; production
  refresh and KuGou media wait on their specific protocol/security gates. After
  refresh evidence is accepted, coordinator, generation install, vault rotation
  and the full refresh acceptance matrix still require implementation. Pending
  historical UI/runtime reviews below remain pending, not superseding this
  explicit Core authorization. No account automation, commit or push is allowed.

# Pending Liked Pagination Acceptance

- The retained Human acceptance task is a maintainer-operated large-playlist scroll/search check on Liked and an ordinary playlist: scroll slowly then quickly through multiple former page boundaries, return upward and confirm content/position remain stable, then start a Liked query while another page is loading. Confirm exact/approximate results appear progressively, clear the query to stop full scanning, and test explicit retry if a real transient failure occurs. Report only perceived pauses, position stability, early-match behavior, and recovery; do not share playlist identity, Track title, account identifier, Cookie, or other private content. The prior Human check already confirms that the corrected authenticated path advances beyond 300 and reaches the reported 1,032-row total. This candidate retains loaded session metadata; it does not implement sparse arbitrary-page jumps, eviction, or cross-launch caching.

# Pending and Historical Scheduling Context

- Pending media-source acceptance: retry the reported official-client-playable Track with the rebuilt compatibility candidate. Report only whether full playback starts and the actual quality label; do not share media URL, account identifier, Cookie, vkey, or other credential material. The agent must not load the stored account from a CLI test.
- Pending Settings Shell review: confirm that entry/exit no longer flashes or reveals the retained page beneath the Settings controls, the medium Rail reads as one uninterrupted navigation group without a divider, and extended desktop sign-in/sign-out is naturally integrated into the top-left identity row with no duplicate top-right action. Automated structure checks and captured transition frames do not self-accept motion or placement.
- Pending Discover/player review: confirm the large heading/description and scrollable five-section tabs feel consistent with Liked, the tabs-only collapsed state and Shell title transition are stable, two-column compact Playlist cards and responsive desktop density are appropriate, and real scrolling content remains visible around the player capsule without making final pagination controls unreachable. Automated geometry, interaction, synthetic screenshots, and the bounded Material review do not self-accept these visual choices.
- Pending Liked-root review: confirm that no visible Library entry remains, Home/compact/rail/extended routes land on Liked, the medium Settings control sits naturally at bottom-left, missing built-in liked songs does not hide Playlists/Albums, and compact/desktop header collapse/expand feels stable. The removed favorite-Artist root and retained internal legacy code are explicit scope boundaries, not claims of data deletion.
- Pending persistent-player review: verify the first-play reveal, constant compact player/navigation height across destinations, MD3 tonal treatment, play/Queue hit isolation, artwork/title/background entry into Expanded Now Playing, and the Artist-line Album/Artist catalog affordance. Automated layout, semantics, transition, and screenshot checks do not self-accept the visual feel.
- Pending Settings hierarchy review: verify the shared navigation-slot replacement, Back placement, section labels, Settings search semantics, absence of account/login actions, retained player/context, and the perceptual quality of both entry and exit motion. Automated renders and transition assertions do not self-accept these visual choices; no adjacent Shell redesign begins while this candidate is pending.
- Desktop QQ Core direct authorization is now live-verified on this Linux host. Human acceptance still needs the rebuilt Fura application: with QQ signed in, open the sign-in dialog, choose QQ, confirm the expected nickname/masked hint and generic account icon appear beside the QQ QR, select it, confirm the dialog completes into authenticated Home, then perform a clean-process restart to verify secure restore. Retest QQ and WeChat QR fallback once. Do not capture or share a real QR, full QQ number, local ticket, cookie, signed URL, OAuth code, or credential. Mobile native work remains blocked as recorded in HD-022.
- The Home candidate needs maintainer visual/runtime review at desktop and compact widths: confirm that the public spotlight rotation feels appropriate, Daily/Radar remain independently recognizable, `Fresh releases` complements rather than displaces personalized songs, and the real account/public endpoints populate the same truthful slots. No adjacent page or further aesthetic iteration starts autonomously while this candidate is pending.
- The QQ read-availability regression is machine-verified. A maintainer runtime pass may now compare previously problematic lyric, playlist-artwork, MV, comment, and guest-playback cases: a missing optional surface must remain absent/unavailable without breaking the parent page, while retryable service failures must not masquerade as empty data. Search result code `2001` is an upstream rate limit and should be retried later rather than repeatedly probed. This does not close the separate authenticated recommendation, QR, platform, or M1 playback evidence.
- The Shell navigation/Playlist/Search candidate is implemented and machine-verified. The next action is maintainer review of primary-page motion, Playlist detail placement at desktop and compact widths, and the direct Track-search submission behavior. No adjacent page or further aesthetic correction starts autonomously while this candidate is pending.
- The signed-out Home public-recommendation candidate is implemented and machine-verified under HD-017. The next action is maintainer visual/runtime review of real anonymous public playlists and new songs; no adjacent page or further aesthetic correction starts autonomously while this candidate is pending.
- Media Source Separation has completed its bounded safe implementation scope. Core routing, the QQ-owned resolver, provider-neutral Bridge, QQ-owned vault-cleanup edge, synthetic routing proof, pinned Bridge generation, full Rust gate, full Flutter tests, and Linux native Bridge integration pass. No additional production source or adjacent feature is authorized; scheduling returns to the still-pending Human/environment/external evidence below without changing execution mode.
- The prior Liked collection-tabs candidate retains the approved dense table/list presentation for Songs; real user playlists are split by typed owned/saved semantics; favorite Albums reuse the existing typed collection; and unsupported program/video account collections remain explicit rather than being fabricated from playlists or Track-associated MV.
- Home still needs a maintainer authenticated rerun for Daily/personalized recommendation availability and the corrected personalized/related recommendation presentation. Liked Songs and Expanded Now Playing remain implemented and unaccepted.
- The Liked implementation intentionally omits unsupported download and batch-edit controls. Program and video tabs expose the requested information architecture, but real collection content remains capability-blocked; synthetic review content does not enter production and no account data was accessed.
- No other page may begin before maintainer visual acceptance or another explicit Human redirect. Automated checks and the bounded Material 3 review cannot supply that acceptance.
- Do not automate stored-account access, real-account mutation acceptance, or secret-bearing screenshots/fixtures.
- QQ Web QR approval and credential exchange passed a maintainer-operated compatibility observation without retaining account material. A clean-process restore after this specific QQ login remains to be confirmed; the removed phone/SMS path is no longer a product capability or pending acceptance item.
- System playback now needs bounded maintainer/runtime checks: Android notification/lock-screen controls, media buttons, audio focus and task-background continuity; Linux KDE/GNOME should recheck that progress advances, scrubbing seeks the current Track, and shell shuffle/repeat round-trip to the app; and later iOS/macOS Control Center plus Windows SMTC when those hosts are available. Platform gaps must remain separate rather than being inferred from another target.
- Pending Android validation is to install a newly produced ARM64 APK and run the bounded anonymous HTTPS regression (or equivalently confirm signed-out Search/Home data loads) on a physical target. Only that target observation can close the Android rustls/network regression; broader account and system-media testing remains separate. The packaging workflow should then be rerun after the fix is pushed, preserving each job's exact result. A failed platform job is a target-specific build regression, not evidence that another artifact works or that the whole project is release-ready.

# Blockers

- **M1 evidence:** maintainer-operated ordinary QQ Track playback → Queue navigation → synchronized lyrics → word timing.
- **Protocol evidence:** playlist rename and Artist follow/unfollow need independent current request/success evidence before Client work.
- **Target environments:** physical Android and Apple/Windows secure-storage/system-media behavior cannot be established on this host. Windows SMTC timeline/seek also remains limited by TD-008.
- **Release:** production identity, signing, external distribution, and native-video notices remain blocked by HD-001 and TD-002/TD-006.

# Pending Human Decisions

- **HD-001:** platform application identifiers, signing custody, and distribution ownership.

# Important Evidence Limits

- Static inspection of the current QQ login script, a loopback TLS check, and the explicitly authorized 2026-09-11 content-free live test prove one successful Linux Core quick-login exchange for the sole local account. Synthetic tests prove current/legacy parsing, strict signed-redirect validation, redaction, selection, request construction, cancellation, and credential installation rules. This does not prove visible Flutter dialog completion, credential restoration after a clean application restart, QR fallback behavior, multiple-account selection, or Windows/macOS compatibility.
- The 2026-09-01 anonymous live gates prove compatibility only for their bounded public samples. They do not prove that every QQ Track owns lyrics, comments, MV, artwork, related Tracks, or a guest-playable source, and they do not justify labeling a generic unavailable result as VIP, region, copyright, or device restriction. Search code `2001` was independently identified as rate limiting, not a zero-result catalog response.
- Offline and Widget tests prove implemented rules and retained presentation behavior, not current authenticated QQ CDN playback, personalized recommendation quality, or broad live catalog compatibility.
- Linux local media, packaged Bridge, and development builds do not prove physical-device audio focus, hardware video decode, unavailable operating systems, or release readiness.
- The locally rebuilt ARM64 Release APK proves the final package declares Internet access, contains the ARM64 Rust bridge plus Android certificate-verifier code, and exposes the startup initializer. It does not prove physical-device DNS/TLS reachability, current QQ compatibility, authenticated behavior, or that a future remote packaging run will pass every target.
- Linux MPRIS unit and real session-bus integrations prove service registration, property signatures, progressing position calculation, Track-bound absolute/relative seek dispatch, and shuffle/repeat round trips through the existing handler. They do not prove a particular KDE/GNOME shell renders or invokes every supported control correctly. Android packaging still does not prove lock-screen/notification behavior, task-removal continuity, or headset controls; Apple/Windows runtime behavior remains unverified.
- Home, Liked Songs, and Expanded Now Playing remain unaccepted visual candidates; canonical synthetic renders and automated tests do not prove Human visual acceptance, current authenticated personalization availability, or recommendation quality across the catalog.
- Historical research/checkpoint documents remain evidence snapshots. Current scheduling is governed by `AGENTS.md`, `ROADMAP.md`, and this file.
