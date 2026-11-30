# QQ Music Track Favorite Production Promotion & Write Compatibility Audit

Date: `2026-11-29`
Decision: `HD-039`
Status: `CORE_AND_FLUTTER_IMPLEMENTED_PENDING_HUMAN_LIVE_ROUNDTRIP_GATE`
Privacy: Secret-free structural analysis only. No account identifiers, UINs,
MIDs from personal accounts, cookies, keys, tokens, or raw personal payloads
are retained.

---

## 1. Real Call Graph (Post-HD-039)

### 1.1 Foreground Heart Status Resolution (Workstream A)

```text
NowPlayingBar._TrackLikeButton / resolveMusicTrackLikeAction
  -> TrackLikePresentationController.stateFor(track) / resolve(track) / retryResolve(track)
     [1] Confirmed mutation override (generation-scoped, mutation-revision fenced)
     [2] Warm authoritative Liked Songs snapshot hit (zero network requests)
     [3] Bounded in-memory direct status cache (TTL 120s, max 512 entries, generation-scoped)
     [4] Single-flight targeted lookup (only when unresolved or explicit retryResolve):
         -> RustTrackLikeStatusGateway (safe-read SessionContinuation retry-once, never clears on 429/2001)
         -> Bridge TrackLikeStatusHandle (cancellable, single-use, redacted Debug)
         -> QqMusicProvider::direct_track_like_status (generation-scoped cache + per-MID watch single-flight)
         -> QqMusicClient::track_like_statuses
            POST https://u.y.qq.com/cgi-bin/musicu.fcg (follow_redirects=false)
            module: music.musicasset.SongFavRead / method: IsSongFanByMid
```

- Heart availability is decoupled from `UserLibraryController.stage` (`UserLibraryStage.error`
  no longer disables QQ Heart) and from full Liked Songs pagination (`preload()` runs
  in the background solely for the Liked Songs page and warm exact membership).
- Same-generation disagreement between an authoritative direct result and an
  authoritative complete exact snapshot (with no active confirmed override)
  blocks as `AuthoritativeTrackLikeState.unknown` and emits
  `operation=trackLikeStatus outcome=conflict` (never last-write-wins).

### 1.2 Single-Track Favorite Mutation (Workstream B — 9-Step State Machine)

```text
_TrackLikeButton / music_track_row / LikedSongsPage
  -> TrackLikePresentationController.setLiked(track, liked)
  -> LibraryMutationCoordinator.setTrackLiked (single-flight per target)
  -> RustTrackLikeGateway (no write replay on rejection; continuation only for future work)
  -> Bridge TrackLikeMutationHandle (cancellable, single-use, redacted Debug)
  -> QqMusicProvider::set_track_liked_with_profile(PRODUCTION_ACTIVE = WebSignedBaseline C0)
     Step 1: Fresh preflight SongFavRead / IsSongFanByMid (abort with 0 writes on error/Unknown)
     Step 2: If pre_state == desired -> zero-write no-op Ok(()) + cache confirmed override
     Step 3: Verify unchanged account generation + evict cached direct/override entry BEFORE write
     Step 4-5: Send EXACTLY ONE PlaylistDetailWrite (AddSonglist/DelSonglist, dirId=201)
               with zero automatic retry and zero automatic profile rotation
     Step 6: Mandatory fresh post-write SongFavRead / IsSongFanByMid readback
     Step 7: Readback == desired -> cache confirmed override + Ok(()) (confirmed / confirmed_by_readback)
     Step 8: Readback == old state -> cache observed state, keep login intact, Err(ServiceUnavailable)
     Step 9: Readback unknown/unavailable -> keep evicted, Err(NetworkOutcomeUnknown / InvalidResponseOutcomeUnknown)
  -> On Flutter outcomeUnknown: TrackLikePresentationController enters `confirming`
     and immediately runs targeted direct readback (`bypassCache: true`) without a 12-page scan.
```

---

## 2. Wire Compatibility Audit (Fura vs Independently Evidenced Implementations)

GPL/unlicensed repositories below were inspected solely as wire/behavioral
evidence under HD-036; zero GPL code was copied.

| Aspect | Fura C0 (`WebSignedBaseline`) | `simple-music` (GPL-3.0, live PASS 2026-10-16) | `YAQMC` / `qm-api-rs` (GPL-3.0) | `yakult-green-tea/qq-music-api` (MIT) | `Viemean/qmtui` (MIT) | `QQMusicPortable` (unlicensed) |
|---|---|---|---|---|---|---|
| Endpoint | `u6.y.qq.com/cgi-bin/musics.fcg` | `u6.y.qq.com/cgi-bin/musics.fcg` | `u.y.qq.com/cgi-bin/musicu.fcg` | `u.y.qq.com/cgi-bin/musicu.fcg` | `u.y.qq.com/cgi-bin/musicu.fcg` | direct + official web WebView fallback |
| Query | `_=ms&encoding=ag-1&sign=zzc(...)` | `_=ms&encoding=ag-1&sign=zzc(...)` | unsigned | unsigned | unsigned | WebView session |
| Body codec | AES-128-GCM (`ag-1`, 96-bit nonce) | AES-128-GCM (`ag-1`, 96-bit nonce) | plain JSON | plain JSON | plain JSON | WebView |
| Response codec | 21-byte XOR + non-fatal UTF-8 | 21-byte XOR + `TextDecoder()` | plain JSON | plain JSON | plain JSON | WebView |
| `comm.ct` / `cv` | `"24"` / `4747474` | `"24"` / `4747474` | `"11"` / `13020508` | `"11"` / `13020508` | `"24"` / `4747474` | browser |
| `comm.g_tk` / `g_tk_new` | `hash33(music_key)` | `hash33(p_skey \|\| skey \|\| qm_keyst)` | omitted | omitted | `hash33` | browser |
| `User-Agent` | Fura default (`C1`–`C3` use write-only Chrome UA) | Desktop Chrome UA | default | app/web UA | default | WebView UA |
| `param` fields | `dirId: 201, v_songInfo` (`C2`/`C4` add `tid: 0, bFmtUtf8: true`) | `dirId: 201, v_songInfo` | `dirId: 201, tid: 0, bFmtUtf8: true, v_songInfo` | `dirId: 201, v_songInfo` | `dirId: 201, v_songInfo` | browser |
| `80105` behavior | Non-auth write rejection + mandatory readback | Observed on unsigned `musicu.fcg`, resolved on signed `musics.fcg` | — | — | — | Observed on some accounts -> WebView fallback |

---

## 3. Cookie & `g_tk` Architectural Audit

- Fura's native QQ QR, Desktop Quick Login, and WeChat QR login paths obtain
  QQ `musicu` JSON credentials (`music_id`, `music_key`, `login_type`,
  `open_id`, `access_token`, `refresh_token`, `refresh_key`, `union_id`,
  `encrypted_uin`). Fura does **not** hold a `y.qq.com` browser cookie jar
  containing `skey` or `p_skey`.
- Consequently:
  1. `QqWebCsrfTokens::from_credential` deterministically derives both `g_tk`
     and `g_tk_new_20200303` from `music_key` (`QqGtkSource::MusicKey`), with
     `music_key` validated as ASCII cookie-octets.
  2. Standard `Credential::musicu_cookie_header()` remains unchanged (`uin`,
     `qqmusic_key`, `qm_keyst`, `tmeLoginType`).
  3. Profile `C3` (`WebSignedExtendedCookie`) appends `euin=<encrypted_uin>;`
     **only** when already captured in the credential and cookie-octet valid.
     Fura never fabricates `p_skey`, `skey`, `psrf_*`, or uncaptured cookies.

---

## 4. Controlled Write-Only Compatibility Matrix (C0–C4)

All compatibility profiles are scoped strictly to `dirId = 201`
`AddSonglist` / `DelSonglist`. Global `QqProtocolProfile::Web.user_agent()`
remains untouched (`flutterustmusic/<version>`). Production uses one fixed
profile (`QqTrackLikeWriteProfile::PRODUCTION_ACTIVE = WebSignedBaseline`) and
**never** rotates profiles automatically after failure.

| ID | Enum Variant | Axis Changed vs C0 | Endpoint / Codec | Global UA Impact |
|---|---|---|---|---|
| `C0` | `WebSignedBaseline` | Current production baseline | `musics.fcg` + `ag-1` + `zzc` | None |
| `C1` | `WebSignedBrowser` | Write-only Desktop Chrome `User-Agent` | `musics.fcg` + `ag-1` + `zzc` | None |
| `C2` | `WebSignedNormalized` | `C1` + `tid: 0`, `bFmtUtf8: true` | `musics.fcg` + `ag-1` + `zzc` | None |
| `C3` | `WebSignedExtendedCookie` | `C1` + captured `euin` cookie (if present) | `musics.fcg` + `ag-1` + `zzc` | None |
| `C4` | `AppModernWrite` | `ct: "11"`, `cv: 13020508`, `tid: 0`, `bFmtUtf8: true` | `musicu.fcg` plain JSON | None |

---

## 5. `IsSongFanById` Research Status

- None of the inspected third-party implementations carry live proof for
  `music.musicasset.SongFavRead / IsSongFanById` (`L-1124/QQMusicApi` only
  implements `GetSongFansNumberById`).
- Fura implements `QqMusicClient::track_like_statuses_by_id_research` behind
  `#[cfg(any(test, feature = "track-like-status-research"))]` with strict
  offline validation (`InvalidSongId`, `DuplicateSongId`, missing/non-boolean
  -> `Unknown`). It is **not** wired into production Heart resolution or
  mutation authority.

---

## 6. `80105` & Non-Auth Code Classification

- Explicit credential rejection codes remain strictly `301`, `1000`, `104400`,
  `104401`.
- Code `80105` (module/data/subcode/retCode write rejection), code `2000`
  (signature required), and rate-limit code `2001` / HTTP `429` **never** clear
  credentials or force sign-out.
- On `80105`, Fura performs one direct `IsSongFanByMid` readback (confirming
  whether cloud state changed despite the code), emits secret-free structural
  diagnostics (`profile`, `login_family`, `http`, `global_code`, `module_code`,
  `data_code`, `data_subcode`, `ret_code`, `is_80105`, `uses_browser_ua`,
  `uses_ag1`, `includes_tid_and_utf8`, `uses_extended_cookie`, `gtk_source`,
  `pre_state`, `post_state`, `outcome`), and never auto-retries or rotates
  profiles.

---

## 7. Human-Operated Reversible Live Acceptance Gate

Because automated stored-account access is forbidden and this environment has
no signed-in real QQ account, real-account write confirmation requires one
explicit Human-operated disposable session run per selected profile (`c0`–`c4`,
default `c0`):

### QQ Type 2 Disposable Session

```bash
FURA_QQ_TRACK_FAVORITE_LIVE_GATE=1 \
FURA_QQ_TRACK_FAVORITE_QR_PATH=/tmp/fura-qq-fav-gate.png \
FURA_QQ_TRACK_FAVORITE_PROFILE=c0 \
cargo test -p qqmusic-client --test live_qq_type2_refresh_gate \
  bounded_disposable_qq_track_favorite_roundtrip_gate -- --ignored --nocapture
```

### WeChat Disposable Session

```bash
FURA_QQ_TRACK_FAVORITE_LIVE_GATE=1 \
FURA_QQ_TRACK_FAVORITE_QR_PATH=/tmp/fura-wechat-fav-gate.png \
FURA_QQ_TRACK_FAVORITE_PROFILE=c0 \
cargo test -p qqmusic-client --test live_wechat_refresh_gate \
  bounded_disposable_wechat_track_favorite_roundtrip_gate -- --ignored --nocapture
```

If `c0` returns `80105` with unchanged readback, change **one** axis at a time
by explicitly re-running with `FURA_QQ_TRACK_FAVORITE_PROFILE=c1`, then `c2`,
`c3`, or `c4` until a profile achieves `LIVE_ADD=PASS`, `LIVE_ADD_READBACK=PASS`,
`LIVE_REMOVE=PASS`, `LIVE_REMOVE_READBACK=PASS`, `INITIAL_STATE_RESTORED=PASS`,
and then freeze that proven profile in `QqTrackLikeWriteProfile::PRODUCTION_ACTIVE`.
