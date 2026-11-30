import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;
import 'dart:ui' show SemanticsAction, Tristate;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutterustmusic/album/album_gateway.dart';
import 'package:flutterustmusic/app.dart';
import 'package:flutterustmusic/artist/artist_gateway.dart';
import 'package:flutterustmusic/authentication/login_gateway.dart';
import 'package:flutterustmusic/catalog/music_artwork_placeholder.dart';
import 'package:flutterustmusic/comments/track_comment_gateway.dart';
import 'package:flutterustmusic/library/library_gateway.dart';
import 'package:flutterustmusic/library/library_mutation_coordinator.dart';
import 'package:flutterustmusic/library/playlist_detail_gateway.dart';
import 'package:flutterustmusic/library/track_like_gateway.dart';
import 'package:flutterustmusic/library/track_like_presentation_controller.dart';
import 'package:flutterustmusic/library/user_library_page.dart';
import 'package:flutterustmusic/l10n/app_localizations.dart';
import 'package:flutterustmusic/lyrics/lyric_gateway.dart';
import 'package:flutterustmusic/playback/foreground_audio_player.dart';
import 'package:flutterustmusic/playback/expanded_now_playing_navigation.dart';
import 'package:flutterustmusic/playback/foreground_playback_controller.dart';
import 'package:flutterustmusic/playback/collection_playback_source.dart';
import 'package:flutterustmusic/playback/media_resolution_gateway.dart';
import 'package:flutterustmusic/playback/now_playing_bar.dart';
import 'package:flutterustmusic/playback/playback_queue_panel.dart';
import 'package:flutterustmusic/playback/playback_queue_gateway.dart';
import 'package:flutterustmusic/playback/queue_playback_controller.dart';
import 'package:flutterustmusic/playback/track_playback_controller.dart';
import 'package:flutterustmusic/settings/app_settings.dart';
import 'package:flutterustmusic/settings/app_settings_store.dart';
import 'package:flutterustmusic/src/rust/api/bootstrap.dart';
import 'package:flutterustmusic/theme/material_theme.dart';

void main() {
  for (final width in [320.0, 360.0, 390.0]) {
    for (final point in [
      'cover',
      'title',
      'top-identity',
      'bottom-identity',
      'left-padding',
      'right-padding',
      'above-play',
      'below-next',
      'outside-left',
      'outside-right',
      'outside-top',
      'outside-bottom',
      'corner-outside',
      'previous',
      'play',
      'resume',
      'next',
      'queue',
      'disabled-previous',
      'disabled-play',
      'disabled-next',
      'feedback',
      'keyboard-open',
      'keyboard-previous',
      'keyboard-play',
      'keyboard-next',
      'keyboard-queue',
    ]) {
      if (point.endsWith('queue') && width < 384) continue;
      testWidgets('compact capsule regression $width $point', (tester) async {
        // Font registration persists in this test isolate. Keep it exclusive
        // to the explicit render run, as for the existing playback renders.
        if (const bool.fromEnvironment('COMPACT_CAPSULE_REVIEW') &&
            const String.fromEnvironment('HOME_REVIEW_CJK_FONT').isNotEmpty) {
          await tester.runAsync(() async {
            await (FontLoader('Roboto')..addFont(
                  File(const String.fromEnvironment('HOME_REVIEW_CJK_FONT'))
                      .readAsBytes()
                      .then(ByteData.sublistView),
                ))
                .load();
            await (FontLoader('MaterialIcons')
                  ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf')))
                .load();
          });
        }
        tester.view.physicalSize = Size(width, 844);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);
        final gateway = _AuditQueue();
        final sessions = List.generate(3, (_) => _AuditAudioSession());
        final audio = _FakeAudioEngine(sessions);
        final pending = Completer<MediaResolutionResult>();
        final media = _FakeMediaGateway([
          if (point == 'disabled-play')
            _PendingMediaOperation(pending.future)
          else
            _ImmediateMediaOperation(_success('one')),
          _ImmediateMediaOperation(_success('two')),
        ]);
        final playback = TrackPlaybackController(
          media,
          ForegroundPlaybackController(audio),
        );
        final queue = QueuePlaybackController(gateway, playback);
        addTearDown(queue.dispose);
        final tracks = List.generate(
          point.startsWith('disabled-') ? 1 : 3,
          (i) => PlaylistTrackSummary(
            providerId: 'qq-music',
            opaqueId: 'audit:$i',
            title: 'Audit $i',
            artistNames: const ['Artist'],
            durationSeconds: 180,
          ),
        );
        final load = queue.replaceAndPlay(tracks, tracks.length == 1 ? 0 : 1);
        if (point != 'disabled-play') await load;
        if (point == 'resume') await queue.activateCurrent();
        var opens = 0;
        final observer = _AuditNavObserver();
        final boundary = GlobalKey();
        await tester.pumpWidget(
          RepaintBoundary(
            key: boundary,
            child: MaterialApp(
              debugShowCheckedModeBanner: false,
              locale: const Locale('en'),
              localizationsDelegates: AppLocalizations.localizationsDelegates,
              supportedLocales: AppLocalizations.supportedLocales,
              theme: MusicMaterialTheme.light(),
              navigatorObservers: [observer],
              home: ExpandedNowPlayingNavigation(
                onOpen: () => opens++,
                child: Scaffold(
                  body: Center(
                    child: NowPlayingBar(
                      controller: queue,
                      onSignInAgain: () {},
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 500));
        final rect = tester.getRect(
          find.byKey(const ValueKey('now-playing-compact-layout')),
        );
        final identity = tester.getRect(
          find.byKey(const ValueKey('now-playing-open-expanded')),
        );
        final prev = tester.getRect(
          find.byKey(const ValueKey('now-playing-previous')),
        );
        final play = tester.getRect(
          find.byKey(const ValueKey('now-playing-primary-action')),
        );
        final next = tester.getRect(
          find.byKey(const ValueKey('now-playing-next')),
        );
        final queueButton = find.byTooltip('Show queue');
        expect(queueButton, width >= 384 ? findsOneWidget : findsNothing);
        final semanticHandle = tester.ensureSemantics();
        final primaryNode = tester.getSemantics(
          find.byKey(const ValueKey('now-playing-open-expanded')),
        );
        expect(
          primaryNode.getSemanticsData().hasAction(SemanticsAction.tap),
          isTrue,
        );
        for (final key in ['previous', 'primary-action', 'next']) {
          final button = find.byKey(ValueKey('now-playing-$key'));
          final node = tester.getSemantics(button);
          expect(node.id, isNot(primaryNode.id));
          expect(
            node.getSemanticsData().hasAction(SemanticsAction.tap),
            tester.widget<IconButton>(button).onPressed != null,
          );
        }
        semanticHandle.dispose();
        final beforePlays = sessions.fold<int>(0, (n, s) => n + s.plays);
        final before = [
          gateway.rewinds,
          gateway.advances,
          sessions.fold<int>(0, (n, s) => n + s.pauses),
          media.requests.length,
          observer.pushes,
        ];
        final Offset tap = switch (point) {
          'cover' => tester.getCenter(
            find.byKey(const ValueKey('now-playing-artwork')),
          ),
          'title' || 'feedback' => tester.getCenter(
            find.byKey(const ValueKey('now-playing-title')),
          ),
          'top-identity' => Offset(identity.center.dx, rect.top + 2),
          'bottom-identity' => Offset(identity.center.dx, rect.bottom - 2),
          'left-padding' => Offset(rect.left + 3, rect.center.dy),
          'right-padding' => Offset(rect.right - 3, rect.center.dy),
          'above-play' => Offset(play.center.dx, rect.top + 2),
          'below-next' => Offset(next.center.dx, rect.bottom - 2),
          'outside-left' => Offset(rect.left - 2, rect.center.dy),
          'outside-right' => Offset(rect.right + 2, rect.center.dy),
          'outside-top' => Offset(rect.center.dx, rect.top - 2),
          'outside-bottom' => Offset(rect.center.dx, rect.bottom + 2),
          'corner-outside' => rect.topLeft + const Offset(1, 1),
          'previous' || 'disabled-previous' => prev.center,
          'play' || 'resume' || 'disabled-play' => play.center,
          'next' || 'disabled-next' => next.center,
          'queue' => tester.getCenter(queueButton),
          _ when point.startsWith('keyboard-') => Offset.zero,
          _ => throw StateError(point),
        };
        if (point.startsWith('keyboard-')) {
          final action = switch (point) {
            'keyboard-open' => find.ancestor(
              of: find.byKey(const ValueKey('now-playing-open-expanded')),
              matching: find.byType(InkWell),
            ),
            'keyboard-queue' => find.ancestor(
              of: queueButton,
              matching: find.byType(IconButton),
            ),
            'keyboard-play' => find.byKey(
              const ValueKey('now-playing-primary-action'),
            ),
            _ => find.byKey(ValueKey('now-playing-${point.substring(9)}')),
          };
          final focusContext = tester.element(
            find.descendant(of: action, matching: find.byType(Focus)).first,
          );
          for (var i = 0; i < 8; i++) {
            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await tester.pump();
            if (FocusManager.instance.primaryFocus?.context == focusContext) {
              break;
            }
          }
          expect(
            FocusManager.instance.primaryFocus?.context,
            same(focusContext),
          );
          await tester.sendKeyEvent(LogicalKeyboardKey.space);
        } else if (point == 'feedback') {
          final gesture = await tester.startGesture(tap);
          await tester.pump();
          await tester.pump(const Duration(milliseconds: 300));
          if (const bool.fromEnvironment('COMPACT_CAPSULE_REVIEW')) {
            await tester.runAsync(() async {
              final image =
                  await (boundary.currentContext!.findRenderObject()
                          as RenderRepaintBoundary)
                      .toImage();
              final bytes = await image.toByteData(
                format: ui.ImageByteFormat.png,
              );
              await File(
                '/tmp/fura-targeted-fix-20260920/compact-feedback-$width.png',
              ).writeAsBytes(bytes!.buffer.asUint8List());
              image.dispose();
            });
          }
          await gesture.up();
        } else {
          await tester.tapAt(tap);
        }
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 450));
        final delta = [
          gateway.rewinds - before[0],
          gateway.advances - before[1],
          sessions.fold<int>(0, (n, s) => n + s.pauses) - before[2],
          media.requests.length - before[3],
          observer.pushes - before[4],
        ];
        debugPrint(
          'compact capsule regression $width $point: opens=$opens delta[prev,next,pause,resolve,queue]=$delta rect=$rect identity=$identity tap=$tap',
        );
        final playDelta =
            sessions.fold<int>(0, (n, s) => n + s.plays) - beforePlays;
        if (point == 'disabled-play') {
          pending.complete(_success('pending'));
          await load;
        }
        await tester.pumpWidget(const SizedBox.shrink());
        final navExpected =
            [
              'cover',
              'title',
              'top-identity',
              'bottom-identity',
              'left-padding',
              'right-padding',
              'above-play',
              'below-next',
              'feedback',
              'keyboard-open',
            ].contains(point)
            ? 1
            : 0;
        expect(
          opens,
          navExpected,
          reason: 'capsule non-controls should open exactly once',
        );
        final expected = switch (point) {
          'previous' || 'keyboard-previous' => [1, 0, 0, 1, 0],
          'next' || 'keyboard-next' => [0, 1, 0, 1, 0],
          'play' || 'keyboard-play' => [0, 0, 1, 0, 0],
          'queue' || 'keyboard-queue' => [0, 0, 0, 0, 1],
          _ => [0, 0, 0, 0, 0],
        };
        expect(delta, expected);
        debugPrint(
          'compact capsule regression $point audio.play delta=$playDelta',
        );
        expect(
          playDelta,
          [
                'previous',
                'next',
                'resume',
                'keyboard-previous',
                'keyboard-next',
              ].contains(point)
              ? 1
              : 0,
        );
      });
    }
  }
  testWidgets(
    'phone outer bar hides Heart and expanded Heart retries an unknown membership',
    (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      const track = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:41:0:fixtureMid:-',
        title: 'Synthetic track',
        artistNames: ['Synthetic artist'],
        durationSeconds: 180,
      );
      const likedPlaylist = UserPlaylistSummary(
        providerId: 'qq-music',
        opaqueId: 'liked',
        title: 'Liked Songs',
        isLikedSongs: true,
        ownership: UserPlaylistOwnership.owned,
      );
      final firstPage = Completer<PlaylistTrackPageResult>();
      final reconciliation = Completer<PlaylistTrackPageResult>();
      final membershipGateway = _LikeMembershipGateway([
        _LikePendingPage(firstPage),
        _LikePendingPage(reconciliation),
      ]);
      final writeGateway = _LikeMutationGateway();
      final mutations = LibraryMutationCoordinator(
        providerId: 'qq-music',
        trackLikeGateway: writeGateway,
      );
      final likes = TrackLikePresentationController(
        providerId: 'qq-music',
        enabled: true,
        playlistGateway: membershipGateway,
        mutations: mutations,
      )..bindLikedPlaylist(likedPlaylist);
      final audio = _FakeAudioEngine([_FakeAudioSession()]);
      final playback = TrackPlaybackController(
        _FakeMediaGateway([_ImmediateMediaOperation(_success('like'))]),
        ForegroundPlaybackController(audio),
      );
      final queue = QueuePlaybackController(_WidgetQueueGateway(), playback);
      addTearDown(() {
        likes.dispose();
        mutations.dispose();
        queue.dispose();
      });
      await queue.replaceAndPlay(const [track], 0);

      Widget buildNowPlaying({required bool expanded}) => TrackLikeActionScope(
        controller: likes,
        child: MaterialApp(
          locale: const Locale('en'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: MusicMaterialTheme.light(),
          home: Scaffold(
            body: expanded
                ? NowPlayingBar.expanded(
                    controller: queue,
                    onSignInAgain: () {},
                    qualityPreference: AppPlaybackQualityPreference.standard,
                    onQualityPreferenceChanged: (_) async {},
                    lyricAuxiliaryMode: LyricAuxiliaryMode.auto,
                    onLyricAuxiliaryModeChanged: (_) async => true,
                  )
                : NowPlayingBar(controller: queue, onSignInAgain: () {}),
          ),
        ),
      );

      await tester.pumpWidget(buildNowPlaying(expanded: false));
      await tester.pump();
      expect(
        find.byKey(const ValueKey('now-playing-track-like')),
        findsNothing,
      );

      await tester.pumpWidget(buildNowPlaying(expanded: true));
      await tester.pump();
      final heart = find.byKey(const ValueKey('now-playing-track-like'));
      expect(heart, findsOneWidget);
      expect(tester.widget<IconButton>(heart).onPressed, isNull);
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      expect(
        tester.getTopLeft(heart).dy,
        greaterThanOrEqualTo(tester.getBottomLeft(find.byType(Slider)).dy - 4),
      );

      firstPage.complete(
        const PlaylistTrackPageResult(failure: UserLibraryFailure.network),
      );
      await tester.pumpAndSettle();

      expect(find.byType(CircularProgressIndicator), findsNothing);
      expect(tester.widget<IconButton>(heart).onPressed, isNotNull);
      await tester.tap(heart);
      await tester.pump();
      expect(writeGateway.runCount, 0, reason: 'unknown state must not write');
      expect(membershipGateway.requestCount, 2);
      expect(find.byType(CircularProgressIndicator), findsOneWidget);

      reconciliation.complete(const PlaylistTrackPageResult(nextOffset: 0));
      await tester.pumpAndSettle();

      final lightColors = MusicMaterialTheme.light().colorScheme;
      final unlikedButton = tester.widget<IconButton>(heart);
      expect(unlikedButton.onPressed, isNotNull);
      expect(unlikedButton.isSelected, isFalse);
      expect(
        unlikedButton.style?.backgroundColor?.resolve(const <WidgetState>{}),
        Colors.transparent,
      );
      await tester.tap(heart);
      await tester.pump();
      expect(writeGateway.runCount, 1);
      expect(find.byIcon(Icons.favorite_rounded), findsOneWidget);
      final likedButton = tester.widget<IconButton>(heart);
      expect(likedButton.isSelected, isTrue);
      expect(
        likedButton.style?.backgroundColor?.resolve(const <WidgetState>{
          WidgetState.selected,
        }),
        lightColors.primary.withValues(alpha: 0.16),
      );
      expect(
        likedButton.style?.foregroundColor?.resolve(const <WidgetState>{
          WidgetState.selected,
        }),
        lightColors.primary,
      );

      final requestsBeforeRebuild = membershipGateway.requestCount;
      await tester.pumpWidget(buildNowPlaying(expanded: true));
      await tester.pump();
      expect(find.byIcon(Icons.favorite_rounded), findsOneWidget);
      expect(membershipGateway.requestCount, requestsBeforeRebuild);

      tester.view.physicalSize = const Size(1100, 800);
      await tester.pumpWidget(buildNowPlaying(expanded: false));
      await tester.pumpAndSettle();
      final outerHeartRect = tester.getRect(heart);
      final outerVolumeRect = tester.getRect(
        find.byKey(const ValueKey('now-playing-volume')),
      );
      final outerQueueRect = tester.getRect(
        find.byKey(const ValueKey('now-playing-show-queue')),
      );
      expect(outerVolumeRect.left - outerHeartRect.right, closeTo(8, 0.5));
      expect(outerQueueRect.left - outerVolumeRect.right, closeTo(8, 0.5));

      for (final width in const [600.0, 1100.0]) {
        tester.view.physicalSize = Size(width, 800);
        await tester.pumpWidget(buildNowPlaying(expanded: true));
        await tester.pumpAndSettle();
        final wideControls = find.byKey(
          const ValueKey('expanded-now-playing-wide-controls'),
        );
        expect(wideControls, findsOneWidget, reason: '$width px');
        expect(
          find.descendant(of: wideControls, matching: heart),
          findsOneWidget,
          reason: '$width px',
        );
        expect(
          tester.getTopLeft(heart).dy,
          greaterThanOrEqualTo(tester.getBottomLeft(find.byType(Slider)).dy),
          reason: '$width px',
        );
        final statusRect = tester.getRect(
          find.byKey(const ValueKey('now-playing-status')),
        );
        final shuffleRect = tester.getRect(
          find.byKey(const ValueKey('now-playing-shuffle')),
        );
        final stopRect = tester.getRect(
          find.byKey(const ValueKey('now-playing-stop')),
        );
        final lyricAuxRect = tester.getRect(
          find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
        );
        expect(
          tester.getBottomRight(heart).dx,
          lessThanOrEqualTo(statusRect.left),
          reason: '$width px',
        );
        expect(
          statusRect.right,
          lessThan(shuffleRect.left),
          reason: '$width px',
        );
        expect(
          stopRect.right,
          lessThanOrEqualTo(lyricAuxRect.left),
          reason: '$width px',
        );
      }
    },
  );

  testWidgets(
    'direct-status Heart works without bound Liked Songs playlist, retries targeted lookup, and renders confirming state',
    (tester) async {
      const track = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:41001:0:directWidgetMid:fileMid',
        title: 'Direct heart track',
        artistNames: ['Artist'],
      );
      final initialDirect = Completer<TrackLikeStatusResult>();
      final retryDirect = Completer<TrackLikeStatusResult>();
      final confirmingReadback = Completer<TrackLikeStatusResult>();
      final directGateway = _WidgetDirectStatusGateway([
        _WidgetPendingDirectStatusOp(initialDirect),
        _WidgetPendingDirectStatusOp(retryDirect),
        _WidgetPendingDirectStatusOp(confirmingReadback),
      ]);
      final playlistGateway = _LikeMembershipGateway(const []);
      final writeGateway = _WidgetConfigurableLikeMutationGateway(
        const TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.networkOutcomeUnknown,
        ),
      );
      final mutations = LibraryMutationCoordinator(
        providerId: 'qq-music',
        trackLikeGateway: writeGateway,
      );
      // Deliberately do NOT bind Liked Songs playlist (simulates UserLibrary failure / preload absent).
      final likes = TrackLikePresentationController(
        providerId: 'qq-music',
        enabled: true,
        playlistGateway: playlistGateway,
        mutations: mutations,
        directStatusGateway: directGateway,
      );
      final audio = _FakeAudioEngine([_FakeAudioSession()]);
      final playback = TrackPlaybackController(
        _FakeMediaGateway([_ImmediateMediaOperation(_success('direct-heart'))]),
        ForegroundPlaybackController(audio),
      );
      final queue = QueuePlaybackController(_WidgetQueueGateway(), playback);
      addTearDown(() {
        likes.dispose();
        mutations.dispose();
        queue.dispose();
      });
      await queue.replaceAndPlay(const [track], 0);

      await tester.pumpWidget(
        TrackLikeActionScope(
          controller: likes,
          child: MaterialApp(
            locale: const Locale('en'),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            theme: MusicMaterialTheme.light(),
            home: Scaffold(
              body: NowPlayingBar.expanded(
                controller: queue,
                onSignInAgain: () {},
                qualityPreference: AppPlaybackQualityPreference.standard,
                onQualityPreferenceChanged: (_) async {},
                lyricAuxiliaryMode: LyricAuxiliaryMode.auto,
                onLyricAuxiliaryModeChanged: (_) async => true,
              ),
            ),
          ),
        ),
      );
      await tester.pump();

      final heart = find.byKey(const ValueKey('now-playing-track-like'));
      expect(heart, findsOneWidget);
      expect(playlistGateway.requestCount, 0);
      expect(directGateway.requests, [('qq-music', track.opaqueId, false)]);
      expect(tester.widget<IconButton>(heart).onPressed, isNull);

      // First direct lookup fails transiently -> unknown -> tap triggers targeted retryResolve (bypassCache: true).
      initialDirect.complete(
        const TrackLikeStatusResult(failure: TrackLikeStatusFailure.network),
      );
      await tester.pumpAndSettle();
      expect(tester.widget<IconButton>(heart).tooltip, 'Try again');
      await tester.tap(heart);
      await tester.pump();
      expect(writeGateway.runCount, 0);
      expect(playlistGateway.requestCount, 0);
      expect(directGateway.requests.last, ('qq-music', track.opaqueId, true));

      // Retry resolves notLiked -> tap triggers write -> outcomeUnknown enters confirming state!
      retryDirect.complete(
        const TrackLikeStatusResult(status: TrackLikeDirectStatus.notLiked),
      );
      await tester.pumpAndSettle();
      expect(tester.widget<IconButton>(heart).isSelected, isFalse);

      await tester.tap(heart);
      await tester.pump();
      expect(writeGateway.runCount, 1);
      expect(
        tester.widget<IconButton>(heart).tooltip,
        'Confirming favorite status…',
      );
      expect(tester.widget<IconButton>(heart).onPressed, isNull);

      // Confirming readback resolves liked -> Heart syncs without any Liked Songs scan!
      confirmingReadback.complete(
        const TrackLikeStatusResult(status: TrackLikeDirectStatus.liked),
      );
      await tester.pumpAndSettle();
      expect(tester.widget<IconButton>(heart).isSelected, isTrue);
      expect(find.byIcon(Icons.favorite_rounded), findsOneWidget);
      expect(playlistGateway.requestCount, 0);
    },
  );

  test('playback SnackBar margins bound compact and desktop surfaces', () {
    for (final width in [320.0, 360.0, 390.0]) {
      final margin = playbackSnackBarMargin(
        viewportWidth: width,
        bottomSafeArea: 0,
        playerPresent: true,
        settingsOpen: false,
        expandedNowPlayingOpen: false,
      );
      expect(margin.left, 16);
      expect(margin.right, 16);
      expect(margin.bottom, 164);
    }
    final desktop = playbackSnackBarMargin(
      viewportWidth: 1440,
      bottomSafeArea: 0,
      playerPresent: true,
      settingsOpen: false,
      expandedNowPlayingOpen: false,
    );
    expect(desktop.left, 540);
    expect(desktop.right, 540);
    expect(desktop.bottom, 100);
  });

  testWidgets('plays a row and exposes pause, resume, and stop controls', (
    tester,
  ) async {
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first')),
    ]);
    final audio = _FakeAudioEngine([_FakeAudioSession()]);
    final queue = _WidgetQueueGateway();
    await _openDetail(tester, media: media, audio: audio, queue: queue);
    final presence = find.byKey(
      const ValueKey('now-playing-presence-transition'),
    );
    expect(presence, findsOneWidget);
    expect(tester.getSize(presence).height, 0);
    expect(
      find.byKey(const ValueKey('now-playing-open-expanded')),
      findsNothing,
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pump();
    expect(find.byKey(const ValueKey('now-playing-present')), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 120));
    final enteringHeight = tester.getSize(presence).height;
    expect(enteringHeight, greaterThan(0));
    expect(enteringHeight, lessThan(88));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('now-playing-title')), findsOneWidget);
    expect(find.byKey(const ValueKey('now-playing-artwork')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('now-playing-artwork-placeholder')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('now-playing-artwork-action')),
      findsNothing,
    );
    final trackIdentityAction = find.byKey(
      const ValueKey('now-playing-open-expanded'),
    );
    final trackIdentityRect = tester.getRect(trackIdentityAction);
    expect(
      trackIdentityRect.contains(
        tester.getCenter(find.byKey(const ValueKey('now-playing-artwork'))),
      ),
      isTrue,
    );
    expect(
      trackIdentityRect.contains(
        tester.getCenter(find.byKey(const ValueKey('now-playing-title'))),
      ),
      isTrue,
    );
    expect(
      tester.getSemantics(trackIdentityAction).label,
      'Open now playing for First track',
    );
    expect(
      find.byKey(const ValueKey('now-playing-catalog-action')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey('now-playing-open-expanded')),
      findsOneWidget,
    );
    expect(find.textContaining('Playing'), findsOneWidget);
    expect(media.requests, [('qq-music', 'first')]);
    expect(queue.replacedTracks, hasLength(2));
    expect(queue.replacedIndex, 0);
    expect(audio.requestedUris.single.queryParameters['vkey'], 'first');

    await tester.tap(find.byTooltip('Pause'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Paused'), findsOneWidget);

    await tester.tap(find.byTooltip('Resume'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Playing'), findsOneWidget);

    await tester.tap(find.byTooltip('Stop'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Stopped'), findsOneWidget);
  });

  testWidgets('first mobile playback bar honors reduced motion', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        FakeAccessibilityFeatures.allOn;
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('reduced-motion')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
    );
    final presence = find.byKey(
      const ValueKey('now-playing-presence-transition'),
    );
    expect(tester.getSize(presence).height, 0);

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pump();

    expect(tester.getSize(presence).height, 80);
    expect(
      find.byKey(const ValueKey('now-playing-compact-layout')),
      findsOneWidget,
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'desktop persistent player groups identity transport and utilities',
    (tester) async {
      tester.view.physicalSize = const Size(1200, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      await _openDetail(
        tester,
        media: _FakeMediaGateway([
          _ImmediateMediaOperation(_success('desktop-zones')),
        ]),
        audio: _FakeAudioEngine([_FakeAudioSession()]),
      );
      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();

      final identity = find.byKey(const ValueKey('now-playing-track-zone'));
      final transport = find.byKey(
        const ValueKey('now-playing-transport-zone'),
      );
      final utilities = find.byKey(const ValueKey('now-playing-utility-zone'));
      expect(
        find.byKey(const ValueKey('now-playing-desktop-layout')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: identity,
          matching: find.byKey(const ValueKey('now-playing-title')),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: transport,
          matching: find.byKey(const ValueKey('now-playing-primary-action')),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: transport,
          matching: find.byKey(const ValueKey('now-playing-progress')),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: utilities,
          matching: find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
        ),
        findsNothing,
      );
      expect(
        find.descendant(
          of: utilities,
          matching: find.byKey(const ValueKey('now-playing-volume')),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: utilities,
          matching: find.byKey(const ValueKey('now-playing-show-queue')),
        ),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);

      final desktopBar = tester.getRect(
        find.byKey(const ValueKey('now-playing-desktop-bar')),
      );
      final desktopLayout = tester.getRect(
        find.byKey(const ValueKey('now-playing-desktop-layout')),
      );
      final primaryAction = tester.getRect(
        find.byKey(const ValueKey('now-playing-primary-action')),
      );
      final progressRow = tester.getRect(
        find.byKey(const ValueKey('now-playing-desktop-progress-row')),
      );
      expect(desktopBar.height, 88);
      expect(desktopLayout.height, 72);
      expect(desktopLayout.top - desktopBar.top, closeTo(8, 1));
      expect(desktopBar.bottom - desktopLayout.bottom, closeTo(8, 1));
      expect(primaryAction.top - desktopLayout.top, closeTo(0, 1));
      expect(primaryAction.bottom, lessThanOrEqualTo(progressRow.top));
      expect(progressRow.bottom, desktopLayout.bottom);
      final transportKeys = const [
        'now-playing-shuffle',
        'now-playing-previous',
        'now-playing-primary-action',
        'now-playing-next',
        'now-playing-repeat',
        'now-playing-stop',
      ];
      final transportRects = [
        for (final key in transportKeys)
          tester.getRect(find.byKey(ValueKey(key))),
      ];
      for (var index = 1; index < transportRects.length; index += 1) {
        expect(
          transportRects[index].left - transportRects[index - 1].right,
          closeTo(8, 0.5),
        );
      }
      final qualityRect = tester.getRect(
        find.byKey(const ValueKey('now-playing-quality')),
      );
      final volumeRect = tester.getRect(
        find.byKey(const ValueKey('now-playing-volume')),
      );
      final showQueueRect = tester.getRect(
        find.byKey(const ValueKey('now-playing-show-queue')),
      );
      expect(volumeRect.left - qualityRect.right, closeTo(8, 0.5));
      expect(showQueueRect.left - volumeRect.right, closeTo(8, 0.5));
      if (const bool.fromEnvironment('NOW_PLAYING_BAR_VISUAL_REVIEW')) {
        await expectLater(
          find.byType(MusicApp),
          matchesGoldenFile(
            Uri.file('/tmp/flutterustmusic-now-playing-bar-desktop.png'),
          ),
        );
      }

      tester.view.physicalSize = const Size(800, 700);
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('now-playing-desktop-layout')),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey('now-playing-title')), findsOneWidget);
      expect(
        find.byKey(const ValueKey('now-playing-primary-action')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);

      expect(primaryAction.size, const Size(48, 48));
      expect(
        tester.getSize(find.byKey(const ValueKey('now-playing-shuffle'))),
        const Size(40, 40),
      );
      expect(
        tester.getSize(find.byKey(const ValueKey('now-playing-volume'))),
        const Size(40, 40),
      );
      tester.view.physicalSize = const Size(640, 700);
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('now-playing-desktop-layout')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    },
    variant: const TargetPlatformVariant(<TargetPlatform>{
      TargetPlatform.android,
      TargetPlatform.linux,
    }),
  );

  testWidgets('quality selector persists SQ and reloads the active source', (
    tester,
  ) async {
    await _prepareQualityNoticeVisualReview(tester);
    final settingsStorage = _MemorySettingsStorage();
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('standard')),
      _ImmediateMediaOperation(
        _qualitySuccess(
          'lossless',
          format: PlaybackAudioFormat.flac,
          quality: PlaybackAudioQuality.lossless,
        ),
      ),
      _ImmediateMediaOperation(
        _qualitySuccess(
          'high',
          format: PlaybackAudioFormat.mp3,
          quality: PlaybackAudioQuality.high,
        ),
      ),
    ]);
    final audio = _FakeAudioEngine([
      _FakeAudioSession(),
      _FakeAudioSession(),
      _FakeAudioSession(),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: audio,
      settingsStore: AppSettingsStore(storage: settingsStorage),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.text('STD'), findsOneWidget);
    final playerTopBeforeNotice = tester
        .getRect(find.byKey(const ValueKey('now-playing-desktop-bar')))
        .top;
    await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
    await tester.pumpAndSettle();
    expect(find.text('SQ · FLAC lossless'), findsOneWidget);
    await tester.tap(
      find.byKey(const ValueKey('now-playing-quality-lossless')),
    );
    if (const bool.fromEnvironment('QUALITY_NOTICE_VISUAL_REVIEW')) {
      await tester.pump();
      await tester.pump();
      await _captureQualityNoticeFrame(tester, 'light-entry-000ms');
      await tester.pump(const Duration(milliseconds: 125));
      await _captureQualityNoticeFrame(tester, 'light-entry-125ms');
      await tester.pump(const Duration(milliseconds: 125));
      await _captureQualityNoticeFrame(tester, 'light-entry-250ms');
      await tester.pumpAndSettle();
    } else {
      await tester.pumpAndSettle();
    }

    expect(find.text('SQ'), findsOneWidget);
    expect(find.text('Playing SQ quality.'), findsOneWidget);
    final notice = find.byKey(const ValueKey('playback-transient-notice'));
    final snackBarFinder = find.byKey(
      const ValueKey('playback-quality-snackbar'),
    );
    final toastSurfaceFinder = find.byKey(
      const ValueKey('playback-quality-toast-surface'),
    );
    expect(notice, findsOneWidget);
    expect(find.byType(SnackBar), findsOneWidget);
    expect(toastSurfaceFinder, findsOneWidget);
    final snackBar = tester.widget<SnackBar>(snackBarFinder);
    final toastSurface = tester.widget<Material>(toastSurfaceFinder);
    final noticeContext = tester.element(notice);
    expect(snackBar.behavior, SnackBarBehavior.floating);
    expect(snackBar.clipBehavior, Clip.none);
    expect(snackBar.backgroundColor, Colors.transparent);
    expect(snackBar.elevation, 0);
    expect(snackBar.shape, const StadiumBorder());
    expect(
      toastSurface.color,
      Theme.of(noticeContext).colorScheme.surfaceContainerHighest,
    );
    expect(toastSurface.elevation, 3);
    expect(toastSurface.shape, const StadiumBorder());
    expect(
      tester.getSize(toastSurfaceFinder).width,
      lessThan(tester.getSize(snackBarFinder).width),
    );
    expect(
      find.descendant(
        of: snackBarFinder,
        matching: find.byIcon(Icons.high_quality_rounded),
      ),
      findsNothing,
    );
    expect(tester.getSemantics(notice).flagsCollection.isLiveRegion, isTrue);
    expect(
      tester.getRect(find.byKey(const ValueKey('now-playing-desktop-bar'))).top,
      playerTopBeforeNotice,
    );
    expect(
      tester.getRect(notice).bottom,
      lessThan(
        tester
            .getRect(find.byKey(const ValueKey('now-playing-desktop-bar')))
            .top,
      ),
    );
    if (const bool.fromEnvironment('QUALITY_NOTICE_VISUAL_REVIEW')) {
      await _captureQualityNoticeFrame(tester, 'light');
    }

    await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality-high')));
    await tester.pump();
    await tester.pump();
    expect(
      find.text('Playing SQ quality.'),
      findsOneWidget,
      reason: 'replacement must use the framework exit instead of removal',
    );
    expect(find.text('Playing HQ quality.'), findsNothing);
    await tester.pumpAndSettle();
    expect(find.text('Playing HQ quality.'), findsOneWidget);
    expect(find.text('Playing SQ quality.'), findsNothing);
    expect(find.byType(SnackBar), findsOneWidget);
    expect(
      find.byKey(const ValueKey('playback-transient-notice')),
      findsOneWidget,
    );
    expect(media.requests, [
      ('qq-music', 'first'),
      ('qq-music', 'first'),
      ('qq-music', 'first'),
    ]);
    expect(audio.requestedFormats, [
      ForegroundAudioFormat.mp3,
      ForegroundAudioFormat.flac,
      ForegroundAudioFormat.mp3,
    ]);
    expect(settingsStorage.document, contains('"playbackQuality":"high"'));
    await tester.pump(const Duration(milliseconds: 1800));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('playback-transient-notice')),
      findsNothing,
    );
  });

  testWidgets('quality notice uses the dark Material surfaceContainerHighest', (
    tester,
  ) async {
    await _prepareQualityNoticeVisualReview(tester);
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('standard-dark')),
      _ImmediateMediaOperation(
        _qualitySuccess(
          'high-dark',
          format: PlaybackAudioFormat.mp3,
          quality: PlaybackAudioQuality.high,
        ),
      ),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
      settingsStore: AppSettingsStore(storage: _MemorySettingsStorage()),
      initialSettings: const AppSettings(
        theme: AppThemePreference.dark,
        playbackQuality: AppPlaybackQualityPreference.standard,
      ),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality-high')));
    await tester.pumpAndSettle();

    final notice = find.byKey(const ValueKey('playback-transient-notice'));
    final toastSurfaceFinder = find.byKey(
      const ValueKey('playback-quality-toast-surface'),
    );
    expect(notice, findsOneWidget);
    expect(toastSurfaceFinder, findsOneWidget);
    final context = tester.element(notice);
    final snackBar = tester.widget<SnackBar>(
      find.byKey(const ValueKey('playback-quality-snackbar')),
    );
    final toastSurface = tester.widget<Material>(toastSurfaceFinder);
    expect(Theme.of(context).brightness, Brightness.dark);
    expect(snackBar.clipBehavior, Clip.none);
    expect(snackBar.backgroundColor, Colors.transparent);
    expect(snackBar.elevation, 0);
    expect(snackBar.shape, const StadiumBorder());
    expect(
      toastSurface.color,
      Theme.of(context).colorScheme.surfaceContainerHighest,
    );
    expect(toastSurface.elevation, 3);
    expect(toastSurface.shape, const StadiumBorder());
    expect(tester.getSemantics(notice).flagsCollection.isLiveRegion, isTrue);
    if (const bool.fromEnvironment('QUALITY_NOTICE_VISUAL_REVIEW')) {
      await _captureQualityNoticeFrame(tester, 'dark');
    }
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'quality feedback preserves unrelated SnackBars and coalesces to latest',
    (tester) async {
      final media = _FakeMediaGateway([
        _ImmediateMediaOperation(_success('standard-notice-queue')),
        _ImmediateMediaOperation(
          _qualitySuccess(
            'lossless-notice-queue',
            format: PlaybackAudioFormat.flac,
            quality: PlaybackAudioQuality.lossless,
          ),
        ),
        _ImmediateMediaOperation(
          _qualitySuccess(
            'high-notice-queue',
            format: PlaybackAudioFormat.mp3,
            quality: PlaybackAudioQuality.high,
          ),
        ),
      ]);
      await _openDetail(
        tester,
        media: media,
        audio: _FakeAudioEngine([
          _FakeAudioSession(),
          _FakeAudioSession(),
          _FakeAudioSession(),
        ]),
        settingsStore: AppSettingsStore(storage: _MemorySettingsStorage()),
      );
      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();
      final pageContext = tester.element(find.byType(UserLibraryPage));
      final important = ScaffoldMessenger.of(pageContext).showSnackBar(
        const SnackBar(
          key: ValueKey('unrelated-important-snackbar'),
          duration: Duration(minutes: 1),
          content: Text('Important account message'),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
      await tester.pumpAndSettle();
      await tester.tap(
        find.byKey(const ValueKey('now-playing-quality-lossless')),
      );
      await tester.pumpAndSettle();
      expect(find.text('Important account message'), findsOneWidget);
      expect(find.text('Playing SQ quality.'), findsNothing);

      await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('now-playing-quality-high')));
      await tester.pumpAndSettle();
      expect(find.text('Important account message'), findsOneWidget);
      expect(find.text('Playing SQ quality.'), findsNothing);
      expect(find.text('Playing HQ quality.'), findsNothing);

      important.close();
      await tester.pumpAndSettle();
      expect(find.text('Important account message'), findsNothing);
      expect(find.text('Playing SQ quality.'), findsNothing);
      expect(find.text('Playing HQ quality.'), findsOneWidget);
      expect(find.byType(SnackBar), findsOneWidget);
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('quality change while paused preserves paused intent', (
    tester,
  ) async {
    final sessions = [_AuditAudioSession(), _AuditAudioSession()];
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('standard-paused-quality')),
        _ImmediateMediaOperation(
          _qualitySuccess(
            'high-paused-quality',
            format: PlaybackAudioFormat.mp3,
            quality: PlaybackAudioQuality.high,
          ),
        ),
      ]),
      audio: _FakeAudioEngine(sessions),
      settingsStore: AppSettingsStore(storage: _MemorySettingsStorage()),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-primary-action')));
    await tester.pumpAndSettle();
    expect(sessions.first.pauses, 1);
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('now-playing-primary-action')),
        matching: find.byIcon(Icons.play_arrow_rounded),
      ),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality-high')));
    await tester.pumpAndSettle();
    expect(sessions.last.plays, 1);
    expect(sessions.last.pauses, 1);
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('now-playing-primary-action')),
        matching: find.byIcon(Icons.play_arrow_rounded),
      ),
      findsOneWidget,
    );
    expect(find.text('Playing HQ quality.'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('quality notice keeps the SDK accessible-navigation behavior', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(
          accessibleNavigation: true,
          disableAnimations: true,
        );
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('standard-reduced-motion')),
        _ImmediateMediaOperation(
          _qualitySuccess(
            'high-reduced-motion',
            format: PlaybackAudioFormat.mp3,
            quality: PlaybackAudioQuality.high,
          ),
        ),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
      settingsStore: AppSettingsStore(storage: _MemorySettingsStorage()),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-quality-high')));
    await tester.pumpAndSettle();

    expect(find.text('Playing HQ quality.'), findsOneWidget);
    expect(
      tester
          .getSemantics(find.byKey(const ValueKey('playback-transient-notice')))
          .flagsCollection
          .isLiveRegion,
      isTrue,
    );
    await tester.pump(const Duration(milliseconds: 1800));
    await tester.pump();
    expect(
      find.byKey(const ValueKey('playback-transient-notice')),
      findsNothing,
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'lyric auxiliary selector persists pronunciation without reloading audio',
    (tester) async {
      final semantics = tester.ensureSemantics();
      final settingsStorage = _MemorySettingsStorage();
      final media = _FakeMediaGateway([
        _ImmediateMediaOperation(_success('lyric-mode')),
      ]);
      await _openDetail(
        tester,
        media: media,
        audio: _FakeAudioEngine([_FakeAudioSession()]),
        lyrics: _FakeLyricGateway(_lyricAuxiliarySuccess()),
        settingsStore: AppSettingsStore(storage: settingsStorage),
      );
      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
      await tester.pumpAndSettle();
      expect(
        tester
            .getSemantics(
              find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
            )
            .label,
        'Lyrics auxiliary: Auto',
      );

      await tester.tap(
        find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
      );
      await tester.pumpAndSettle();
      expect(
        tester
            .widget<CheckedPopupMenuItem<LyricAuxiliaryMode>>(
              find.byKey(
                const ValueKey('now-playing-lyric-auxiliary-romanization'),
              ),
            )
            .enabled,
        isTrue,
      );
      await tester.tap(
        find.byKey(const ValueKey('now-playing-lyric-auxiliary-romanization')),
      );
      await tester.pumpAndSettle();

      expect(
        settingsStorage.document,
        contains('"lyricAuxiliaryMode":"romanization"'),
      );
      expect(media.requests, [('qq-music', 'first')]);
      expect(
        tester
            .getSemantics(
              find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
            )
            .label,
        'Lyrics auxiliary: Pronunciation',
      );

      expect(find.text('fixture pronunciation'), findsOneWidget);
      expect(find.text('fixture translation'), findsNothing);
      expect(tester.takeException(), isNull);
      semantics.dispose();
    },
  );

  testWidgets(
    'unavailable auxiliary choices stay disabled without mutating preference',
    (tester) async {
      final settingsStorage = _MemorySettingsStorage();
      await _openDetail(
        tester,
        media: _FakeMediaGateway([
          _ImmediateMediaOperation(_success('no-auxiliary')),
        ]),
        audio: _FakeAudioEngine([_FakeAudioSession()]),
        settingsStore: AppSettingsStore(storage: settingsStorage),
      );
      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
      await tester.pumpAndSettle();

      await tester.tap(
        find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
      );
      await tester.pumpAndSettle();
      final translation = tester
          .widget<CheckedPopupMenuItem<LyricAuxiliaryMode>>(
            find.byKey(
              const ValueKey('now-playing-lyric-auxiliary-translation'),
            ),
          );
      final romanization = tester
          .widget<CheckedPopupMenuItem<LyricAuxiliaryMode>>(
            find.byKey(
              const ValueKey('now-playing-lyric-auxiliary-romanization'),
            ),
          );
      expect(translation.enabled, isFalse);
      expect(romanization.enabled, isFalse);
      expect(settingsStorage.document, isNull);
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'desktop identity area opens lyrics before the Artist catalog chooser',
    (tester) async {
      const captureCatalogEntry = bool.fromEnvironment(
        'NOW_PLAYING_CATALOG_VISUAL_REVIEW',
      );
      final semantics = tester.ensureSemantics();
      tester.view.physicalSize = const Size(1440, 960);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      const album = AlbumSummary(
        providerId: 'qq-music',
        opaqueId: 'album:43001:dialogAlbumMid',
        title: 'Dialog Album',
      );
      const artist = ArtistSummary(
        providerId: 'qq-music',
        opaqueId: 'artist:42001:dialogArtistMid',
        name: 'Dialog Artist',
      );

      await _openDetail(
        tester,
        media: _FakeMediaGateway([
          _ImmediateMediaOperation(_success('desktop-dialog')),
        ]),
        audio: _FakeAudioEngine([_FakeAudioSession()]),
        albumTitle: album.title,
        album: album,
        artists: const [artist],
      );
      // This fixture exposes independent Artist/Album hit targets. Activate
      // the title portion when the test intends to play the row.
      await tester.tap(find.text('First track'));
      await tester.pumpAndSettle();

      expect(
        find.byKey(const ValueKey('now-playing-catalog-action')),
        findsNothing,
      );
      await tester.tap(find.byKey(const ValueKey('now-playing-artwork')));
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('expanded-now-playing-page')),
        findsOneWidget,
      );
      if (captureCatalogEntry) {
        await expectLater(
          find.byType(MusicApp),
          matchesGoldenFile(
            Uri.file('/tmp/fura-expanded-now-playing-catalog-link.png'),
          ),
        );
      }
      await tester.tap(
        find.byKey(const ValueKey('expanded-now-playing-open-catalog')),
      );
      await tester.pumpAndSettle();

      final selection = find.byKey(
        const ValueKey('now-playing-catalog-selection'),
      );
      expect(selection, findsOneWidget);
      expect(
        find.descendant(of: selection, matching: find.text('Dialog Album')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: selection, matching: find.text('Dialog Artist')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);

      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('now-playing-catalog-selection')),
        findsNothing,
      );
      expect(tester.takeException(), isNull);
      semantics.dispose();
    },
  );

  testWidgets('now-playing status announces meaningful state changes', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([_ImmediateMediaOperation(_success('status'))]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    var status = tester.getSemantics(
      find.byKey(const ValueKey('now-playing-status')),
    );
    expect(status.label, 'Fixture artist · Playing');
    expect(status.getSemanticsData().flagsCollection.isLiveRegion, isTrue);

    await tester.tap(find.byTooltip('Pause'));
    await tester.pumpAndSettle();
    status = tester.getSemantics(
      find.byKey(const ValueKey('now-playing-status')),
    );
    expect(status.label, 'Fixture artist · Paused');
    expect(status.getSemanticsData().flagsCollection.isLiveRegion, isTrue);
    semantics.dispose();
  });

  testWidgets('loads lyrics for the exact selected provider identity', (
    tester,
  ) async {
    final lyrics = _FakeLyricGateway(
      const LyricLoadResult(failure: LyricFailure.unavailable),
    );
    await _openDetail(
      tester,
      media: _FakeMediaGateway([_ImmediateMediaOperation(_success('first'))]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      lyrics: lyrics,
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(lyrics.requests, [('qq-music', 'first')]);
    expect(find.textContaining('Playing'), findsOneWidget);
    expect(find.text('Scan with WeChat'), findsNothing);
  });

  testWidgets('retries media resolution for the same queue position', (
    tester,
  ) async {
    final queue = _WidgetQueueGateway();
    final media = _FakeMediaGateway([
      const _ImmediateMediaOperation(
        MediaResolutionResult(failure: MediaResolutionFailure.network),
      ),
      _ImmediateMediaOperation(_success('retry-success')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    expect(find.textContaining('Couldn’t reach QQ Music'), findsOneWidget);
    expect(find.byTooltip('Try again'), findsOneWidget);
    expect(queue._snapshot.currentIndex, 0);

    await tester.tap(find.byTooltip('Try again'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Playing'), findsOneWidget);
    expect(queue._snapshot.currentIndex, 0);
    expect(media.requests, [('qq-music', 'first'), ('qq-music', 'first')]);
  });

  testWidgets('shows exact progress and seeks once when a drag commits', (
    tester,
  ) async {
    final session = _FakeAudioSession();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('seekable')),
      ]),
      audio: _FakeAudioEngine([session]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    session.emitPosition(15000);
    await tester.pumpAndSettle();
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('now-playing-position')))
          .data,
      '0:15',
    );
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('now-playing-duration')))
          .data,
      '2:00',
    );

    final progress = find.byKey(const ValueKey('now-playing-progress'));
    await tester.tapAt(tester.getCenter(progress));
    await tester.pumpAndSettle();

    expect(session.seekPositions, hasLength(1));
    expect(session.seekPositions.single, closeTo(60000, 5000));
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('now-playing-position')))
          .data,
      '1:00',
    );
  });

  testWidgets('does not invent progress when track duration is unknown', (
    tester,
  ) async {
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('unknown-duration')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      durationSeconds: null,
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('now-playing-progress')), findsNothing);
  });

  testWidgets('artwork load failure keeps a local now-playing placeholder', (
    tester,
  ) async {
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('artwork-fallback')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      artworkUri: 'https://images.example.test/missing.jpg',
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('now-playing-artwork')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('now-playing-artwork-placeholder')),
      findsOneWidget,
    );
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('queue-artwork-placeholder')),
      findsNWidgets(2),
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('volume commits once and applies to replacement sessions', (
    tester,
  ) async {
    final firstSession = _FakeAudioSession();
    final secondSession = _FakeAudioSession();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('first-volume')),
        _ImmediateMediaOperation(_success('second-volume')),
      ]),
      audio: _FakeAudioEngine([firstSession, secondSession]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    expect(firstSession.volumes, [1]);

    await tester.tap(find.byTooltip('Volume'));
    await tester.pumpAndSettle();
    final popover = find.byKey(const ValueKey('volume-popover'));
    expect(popover, findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);
    expect(
      tester.getBottomLeft(popover).dy,
      lessThanOrEqualTo(
        tester.getTopLeft(find.byKey(const ValueKey('now-playing-volume'))).dy,
      ),
    );
    final slider = find.byKey(const ValueKey('volume-slider'));
    await tester.tapAt(tester.getCenter(slider));
    await tester.pumpAndSettle();

    expect(firstSession.volumes, hasLength(2));
    expect(firstSession.volumes.last, closeTo(0.5, 0.05));
    expect(
      tester.widget<Text>(find.byKey(const ValueKey('volume-percent'))).data,
      '50%',
    );

    // Narrowing the desktop window while open must keep the popover clamped inside the viewport.
    final originalSize = tester.view.physicalSize;
    final originalDpr = tester.view.devicePixelRatio;
    addTearDown(() {
      tester.view.physicalSize = originalSize;
      tester.view.devicePixelRatio = originalDpr;
    });
    tester.view.devicePixelRatio = 1.0;
    tester.view.physicalSize = const Size(1200, 800);
    await tester.pumpAndSettle();
    tester.view.physicalSize = const Size(700, 800);
    await tester.pumpAndSettle();
    expect(popover, findsOneWidget);
    expect(tester.getTopLeft(popover).dx, greaterThanOrEqualTo(12));
    expect(tester.getTopRight(popover).dx, lessThanOrEqualTo(700 - 12));

    // Crossing below the 600dp compact breakpoint must cleanly dismiss the desktop popover.
    tester.view.physicalSize = const Size(480, 800);
    await tester.pumpAndSettle();
    expect(popover, findsNothing);
    expect(tester.takeException(), isNull);

    tester.view.physicalSize = originalSize;
    tester.view.devicePixelRatio = originalDpr;
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Next'));
    await tester.pumpAndSettle();
    expect(secondSession.volumes, hasLength(1));
    expect(secondSession.volumes.single, closeTo(0.5, 0.05));
  });

  for (final failure in [
    LyricFailure.credentialRejected,
    LyricFailure.credentialRejectedStorageCleanupFailed,
  ]) {
    testWidgets('returns ${failure.name} lyrics to the existing sign-in flow', (
      tester,
    ) async {
      await _openDetail(
        tester,
        media: _FakeMediaGateway([
          _ImmediateMediaOperation(_success('must-not-start')),
        ]),
        audio: _FakeAudioEngine(const []),
        lyrics: _FakeLyricGateway(LyricLoadResult(failure: failure)),
      );

      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();

      expect(find.text('Scan with WeChat'), findsOneWidget);
      expect(find.byKey(const ValueKey('user-library-page')), findsNothing);
    });
  }

  testWidgets('keeps the authenticated shell on a lyric network failure', (
    tester,
  ) async {
    await _openDetail(
      tester,
      media: _FakeMediaGateway([_ImmediateMediaOperation(_success('first'))]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      lyrics: _FakeLyricGateway(
        const LyricLoadResult(failure: LyricFailure.network),
      ),
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('user-library-page')), findsOneWidget);
    expect(find.textContaining('Playing'), findsOneWidget);
    expect(find.text('Scan with WeChat'), findsNothing);
  });

  testWidgets('switches tracks and keeps the coordinator across local back', (
    tester,
  ) async {
    final firstResult = Completer<MediaResolutionResult>();
    final first = _PendingMediaOperation(firstResult.future);
    final media = _FakeMediaGateway([
      first,
      _ImmediateMediaOperation(_success('second')),
    ]);
    final audio = _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]);
    await _openDetail(tester, media: media, audio: audio);

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await first.started.future;
    await tester.pump();
    expect(find.textContaining('Finding a playable source'), findsOneWidget);
    expect(
      find.byKey(const ValueKey('now-playing-artwork-state')),
      findsOneWidget,
    );

    await tester.tap(find.byTooltip('Back to playlists'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const ValueKey('liked-songs-page')), findsOneWidget);
    expect(find.textContaining('Finding a playable source'), findsOneWidget);

    firstResult.complete(_success('first'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Playing'), findsOneWidget);
    expect(
      find.byKey(const ValueKey('now-playing-artwork-state')),
      findsNothing,
    );

    final playlist = find.text('Fixture playlist').last;
    await tester.ensureVisible(playlist);
    await tester.pumpAndSettle();
    await tester.tap(playlist);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-2')));
    await tester.pumpAndSettle();

    expect(find.text('Second track'), findsNWidgets(2));
    expect(media.requests.last, ('qq-music', 'second'));
    expect(audio.requestedUris.last.queryParameters['vkey'], 'second');
  });

  testWidgets(
    'returns a rejected playback session to sign-in without URI copy',
    (tester) async {
      final privateUri =
          'https://audio.example.test/private.mp3?vkey=must-not-appear';
      final media = _FakeMediaGateway([
        const _ImmediateMediaOperation(
          MediaResolutionResult(
            failure: MediaResolutionFailure.credentialRejected,
          ),
        ),
      ]);
      await _openDetail(
        tester,
        media: media,
        audio: _FakeAudioEngine(const []),
        firstOpaqueId: privateUri,
      );

      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();

      expect(
        find.textContaining('Your QQ Music session was rejected and removed.'),
        findsOneWidget,
      );
      expect(find.textContaining('must-not-appear'), findsNothing);
      await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
      await tester.pumpAndSettle();
      expect(media.requests, hasLength(1));
      expect(tester.takeException(), isNull);
      await tester.tap(find.byKey(const ValueKey('now-playing-sign-in-again')));
      await tester.pumpAndSettle();
      expect(find.text('Scan with WeChat'), findsOneWidget);
    },
  );

  testWidgets('navigates previous and next then advances on completion', (
    tester,
  ) async {
    final firstSession = _FakeAudioSession();
    final secondSession = _FakeAudioSession();
    final returnedSession = _FakeAudioSession();
    final completedSession = _FakeAudioSession();
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first')),
      _ImmediateMediaOperation(_success('second')),
      _ImmediateMediaOperation(_success('returned')),
      _ImmediateMediaOperation(_success('completed-next')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([
        firstSession,
        secondSession,
        returnedSession,
        completedSession,
      ]),
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    expect(_nowPlayingTitle(tester), 'First track');

    await tester.tap(find.byTooltip('Next'));
    await tester.pumpAndSettle();
    expect(_nowPlayingTitle(tester), 'Second track');

    await tester.tap(find.byTooltip('Previous'));
    await tester.pumpAndSettle();
    expect(_nowPlayingTitle(tester), 'First track');

    returnedSession.emitState(ForegroundAudioState.completed);
    await tester.pumpAndSettle();
    expect(_nowPlayingTitle(tester), 'Second track');
    expect(media.requests, [
      ('qq-music', 'first'),
      ('qq-music', 'second'),
      ('qq-music', 'first'),
      ('qq-music', 'second'),
    ]);
  });

  testWidgets('desktop shortcuts control playback and positional navigation', (
    tester,
  ) async {
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first')),
      _ImmediateMediaOperation(_success('second')),
      _ImmediateMediaOperation(_success('returned')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([
        _FakeAudioSession(),
        _FakeAudioSession(),
        _FakeAudioSession(),
      ]),
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    await tester.tap(find.byTooltip('Back to playlists'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('liked-songs-page')), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.textContaining('Paused'), findsOneWidget);

    await _sendControlShortcut(tester, LogicalKeyboardKey.space);
    expect(find.textContaining('Playing'), findsOneWidget);

    await _sendControlShortcut(tester, LogicalKeyboardKey.arrowRight);
    expect(_nowPlayingTitle(tester), 'Second track');

    final playlist = find.text('Fixture playlist').last;
    await tester.ensureVisible(playlist);
    await tester.pumpAndSettle();
    await tester.tap(playlist);
    await tester.pumpAndSettle();

    await tester.sendKeyEvent(LogicalKeyboardKey.mediaTrackPrevious);
    await tester.pumpAndSettle();
    expect(_nowPlayingTitle(tester), 'First track');

    await tester.sendKeyEvent(LogicalKeyboardKey.mediaStop);
    await tester.pumpAndSettle();
    expect(find.textContaining('Stopped'), findsOneWidget);
    expect(media.requests, [
      ('qq-music', 'first'),
      ('qq-music', 'second'),
      ('qq-music', 'first'),
    ]);
  });

  testWidgets('sign out stops playback before credential cleanup completes', (
    tester,
  ) async {
    final signOut = Completer<CredentialSignOutResult>();
    final session = _FakeAudioSession();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('sign-out-stop')),
      ]),
      audio: _FakeAudioEngine([session]),
      authenticationGateway: _AuthenticatedGateway(
        onSignOut: () => signOut.future,
      ),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Back to playlists'));
    await tester.pumpAndSettle();

    await tester.tap(find.byTooltip('Sign out'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('sign-out-confirm')));
    await tester.pump();

    expect(session.stopCalls, 1);
    expect(find.textContaining('Stopped'), findsOneWidget);
    expect(
      tester
          .widget<IconButton>(find.byKey(const ValueKey('sign-out')))
          .onPressed,
      isNull,
    );

    signOut.complete(CredentialSignOutResult.signedOut);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('signed-out-main-page')), findsOneWidget);
    expect(find.byKey(const ValueKey('home-heading')), findsOneWidget);
    expect(find.text('Scan with WeChat'), findsNothing);
  });

  testWidgets('track action semantics do not repeat visible metadata', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await _openDetail(
      tester,
      media: _FakeMediaGateway(const []),
      audio: _FakeAudioEngine(const []),
    );

    final trackSemantics = tester.getSemantics(
      find.byKey(const ValueKey('playlist-track-row-1')),
    );
    expect(trackSemantics.label, 'First track, Fixture artist');
    expect(
      trackSemantics.getSemanticsData().hasAction(SemanticsAction.tap),
      isTrue,
    );
    semantics.dispose();
  });

  testWidgets('desktop shortcuts remain active while queue sheet has focus', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first-modal-shortcut')),
      _ImmediateMediaOperation(_success('second-modal-shortcut')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const ValueKey('playback-queue-wide-side-sheet')),
      findsOneWidget,
    );
    expect(find.byType(Dialog), findsNothing);
    expect(FocusManager.instance.primaryFocus?.skipTraversal, isTrue);
    await _sendControlShortcut(tester, LogicalKeyboardKey.arrowRight);
    expect(_nowPlayingTitle(tester), 'Second track');
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.textContaining('Paused'), findsOneWidget);
  });

  testWidgets('desktop traversal reaches consecutive track actions', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await _openDetail(
      tester,
      media: _FakeMediaGateway(const []),
      audio: _FakeAudioEngine(const []),
    );
    final firstRow = find.byKey(const ValueKey('playlist-track-row-1'));
    final secondRow = find.byKey(const ValueKey('playlist-track-row-2'));
    final first = find
        .descendant(of: firstRow, matching: find.byType(InkWell))
        .first;
    final second = find
        .descendant(of: secondRow, matching: find.byType(InkWell))
        .first;

    for (var attempt = 0; attempt < 20; attempt += 1) {
      if (tester.widget<InkWell>(first).focusNode?.hasFocus ?? false) break;
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
    }
    expect(tester.widget<InkWell>(first).focusNode?.hasFocus, isTrue);

    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();
    expect(tester.widget<InkWell>(second).focusNode?.hasFocus, isTrue);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.f10);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();
    expect(find.text('Play from here'), findsOneWidget);
    expect(find.text('Add to queue'), findsOneWidget);
  });

  testWidgets('desktop shortcuts remain active in expanded lyrics and volume', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first-modal-tools')),
      _ImmediateMediaOperation(_success('second-modal-tools')),
      _ImmediateMediaOperation(_success('returned-modal-tools')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([
        _FakeAudioSession(),
        _FakeAudioSession(),
        _FakeAudioSession(),
      ]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.byTooltip('Show lyrics'), findsNothing);
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsOneWidget,
    );
    await _sendControlShortcut(tester, LogicalKeyboardKey.arrowRight);
    expect(
      tester
          .widget<Text>(
            find.byKey(const ValueKey('expanded-now-playing-title')),
          )
          .data,
      'Second track',
    );

    await tester.tap(find.byTooltip('Volume'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('volume-slider')), findsOneWidget);
    await _sendControlShortcut(tester, LogicalKeyboardKey.arrowLeft);
    expect(find.text('First track'), findsWidgets);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.textContaining('Paused'), findsOneWidget);
  });

  testWidgets('narrow expanded lyrics and volume retain playback shortcuts', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('narrow-modal-tools')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const ValueKey('now-playing-artwork')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsOneWidget,
    );
    await tester.tap(find.byTooltip('Pause'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Resume'), findsOneWidget);

    expect(
      find.byKey(const ValueKey('expanded-now-playing-compact-control-row')),
      findsOneWidget,
    );
    expect(find.byTooltip('Volume'), findsNothing);
    expect(find.byTooltip('Stop'), findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.byTooltip('Pause'), findsOneWidget);
  });

  testWidgets('desktop context actions preserve positional queue intent', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1000, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final queue = _WidgetQueueGateway();
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('first-context')),
      _ImmediateMediaOperation(_success('second-context')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
      queue: queue,
    );
    await tester.tap(
      find.byKey(const ValueKey('playlist-track-row-1')),
      kind: PointerDeviceKind.mouse,
    );
    await tester.pumpAndSettle();

    await tester.sendKeyEvent(LogicalKeyboardKey.contextMenu);
    await tester.pumpAndSettle();
    expect(find.text('Play from here'), findsOneWidget);
    expect(find.text('Add to queue'), findsOneWidget);
    await tester.tapAt(const Offset(8, 8));
    await tester.pumpAndSettle();

    final secondRow = find.byKey(const ValueKey('playlist-track-row-2'));
    await tester.tap(
      secondRow,
      buttons: kSecondaryButton,
      kind: PointerDeviceKind.mouse,
    );
    await tester.pumpAndSettle();
    expect(find.text('Play from here'), findsOneWidget);
    expect(find.text('Add to queue'), findsOneWidget);
    await tester.tap(find.text('Add to queue'));
    await tester.pumpAndSettle();

    expect(queue.pushedTracks, hasLength(1));
    expect(queue.pushedTracks.single.opaqueId, 'second');
    expect(queue._snapshot.tracks, hasLength(3));
    expect(queue._snapshot.currentIndex, 0);
    expect(media.requests, [('qq-music', 'first')]);
    expect(find.text('Added to queue'), findsOneWidget);

    await tester.tap(
      secondRow,
      buttons: kSecondaryButton,
      kind: PointerDeviceKind.mouse,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Play from here'));
    await tester.pumpAndSettle();

    expect(queue.replacedIndex, 1);
    expect(queue._snapshot.tracks, hasLength(2));
    expect(_nowPlayingTitle(tester), 'Second track');
    expect(media.requests.last, ('qq-music', 'second'));
  });

  testWidgets('mobile long press exposes the same bounded track actions', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final queue = _WidgetQueueGateway();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('mobile-queue')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );

    final trackSemantics = tester.getSemantics(
      find.byKey(const ValueKey('playlist-track-row-2')),
    );
    expect(
      trackSemantics.getSemanticsData().hasAction(SemanticsAction.longPress),
      isTrue,
    );
    semantics.dispose();

    await tester.longPress(find.byKey(const ValueKey('playlist-track-row-2')));
    await tester.pumpAndSettle();
    expect(find.byType(BottomSheet), findsOneWidget);
    expect(find.byType(PopupMenuItem), findsNothing);
    expect(find.text('Play from here'), findsOneWidget);
    expect(find.text('Add to queue'), findsOneWidget);

    await tester.tap(find.text('Add to queue'));
    await tester.pumpAndSettle();
    expect(queue.pushedTracks.single.opaqueId, 'second');
    expect(queue._snapshot.currentIndex, 0);
    expect(_nowPlayingTitle(tester), 'Second track');
    expect(find.text('Added to queue'), findsOneWidget);
  });

  testWidgets('empty-queue add confirms before media resolution completes', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final result = Completer<MediaResolutionResult>();
    final pending = _PendingMediaOperation(result.future);
    final queue = _WidgetQueueGateway();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([pending]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );

    await tester.longPress(find.byKey(const ValueKey('playlist-track-row-2')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add to queue'));
    await tester.pump();
    await pending.started.future;
    await tester.pump();

    expect(queue._snapshot.currentIndex, 0);
    expect(queue._snapshot.tracks.single.opaqueId, 'second');
    expect(find.text('Added to queue'), findsOneWidget);
    expect(_nowPlayingTitle(tester), 'Second track');

    result.complete(_success('empty-queue-pending'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Playing'), findsOneWidget);
  });

  testWidgets(
    'failed context queue action keeps playback and reports failure',
    (tester) async {
      tester.view.physicalSize = const Size(1000, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final queue = _WidgetQueueGateway()
        ..nextPushResult = const PlaybackQueueResult(
          failure: PlaybackQueueFailure.coreUnavailable,
        );
      final media = _FakeMediaGateway(const []);
      await _openDetail(
        tester,
        media: media,
        audio: _FakeAudioEngine(const []),
        queue: queue,
      );

      await tester.tap(
        find.byKey(const ValueKey('playlist-track-row-2')),
        buttons: kSecondaryButton,
        kind: PointerDeviceKind.mouse,
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Add to queue'));
      await tester.pumpAndSettle();

      expect(queue.pushedTracks, isEmpty);
      expect(queue._snapshot.tracks, isEmpty);
      expect(media.requests, isEmpty);
      expect(find.text('Couldn’t update the queue'), findsOneWidget);
    },
  );

  testWidgets('queue panel preserves and removes duplicate positions', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    final queue = _WidgetQueueGateway();
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('duplicate')),
      _ImmediateMediaOperation(_success('selected-duplicate')),
    ]);
    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
      firstOpaqueId: 'duplicate',
      secondOpaqueId: 'duplicate',
      secondTitle: 'First track',
      queue: queue,
    );

    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('queue-entry-0')), findsOneWidget);
    expect(find.byKey(const ValueKey('queue-entry-1')), findsOneWidget);
    expect(find.byKey(const ValueKey('queue-artwork-0')), findsOneWidget);
    expect(find.byKey(const ValueKey('queue-artwork-1')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('queue-artwork-placeholder')),
      findsNWidgets(2),
    );
    expect(
      find.byKey(const ValueKey('queue-current-indicator-0')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('queue-current-indicator-1')),
      findsNothing,
    );
    expect(find.text('2 tracks'), findsOneWidget);
    expect(
      tester.getSemantics(find.byKey(const ValueKey('queue-entry-0'))).label,
      'First track\nFixture artist',
    );
    final currentSemantics = tester
        .getSemantics(find.byKey(const ValueKey('queue-entry-0')))
        .getSemanticsData();
    final nextSemantics = tester
        .getSemantics(find.byKey(const ValueKey('queue-entry-1')))
        .getSemanticsData();
    expect(currentSemantics.flagsCollection.isSelected, Tristate.isTrue);
    expect(currentSemantics.flagsCollection.isButton, isFalse);
    expect(currentSemantics.hasAction(SemanticsAction.tap), isFalse);
    expect(nextSemantics.flagsCollection.isSelected, Tristate.isFalse);
    expect(nextSemantics.flagsCollection.isButton, isTrue);
    expect(nextSemantics.hasAction(SemanticsAction.tap), isTrue);

    queue.nextRemoveResult = const PlaybackQueueResult(
      failure: PlaybackQueueFailure.coreUnavailable,
    );
    await tester.tap(find.byKey(const ValueKey('queue-remove-0')));
    await tester.pumpAndSettle();
    expect(find.text('2 tracks'), findsOneWidget);
    final failureSemantics = tester.getSemantics(
      find.text('The music core could not update the queue.'),
    );
    expect(
      failureSemantics.label,
      'The music core could not update the queue.',
    );
    expect(
      failureSemantics.getSemanticsData().flagsCollection.isLiveRegion,
      isTrue,
    );
    await tester.tap(find.byKey(const ValueKey('queue-entry-1')));
    await tester.pumpAndSettle();
    expect(media.requests, hasLength(2));
    expect(
      find.byKey(const ValueKey('queue-current-indicator-0')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey('queue-current-indicator-1')),
      findsOneWidget,
    );
    final previousSemantics = tester
        .getSemantics(find.byKey(const ValueKey('queue-entry-0')))
        .getSemanticsData();
    final selectedSemantics = tester
        .getSemantics(find.byKey(const ValueKey('queue-entry-1')))
        .getSemanticsData();
    expect(previousSemantics.flagsCollection.isSelected, Tristate.isFalse);
    expect(previousSemantics.flagsCollection.isButton, isTrue);
    expect(previousSemantics.hasAction(SemanticsAction.tap), isTrue);
    expect(selectedSemantics.flagsCollection.isSelected, Tristate.isTrue);
    expect(selectedSemantics.flagsCollection.isButton, isFalse);
    expect(selectedSemantics.hasAction(SemanticsAction.tap), isFalse);

    await tester.tap(find.byKey(const ValueKey('queue-remove-0')));
    await tester.pumpAndSettle();
    expect(find.text('1 track'), findsOneWidget);
    expect(find.byKey(const ValueKey('queue-entry-1')), findsNothing);
    expect(media.requests, hasLength(2));

    await tester.tap(find.byKey(const ValueKey('queue-remove-0')));
    await tester.pumpAndSettle();
    expect(find.textContaining('The queue is empty'), findsOneWidget);
    expect(find.byKey(const ValueKey('now-playing-title')), findsNothing);
    expect(media.requests, hasLength(2));
    semantics.dispose();
  });

  testWidgets('queue rows adapt existing metadata without changing actions', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    tester.view.physicalSize = const Size(360, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('queue-metadata')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      durationSeconds: 125,
      albumTitle: 'Fixture album',
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsOneWidget);
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('queue-entry-0')),
        matching: find.text('1'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('queue-entry-1')),
        matching: find.text('2'),
      ),
      findsOneWidget,
    );
    expect(
      find.text('Fixture artist · Fixture album · 2:05'),
      findsNWidgets(2),
    );
    expect(find.byKey(const ValueKey('queue-duration-0')), findsNothing);
    expect(
      tester.getSemantics(find.byKey(const ValueKey('queue-entry-0'))).label,
      contains('Fixture artist · Fixture album · 2:05'),
    );
    expect(find.byKey(const ValueKey('queue-remove-0')), findsOneWidget);
    expect(tester.takeException(), isNull);

    await tester.tapAt(const Offset(8, 8));
    await tester.pumpAndSettle();
    tester.view.physicalSize = const Size(1000, 700);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const ValueKey('playback-queue-wide-side-sheet')),
      findsOneWidget,
    );
    expect(find.byType(Dialog), findsNothing);
    expect(find.text('Fixture artist · Fixture album'), findsNWidgets(2));
    expect(find.byKey(const ValueKey('queue-duration-0')), findsOneWidget);
    expect(find.byKey(const ValueKey('queue-duration-1')), findsOneWidget);
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('queue-entry-0')),
        matching: find.text('2:05'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('queue-entry-1')),
        matching: find.text('2:05'),
      ),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('queue-remove-1')), findsOneWidget);
    expect(tester.takeException(), isNull);
    semantics.dispose();
  });

  testWidgets(
    'queue viewport loads one continuation page and exposes retry then end',
    (tester) async {
      tester.view.physicalSize = const Size(800, 480);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final pages = [
        Completer<CollectionPlaybackPage>(),
        Completer<CollectionPlaybackPage>(),
      ];
      var loads = 0;
      final initial = List.generate(
        20,
        (index) => PlaylistTrackSummary(
          providerId: 'qq-music',
          opaqueId: 'queue-page-$index',
          title: 'Queue page $index',
          artistNames: const ['Queue artist'],
        ),
      );
      final queue = _WidgetQueueGateway();
      final controller = QueuePlaybackController(
        queue,
        TrackPlaybackController(
          _FakeMediaGateway([
            _ImmediateMediaOperation(_success('queue-page-0')),
          ]),
          ForegroundPlaybackController(_FakeAudioEngine([_FakeAudioSession()])),
        ),
      );
      addTearDown(controller.dispose);
      await controller.replaceAndPlayCollection(
        CollectionPlaybackSource(
          sourceId: 'playlist:queue-panel',
          providerId: 'qq-music',
          initialTracks: initial,
          nextCursor: 20,
          hasMore: true,
          loader: (cursor) {
            final page = pages[loads++];
            return CallbackCollectionPlaybackPageOperation(
              () => page.future,
              () => true,
            );
          },
        ),
        0,
      );

      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: Scaffold(
            body: PlaybackQueuePanel(controller: controller, onClose: () {}),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.drag(find.byType(ListView), const Offset(0, -1600));
      await tester.pump();
      await tester.pump();

      expect(loads, 1);
      expect(controller.collectionStage, CollectionPlaybackStage.loading);
      expect(
        find.byKey(const ValueKey('queue-continuation-footer')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);

      pages[0].complete(
        const CollectionPlaybackPage(
          requestCursor: 20,
          nextCursor: 20,
          hasMore: false,
          failure: CollectionPlaybackFailure.network,
        ),
      );
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('queue-continuation-retry')),
        findsOneWidget,
      );

      await tester.ensureVisible(
        find.byKey(const ValueKey('queue-continuation-retry')),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('queue-continuation-retry')));
      await tester.pump();
      expect(loads, 2);
      pages[1].complete(
        const CollectionPlaybackPage(
          requestCursor: 20,
          nextCursor: 21,
          hasMore: false,
          tracks: [
            PlaylistTrackSummary(
              providerId: 'qq-music',
              opaqueId: 'queue-page-20',
              title: 'Queue page 20',
              artistNames: ['Queue artist'],
            ),
          ],
        ),
      );
      await tester.pumpAndSettle();

      expect(queue.extensionCalls, 1);
      expect(controller.tracks, hasLength(21));
      expect(controller.collectionStage, CollectionPlaybackStage.exhausted);
      expect(find.text('End of this collection'), findsOneWidget);
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'opening queue scrolls deep active track into view without disarming continuation demand',
    (tester) async {
      tester.view.physicalSize = const Size(1200, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

      final nextPage = Completer<CollectionPlaybackPage>();
      var loads = 0;
      final initialTracks = List.generate(
        30,
        (index) => PlaylistTrackSummary(
          providerId: 'qq-music',
          opaqueId: 'deep-queue-$index',
          title: 'Deep queue track $index',
          artistNames: const ['Queue artist'],
          durationSeconds: 200,
        ),
      );
      final queue = _WidgetQueueGateway();
      final controller = QueuePlaybackController(
        queue,
        TrackPlaybackController(
          _FakeMediaGateway([
            _ImmediateMediaOperation(_success('deep-queue-18')),
            _ImmediateMediaOperation(_success('deep-queue-29')),
          ]),
          ForegroundPlaybackController(
            _FakeAudioEngine([_FakeAudioSession(), _FakeAudioSession()]),
          ),
        ),
      );
      addTearDown(controller.dispose);

      // Index 18 of 30 keeps remaining (11) above lookahead (3), so opening the
      // side sheet must position to index 18 without triggering an unsolicited
      // continuation load before the user scrolls downward.
      await controller.replaceAndPlayCollection(
        CollectionPlaybackSource(
          sourceId: 'playlist:deep-queue',
          providerId: 'qq-music',
          initialTracks: initialTracks,
          nextCursor: 30,
          hasMore: true,
          loader: (_) {
            loads += 1;
            return CallbackCollectionPlaybackPageOperation(
              () => nextPage.future,
              () => true,
            );
          },
        ),
        18,
      );
      expect(loads, 0);

      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: MusicMaterialTheme.light(),
          home: Scaffold(
            bottomNavigationBar: NowPlayingBar(
              controller: controller,
              onSignInAgain: () {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const ValueKey('now-playing-show-queue')));
      await tester.pumpAndSettle();

      expect(
        find.byKey(const ValueKey('playback-queue-wide-side-sheet')),
        findsOneWidget,
      );
      expect(loads, 0);
      expect(find.byKey(const ValueKey('queue-entry-0')), findsNothing);
      final activeTile = find.byKey(const ValueKey('queue-entry-18'));
      expect(activeTile, findsOneWidget);
      expect(
        find.byKey(const ValueKey('queue-current-indicator-18')),
        findsOneWidget,
      );
      final listRect = tester.getRect(find.byType(ListView));
      final activeRect = tester.getRect(activeTile);
      expect(activeRect.top, greaterThanOrEqualTo(listRect.top));
      expect(activeRect.bottom, lessThanOrEqualTo(listRect.bottom));

      // Scrolling downward from the positioned offset still triggers bounded
      // continuation demand normally.
      await tester.drag(find.byType(ListView), const Offset(0, -600));
      await tester.pump();
      await tester.pump();
      expect(loads, 1);
      expect(
        find.byKey(const ValueKey('queue-continuation-footer')),
        findsOneWidget,
      );

      nextPage.complete(
        const CollectionPlaybackPage(
          requestCursor: 30,
          nextCursor: 31,
          hasMore: false,
          tracks: [
            PlaylistTrackSummary(
              providerId: 'qq-music',
              opaqueId: 'deep-queue-30',
              title: 'Deep queue track 30',
              artistNames: ['Queue artist'],
              durationSeconds: 200,
            ),
          ],
        ),
      );
      await tester.pumpAndSettle();
      expect(controller.tracks, hasLength(31));

      await tester.tap(find.byTooltip('Close queue'));
      await tester.pumpAndSettle();

      // Reopening at the tail track under enlarged accessibility text scaling
      // on a compact viewport also brings the active row into view.
      await controller.select(29);
      tester.view.physicalSize = const Size(390, 844);
      tester.platformDispatcher.textScaleFactorTestValue = 1.8;
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const ValueKey('now-playing-show-queue')));
      await tester.pumpAndSettle();

      expect(find.byType(BottomSheet), findsOneWidget);
      final tailTile = find.byKey(const ValueKey('queue-entry-29'));
      expect(tailTile, findsOneWidget);
      expect(
        find.byKey(const ValueKey('queue-current-indicator-29')),
        findsOneWidget,
      );
      final sheetListRect = tester.getRect(find.byType(ListView));
      final tailRect = tester.getRect(tailTile);
      expect(tailRect.top, greaterThanOrEqualTo(sheetListRect.top));
      expect(tailRect.bottom, lessThanOrEqualTo(sheetListRect.bottom));
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'desktop playback bar avoids overflow on narrow 640px auth failure and horizontal safe-area insets',
    (tester) async {
      tester.view.physicalSize = const Size(640, 700);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

      final queue = _WidgetQueueGateway();
      final controller = QueuePlaybackController(
        queue,
        TrackPlaybackController(
          _FakeMediaGateway([
            const _ImmediateMediaOperation(
              MediaResolutionResult(
                failure: MediaResolutionFailure.authenticationRequired,
              ),
            ),
          ]),
          ForegroundPlaybackController(_FakeAudioEngine([])),
        ),
      );
      addTearDown(controller.dispose);

      const track = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:41:0:fixtureMid:-',
        title: 'Narrow Desktop Auth Track',
        artistNames: ['Desktop Artist'],
        durationSeconds: 215,
      );
      await controller.replaceAndPlay(const [track], 0);

      final page = Completer<PlaylistTrackPageResult>()
        ..complete(const PlaylistTrackPageResult());
      final mutations = LibraryMutationCoordinator(
        providerId: 'qq-music',
        trackLikeGateway: _LikeMutationGateway(),
      );
      addTearDown(mutations.dispose);
      final likes =
          TrackLikePresentationController(
            providerId: 'qq-music',
            enabled: true,
            playlistGateway: _LikeMembershipGateway([_LikePendingPage(page)]),
            mutations: mutations,
          )..bindLikedPlaylist(
            const UserPlaylistSummary(
              providerId: 'qq-music',
              opaqueId: 'liked',
              title: 'Liked Songs',
              isLikedSongs: true,
              ownership: UserPlaylistOwnership.owned,
            ),
          );
      addTearDown(likes.dispose);

      tester.platformDispatcher.textScaleFactorTestValue = 1.4;
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: MusicMaterialTheme.light(),
          home: MediaQuery(
            data: const MediaQueryData(
              size: Size(640, 700),
              padding: EdgeInsets.symmetric(horizontal: 16),
              textScaler: TextScaler.linear(1.4),
            ),
            child: TrackLikeActionScope(
              controller: likes,
              child: Scaffold(
                bottomNavigationBar: NowPlayingBar(
                  controller: controller,
                  onSignInAgain: () {},
                  qualityPreference: AppPlaybackQualityPreference.lossless,
                  onQualityPreferenceChanged: (_) async {},
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey('now-playing-desktop-layout')),
        findsOneWidget,
      );
      expect(
        find.byKey(const ValueKey('now-playing-sign-in-again')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'queue panel positions deep rows in medium RTL dialog at large text scale and across empty repopulation',
    (tester) async {
      tester.view.physicalSize = const Size(720, 700);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

      final tracks = List.generate(
        200,
        (index) => PlaylistTrackSummary(
          providerId: 'qq-music',
          opaqueId: 'dialog-queue-$index',
          title: index < 150
              ? '🎵 歌曲标题 Deep Track $index'
              : 'Plain track $index',
          artistNames: const ['Queue artist'],
          durationSeconds: 200,
        ),
      );
      final queue = _WidgetQueueGateway();
      final controller = QueuePlaybackController(
        queue,
        TrackPlaybackController(
          _FakeMediaGateway([
            _ImmediateMediaOperation(_success('dialog-queue-185')),
            _ImmediateMediaOperation(_success('dialog-queue-0')),
            _ImmediateMediaOperation(_success('dialog-queue-14')),
          ]),
          ForegroundPlaybackController(
            _FakeAudioEngine([
              _FakeAudioSession(),
              _FakeAudioSession(),
              _FakeAudioSession(),
            ]),
          ),
        ),
      );
      addTearDown(controller.dispose);

      await controller.replaceAndPlay(tracks, 185);
      tester.platformDispatcher.textScaleFactorTestValue = 2.4;

      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: MusicMaterialTheme.light(),
          builder: (context, child) =>
              Directionality(textDirection: TextDirection.rtl, child: child!),
          home: Scaffold(
            bottomNavigationBar: NowPlayingBar(
              controller: controller,
              onSignInAgain: () {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const ValueKey('now-playing-show-queue')));
      await tester.pumpAndSettle();

      expect(find.byType(Dialog), findsOneWidget);
      final activeTile = find.byKey(const ValueKey('queue-entry-185'));
      expect(activeTile, findsOneWidget);
      final listRect = tester.getRect(find.byType(ListView));
      final activeRect = tester.getRect(activeTile);
      expect(activeRect.top, greaterThanOrEqualTo(listRect.top));
      expect(activeRect.bottom, lessThanOrEqualTo(listRect.bottom));
      expect(tester.takeException(), isNull);

      // Clear and repopulate while the queue dialog remains open.
      await controller.clear();
      await tester.pumpAndSettle();
      expect(find.byType(ListView), findsNothing);

      await controller.replaceAndPlay(tracks.take(25).toList(), 14);
      await tester.pumpAndSettle();
      final repopulatedTile = find.byKey(const ValueKey('queue-entry-14'));
      expect(repopulatedTile, findsOneWidget);
      final repopulatedListRect = tester.getRect(find.byType(ListView));
      final repopulatedRect = tester.getRect(repopulatedTile);
      expect(
        repopulatedRect.top,
        greaterThanOrEqualTo(repopulatedListRect.top),
      );
      expect(
        repopulatedRect.bottom,
        lessThanOrEqualTo(repopulatedListRect.bottom),
      );

      // Clearing again and repopulating at index 0 must start at the top rather
      // than restoring the previous scroll offset from route PageStorage.
      await controller.clear();
      await tester.pumpAndSettle();
      await controller.replaceAndPlay(tracks.take(25).toList(), 0);
      await tester.pumpAndSettle();
      final firstTile = find.byKey(const ValueKey('queue-entry-0'));
      expect(firstTile, findsOneWidget);
      final resetListRect = tester.getRect(find.byType(ListView));
      final firstRect = tester.getRect(firstTile);
      expect(firstRect.top, greaterThanOrEqualTo(resetListRect.top));
      expect(firstRect.bottom, lessThanOrEqualTo(resetListRect.bottom));
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('queue clear requires confirmation and keeps shortcuts active', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final queue = _WidgetQueueGateway();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('clear-confirmation')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();
    expect(find.byType(BottomSheet), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('queue-clear')));
    await tester.pumpAndSettle();
    expect(find.text('Clear queue?'), findsOneWidget);
    expect(
      find.byKey(const ValueKey('queue-clear-confirmation-sheet')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('queue-clear-confirmation-dialog')),
      findsNothing,
    );
    expect(
      find.text('This will remove all 2 tracks and stop playback.'),
      findsOneWidget,
    );
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.textContaining('Paused'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('queue-clear-cancel')));
    await tester.pumpAndSettle();
    expect(queue._snapshot.tracks, hasLength(2));
    expect(find.byKey(const ValueKey('now-playing-title')), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('queue-clear')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('queue-clear-confirmation-sheet')),
      findsOneWidget,
    );
    await tester.tap(find.byKey(const ValueKey('queue-clear-confirm')));
    await tester.pumpAndSettle();
    expect(queue._snapshot.tracks, isEmpty);
    expect(find.textContaining('The queue is empty'), findsOneWidget);
    expect(find.byKey(const ValueKey('now-playing-title')), findsNothing);
  });

  testWidgets('failed confirmed clear retains the queue and reports failure', (
    tester,
  ) async {
    final queue = _WidgetQueueGateway()
      ..nextClearResult = const PlaybackQueueResult(
        failure: PlaybackQueueFailure.coreUnavailable,
      );
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('failed-clear')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('queue-clear')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('queue-clear-confirmation-dialog')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('queue-clear-confirmation-sheet')),
      findsNothing,
    );
    await tester.tap(find.byKey(const ValueKey('queue-clear-confirm')));
    await tester.pumpAndSettle();

    expect(queue._snapshot.tracks, hasLength(2));
    expect(
      find.text('The music core could not update the queue.'),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('now-playing-title')), findsOneWidget);
  });

  testWidgets('opens synchronized lyrics from the narrow playback surface', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final session = _FakeAudioSession();
    await _openDetail(
      tester,
      media: _FakeMediaGateway([_ImmediateMediaOperation(_success('narrow'))]),
      audio: _FakeAudioEngine([session]),
      lyrics: _FakeLyricGateway(_lyricSuccess('Narrow synchronized line')),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    session.emitPosition(1250);
    await tester.pump();

    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsOneWidget,
    );
    expect(find.byType(BottomSheet), findsNothing);
    expect(find.byType(Dialog), findsNothing);
    expect(find.text('Narrow synchronized line'), findsOneWidget);
    expect(find.text('First track'), findsWidgets);
    final lyricLine = find.byKey(const ValueKey('lyrics-line-0'));
    expect(
      tester
          .getSemantics(lyricLine)
          .getSemanticsData()
          .hasAction(SemanticsAction.tap),
      isTrue,
    );
    await tester.tap(lyricLine);
    await tester.pumpAndSettle();
    expect(session.seekPositions, [1000]);

    await tester.sendKeyEvent(LogicalKeyboardKey.mediaStop);
    await tester.pumpAndSettle();
    expect(
      tester
          .getSemantics(lyricLine)
          .getSemanticsData()
          .hasAction(SemanticsAction.tap),
      isFalse,
    );
    expect(tester.takeException(), isNull);
    semantics.dispose();
  });

  testWidgets('wide expanded lyrics follow completion to the next track', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final firstSession = _FakeAudioSession();
    final secondSession = _FakeAudioSession();
    final lyrics = _FakeLyricGateway.scripted([
      _lyricSuccess('First synchronized line'),
      _lyricSuccess('Second synchronized line'),
    ]);
    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('first')),
        _ImmediateMediaOperation(_success('second')),
      ]),
      audio: _FakeAudioEngine([firstSession, secondSession]),
      lyrics: lyrics,
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Show lyrics'), findsNothing);
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsOneWidget,
    );
    expect(find.text('First synchronized line'), findsOneWidget);
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('lyrics-track-title')))
          .data,
      'First track',
    );

    firstSession.emitState(ForegroundAudioState.completed);
    await tester.pumpAndSettle();

    expect(find.text('First synchronized line'), findsNothing);
    expect(find.text('Second synchronized line'), findsOneWidget);
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('lyrics-track-title')))
          .data,
      'Second track',
    );
    expect(lyrics.requests, [('qq-music', 'first'), ('qq-music', 'second')]);
    expect(tester.takeException(), isNull);
  });

  testWidgets('now-playing surface does not overflow on a narrow screen', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await _openDetail(
      tester,
      media: _FakeMediaGateway([_ImmediateMediaOperation(_success('narrow'))]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pump();
    final presence = find.byKey(
      const ValueKey('now-playing-presence-transition'),
    );
    await tester.pump(const Duration(milliseconds: 120));
    expect(tester.getSize(presence).height, greaterThan(0));
    expect(tester.getSize(presence).height, lessThan(80));
    await tester.pumpAndSettle();

    expect(
      tester.getSize(find.byKey(const ValueKey('now-playing-compact-layout'))),
      const Size(366, 68),
    );
    final compactSurface = tester.widget<Material>(
      find.byKey(const ValueKey('now-playing-compact-layout')),
    );
    expect(compactSurface.elevation, 0);
    final compactShape = compactSurface.shape! as RoundedRectangleBorder;
    expect(compactShape.side, BorderSide.none);
    expect(compactShape.borderRadius, BorderRadius.circular(28));
    final primaryAction = find.byKey(
      const ValueKey('now-playing-primary-action'),
    );
    final primaryColor = Theme.of(tester.element(primaryAction))
        .colorScheme
        .primary;
    expect(
      tester
          .widgetList<Material>(
            find.descendant(of: primaryAction, matching: find.byType(Material)),
          )
          .any((material) => material.color == primaryColor),
      isTrue,
    );
    expect(find.byTooltip('Pause'), findsOneWidget);
    expect(find.byTooltip('Stop'), findsNothing);
    expect(find.byTooltip('Volume'), findsNothing);
    expect(find.byTooltip('Show queue'), findsOneWidget);
    tester.platformDispatcher.textScaleFactorTestValue = 1.4;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    for (final width in const [390.0, 360.0, 320.0]) {
      tester.view.physicalSize = Size(width, 844);
      await tester.pumpAndSettle();
      final previous = find.byKey(const ValueKey('now-playing-previous'));
      final play = find.byKey(const ValueKey('now-playing-primary-action'));
      final next = find.byKey(const ValueKey('now-playing-next'));
      final previousRect = tester.getRect(previous);
      final playRect = tester.getRect(play);
      final nextRect = tester.getRect(next);
      expect(previousRect.size, const Size.square(48), reason: '$width px');
      expect(playRect.size, const Size.square(48), reason: '$width px');
      expect(nextRect.size, const Size.square(48), reason: '$width px');
      expect(playRect.center.dx - previousRect.center.dx, closeTo(48, 0.1));
      expect(nextRect.center.dx - playRect.center.dx, closeTo(48, 0.1));
      expect(
        find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
        findsNothing,
      );
      expect(find.byKey(const ValueKey('now-playing-quality')), findsNothing);
      expect(
        find.byTooltip('Show queue'),
        width == 390 ? findsOneWidget : findsNothing,
      );
      expect(tester.takeException(), isNull, reason: '$width px');
    }
    tester.view.physicalSize = const Size(390, 844);
    tester.platformDispatcher.clearTextScaleFactorTestValue();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-primary-action')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsNothing,
    );
    expect(find.byTooltip('Resume'), findsOneWidget);
    await tester.tap(find.byTooltip('Show queue'));
    await tester.pumpAndSettle();
    expect(find.text('Queue'), findsOneWidget);
    expect(
      find.byKey(const ValueKey('expanded-now-playing-page')),
      findsNothing,
    );
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.pumpAndSettle();
    expect(find.textContaining('Playing'), findsOneWidget);
    await tester.tap(find.byTooltip('Close queue'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('expanded-now-playing-compact-control-row')),
      findsOneWidget,
    );
    expect(find.byTooltip('Stop'), findsNothing);
    expect(find.byTooltip('Volume'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('playback modes are reachable and stable at 360 px', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(360, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final queue = _WidgetQueueGateway();
    final media = _FakeMediaGateway([
      _ImmediateMediaOperation(_success('mode-controls')),
    ]);

    await _openDetail(
      tester,
      media: media,
      audio: _FakeAudioEngine([_FakeAudioSession()]),
      queue: queue,
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();

    expect(find.byTooltip('Shuffle off. Turn on shuffle'), findsNothing);
    expect(find.byTooltip('Repeat off. Set repeat all'), findsNothing);
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('expanded-now-playing-compact-controls')),
      findsOneWidget,
    );
    expect(find.byTooltip('Shuffle off. Turn on shuffle'), findsOneWidget);
    expect(find.byTooltip('Repeat off. Set repeat all'), findsOneWidget);
    final shuffleFinder = find.byKey(const ValueKey('now-playing-shuffle'));
    final repeatFinder = find.byKey(const ValueKey('now-playing-repeat'));
    final scheme = Theme.of(tester.element(shuffleFinder)).colorScheme;
    expect(
      tester
          .widget<IconButton>(shuffleFinder)
          .style
          ?.backgroundColor
          ?.resolve(const <WidgetState>{}),
      Colors.transparent,
    );
    await tester.tap(shuffleFinder);
    await tester.pumpAndSettle();
    expect(queue._snapshot.order, PlaybackOrder.shuffle);
    expect(find.byTooltip('Shuffle on. Turn off shuffle'), findsOneWidget);
    final shuffleSelectedStyle = tester.widget<IconButton>(shuffleFinder).style;
    expect(
      shuffleSelectedStyle?.backgroundColor?.resolve(const <WidgetState>{
        WidgetState.selected,
      }),
      scheme.primary.withValues(alpha: 0.16),
    );
    expect(
      shuffleSelectedStyle?.foregroundColor?.resolve(const <WidgetState>{
        WidgetState.selected,
      }),
      scheme.primary,
    );
    expect(
      shuffleSelectedStyle?.side?.resolve(const <WidgetState>{
        WidgetState.selected,
      }),
      BorderSide.none,
    );

    await tester.tap(repeatFinder);
    await tester.pumpAndSettle();
    expect(queue._snapshot.repeatMode, PlaybackRepeatMode.all);
    expect(find.byTooltip('Repeat all. Set repeat one'), findsOneWidget);
    final repeatAllStyle = tester.widget<IconButton>(repeatFinder).style;
    expect(
      repeatAllStyle?.backgroundColor?.resolve(const <WidgetState>{
        WidgetState.selected,
      }),
      scheme.primary.withValues(alpha: 0.16),
    );
    expect(
      repeatAllStyle?.foregroundColor?.resolve(const <WidgetState>{
        WidgetState.selected,
      }),
      scheme.primary,
    );
    await tester.tap(repeatFinder);
    await tester.pumpAndSettle();
    expect(queue._snapshot.repeatMode, PlaybackRepeatMode.one);
    expect(find.byTooltip('Repeat one. Turn off repeat'), findsOneWidget);
    await tester.tap(repeatFinder);
    await tester.pumpAndSettle();
    expect(queue._snapshot.repeatMode, PlaybackRepeatMode.off);
    expect(
      tester
          .widget<IconButton>(repeatFinder)
          .style
          ?.backgroundColor
          ?.resolve(const <WidgetState>{}),
      Colors.transparent,
    );
    expect(media.requests, [('qq-music', 'first')]);
    expect(tester.takeException(), isNull);

    expect(shuffleFinder, findsOneWidget);
    expect(repeatFinder, findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('compact expanded controls form one formula-positioned strip', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(430, 932);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await _loadPlaybackControlReviewFonts(tester);

    await _openDetail(
      tester,
      media: _FakeMediaGateway([
        _ImmediateMediaOperation(_success('compact-geometry')),
      ]),
      audio: _FakeAudioEngine([_FakeAudioSession()]),
    );
    await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
    await tester.pumpAndSettle();

    for (final size in const [
      Size(430, 932),
      Size(412, 915),
      Size(390, 844),
      Size(360, 800),
      Size(320, 700),
    ]) {
      if (size.width == 320) {
        tester.platformDispatcher.accessibilityFeaturesTestValue =
            FakeAccessibilityFeatures.allOn;
      }
      tester.view.physicalSize = size;
      await tester.pumpAndSettle();

      final controls = find.byKey(
        const ValueKey('expanded-now-playing-compact-controls'),
      );
      final row = find.byKey(
        const ValueKey('expanded-now-playing-compact-control-row'),
      );
      final strip = find.byKey(
        const ValueKey('expanded-now-playing-compact-control-strip'),
      );
      final primary = find.byKey(const ValueKey('now-playing-primary-action'));
      expect(controls, findsOneWidget);
      expect(strip, findsOneWidget);
      expect(
        find.descendant(of: controls, matching: find.byType(FittedBox)),
        findsNothing,
      );
      expect(
        find.descendant(of: row, matching: find.byType(PositionedDirectional)),
        findsOneWidget,
      );
      final rowRect = tester.getRect(row);
      final stripRect = tester.getRect(strip);
      final primaryRect = tester.getRect(primary);
      final geometry = _expectedCompactControlGeometry(size.width);
      expect(rowRect.width, size.width);
      expect(rowRect.center.dx, closeTo(size.width / 2, 0.5));
      expect(stripRect.left, closeTo(rowRect.left + geometry.stripStart, 0.5));
      expect(stripRect.width, closeTo(geometry.stripExtent, 0.5));
      expect(
        primaryRect.center.dx,
        closeTo(stripRect.left + geometry.primaryCenterInsideStrip, 0.5),
      );
      expect(primaryRect.width, 48);
      expect(primaryRect.height, 48);
      expect(stripRect.left, greaterThanOrEqualTo(rowRect.left + 3.5));
      expect(stripRect.right, lessThanOrEqualTo(rowRect.right - 3.5));
      expect(stripRect.width, lessThanOrEqualTo(rowRect.width - 8));
      expect(
        find.byKey(const ValueKey('now-playing-quality')),
        geometry.showQuality ? findsOneWidget : findsNothing,
      );
      expect(
        find.byKey(const ValueKey('now-playing-lyric-auxiliary')),
        findsOneWidget,
      );
      final orderedKeys = <String>[
        if (!geometry.combineOptions) 'now-playing-lyric-auxiliary',
        if (geometry.combineOptions)
          geometry.showQuality
              ? 'now-playing-quality'
              : 'now-playing-lyric-auxiliary',
        'now-playing-shuffle',
        'now-playing-previous',
        'now-playing-primary-action',
        'now-playing-next',
        'now-playing-repeat',
        if (!geometry.combineOptions && geometry.showQuality)
          'now-playing-quality',
        'now-playing-show-queue',
      ];
      final targetRects = [
        for (final key in orderedKeys)
          tester.getRect(find.byKey(ValueKey(key))),
      ];
      for (var index = 0; index < targetRects.length; index += 1) {
        final target = targetRects[index];
        final expectedExtent =
            orderedKeys[index] == 'now-playing-primary-action' ? 48.0 : 40.0;
        expect(target.width, closeTo(expectedExtent, 0.5));
        expect(target.height, closeTo(expectedExtent, 0.5));
        if (index == 0) continue;
        final adjacentGap = target.left - targetRects[index - 1].right;
        expect(adjacentGap, closeTo(geometry.gap, 0.5));
        expect(adjacentGap, inInclusiveRange(2, 4));
      }
      if (const bool.fromEnvironment('PLAYBACK_CONTROL_VISUAL_REVIEW')) {
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            Uri.file(
              '/tmp/fura-expanded-controls-'
              '${size.width.toInt()}x${size.height.toInt()}.png',
            ),
          ),
        );
      }
      expect(tester.takeException(), isNull);
    }
  });

  testWidgets('compact expanded controls remain one contiguous strip in RTL', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 240);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    const tracks = [
      PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:rtl:first',
        title: 'RTL first',
        artistNames: ['RTL artist'],
        durationSeconds: 120,
      ),
      PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:rtl:second',
        title: 'RTL second',
        artistNames: ['RTL artist'],
        durationSeconds: 120,
      ),
    ];
    final queue = _WidgetQueueGateway();
    final controller = QueuePlaybackController(
      queue,
      TrackPlaybackController(
        _FakeMediaGateway([_ImmediateMediaOperation(_success('rtl-geometry'))]),
        ForegroundPlaybackController(_FakeAudioEngine([_FakeAudioSession()])),
      ),
    );
    addTearDown(controller.dispose);
    await controller.replaceAndPlay(tracks, 0);

    await tester.pumpWidget(
      MaterialApp(
        home: Directionality(
          textDirection: TextDirection.rtl,
          child: Scaffold(
            bottomNavigationBar: NowPlayingBar.expanded(
              controller: controller,
              onSignInAgain: () {},
              qualityPreference: AppPlaybackQualityPreference.standard,
              onQualityPreferenceChanged: (_) async {},
              lyricAuxiliaryMode: LyricAuxiliaryMode.auto,
              onLyricAuxiliaryModeChanged: (_) async => true,
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final rowRect = tester.getRect(
      find.byKey(const ValueKey('expanded-now-playing-compact-control-row')),
    );
    final stripRect = tester.getRect(
      find.byKey(const ValueKey('expanded-now-playing-compact-control-strip')),
    );
    final primaryRect = tester.getRect(
      find.byKey(const ValueKey('now-playing-primary-action')),
    );
    final geometry = _expectedCompactControlGeometry(rowRect.width);
    expect(stripRect.width, closeTo(geometry.stripExtent, 0.5));
    expect(stripRect.right, closeTo(rowRect.right - geometry.stripStart, 0.5));
    expect(
      rowRect.right - primaryRect.center.dx,
      closeTo(geometry.stripStart + geometry.primaryCenterInsideStrip, 0.5),
    );
    final physicalOrder = [
      'now-playing-show-queue',
      'now-playing-quality',
      'now-playing-repeat',
      'now-playing-next',
      'now-playing-primary-action',
      'now-playing-previous',
      'now-playing-shuffle',
      'now-playing-lyric-auxiliary',
    ];
    final physicalRects = [
      for (final key in physicalOrder)
        tester.getRect(find.byKey(ValueKey(key))),
    ];
    for (var index = 1; index < physicalRects.length; index += 1) {
      expect(
        physicalRects[index].left - physicalRects[index - 1].right,
        closeTo(geometry.gap, 0.5),
      );
    }
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'Track comments keep playback context across compact and wide surfaces',
    (tester) async {
      tester.view.physicalSize = const Size(360, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final comments = _FakeCommentGateway([
        _ImmediateCommentOperation(
          TrackCommentPageResult(
            total: 1,
            nextOffset: 1,
            hotComments: [_comment('hot', 'A hot comment')],
            latestComments: [_comment('latest', 'A newest comment')],
          ),
        ),
        _ImmediateCommentOperation(
          TrackCommentPageResult(
            total: 1,
            nextOffset: 1,
            latestComments: [
              _comment(
                'wide',
                'A wide comment',
                avatarUri: 'https://example.invalid/avatar.jpg',
              ),
            ],
          ),
        ),
      ]);

      await _openDetail(
        tester,
        media: _FakeMediaGateway([
          _ImmediateMediaOperation(_success('comments')),
        ]),
        audio: _FakeAudioEngine([_FakeAudioSession()]),
        comments: comments,
      );
      await tester.tap(find.byKey(const ValueKey('playlist-track-row-1')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('now-playing-open-expanded')));
      await tester.pumpAndSettle();
      final commentsButton = find.byKey(
        const ValueKey('expanded-now-playing-comments'),
      );
      await tester.ensureVisible(commentsButton);
      await tester.tap(commentsButton);
      await tester.pumpAndSettle();

      expect(
        find.byKey(const ValueKey('track-comments-compact-surface')),
        findsOneWidget,
      );
      expect(find.text('Hot comments'), findsOneWidget);
      expect(find.text('A newest comment'), findsOneWidget);
      expect(comments.requests, [('first', 0, 20)]);
      expect(
        find.byKey(const ValueKey('expanded-now-playing-compact-layout')),
        findsOneWidget,
      );
      expect(tester.takeException(), isNull);

      await tester.tap(find.byKey(const ValueKey('track-comments-close')));
      await tester.pumpAndSettle();
      expect(find.text('First track'), findsWidgets);

      tester.view.physicalSize = const Size(1100, 844);
      await tester.pumpAndSettle();
      final pageColors = Theme.of(
        tester.element(
          find.byKey(const ValueKey('expanded-now-playing-artwork-backdrop')),
        ),
      ).colorScheme;
      await tester.tap(
        find.byKey(const ValueKey('expanded-now-playing-comments')),
      );
      await tester.pumpAndSettle();
      final sideSheet = find.byKey(
        const ValueKey('track-comments-wide-side-sheet'),
      );
      expect(sideSheet, findsOneWidget);
      expect(
        find.byKey(const ValueKey('track-comments-wide-surface')),
        findsNothing,
      );
      expect(tester.getRect(sideSheet).right, 1088);
      expect(
        Theme.of(tester.element(sideSheet)).colorScheme.primary,
        pageColors.primary,
      );
      expect(
        find.descendant(
          of: find.byKey(const ValueKey('track-comment-avatar')),
          matching: find.byType(Image),
        ),
        findsOneWidget,
      );
      expect(find.text('A wide comment'), findsOneWidget);
      expect(comments.requests, [('first', 0, 20), ('first', 0, 20)]);
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'NowPlayingBar and QueueArtwork keep decoded frames scoped to the track identity',
    (tester) async {
      addTearDown(PaintingBinding.instance.imageCache.clear);
      addTearDown(PaintingBinding.instance.imageCache.clearLiveImages);
      tester.view.physicalSize = const Size(1100, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      // Two distinct valid 1x1 PNG payloads.
      final pngA = base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
      );
      final pngB = base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
      );
      final completerA = Completer<List<int>>();
      final completerB = Completer<List<int>>();

      const trackA = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:bar-gapless-a',
        title: 'Bar Gapless A',
        artistNames: ['Artist A'],
        artworkUri: 'https://example.invalid/bar-gapless-a.png',
        durationSeconds: 180,
      );
      const trackB = PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: 'track:bar-gapless-b',
        title: 'Bar Gapless B',
        artistNames: ['Artist B'],
        artworkUri: 'https://example.invalid/bar-gapless-b.png',
        durationSeconds: 190,
      );

      final gateway = _AuditQueue();
      final sessions = [_AuditAudioSession(), _AuditAudioSession()];
      final media = _FakeMediaGateway([
        _ImmediateMediaOperation(_success('bar-gapless-a')),
        _ImmediateMediaOperation(_success('bar-gapless-b')),
      ]);
      final queue = QueuePlaybackController(
        gateway,
        TrackPlaybackController(
          media,
          ForegroundPlaybackController(_FakeAudioEngine(sessions)),
        ),
      );
      addTearDown(queue.dispose);

      final previousHttpClientProvider = debugNetworkImageHttpClientProvider;
      debugNetworkImageHttpClientProvider = () => _ControlledArtworkHttpClient({
        trackA.artworkUri!: completerA.future,
        trackB.artworkUri!: completerB.future,
      });
      Future<void> deliverArtwork(
        String uri,
        Completer<List<int>> response,
        List<int> bytes,
      ) async {
        await tester.runAsync(() async {
          final stream = NetworkImage(uri).resolve(ImageConfiguration.empty);
          final decoded = Completer<void>();
          final listener = ImageStreamListener((info, _) {
            info.dispose();
            if (!decoded.isCompleted) decoded.complete();
          }, onError: decoded.completeError);
          stream.addListener(listener);
          try {
            response.complete(bytes);
            await decoded.future.timeout(const Duration(seconds: 5));
          } finally {
            stream.removeListener(listener);
          }
        });
        await tester.pump();
      }

      try {
        await queue.replaceAndPlay(const [trackA, trackB], 0);
        await tester.pumpWidget(
          MaterialApp(
            locale: const Locale('en'),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            theme: MusicMaterialTheme.light(),
            home: Scaffold(
              body: Column(
                children: [
                  Expanded(
                    child: PlaybackQueuePanel(
                      controller: queue,
                      onClose: () {},
                    ),
                  ),
                  NowPlayingBar(controller: queue, onSignInAgain: () {}),
                ],
              ),
            ),
          ),
        );

        final barArtwork = find.byKey(const ValueKey('now-playing-artwork'));
        final barImage = tester.widget<Image>(
          find.descendant(of: barArtwork, matching: find.byType(Image)),
        );
        expect(barImage.gaplessPlayback, isTrue);

        // Queue rows must disable gaplessPlayback so list mutations never show stale artwork.
        final queueImages = tester.widgetList<Image>(
          find.descendant(
            of: find.byType(PlaybackQueuePanel),
            matching: find.byType(Image),
          ),
        );
        expect(queueImages, isNotEmpty);
        for (final image in queueImages) {
          expect(image.gaplessPlayback, isFalse);
        }

        // Cold mount shows placeholder until A decodes.
        expect(
          find.descendant(
            of: barArtwork,
            matching: find.byType(MusicArtworkPlaceholder),
          ),
          findsOneWidget,
        );

        // Deliver A and allow native PNG decoding + initial reveal to complete.
        await deliverArtwork(trackA.artworkUri!, completerA, pngA);
        await tester.pumpAndSettle();

        expect(
          find.descendant(
            of: barArtwork,
            matching: find.byType(MusicArtworkPlaceholder),
          ),
          findsNothing,
        );
        final rawA = tester.widget<RawImage>(
          find.descendant(of: barArtwork, matching: find.byType(RawImage)),
        );
        expect(rawA.image, isNotNull);

        await queue.advance();
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 40));

        expect(
          find.descendant(
            of: barArtwork,
            matching: find.byType(MusicArtworkPlaceholder),
          ),
          findsOneWidget,
        );
        expect(
          find.descendant(of: barArtwork, matching: find.byType(RawImage)),
          findsNothing,
        );

        await deliverArtwork(trackB.artworkUri!, completerB, pngB);
        await tester.pump(const Duration(milliseconds: 40));
        expect(
          find.descendant(
            of: barArtwork,
            matching: find.byType(FadeTransition),
          ),
          findsOneWidget,
        );

        await tester.pump(const Duration(milliseconds: 120));
        expect(
          find.descendant(
            of: barArtwork,
            matching: find.byType(MusicArtworkPlaceholder),
          ),
          findsNothing,
        );
        final rawB = tester.widget<RawImage>(
          find.descendant(of: barArtwork, matching: find.byType(RawImage)),
        );
        expect(rawB.image, isNotNull);
        expect(rawB.image, isNot(same(rawA.image)));

        await tester.pumpWidget(const SizedBox.shrink());
      } finally {
        debugNetworkImageHttpClientProvider = previousHttpClientProvider;
      }
    },
  );
}

class _ControlledArtworkHttpClient implements HttpClient {
  _ControlledArtworkHttpClient(this._responses);

  final Map<String, Future<List<int>>> _responses;

  @override
  bool autoUncompress = true;

  @override
  Future<HttpClientRequest> getUrl(Uri url) async =>
      _ControlledArtworkHttpRequest(_responses[url.toString()]);

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _ControlledArtworkHttpRequest implements HttpClientRequest {
  _ControlledArtworkHttpRequest(this._bytesFuture);

  final Future<List<int>>? _bytesFuture;

  @override
  final HttpHeaders headers = _NoopHttpHeaders();

  @override
  Future<HttpClientResponse> close() async {
    final future = _bytesFuture;
    if (future == null) {
      return _ControlledArtworkHttpResponse(const <int>[], statusCode: 404);
    }
    final bytes = await future;
    return _ControlledArtworkHttpResponse(bytes, statusCode: 200);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _ControlledArtworkHttpResponse extends Stream<List<int>>
    implements HttpClientResponse {
  _ControlledArtworkHttpResponse(this._bytes, {required this.statusCode});

  final List<int> _bytes;

  @override
  final int statusCode;

  @override
  int get contentLength => _bytes.length;

  @override
  HttpClientResponseCompressionState get compressionState =>
      HttpClientResponseCompressionState.notCompressed;

  @override
  StreamSubscription<List<int>> listen(
    void Function(List<int> event)? onData, {
    Function? onError,
    void Function()? onDone,
    bool? cancelOnError,
  }) => Stream<List<int>>.value(_bytes).listen(
    onData,
    onError: onError,
    onDone: onDone,
    cancelOnError: cancelOnError,
  );

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _NoopHttpHeaders implements HttpHeaders {
  @override
  void add(String name, Object value, {bool preserveHeaderCase = false}) {}

  @override
  void set(String name, Object value, {bool preserveHeaderCase = false}) {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

({
  bool showQuality,
  bool combineOptions,
  double gap,
  double stripExtent,
  double primaryCenterInsideStrip,
  double stripStart,
})
_expectedCompactControlGeometry(double availableWidth) {
  const secondaryExtent = 40.0;
  const primaryExtent = 48.0;
  const minimumGap = 2.0;
  const preferredGap = 4.0;
  const horizontalInset = 4.0;
  final showQuality = availableWidth > 320;
  final combineOptions = availableWidth <= 360;
  final leadingControlCount = 3;
  final trailingControlCount = combineOptions ? 3 : 4;
  final secondaryCount = leadingControlCount + trailingControlCount;
  final gapCount = secondaryCount;
  final baseStripExtent = (secondaryCount * secondaryExtent) + primaryExtent;
  final centeredGapCapacity =
      ((availableWidth / 2) -
          horizontalInset -
          (primaryExtent / 2) -
          (trailingControlCount * secondaryExtent)) /
      trailingControlCount;
  final fitGapCapacity =
      (availableWidth - (2 * horizontalInset) - baseStripExtent) / gapCount;
  final gapCapacity = centeredGapCapacity < fitGapCapacity
      ? centeredGapCapacity
      : fitGapCapacity;
  final gap = gapCapacity.clamp(minimumGap, preferredGap).toDouble();
  final stripExtent = baseStripExtent + (gapCount * gap);
  final primaryCenterInsideStrip =
      (leadingControlCount * secondaryExtent) +
      (leadingControlCount * gap) +
      (primaryExtent / 2);
  final idealStart = (availableWidth / 2) - primaryCenterInsideStrip;
  final maximumStart = availableWidth - horizontalInset - stripExtent;
  final stripStart = idealStart
      .clamp(
        horizontalInset,
        maximumStart < horizontalInset ? horizontalInset : maximumStart,
      )
      .toDouble();
  return (
    showQuality: showQuality,
    combineOptions: combineOptions,
    gap: gap,
    stripExtent: stripExtent,
    primaryCenterInsideStrip: primaryCenterInsideStrip,
    stripStart: stripStart,
  );
}

Future<void> _loadPlaybackControlReviewFonts(WidgetTester tester) async {
  const capture = bool.fromEnvironment('PLAYBACK_CONTROL_VISUAL_REVIEW');
  const reviewFont = String.fromEnvironment('HOME_REVIEW_CJK_FONT');
  if (!capture || reviewFont.isEmpty) return;
  await tester.runAsync(() async {
    await (FontLoader('Roboto')
          ..addFont(File(reviewFont).readAsBytes().then(ByteData.sublistView)))
        .load();
    await (FontLoader(
      'MaterialIcons',
    )..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'))).load();
  });
}

Future<void> _prepareQualityNoticeVisualReview(WidgetTester tester) async {
  if (!const bool.fromEnvironment('QUALITY_NOTICE_VISUAL_REVIEW')) return;
  const reviewFont = String.fromEnvironment('HOME_REVIEW_CJK_FONT');
  if (reviewFont.isNotEmpty) {
    await tester.runAsync(() async {
      await (FontLoader(
            'Roboto',
          )..addFont(File(reviewFont).readAsBytes().then(ByteData.sublistView)))
          .load();
      await (FontLoader(
        'MaterialIcons',
      )..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'))).load();
    });
  }
  final width = double.parse(
    const String.fromEnvironment(
      'QUALITY_NOTICE_VISUAL_WIDTH',
      defaultValue: '1180',
    ),
  );
  final textScale = double.parse(
    const String.fromEnvironment(
      'QUALITY_NOTICE_VISUAL_TEXT_SCALE',
      defaultValue: '1',
    ),
  );
  tester.view.physicalSize = Size(width, 844);
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
}

String _qualityNoticeReviewPath(String brightness) {
  const reviewDirectory = String.fromEnvironment(
    'QUALITY_NOTICE_VISUAL_REVIEW_DIR',
    defaultValue: '/tmp/fura-md3-default-review-20260920/a-post',
  );
  final width = double.parse(
    const String.fromEnvironment(
      'QUALITY_NOTICE_VISUAL_WIDTH',
      defaultValue: '1180',
    ),
  );
  final textScale = double.parse(
    const String.fromEnvironment(
      'QUALITY_NOTICE_VISUAL_TEXT_SCALE',
      defaultValue: '1',
    ),
  );
  final scaleLabel = textScale == 1 ? '1x' : '${textScale}x';
  return '$reviewDirectory/'
      'quality-$brightness-${width.toInt()}-$scaleLabel.png';
}

Future<void> _captureQualityNoticeFrame(
  WidgetTester tester,
  String state,
) async {
  final previousShadows = debugDisableShadows;
  debugDisableShadows = false;
  try {
    for (final renderObject in tester.allRenderObjects) {
      renderObject.markNeedsPaint();
    }
    await tester.pump();
    await expectLater(
      find.byType(MusicApp),
      matchesGoldenFile(Uri.file(_qualityNoticeReviewPath(state))),
    );
  } finally {
    debugDisableShadows = previousShadows;
  }
}

String? _nowPlayingTitle(WidgetTester tester) =>
    tester.widget<Text>(find.byKey(const ValueKey('now-playing-title'))).data;

Future<void> _sendControlShortcut(
  WidgetTester tester,
  LogicalKeyboardKey key,
) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  await tester.sendKeyEvent(key);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  await tester.pumpAndSettle();
}

Future<void> _openDetail(
  WidgetTester tester, {
  required _FakeMediaGateway media,
  required _FakeAudioEngine audio,
  _WidgetQueueGateway? queue,
  LyricGateway? lyrics,
  String firstOpaqueId = 'first',
  String secondOpaqueId = 'second',
  String secondTitle = 'Second track',
  int? durationSeconds = 120,
  String? artworkUri,
  String? albumTitle,
  AlbumSummary? album,
  List<ArtistSummary> artists = const [],
  QqMusicAuthenticationGateway? authenticationGateway,
  TrackCommentGateway? comments,
  AppSettingsStore? settingsStore,
  AppSettings initialSettings = AppSettings.defaults,
}) async {
  await tester.pumpWidget(
    MusicApp(
      bootstrap: _bootstrap,
      authenticationGateway:
          authenticationGateway ?? const _AuthenticatedGateway(),
      libraryGateway: const _LibraryGateway(),
      playlistDetailGateway: _DetailGateway(
        firstOpaqueId,
        secondOpaqueId,
        secondTitle,
        durationSeconds,
        artworkUri,
        albumTitle,
        album,
        artists,
      ),
      mediaResolutionGateway: media,
      lyricGateway:
          lyrics ??
          _FakeLyricGateway(
            const LyricLoadResult(failure: LyricFailure.unavailable),
          ),
      playbackQueueGateway: queue ?? _WidgetQueueGateway(),
      trackCommentGateway: comments,
      audioEngine: audio,
      initialSettings: initialSettings,
      settingsStore: settingsStore,
    ),
  );
  await tester.pumpAndSettle();
  final sidebarPlaylist = find.text('Fixture playlist');
  if (find.byKey(const ValueKey('open-liked-songs')).evaluate().isEmpty) {
    await tester.tap(find.byKey(const ValueKey('primary-library-destination')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('liked-tab-playlists')));
    await tester.pumpAndSettle();
  }
  await tester.ensureVisible(sidebarPlaylist.last);
  await tester.tap(find.text('Fixture playlist').last);
  await tester.pumpAndSettle();
}

class _WidgetQueueGateway
    implements PlaybackQueueGateway, PlaybackQueueBatchGateway {
  PlaybackQueueSnapshot _snapshot = PlaybackQueueSnapshot.empty();
  List<PlaylistTrackSummary> replacedTracks = const [];
  final List<PlaylistTrackSummary> pushedTracks = [];
  int? replacedIndex;
  int extensionCalls = 0;
  PlaybackQueueResult? nextPushResult;
  PlaybackQueueResult? nextRemoveResult;
  PlaybackQueueResult? nextClearResult;

  @override
  PlaybackQueueResult snapshot() => PlaybackQueueResult(snapshot: _snapshot);

  @override
  PlaybackQueueResult replace({
    required List<PlaylistTrackSummary> tracks,
    required int? currentIndex,
  }) {
    replacedTracks = List.of(tracks);
    replacedIndex = currentIndex;
    _snapshot = _makeSnapshot(
      tracks,
      currentIndex,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: true);
  }

  @override
  PlaybackQueueResult completeCurrent() {
    final current = _snapshot.currentIndex;
    if (current != null && _snapshot.repeatMode == PlaybackRepeatMode.one) {
      return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: true);
    }
    if (current == null || current + 1 >= _snapshot.tracks.length) {
      if (current != null && _snapshot.repeatMode == PlaybackRepeatMode.all) {
        _snapshot = _makeSnapshot(
          _snapshot.tracks,
          0,
          order: _snapshot.order,
          repeatMode: _snapshot.repeatMode,
        );
        return PlaybackQueueResult(
          snapshot: _snapshot,
          playbackRequested: true,
        );
      }
      return PlaybackQueueResult(snapshot: _snapshot);
    }
    _snapshot = _makeSnapshot(
      _snapshot.tracks,
      current + 1,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: true);
  }

  @override
  PlaybackQueueResult advance() => completeCurrent();

  @override
  PlaybackQueueResult rewind() {
    final current = _snapshot.currentIndex;
    if (current == null || current == 0) {
      return PlaybackQueueResult(snapshot: _snapshot);
    }
    _snapshot = _makeSnapshot(
      _snapshot.tracks,
      current - 1,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: true);
  }

  @override
  PlaybackQueueResult select(int index) {
    if (index < 0 || index >= _snapshot.tracks.length) {
      return const PlaybackQueueResult(
        failure: PlaybackQueueFailure.invalidPosition,
      );
    }
    final changed = index != _snapshot.currentIndex;
    _snapshot = _makeSnapshot(
      _snapshot.tracks,
      index,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: changed);
  }

  @override
  PlaybackQueueResult clear() {
    final override = nextClearResult;
    nextClearResult = null;
    if (override != null) return override;
    final changed = _snapshot.current != null;
    _snapshot = _makeSnapshot(
      const [],
      null,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot, playbackRequested: changed);
  }

  @override
  PlaybackQueueResult push(PlaylistTrackSummary track) {
    final override = nextPushResult;
    nextPushResult = null;
    if (override != null) return override;
    pushedTracks.add(track);
    final tracks = [..._snapshot.tracks, track];
    final currentIndex = _snapshot.currentIndex ?? 0;
    final playbackRequested = _snapshot.currentIndex == null;
    _snapshot = _makeSnapshot(
      tracks,
      currentIndex,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(
      snapshot: _snapshot,
      playbackRequested: playbackRequested,
    );
  }

  @override
  PlaybackQueueResult extend(List<PlaylistTrackSummary> tracks) {
    extensionCalls += 1;
    _snapshot = _makeSnapshot(
      [..._snapshot.tracks, ...tracks],
      _snapshot.currentIndex,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot);
  }

  @override
  PlaybackQueueResult extendAndAdvanceFromTerminal(
    List<PlaylistTrackSummary> tracks,
  ) => PlaybackQueueResult(snapshot: _snapshot);

  @override
  PlaybackQueueResult remove(int index) {
    final override = nextRemoveResult;
    nextRemoveResult = null;
    if (override != null) return override;
    if (index < 0 || index >= _snapshot.tracks.length) {
      return const PlaybackQueueResult(
        failure: PlaybackQueueFailure.invalidPosition,
      );
    }
    final tracks = List.of(_snapshot.tracks)..removeAt(index);
    final oldCurrent = _snapshot.currentIndex!;
    final removedCurrent = index == oldCurrent;
    final currentIndex = tracks.isEmpty
        ? null
        : index < oldCurrent
        ? oldCurrent - 1
        : index > oldCurrent
        ? oldCurrent
        : index < tracks.length
        ? index
        : tracks.length - 1;
    _snapshot = _makeSnapshot(
      tracks,
      currentIndex,
      order: _snapshot.order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(
      snapshot: _snapshot,
      playbackRequested: removedCurrent,
    );
  }

  @override
  PlaybackQueueResult setOrder(PlaybackOrder order) {
    _snapshot = _makeSnapshot(
      _snapshot.tracks,
      _snapshot.currentIndex,
      order: order,
      repeatMode: _snapshot.repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot);
  }

  @override
  PlaybackQueueResult setRepeatMode(PlaybackRepeatMode repeatMode) {
    _snapshot = _makeSnapshot(
      _snapshot.tracks,
      _snapshot.currentIndex,
      order: _snapshot.order,
      repeatMode: repeatMode,
    );
    return PlaybackQueueResult(snapshot: _snapshot);
  }
}

PlaybackQueueSnapshot _makeSnapshot(
  List<PlaylistTrackSummary> tracks,
  int? currentIndex, {
  PlaybackOrder order = PlaybackOrder.sequential,
  PlaybackRepeatMode repeatMode = PlaybackRepeatMode.off,
}) => PlaybackQueueSnapshot(
  tracks: tracks,
  currentIndex: currentIndex,
  hasPrevious:
      currentIndex != null &&
      (currentIndex > 0 || repeatMode == PlaybackRepeatMode.all),
  hasNext:
      currentIndex != null &&
      (currentIndex + 1 < tracks.length ||
          repeatMode == PlaybackRepeatMode.all),
  order: order,
  repeatMode: repeatMode,
);

const _bootstrap = BootstrapStatus(
  coreVersion: '0.1.0-test',
  providers: [
    ProviderStatus(
      id: 'qq-music',
      displayName: 'QQ Music',
      implementedCapabilities: ['Authentication', 'MediaResolution'],
    ),
  ],
  defaultProviderId: 'qq-music',
);

class _AuthenticatedGateway implements QqMusicAuthenticationGateway {
  const _AuthenticatedGateway({this.onSignOut});

  final Future<CredentialSignOutResult> Function()? onSignOut;

  @override
  bool get hasAuthenticatedCredential => true;

  @override
  LoginStartOperation beginStart() => throw StateError('not used');

  @override
  CredentialVerificationOperation beginCredentialVerification() =>
      throw StateError('not used');

  @override
  Future<CredentialPersistenceResult> persistAuthenticatedCredential() async =>
      CredentialPersistenceResult.stored;

  @override
  Future<CredentialRestoreResult> restoreCredential() async =>
      CredentialRestoreResult.signedOut;

  @override
  Future<CredentialSignOutResult> signOut() async =>
      onSignOut?.call() ?? CredentialSignOutResult.signedOut;
}

class _LibraryGateway implements UserLibraryGateway {
  const _LibraryGateway();

  @override
  UserLibraryLoadOperation beginLoad() => const _LibraryOperation();
}

class _LibraryOperation implements UserLibraryLoadOperation {
  const _LibraryOperation();

  @override
  bool cancel() => true;

  @override
  Future<UserLibraryResult> run() async => const UserLibraryResult(
    playlists: [
      UserPlaylistSummary(
        providerId: 'qq-music',
        opaqueId: 'favorite:fixture',
        title: 'Fixture playlist',
        trackCount: 2,
      ),
    ],
  );
}

class _DetailGateway implements PlaylistDetailGateway {
  const _DetailGateway(
    this.firstOpaqueId,
    this.secondOpaqueId,
    this.secondTitle,
    this.durationSeconds,
    this.artworkUri,
    this.albumTitle,
    this.album,
    this.artists,
  );

  final String firstOpaqueId;
  final String secondOpaqueId;
  final String secondTitle;
  final int? durationSeconds;
  final String? artworkUri;
  final String? albumTitle;
  final AlbumSummary? album;
  final List<ArtistSummary> artists;

  @override
  PlaylistTrackPageLoadOperation beginLoad({
    required UserPlaylistSummary playlist,
    required int offset,
    required int size,
  }) => _DetailOperation(
    firstOpaqueId,
    secondOpaqueId,
    secondTitle,
    durationSeconds,
    artworkUri,
    albumTitle,
    album,
    artists,
  );
}

class _DetailOperation implements PlaylistTrackPageLoadOperation {
  const _DetailOperation(
    this.firstOpaqueId,
    this.secondOpaqueId,
    this.secondTitle,
    this.durationSeconds,
    this.artworkUri,
    this.albumTitle,
    this.album,
    this.artists,
  );

  final String firstOpaqueId;
  final String secondOpaqueId;
  final String secondTitle;
  final int? durationSeconds;
  final String? artworkUri;
  final String? albumTitle;
  final AlbumSummary? album;
  final List<ArtistSummary> artists;

  @override
  bool cancel() => true;

  @override
  Future<PlaylistTrackPageResult> run() async => PlaylistTrackPageResult(
    nextOffset: 2,
    total: 2,
    tracks: [
      PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: firstOpaqueId,
        title: 'First track',
        artistNames: const ['Fixture artist'],
        artists: artists,
        albumTitle: albumTitle,
        album: album,
        durationSeconds: durationSeconds,
        artworkUri: artworkUri,
      ),
      PlaylistTrackSummary(
        providerId: 'qq-music',
        opaqueId: secondOpaqueId,
        title: secondTitle,
        artistNames: const ['Fixture artist'],
        artists: artists,
        albumTitle: albumTitle,
        album: album,
        durationSeconds: durationSeconds,
        artworkUri: artworkUri,
      ),
    ],
  );
}

TrackCommentSummary _comment(String id, String content, {String? avatarUri}) =>
    TrackCommentSummary(
      providerId: 'qq-music',
      opaqueId: 'comment:$id',
      authorDisplayName: 'Author $id',
      authorAvatarUri: avatarUri,
      content: content,
      publishedAtUnixSeconds: 1700000000,
      praiseCount: 8,
    );

class _FakeCommentGateway implements TrackCommentGateway {
  _FakeCommentGateway(this.operations);

  final List<_ImmediateCommentOperation> operations;
  final List<(String, int, int)> requests = [];
  int next = 0;

  @override
  TrackCommentPageLoadOperation beginLoad({
    required PlaylistTrackSummary track,
    required int offset,
    required int size,
  }) {
    requests.add((track.opaqueId, offset, size));
    return operations[next++];
  }
}

class _ImmediateCommentOperation implements TrackCommentPageLoadOperation {
  const _ImmediateCommentOperation(this.result);

  final TrackCommentPageResult result;

  @override
  bool cancel() => true;

  @override
  Future<TrackCommentPageResult> run() async => result;
}

MediaResolutionResult _success(String vkey) => MediaResolutionResult(
  source: ResolvedPlaybackSource(
    uri: Uri.parse('https://audio.example.test/source.mp3?vkey=$vkey'),
    format: PlaybackAudioFormat.mp3,
    quality: PlaybackAudioQuality.standard,
    validForSeconds: 7200,
  ),
);

MediaResolutionResult _qualitySuccess(
  String vkey, {
  required PlaybackAudioFormat format,
  required PlaybackAudioQuality quality,
}) => MediaResolutionResult(
  source: ResolvedPlaybackSource(
    uri: Uri.parse('https://audio.example.test/source?vkey=$vkey'),
    format: format,
    quality: quality,
    validForSeconds: 7200,
  ),
);

LyricLoadResult _lyricSuccess(String text) => LyricLoadResult(
  lyrics: SynchronizedLyrics([
    SynchronizedLyricLine(
      text: text,
      startMs: 1000,
      durationMs: 1500,
      segments: const [],
    ),
  ]),
);

LyricLoadResult _lyricAuxiliarySuccess() => LyricLoadResult(
  lyrics: SynchronizedLyrics([
    SynchronizedLyricLine(
      text: 'fixture original',
      startMs: 1000,
      durationMs: 1500,
      translation: 'fixture translation',
      romanization: 'fixture pronunciation',
      segments: const [],
    ),
  ]),
);

class _FakeMediaGateway implements MediaResolutionGateway {
  _FakeMediaGateway(this.operations);

  final List<MediaResolutionOperation> operations;
  final List<(String, String)> requests = [];
  int _next = 0;

  @override
  MediaResolutionOperation beginResolution({
    required String providerId,
    required String opaqueTrackId,
  }) {
    requests.add((providerId, opaqueTrackId));
    return operations[_next++];
  }
}

class _ImmediateMediaOperation implements MediaResolutionOperation {
  const _ImmediateMediaOperation(this.result);

  final MediaResolutionResult result;

  @override
  bool cancel() => true;

  @override
  Future<MediaResolutionResult> run() async => result;
}

class _FakeLyricGateway implements LyricGateway {
  _FakeLyricGateway(LyricLoadResult result) : results = [result];

  _FakeLyricGateway.scripted(this.results);

  final List<LyricLoadResult> results;
  final List<(String, String)> requests = [];
  int _next = 0;

  @override
  LyricLoadOperation beginLoad({
    required String providerId,
    required String opaqueTrackId,
  }) {
    requests.add((providerId, opaqueTrackId));
    final result = results.length == 1 ? results.single : results[_next++];
    return _ImmediateLyricOperation(result);
  }
}

class _ImmediateLyricOperation implements LyricLoadOperation {
  const _ImmediateLyricOperation(this.result);

  final LyricLoadResult result;

  @override
  bool cancel() => true;

  @override
  Future<LyricLoadResult> run() async => result;
}

class _PendingMediaOperation implements MediaResolutionOperation {
  _PendingMediaOperation(this.result);

  final Future<MediaResolutionResult> result;
  final Completer<void> started = Completer<void>();

  @override
  bool cancel() => true;

  @override
  Future<MediaResolutionResult> run() {
    started.complete();
    return result;
  }
}

class _FakeAudioEngine implements ForegroundAudioEngine {
  _FakeAudioEngine(this.sessions);

  final List<ForegroundAudioSession> sessions;
  final List<Uri> requestedUris = [];
  final List<ForegroundAudioFormat> requestedFormats = [];
  int _next = 0;

  @override
  Future<void> dispose() async {}

  @override
  Future<ForegroundAudioSession> loadRemote(
    Uri source, {
    ForegroundAudioFormat format = ForegroundAudioFormat.mp3,
  }) async {
    requestedUris.add(source);
    requestedFormats.add(format);
    return sessions[_next++];
  }
}

class _MemorySettingsStorage implements AppSettingsDocumentStorage {
  String? document;

  @override
  Future<void> delete() async => document = null;

  @override
  Future<String?> read() async => document;

  @override
  Future<void> write(String document) async => this.document = document;
}

class _FakeAudioSession implements ForegroundAudioSession {
  final StreamController<ForegroundAudioState> _states =
      StreamController<ForegroundAudioState>.broadcast();
  final StreamController<ForegroundAudioFailure> _failures =
      StreamController<ForegroundAudioFailure>.broadcast();
  final StreamController<int> _positions = StreamController<int>.broadcast();
  final List<int> seekPositions = [];
  final List<double> volumes = [];
  int stopCalls = 0;

  @override
  Stream<ForegroundAudioState> get states => _states.stream;

  @override
  Stream<ForegroundAudioFailure> get failures => _failures.stream;

  @override
  Stream<int> get positionMs => _positions.stream;

  @override
  Future<void> play() async => _states.add(ForegroundAudioState.playing);

  @override
  Future<void> pause() async => _states.add(ForegroundAudioState.paused);

  @override
  Future<void> seekToMs(int positionMs) async {
    seekPositions.add(positionMs);
    _positions.add(positionMs);
  }

  @override
  Future<void> setVolume(double volume) async {
    volumes.add(volume);
  }

  @override
  Future<void> stop() async {
    stopCalls += 1;
    _states.add(ForegroundAudioState.stopped);
  }

  @override
  Future<void> dispose() async {
    await _states.close();
    await _failures.close();
    await _positions.close();
  }

  void emitState(ForegroundAudioState state) => _states.add(state);

  void emitPosition(int positionMs) => _positions.add(positionMs);
}

class _AuditQueue extends _WidgetQueueGateway {
  int rewinds = 0, advances = 0;
  @override
  PlaybackQueueResult advance() {
    advances++;
    return super.advance();
  }

  @override
  PlaybackQueueResult rewind() {
    rewinds++;
    return super.rewind();
  }
}

class _AuditAudioSession extends _FakeAudioSession {
  int pauses = 0;
  int plays = 0;
  @override
  Future<void> play() {
    plays++;
    return super.play();
  }

  @override
  Future<void> pause() {
    pauses++;
    return super.pause();
  }
}

class _AuditNavObserver extends NavigatorObserver {
  int pushes = 0;
  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    pushes++;
  }
}

class _LikeMembershipGateway implements PlaylistDetailGateway {
  _LikeMembershipGateway(this.operations);

  final List<PlaylistTrackPageLoadOperation> operations;
  int _next = 0;
  int get requestCount => _next;

  @override
  PlaylistTrackPageLoadOperation beginLoad({
    required UserPlaylistSummary playlist,
    required int offset,
    required int size,
  }) => operations[_next++];
}

class _LikePendingPage implements PlaylistTrackPageLoadOperation {
  const _LikePendingPage(this.completer);

  final Completer<PlaylistTrackPageResult> completer;

  @override
  bool cancel() => true;

  @override
  Future<PlaylistTrackPageResult> run() => completer.future;
}

class _LikeMutationGateway implements TrackLikeGateway {
  int runCount = 0;

  @override
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  }) => _LikeMutationOperation(this, desiredState);
}

class _LikeMutationOperation implements TrackLikeMutationOperation {
  const _LikeMutationOperation(this.owner, this.desiredState);

  final _LikeMutationGateway owner;
  final TrackLikeState desiredState;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeMutationResult> run() async {
    owner.runCount += 1;
    return TrackLikeMutationResult(confirmedState: desiredState);
  }
}

class _WidgetDirectStatusGateway implements TrackLikeStatusGateway {
  _WidgetDirectStatusGateway(this.operations);

  final List<TrackLikeStatusOperation> operations;
  final List<(String, String, bool)> requests = [];
  int _next = 0;

  @override
  TrackLikeStatusOperation beginLookup({
    required String providerId,
    required String opaqueTrackId,
    bool bypassCache = false,
  }) {
    requests.add((providerId, opaqueTrackId, bypassCache));
    return operations[_next++];
  }
}

class _WidgetPendingDirectStatusOp implements TrackLikeStatusOperation {
  const _WidgetPendingDirectStatusOp(this.completer);

  final Completer<TrackLikeStatusResult> completer;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeStatusResult> run() => completer.future;
}

class _WidgetConfigurableLikeMutationGateway implements TrackLikeGateway {
  _WidgetConfigurableLikeMutationGateway(this.result);

  final TrackLikeMutationResult result;
  int runCount = 0;

  @override
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  }) => _WidgetConfigurableLikeMutationOperation(this);
}

class _WidgetConfigurableLikeMutationOperation
    implements TrackLikeMutationOperation {
  const _WidgetConfigurableLikeMutationOperation(this.owner);

  final _WidgetConfigurableLikeMutationGateway owner;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeMutationResult> run() async {
    owner.runCount += 1;
    return owner.result;
  }
}
