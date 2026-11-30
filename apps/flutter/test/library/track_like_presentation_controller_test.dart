import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutterustmusic/library/library_gateway.dart';
import 'package:flutterustmusic/library/library_mutation_coordinator.dart';
import 'package:flutterustmusic/library/playlist_detail_gateway.dart';
import 'package:flutterustmusic/library/track_like_gateway.dart';
import 'package:flutterustmusic/library/track_like_presentation_controller.dart';
import 'package:flutterustmusic/provider_diagnostics.dart';

void main() {
  const likedPlaylist = UserPlaylistSummary(
    providerId: 'qq-music',
    opaqueId: 'liked',
    title: 'Liked Songs',
    isLikedSongs: true,
    ownership: UserPlaylistOwnership.owned,
  );
  const liked = PlaylistTrackSummary(
    providerId: 'qq-music',
    opaqueId: 'liked-track',
    title: 'Liked',
    artistNames: ['Artist'],
  );
  const other = PlaylistTrackSummary(
    providerId: 'qq-music',
    opaqueId: 'other-track',
    title: 'Other',
    artistNames: ['Artist'],
  );

  test(
    '1032 identities preload once and route resolves reuse snapshot',
    () async {
      final results = <PlaylistTrackPageResult>[];
      for (var offset = 0; offset < 1032; offset += 100) {
        final next = (offset + 100).clamp(0, 1032);
        results.add(
          PlaylistTrackPageResult(
            offset: offset,
            nextOffset: next,
            total: 1032,
            hasMore: next < 1032,
            membershipTrackOpaqueIds: [
              for (var index = offset; index < next; index++) 'track-$index',
            ],
          ),
        );
      }
      final gateway = _FakePlaylistGateway.fromResults(results);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

      await controller.preload();

      const member = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track-1031',
        title: 'Member',
        artistNames: ['Artist'],
      );
      expect(controller.stateFor(member), AuthoritativeTrackLikeState.liked);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
      expect(gateway.requests, [
        for (var offset = 0; offset < 1032; offset += 100) (offset, 100),
      ]);

      const routeSequence = [
        'home',
        'search',
        'album',
        'playlist',
        'recent',
        'now-playing-expanded',
        'home',
      ];
      for (var repetition = 0; repetition < 3; repetition++) {
        for (final _ in routeSequence) {
          expect(
            await controller.resolve(member),
            AuthoritativeTrackLikeState.liked,
          );
          expect(
            await controller.resolve(other),
            AuthoritativeTrackLikeState.notLiked,
          );
        }
      }
      expect(gateway.requests.length, 11);
      controller.dispose();
    },
  );

  test(
    'twelve-page snapshot cost is explicit and listener fan-out is bounded',
    () async {
      const total = 1151;
      final results = <PlaylistTrackPageResult>[];
      for (var offset = 0; offset < total; offset += 100) {
        final next = (offset + 100).clamp(0, total);
        results.add(
          PlaylistTrackPageResult(
            offset: offset,
            nextOffset: next,
            total: total,
            hasMore: next < total,
            membershipTrackOpaqueIds: [
              for (var index = offset; index < next; index++) 'track-$index',
            ],
          ),
        );
      }
      final gateway = _FakePlaylistGateway.fromResults(results);
      final controller = _controller(gateway);
      var notifications = 0;
      controller.addListener(() => notifications += 1);

      controller.bindLikedPlaylist(likedPlaylist);
      await controller.preload();

      expect(gateway.requests.length, 12);
      expect(notifications, 15);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
      controller.dispose();
    },
  );

  test(
    'presentation omission does not poison provider identity membership',
    () async {
      final gateway = _FakePlaylistGateway.fromResults([
        const PlaylistTrackPageResult(
          nextOffset: 1,
          total: 1,
          omittedTrackCount: 1,
          membershipTrackOpaqueIds: ['liked-track'],
        ),
      ]);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

      await controller.preload();

      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
      controller.dispose();
    },
  );

  test(
    'complete account membership snapshot does not scan presentation pages',
    () async {
      final membership = [
        for (var index = 0; index < 1032; index++) 'track-$index',
      ];
      final gateway = _FakePlaylistGateway.fromResults([
        PlaylistTrackPageResult(
          nextOffset: 100,
          total: 1032,
          hasMore: true,
          membershipTrackOpaqueIds: membership,
        ),
      ]);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

      await controller.preload();

      expect(
        controller.stateFor(
          const PlaylistTrackSummary(
            providerId: 'qq-music',
            opaqueId: 'track-1031',
            title: 'Member',
            artistNames: ['Artist'],
          ),
        ),
        AuthoritativeTrackLikeState.liked,
      );
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
      expect(gateway.requests, [(0, 100)]);
      controller.dispose();
    },
  );

  test('identity-incomplete collection never fabricates a negative', () async {
    final gateway = _FakePlaylistGateway.fromResults([
      const PlaylistTrackPageResult(
        nextOffset: 1,
        total: 1,
        membershipIsExact: false,
        omittedTrackCount: 1,
      ),
    ]);
    final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

    await controller.preload();

    expect(controller.stateFor(other), AuthoritativeTrackLikeState.unknown);
    controller.dispose();
  });

  test('retry after a terminal inexact snapshot performs a real offset-zero rescan', () async {
    final refresh = Completer<PlaylistTrackPageResult>();
    final gateway = _FakePlaylistGateway([
      const _ImmediateOperation(
        PlaylistTrackPageResult(
          nextOffset: 1,
          total: 1,
          membershipIsExact: false,
          omittedTrackCount: 1,
        ),
      ),
      _PendingOperation(refresh),
    ]);
    final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);
    await controller.preload();

    expect(controller.stateFor(other), AuthoritativeTrackLikeState.unknown);

    final resolution = controller.resolve(other);
    await Future<void>.delayed(Duration.zero);

    expect(gateway.requests, [(0, 100), (0, 100)]);
    expect(gateway.membershipRefreshRequests, [likedPlaylist]);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.loading);

    refresh.complete(const PlaylistTrackPageResult(nextOffset: 0));

    expect(await resolution, AuthoritativeTrackLikeState.notLiked);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
    controller.dispose();
  });

  test('page UI and membership preload join the same page future', () async {
    final pending = Completer<PlaylistTrackPageResult>();
    final source = _PendingOperation(pending);
    final gateway = _FakePlaylistGateway([source]);
    final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

    final pageOperation = controller.sessionGateway.beginLoad(
      playlist: likedPlaylist,
      offset: 0,
      size: 100,
    );
    final pageResult = pageOperation.run();
    expect(gateway.requests, [(0, 100)]);

    pending.complete(
      const PlaylistTrackPageResult(
        nextOffset: 1,
        total: 1,
        membershipTrackOpaqueIds: ['liked-track'],
        tracks: [liked],
      ),
    );
    await pageResult;
    await controller.preload();

    expect(gateway.requests, [(0, 100)]);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
    controller.dispose();
  });

  test(
    'positive state is available before the remaining scan completes',
    () async {
      final tail = Completer<PlaylistTrackPageResult>();
      final gateway = _FakePlaylistGateway([
        const _ImmediateOperation(
          PlaylistTrackPageResult(
            nextOffset: 1,
            total: 2,
            hasMore: true,
            membershipTrackOpaqueIds: ['liked-track'],
          ),
        ),
        _PendingOperation(tail),
      ]);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

      await Future<void>.delayed(Duration.zero);

      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
      expect(gateway.requests, [(0, 100), (1, 100)]);
      tail.complete(
        const PlaylistTrackPageResult(offset: 1, nextOffset: 2, total: 2),
      );
      await controller.preload();
      controller.dispose();
    },
  );

  test(
    'paused scan resumes from retained continuation, never offset zero',
    () async {
      final gateway = _FakePlaylistGateway.fromResults([
        const PlaylistTrackPageResult(
          nextOffset: 100,
          total: 200,
          hasMore: true,
          membershipTrackOpaqueIds: ['liked-track'],
        ),
        const PlaylistTrackPageResult(failure: UserLibraryFailure.network),
        const PlaylistTrackPageResult(offset: 100, nextOffset: 200, total: 200),
      ]);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

      await controller.preload();
      await controller.preload();

      expect(gateway.requests, [(0, 100), (100, 100), (100, 100)]);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.notLiked);
      controller.dispose();
    },
  );

  test('rebinding playlist cancels an old account-generation scan', () async {
    final pending = Completer<PlaylistTrackPageResult>();
    final operation = _PendingOperation(pending);
    final gateway = _FakePlaylistGateway([operation]);
    final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);
    final resolution = controller.resolve(other);

    controller.bindLikedPlaylist(null);
    pending.complete(const PlaylistTrackPageResult(nextOffset: 0));

    expect(await resolution, AuthoritativeTrackLikeState.unavailable);
    expect(operation.cancelled, isTrue);
    controller.dispose();
  });

  test(
    'account generation replacement and logout discard the old snapshot',
    () async {
      const replacementPlaylist = UserPlaylistSummary(
        providerId: 'qq-music',
        opaqueId: 'liked-replacement-account',
        title: 'Liked Songs',
        isLikedSongs: true,
        ownership: UserPlaylistOwnership.owned,
      );
      final gateway = _FakePlaylistGateway.fromResults([
        const PlaylistTrackPageResult(
          nextOffset: 1,
          total: 1,
          membershipTrackOpaqueIds: ['liked-track'],
        ),
        const PlaylistTrackPageResult(nextOffset: 0),
      ]);
      final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);
      await controller.preload();
      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);

      controller.bindLikedPlaylist(replacementPlaylist);
      await controller.preload();
      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.notLiked);
      expect(gateway.requests, [(0, 100), (0, 100)]);

      controller.bindLikedPlaylist(null);
      expect(
        controller.stateFor(liked),
        AuthoritativeTrackLikeState.unavailable,
      );
      controller.dispose();
    },
  );

  test('credential rejection invalidates the Track account session', () async {
    final gateway = _FakePlaylistGateway.fromResults([
      const PlaylistTrackPageResult(
        failure: UserLibraryFailure.credentialRejected,
      ),
    ]);
    final controller = _controller(gateway)..bindLikedPlaylist(likedPlaylist);

    await controller.preload();

    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.unavailable);
    controller.dispose();
  });

  test(
    'confirmed mutation applies a local delta without full invalidation',
    () async {
      final gateway = _FakePlaylistGateway.fromResults([
        const PlaylistTrackPageResult(nextOffset: 0),
      ]);
      final mutationGateway = _TrackMutationGateway(
        const TrackLikeMutationResult(confirmedState: TrackLikeState.liked),
      );
      final controller = _controller(gateway, trackLikeGateway: mutationGateway)
        ..bindLikedPlaylist(likedPlaylist);
      await controller.preload();

      var additionalRefreshes = 0;
      final outcome = await controller.setLiked(
        track: other,
        liked: true,
        refreshAdditionalState: () async {
          additionalRefreshes += 1;
        },
      );
      await Future<void>.delayed(Duration.zero);

      expect(outcome.status, LibraryMutationStatus.confirmed);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
      expect(gateway.requests, [(0, 100)]);
      expect(gateway.membershipRefreshRequests, isEmpty);
      expect(mutationGateway.runCount, 1);
      expect(additionalRefreshes, 1);
      controller.dispose();
    },
  );

  test(
    'outcome unknown targets one identity and keeps unrelated state',
    () async {
      final refresh = Completer<PlaylistTrackPageResult>();
      final gateway = _FakePlaylistGateway([
        const _ImmediateOperation(
          PlaylistTrackPageResult(
            nextOffset: 1,
            total: 1,
            membershipTrackOpaqueIds: ['liked-track'],
          ),
        ),
        _PendingOperation(refresh),
      ]);
      final controller = _controller(
        gateway,
        trackLikeGateway: _TrackMutationGateway(
          const TrackLikeMutationResult(
            failure: TrackLikeMutationFailure.networkOutcomeUnknown,
          ),
        ),
      )..bindLikedPlaylist(likedPlaylist);
      await controller.preload();

      final outcome = await controller.setLiked(track: other, liked: true);

      expect(outcome.status, LibraryMutationStatus.outcomeUnknown);
      expect(controller.stateFor(other), AuthoritativeTrackLikeState.unknown);
      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
      expect(gateway.membershipRefreshRequests, [likedPlaylist]);
      controller.dispose();
    },
  );

  test('confirmed unlike applies an immediate negative delta', () async {
    final refresh = Completer<PlaylistTrackPageResult>();
    final gateway = _FakePlaylistGateway([
      const _ImmediateOperation(
        PlaylistTrackPageResult(
          nextOffset: 1,
          total: 1,
          membershipTrackOpaqueIds: ['liked-track'],
        ),
      ),
      _PendingOperation(refresh),
    ]);
    final controller = _controller(
      gateway,
      trackLikeGateway: _TrackMutationGateway(
        const TrackLikeMutationResult(confirmedState: TrackLikeState.notLiked),
      ),
    )..bindLikedPlaylist(likedPlaylist);
    await controller.preload();

    final outcome = await controller.setLiked(track: liked, liked: false);

    expect(outcome.status, LibraryMutationStatus.confirmed);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.notLiked);
    expect(gateway.requests, [(0, 100)]);
    controller.dispose();
  });

  test(
    'definitive failure preserves authoritative state and does not refresh',
    () async {
      final gateway = _FakePlaylistGateway.fromResults([
        const PlaylistTrackPageResult(
          nextOffset: 1,
          total: 1,
          membershipTrackOpaqueIds: ['liked-track'],
        ),
      ]);
      final controller = _controller(
        gateway,
        trackLikeGateway: _TrackMutationGateway(
          const TrackLikeMutationResult(
            failure: TrackLikeMutationFailure.invalidRequest,
          ),
        ),
      )..bindLikedPlaylist(likedPlaylist);
      await controller.preload();

      final outcome = await controller.setLiked(track: liked, liked: false);

      expect(outcome.status, LibraryMutationStatus.definitiveFailure);
      expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
      expect(gateway.requests, [(0, 100)]);
      controller.dispose();
    },
  );

  test('direct status resolves Heart immediately with zero Liked Songs preload or bound playlist', () async {
    final playlistGateway = _FakePlaylistGateway(const []);
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
      TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    ]);
    final controller = _controller(
      playlistGateway,
      directStatusGateway: directGateway,
    );

    // Available even before UserLibraryController loads or binds Liked Songs.
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.unknown);
    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.notLiked,
    );
    expect(await controller.resolve(liked), AuthoritativeTrackLikeState.liked);
    expect(playlistGateway.requests, isEmpty);
    expect(directGateway.requests, [
      ('qq-music', 'other-track', false),
      ('qq-music', 'liked-track', false),
    ]);
    controller.dispose();
  });

  test('direct status single-flight deduplicates concurrent calls and TTL cache absorbs rebuilds', () async {
    var now = DateTime.utc(2026, 11, 29, 12);
    final first = Completer<TrackLikeStatusResult>();
    final directGateway = _FakeDirectStatusGateway([
      _PendingDirectStatusOperation(first),
      const _ImmediateDirectStatusOperation(
        TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
      ),
    ]);
    final controller = _controller(
      _FakePlaylistGateway(const []),
      directStatusGateway: directGateway,
      clock: () => now,
    );

    final r1 = controller.resolve(other);
    final r2 = controller.resolve(other);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.loading);
    expect(directGateway.requests.length, 1);

    first.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    );
    expect(await r1, AuthoritativeTrackLikeState.notLiked);
    expect(await r2, AuthoritativeTrackLikeState.notLiked);
    expect(directGateway.requests.length, 1);

    // Rebuilds within TTL hit cache with zero extra requests.
    now = now.add(const Duration(seconds: 90));
    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.notLiked,
    );
    expect(directGateway.requests.length, 1);

    // After TTL expiry, next resolve refetches.
    now = now.add(const Duration(seconds: 31));
    expect(await controller.resolve(other), AuthoritativeTrackLikeState.liked);
    expect(directGateway.requests.length, 2);
    controller.dispose();
  });

  test('direct status never fabricates notLiked on unknown, rateLimited, or network error', () async {
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      TrackLikeStatusResult(status: TrackLikeDirectStatus.unknown),
      TrackLikeStatusResult(failure: TrackLikeStatusFailure.rateLimited),
      TrackLikeStatusResult(failure: TrackLikeStatusFailure.network),
      TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    ]);
    final controller = _controller(
      _FakePlaylistGateway(const []),
      directStatusGateway: directGateway,
    );

    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(await controller.resolve(other), AuthoritativeTrackLikeState.liked);
    expect(directGateway.requests.length, 4);
    controller.dispose();
  });

  test('direct status conflict with complete exact snapshot blocks as unknown without last-write-wins', () async {
    final playlistGateway = _FakePlaylistGateway.fromResults([
      const PlaylistTrackPageResult(
        nextOffset: 1,
        total: 1,
        membershipTrackOpaqueIds: ['liked-track'],
      ),
    ]);
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      // Contradicts complete exact snapshot (which has liked-track present).
      TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
      // Still contradicts when explicitly retried.
      TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    ]);
    final controller = _controller(
      playlistGateway,
      directStatusGateway: directGateway,
    )..bindLikedPlaylist(likedPlaylist);
    await controller.preload();
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);

    // Force direct read via retryResolve -> server says notLiked while snapshot says liked -> conflict -> unknown!
    expect(
      await controller.retryResolve(liked),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.unknown);
    controller.dispose();
  });

  test('initial bindLikedPlaylist preserves direct cache and confirmed overrides while background preload stays non-blocking', () async {
    final slowPage = Completer<PlaylistTrackPageResult>();
    final playlistGateway = _FakePlaylistGateway([_PendingOperation(slowPage)]);
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    ]);
    final mutationGateway = _TrackMutationGateway(
      const TrackLikeMutationResult(confirmedState: TrackLikeState.liked),
    );
    final controller = _controller(
      playlistGateway,
      trackLikeGateway: mutationGateway,
      directStatusGateway: directGateway,
    );

    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.notLiked,
    );
    await controller.setLiked(track: other, liked: true);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);

    // Binding Liked Songs playlist later for same account preserves override and never shows loading on Heart.
    controller.bindLikedPlaylist(likedPlaylist);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.unknown);

    // Even if slow snapshot resolves without `other` (stale), confirmed override stays authoritative!
    slowPage.complete(
      const PlaylistTrackPageResult(
        nextOffset: 1,
        total: 1,
        membershipTrackOpaqueIds: ['liked-track'],
      ),
    );
    await controller.preload();
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
    controller.dispose();
  });

  test('invalidateSession and account replacement cancel in-flight direct lookups and clear cache', () async {
    final pending = Completer<TrackLikeStatusResult>();
    final op = _PendingDirectStatusOperation(pending);
    final directGateway = _FakeDirectStatusGateway([
      op,
      const _ImmediateDirectStatusOperation(
        TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
      ),
    ]);
    final controller = _controller(
      _FakePlaylistGateway(const []),
      directStatusGateway: directGateway,
    );

    final lookup = controller.resolve(other);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.loading);

    controller.invalidateSession();
    expect(op.cancelled, isTrue);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.unavailable);

    pending.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    );
    expect(await lookup, AuthoritativeTrackLikeState.unavailable);
    controller.dispose();
  });

  test('unknown mutation outcome with direct status enters confirming and resolves via targeted readback without full scan', () async {
    final readback = Completer<TrackLikeStatusResult>();
    final playlistGateway = _FakePlaylistGateway(const []);
    final directGateway = _FakeDirectStatusGateway([
      const _ImmediateDirectStatusOperation(
        TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
      ),
      _PendingDirectStatusOperation(readback),
    ]);
    final controller = _controller(
      playlistGateway,
      trackLikeGateway: _TrackMutationGateway(
        const TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.networkOutcomeUnknown,
        ),
      ),
      directStatusGateway: directGateway,
    );

    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.notLiked,
    );
    final outcome = await controller.setLiked(track: other, liked: true);
    expect(outcome.status, LibraryMutationStatus.outcomeUnknown);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.confirming);
    expect(playlistGateway.requests, isEmpty);
    expect(directGateway.requests, [
      ('qq-music', 'other-track', false),
      ('qq-music', 'other-track', true),
    ]);

    readback.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    );
    await Future<void>.delayed(Duration.zero);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
    expect(playlistGateway.requests, isEmpty);
    controller.dispose();
  });

  test('retryResolve retries only the target track directly without scanning Liked Songs', () async {
    final playlistGateway = _FakePlaylistGateway(const []);
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      TrackLikeStatusResult(failure: TrackLikeStatusFailure.network),
      TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    ]);
    final controller = _controller(
      playlistGateway,
      directStatusGateway: directGateway,
    );

    expect(
      await controller.resolve(other),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(
      await controller.retryResolve(other),
      AuthoritativeTrackLikeState.liked,
    );
    expect(playlistGateway.requests, isEmpty);
    expect(directGateway.requests, [
      ('qq-music', 'other-track', false),
      ('qq-music', 'other-track', true),
    ]);
    controller.dispose();
  });

  test('direct/snapshot conflict emits secret-free diagnostic and later authoritative refresh reconciles overrides', () async {
    final logs = <String>[];
    final previousDebugPrint = debugPrint;
    debugProviderDiagnosticsEnabledOverride = true;
    debugPrint = (String? message, {int? wrapWidth}) {
      if (message != null) logs.add(message);
    };
    addTearDown(() {
      debugProviderDiagnosticsEnabledOverride = null;
      debugPrint = previousDebugPrint;
    });

    final playlistGateway = _FakePlaylistGateway.fromResults([
      const PlaylistTrackPageResult(
        nextOffset: 1,
        total: 1,
        membershipTrackOpaqueIds: ['liked-track'],
      ),
      const PlaylistTrackPageResult(
        nextOffset: 2,
        total: 2,
        membershipTrackOpaqueIds: ['liked-track', 'other-track'],
      ),
    ]);
    final directGateway = _FakeDirectStatusGateway.fromResults(const [
      TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    ]);
    final controller = _controller(
      playlistGateway,
      trackLikeGateway: _TrackMutationGateway(
        const TrackLikeMutationResult(confirmedState: TrackLikeState.liked),
      ),
      directStatusGateway: directGateway,
    )..bindLikedPlaylist(likedPlaylist);
    await controller.preload();

    expect(
      await controller.retryResolve(liked),
      AuthoritativeTrackLikeState.unknown,
    );
    expect(
      logs.any(
        (line) =>
            line.contains('operation=trackLikeStatus') &&
            line.contains('outcome=conflict') &&
            !line.contains('liked-track'),
      ),
      isTrue,
    );

    // Confirmed mutation clears conflict on target; later refresh reconciles snapshot cleanly.
    await controller.setLiked(track: liked, liked: true);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
    await controller.setLiked(track: other, liked: true);
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
    await controller.refreshSnapshot();
    expect(controller.stateFor(other), AuthoritativeTrackLikeState.liked);
    expect(controller.stateFor(liked), AuthoritativeTrackLikeState.liked);
    controller.dispose();
  });

  test('superseded direct lookup and invalidated-session mutation cannot contaminate state', () async {
    const track = PlaylistTrackSummary(
      providerId: 'qq-music',
      opaqueId: 'track:41002:0:SupersededMid:FileMid',
      title: 'Superseded',
      artistNames: ['Artist'],
    );

    // 1. Stale pre-write lookup completing AFTER outcomeUnknown confirming lookup
    // starts must not clear confirming state or overwrite state.
    final staleLookup = Completer<TrackLikeStatusResult>();
    final confirmingLookup = Completer<TrackLikeStatusResult>();
    final staleOp = _PendingDirectStatusOperation(staleLookup);
    final confirmingOp = _PendingDirectStatusOperation(confirmingLookup);
    final unknownController = _controller(
      _FakePlaylistGateway.fromResults(const []),
      trackLikeGateway: _TrackMutationGateway(
        const TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.networkOutcomeUnknown,
        ),
      ),
      directStatusGateway: _FakeDirectStatusGateway([staleOp, confirmingOp]),
    );
    final firstResolve = unknownController.resolve(track);
    expect(
      unknownController.stateFor(track),
      AuthoritativeTrackLikeState.loading,
    );

    await unknownController.setLiked(track: track, liked: true);
    expect(staleOp.cancelled, isTrue);
    expect(
      unknownController.stateFor(track),
      AuthoritativeTrackLikeState.confirming,
    );

    // Late stale pre-write response arrives while confirming readback is in flight.
    staleLookup.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    );
    await firstResolve;
    expect(
      unknownController.stateFor(track),
      AuthoritativeTrackLikeState.confirming,
    );

    confirmingLookup.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
    );
    await pumpEventQueue();
    expect(
      unknownController.stateFor(track),
      AuthoritativeTrackLikeState.liked,
    );
    unknownController.dispose();

    // 2. Stale pre-write lookup completing AFTER confirmed mutation cannot overwrite it.
    final preConfirmLookup = Completer<TrackLikeStatusResult>();
    final preConfirmOp = _PendingDirectStatusOperation(preConfirmLookup);
    final confirmController = _controller(
      _FakePlaylistGateway.fromResults(const []),
      trackLikeGateway: _TrackMutationGateway(
        const TrackLikeMutationResult(confirmedState: TrackLikeState.liked),
      ),
      directStatusGateway: _FakeDirectStatusGateway([preConfirmOp]),
    );
    final staleBeforeConfirm = confirmController.retryResolve(track);
    await confirmController.setLiked(track: track, liked: true);
    expect(preConfirmOp.cancelled, isTrue);
    expect(
      confirmController.stateFor(track),
      AuthoritativeTrackLikeState.liked,
    );

    preConfirmLookup.complete(
      const TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
    );
    await staleBeforeConfirm;
    expect(
      confirmController.stateFor(track),
      AuthoritativeTrackLikeState.liked,
    );
    confirmController.dispose();

    // 3. Mutation completing AFTER invalidateSession() must not revive cleared state.
    final pendingMutation = Completer<TrackLikeMutationResult>();
    final invalidatedController = _controller(
      _FakePlaylistGateway.fromResults(const []),
      trackLikeGateway: _PendingTrackMutationGateway(pendingMutation),
      directStatusGateway: _FakeDirectStatusGateway.fromResults(const []),
    );
    final mutationFuture = invalidatedController.setLiked(
      track: track,
      liked: true,
    );
    invalidatedController.invalidateSession();
    pendingMutation.complete(
      const TrackLikeMutationResult(confirmedState: TrackLikeState.liked),
    );
    await mutationFuture;
    expect(
      invalidatedController.stateFor(track),
      AuthoritativeTrackLikeState.unavailable,
    );
    invalidatedController.dispose();
  });
}

TrackLikePresentationController _controller(
  PlaylistDetailGateway gateway, {
  TrackLikeGateway? trackLikeGateway,
  TrackLikeStatusGateway? directStatusGateway,
  DateTime Function()? clock,
}) {
  final mutations = LibraryMutationCoordinator(
    providerId: 'qq-music',
    trackLikeGateway: trackLikeGateway,
  );
  addTearDown(mutations.dispose);
  return TrackLikePresentationController(
    providerId: 'qq-music',
    enabled: true,
    playlistGateway: gateway,
    mutations: mutations,
    directStatusGateway: directStatusGateway,
    clock: clock,
  );
}

class _FakeDirectStatusGateway implements TrackLikeStatusGateway {
  _FakeDirectStatusGateway(this.operations);

  _FakeDirectStatusGateway.fromResults(List<TrackLikeStatusResult> results)
    : operations = results
          .map<TrackLikeStatusOperation>(_ImmediateDirectStatusOperation.new)
          .toList();

  final List<TrackLikeStatusOperation> operations;
  final List<(String, String, bool)> requests = [];
  int _index = 0;

  @override
  TrackLikeStatusOperation beginLookup({
    required String providerId,
    required String opaqueTrackId,
    bool bypassCache = false,
  }) {
    requests.add((providerId, opaqueTrackId, bypassCache));
    return operations[_index++];
  }
}

class _ImmediateDirectStatusOperation implements TrackLikeStatusOperation {
  const _ImmediateDirectStatusOperation(this.result);

  final TrackLikeStatusResult result;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeStatusResult> run() async => result;
}

class _PendingDirectStatusOperation implements TrackLikeStatusOperation {
  _PendingDirectStatusOperation(this.completer);

  final Completer<TrackLikeStatusResult> completer;
  bool cancelled = false;

  @override
  bool cancel() {
    cancelled = true;
    return true;
  }

  @override
  Future<TrackLikeStatusResult> run() => completer.future;
}

class _FakePlaylistGateway
    implements PlaylistDetailGateway, TrackMembershipRefreshGateway {
  _FakePlaylistGateway(this.operations);

  _FakePlaylistGateway.fromResults(List<PlaylistTrackPageResult> results)
    : operations = results
          .map<PlaylistTrackPageLoadOperation>(_ImmediateOperation.new)
          .toList();

  final List<PlaylistTrackPageLoadOperation> operations;
  final List<(int, int)> requests = [];
  final List<UserPlaylistSummary> membershipRefreshRequests = [];
  int _index = 0;

  @override
  void requestTrackMembershipRefresh({required UserPlaylistSummary playlist}) {
    membershipRefreshRequests.add(playlist);
  }

  @override
  PlaylistTrackPageLoadOperation beginLoad({
    required UserPlaylistSummary playlist,
    required int offset,
    required int size,
  }) {
    requests.add((offset, size));
    return operations[_index++];
  }
}

class _ImmediateOperation implements PlaylistTrackPageLoadOperation {
  const _ImmediateOperation(this.result);

  final PlaylistTrackPageResult result;

  @override
  bool cancel() => true;

  @override
  Future<PlaylistTrackPageResult> run() async => result;
}

class _PendingOperation implements PlaylistTrackPageLoadOperation {
  _PendingOperation(this.completer);

  final Completer<PlaylistTrackPageResult> completer;
  bool cancelled = false;

  @override
  bool cancel() {
    cancelled = true;
    return true;
  }

  @override
  Future<PlaylistTrackPageResult> run() => completer.future;
}

class _TrackMutationGateway implements TrackLikeGateway {
  _TrackMutationGateway(this.result);

  final TrackLikeMutationResult result;
  int runCount = 0;

  @override
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  }) => _TrackMutationOperation(this);
}

class _TrackMutationOperation implements TrackLikeMutationOperation {
  const _TrackMutationOperation(this.owner);

  final _TrackMutationGateway owner;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeMutationResult> run() async {
    owner.runCount += 1;
    return owner.result;
  }
}

class _PendingTrackMutationGateway implements TrackLikeGateway {
  const _PendingTrackMutationGateway(this.completer);

  final Completer<TrackLikeMutationResult> completer;

  @override
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  }) => _PendingTrackMutationOperation(completer);
}

class _PendingTrackMutationOperation implements TrackLikeMutationOperation {
  const _PendingTrackMutationOperation(this.completer);

  final Completer<TrackLikeMutationResult> completer;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeMutationResult> run() => completer.future;
}
