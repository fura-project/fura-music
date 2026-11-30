import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/semantics.dart';
import 'package:flutterustmusic/fura_toast.dart';
import 'package:flutterustmusic/album/album_gateway.dart';
import 'package:flutterustmusic/artist/artist_gateway.dart';
import 'package:flutterustmusic/catalog/music_artwork_network.dart';
import 'package:flutterustmusic/catalog/music_artwork_placeholder.dart';
import 'package:flutterustmusic/library/playlist_detail_gateway.dart';
import 'package:flutterustmusic/library/track_like_presentation_controller.dart';
import 'package:flutterustmusic/l10n/app_localizations.dart';
import 'package:flutterustmusic/l10n/app_localizations_context.dart';
import 'package:flutterustmusic/playback/expanded_now_playing_navigation.dart';
import 'package:flutterustmusic/playback/media_resolution_gateway.dart';
import 'package:flutterustmusic/playback/playback_queue_gateway.dart';
import 'package:flutterustmusic/playback/playback_queue_panel.dart';
import 'package:flutterustmusic/playback/playback_quality.dart';
import 'package:flutterustmusic/playback/playback_shortcuts.dart';
import 'package:flutterustmusic/playback/queue_playback_controller.dart';
import 'package:flutterustmusic/playback/track_playback_controller.dart';
import 'package:flutterustmusic/provider_presentation.dart';
import 'package:flutterustmusic/settings/app_settings.dart';
import 'package:flutterustmusic/theme/material_theme.dart';

const _desktopNowPlayingHeight = 88.0;
const _desktopNowPlayingVerticalInset = 8.0;
const _mobileNowPlayingHeight = 68.0;

typedef PlaybackQualityPreferenceChanged = Future<void> Function(
  AppPlaybackQualityPreference preference,
);
typedef LyricAuxiliaryModeChanged = Future<bool> Function(
  LyricAuxiliaryMode mode,
);

/// Presentation-only callbacks for opening already-validated catalog context
/// from the retained now-playing experience. The authenticated page owns the
/// actual retained overlays and return semantics.
class NowPlayingCatalogNavigation extends InheritedWidget {
  const NowPlayingCatalogNavigation({
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required super.child,
    super.key,
  });

  final ValueChanged<AlbumSummary> onOpenAlbum;
  final ValueChanged<ArtistSummary> onOpenArtist;

  static NowPlayingCatalogNavigation? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<NowPlayingCatalogNavigation>();

  @override
  bool updateShouldNotify(NowPlayingCatalogNavigation oldWidget) =>
      onOpenAlbum != oldWidget.onOpenAlbum ||
      onOpenArtist != oldWidget.onOpenArtist;
}

class NowPlayingBar extends StatelessWidget {
  const NowPlayingBar({
    required this.controller,
    required this.onSignInAgain,
    this.qualityPreference,
    this.onQualityPreferenceChanged,
    this.lyricAuxiliaryMode,
    this.onLyricAuxiliaryModeChanged,
    super.key,
  }) : _expanded = false;

  const NowPlayingBar.expanded({
    required this.controller,
    required this.onSignInAgain,
    this.qualityPreference,
    this.onQualityPreferenceChanged,
    this.lyricAuxiliaryMode,
    this.onLyricAuxiliaryModeChanged,
    super.key,
  }) : _expanded = true;

  final QueuePlaybackController controller;
  final VoidCallback onSignInAgain;
  final AppPlaybackQualityPreference? qualityPreference;
  final PlaybackQualityPreferenceChanged? onQualityPreferenceChanged;
  final LyricAuxiliaryMode? lyricAuxiliaryMode;
  final LyricAuxiliaryModeChanged? onLyricAuxiliaryModeChanged;
  final bool _expanded;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: controller.stateListenable,
    builder: (context, _) {
      final track = controller.current;
      if (track == null) {
        return _presenceTransition(
          context,
          const SizedBox.shrink(key: ValueKey('now-playing-empty')),
        );
      }
      final playback = controller.playback;
      final authenticationFailure = playback.requiresAuthentication;
      final error =
          controller.failure != null ||
          playback.stage == TrackPlaybackStage.resolutionError ||
          playback.stage == TrackPlaybackStage.engineError;
      final expandedNavigation = ExpandedNowPlayingNavigation.maybeOf(context);
      final Widget bar;
      if (_expanded) {
        bar = _ExpandedPlaybackControls(
          controller: controller,
          track: track,
          authenticationFailure: authenticationFailure,
          onSignInAgain: onSignInAgain,
          qualityPreference: qualityPreference,
          onQualityPreferenceChanged: onQualityPreferenceChanged,
          lyricAuxiliaryMode: lyricAuxiliaryMode,
          onLyricAuxiliaryModeChanged: onLyricAuxiliaryModeChanged,
        );
      } else if (MediaQuery.sizeOf(context).width < 640) {
        bar = _CompactNowPlayingBar(
          controller: controller,
          track: track,
          authenticationFailure: authenticationFailure,
          error: error,
          onSignInAgain: onSignInAgain,
          onOpenExpanded: expandedNavigation?.onOpen,
        );
      } else {
        final editorial = context.editorialTheme;
        bar = SafeArea(
          top: false,
          child: DecoratedBox(
            position: DecorationPosition.foreground,
            decoration: BoxDecoration(
              border: editorial.isEditorial
                  ? Border(top: BorderSide(color: editorial.hairline))
                  : null,
            ),
            child: Material(
              color: editorial.isEditorial
                  ? editorial.paperCanvas
                  : Theme.of(context).colorScheme.surfaceContainer,
              elevation: editorial.isEditorial ? 0 : 3,
              child: SizedBox(
                key: const ValueKey('now-playing-desktop-bar'),
                height: _desktopNowPlayingHeight,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(
                    16,
                    _desktopNowPlayingVerticalInset,
                    12,
                    _desktopNowPlayingVerticalInset,
                  ),
                  child: _DesktopNowPlayingLayout(
                    controller: controller,
                    track: track,
                    authenticationFailure: authenticationFailure,
                    error: error,
                    onSignInAgain: onSignInAgain,
                    onOpenExpanded: expandedNavigation?.onOpen,
                    qualityPreference: qualityPreference,
                    onQualityPreferenceChanged: onQualityPreferenceChanged,
                  ),
                ),
              ),
            ),
          ),
        );
      }
      return _presenceTransition(
        context,
        KeyedSubtree(key: const ValueKey('now-playing-present'), child: bar),
      );
    },
  );

  Widget _presenceTransition(BuildContext context, Widget child) =>
      AnimatedSwitcher(
        key: const ValueKey('now-playing-presence-transition'),
        duration: MediaQuery.disableAnimationsOf(context)
            ? Duration.zero
            : const Duration(milliseconds: 320),
        switchInCurve: Easing.emphasizedDecelerate,
        switchOutCurve: Easing.emphasizedAccelerate,
        transitionBuilder: (child, animation) {
          if (child.key != const ValueKey('now-playing-present')) return child;
          return ClipRect(
            child: SizeTransition(
              sizeFactor: animation,
              alignment: Alignment.bottomCenter,
              child: FadeTransition(
                opacity: animation,
                child: SlideTransition(
                  position: Tween<Offset>(
                    begin: const Offset(0, 0.22),
                    end: Offset.zero,
                  ).animate(animation),
                  child: child,
                ),
              ),
            ),
          );
        },
        child: child,
      );
}

class _CompactNowPlayingBar extends StatelessWidget {
  const _CompactNowPlayingBar({
    required this.controller,
    required this.track,
    required this.authenticationFailure,
    required this.error,
    required this.onSignInAgain,
    required this.onOpenExpanded,
  });

  final QueuePlaybackController controller;
  final PlaylistTrackSummary track;
  final bool authenticationFailure;
  final bool error;
  final VoidCallback onSignInAgain;
  final VoidCallback? onOpenExpanded;

  @override
  Widget build(BuildContext context) {
    final playback = controller.playback;
    final colors = Theme.of(context).colorScheme;
    final onOpenExpanded = this.onOpenExpanded;
    final row = LayoutBuilder(
      builder: (context, constraints) {
        const controlExtent = 40.0;
        // The outer compact surface already consumes 24 px of viewport inset.
        // A 390 px phone therefore offers roughly 366 px here; keep Queue at
        // that size, but move it into Expanded Now Playing at 360 px and below.
        final showQueue = constraints.maxWidth >= 360;
        return SizedBox(
          height: _mobileNowPlayingHeight,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10),
            child: Row(
              children: [
                Expanded(
                  child: Builder(
                    builder: (context) {
                      final identity = Row(
                        children: [
                          _NowPlayingArtwork(
                            track: track,
                            stage: playback.stage,
                            dimension: 48,
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: _TrackInfo(
                              track: track,
                              status: _statusCopy(context.l10n, controller),
                              error: error,
                              compact: true,
                            ),
                          ),
                        ],
                      );
                      if (onOpenExpanded == null) return identity;
                      return Tooltip(
                        message: context.l10n.playbackOpenNowPlaying,
                        child: Semantics(
                          key: const ValueKey('now-playing-open-expanded'),
                          button: true,
                          container: true,
                          explicitChildNodes: true,
                          label: context.l10n.playbackOpenNowPlayingFor(
                            track.title,
                          ),
                          onTap: onOpenExpanded,
                          child: identity,
                        ),
                      );
                    },
                  ),
                ),
                _CompactControlHitRegion(
                  child: IconButton(
                    key: const ValueKey('now-playing-previous'),
                    tooltip: context.l10n.playbackPrevious,
                    onPressed: !authenticationFailure && controller.hasPrevious
                        ? () => unawaited(controller.rewind())
                        : null,
                    constraints: const BoxConstraints.tightFor(
                      width: controlExtent,
                      height: controlExtent,
                    ),
                    padding: EdgeInsets.zero,
                    icon: const Icon(Icons.skip_previous_rounded),
                  ),
                ),
                if (authenticationFailure)
                  _CompactControlHitRegion(
                    child: IconButton.filled(
                      key: const ValueKey('now-playing-sign-in-again'),
                      tooltip: context.l10n.playbackSignIn,
                      onPressed: onSignInAgain,
                      constraints: const BoxConstraints.tightFor(
                        width: 42,
                        height: 42,
                      ),
                      icon: const Icon(Icons.login_rounded),
                    ),
                  )
                else
                  _CompactControlHitRegion(
                    child: IconButton.filled(
                      key: const ValueKey('now-playing-primary-action'),
                      tooltip: _primaryTooltip(context.l10n, playback.stage),
                      onPressed: playback.canActivate
                          ? () => unawaited(controller.activateCurrent())
                          : null,
                      constraints: const BoxConstraints.tightFor(
                        width: 42,
                        height: 42,
                      ),
                      icon: Icon(_primaryIcon(playback.stage)),
                    ),
                  ),
                _CompactControlHitRegion(
                  child: IconButton(
                    key: const ValueKey('now-playing-next'),
                    tooltip: context.l10n.playbackNext,
                    onPressed: !authenticationFailure && controller.hasNext
                        ? () => unawaited(controller.advance())
                        : null,
                    constraints: const BoxConstraints.tightFor(
                      width: controlExtent,
                      height: controlExtent,
                    ),
                    padding: EdgeInsets.zero,
                    icon: const Icon(Icons.skip_next_rounded),
                  ),
                ),
                if (showQueue)
                  _CompactControlHitRegion(
                    child: _QueueButton(
                      controller: controller,
                      dimension: controlExtent,
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    );
    final editorial = context.editorialTheme;
    final compactRadius = editorial.isEditorial
        ? const BorderRadius.all(Radius.circular(6))
        : BorderRadius.circular(28);
    return SafeArea(
      top: false,
      bottom: false,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
        child: Material(
          key: const ValueKey('now-playing-compact-layout'),
          color: editorial.isEditorial
              ? editorial.paperCanvas
              : colors.surfaceContainerHigh,
          elevation: 0,
          shape: RoundedRectangleBorder(
            borderRadius: compactRadius,
            side: editorial.isEditorial
                ? BorderSide(color: editorial.hairline)
                : BorderSide.none,
          ),
          clipBehavior: Clip.antiAlias,
          child: onOpenExpanded == null
              ? row
              : InkWell(
                  onTap: onOpenExpanded,
                  excludeFromSemantics: true,
                  borderRadius: compactRadius,
                  child: row,
                ),
        ),
      ),
    );
  }
}

// Even a disabled button owns its pointer region. Enabled standard buttons
// win the inner gesture arena; the fallback only consumes disabled-region taps.
class _CompactControlHitRegion extends StatelessWidget {
  const _CompactControlHitRegion({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    excludeFromSemantics: true,
    onTap: () {},
    child: child,
  );
}

class _TrackLikeButton extends StatefulWidget {
  const _TrackLikeButton({
    required this.track,
    this.dimension = 40,
    this.trailingSpacing = 0,
  });

  final PlaylistTrackSummary track;
  final double dimension;
  final double trailingSpacing;

  @override
  State<_TrackLikeButton> createState() => _TrackLikeButtonState();
}

class _TrackLikeButtonState extends State<_TrackLikeButton> {
  TrackLikePresentationController? _controller;
  String? _scheduledIdentity;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final controller = TrackLikeActionScope.maybeOf(context);
    if (!identical(_controller, controller)) {
      _controller?.removeListener(_changed);
      _controller = controller;
      _scheduledIdentity = null;
      controller?.addListener(_changed);
    }
    _scheduleResolve(controller);
  }

  @override
  void didUpdateWidget(_TrackLikeButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.track.providerId != widget.track.providerId ||
        oldWidget.track.opaqueId != widget.track.opaqueId) {
      _scheduleResolve(_controller);
    }
  }

  void _scheduleResolve(TrackLikePresentationController? controller) {
    if (controller == null) return;
    final identity = '${widget.track.providerId}\u0000${widget.track.opaqueId}';
    if (_scheduledIdentity == identity) return;
    _scheduledIdentity = identity;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && identical(_controller, controller)) {
        unawaited(controller.resolve(widget.track));
      }
    });
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    _controller?.removeListener(_changed);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final controller = _controller;
    if (controller == null) return const SizedBox.shrink();
    final state = controller.stateFor(widget.track);
    if (state == AuthoritativeTrackLikeState.unavailable) {
      return const SizedBox.shrink();
    }
    final liked = state == AuthoritativeTrackLikeState.liked;
    final confirming = state == AuthoritativeTrackLikeState.confirming;
    final pending =
        state == AuthoritativeTrackLikeState.loading ||
        confirming ||
        controller.mutations.isTrackPending(widget.track);
    final membershipUnknown = state == AuthoritativeTrackLikeState.unknown;
    final button = IconButton(
      key: const ValueKey('now-playing-track-like'),
      tooltip: confirming
          ? context.l10n.libraryTrackLikeConfirming
          : membershipUnknown
          ? context.l10n.commonRetry
          : liked
          ? context.l10n.libraryUnlikeTrack
          : context.l10n.libraryLikeTrack,
      isSelected: liked,
      style: _toggleControlButtonStyle(context, selected: liked),
      onPressed: pending
          ? null
          : membershipUnknown
          ? () => unawaited(controller.retryResolve(widget.track))
          : () => unawaited(
              performTrackLikeAction(
                context: context,
                track: widget.track,
                liked: !liked,
              ),
            ),
      constraints: BoxConstraints.tightFor(
        width: widget.dimension,
        height: widget.dimension,
      ),
      padding: EdgeInsets.zero,
      icon: pending
          ? SizedBox.square(
              dimension: 18,
              child: CircularProgressIndicator(
                strokeWidth: 2.25,
                color: Theme.of(context).colorScheme.onSurfaceVariant,
              ),
            )
          : Icon(
              liked ? Icons.favorite_rounded : Icons.favorite_border_rounded,
            ),
    );
    if (widget.trailingSpacing <= 0) return button;
    return Padding(
      padding: EdgeInsetsDirectional.only(end: widget.trailingSpacing),
      child: button,
    );
  }
}

class _DesktopNowPlayingLayout extends StatelessWidget {
  const _DesktopNowPlayingLayout({
    required this.controller,
    required this.track,
    required this.authenticationFailure,
    required this.error,
    required this.onSignInAgain,
    required this.onOpenExpanded,
    required this.qualityPreference,
    required this.onQualityPreferenceChanged,
  });

  static const _secondaryControlExtent = 40.0;
  static const _primaryControlExtent = 48.0;
  static const _preferredControlGap = 8.0;

  final QueuePlaybackController controller;
  final PlaylistTrackSummary track;
  final bool authenticationFailure;
  final bool error;
  final VoidCallback onSignInAgain;
  final VoidCallback? onOpenExpanded;
  final AppPlaybackQualityPreference? qualityPreference;
  final PlaybackQualityPreferenceChanged? onQualityPreferenceChanged;

  @override
  Widget build(BuildContext context) {
    final playback = controller.playback;
    const innerBarHeight =
        _desktopNowPlayingHeight - (2 * _desktopNowPlayingVerticalInset);
    final trackIdentity = Row(
      key: const ValueKey('now-playing-track-zone'),
      children: [
        _NowPlayingArtwork(track: track, stage: playback.stage, dimension: 56),
        const SizedBox(width: 12),
        Expanded(
          child: _TrackInfo(
            track: track,
            status: _statusCopy(context.l10n, controller),
            error: error,
          ),
        ),
        const SizedBox(width: 16),
      ],
    );
    final onOpenExpanded = this.onOpenExpanded;
    final interactiveTrackIdentity = onOpenExpanded == null
        ? trackIdentity
        : Tooltip(
            message: context.l10n.playbackOpenNowPlaying,
            child: Semantics(
              key: const ValueKey('now-playing-open-expanded'),
              button: true,
              container: true,
              explicitChildNodes: true,
              label: context.l10n.playbackOpenNowPlayingFor(track.title),
              onTap: onOpenExpanded,
              child: InkWell(
                borderRadius: context.isEditorialTheme
                    ? context.editorialTheme.controlRadius
                    : BorderRadius.circular(12),
                onTap: onOpenExpanded,
                excludeFromSemantics: true,
                child: trackIdentity,
              ),
            ),
          );
    final likeController = TrackLikeActionScope.maybeOf(context);
    final hasQuality =
        qualityPreference != null && onQualityPreferenceChanged != null;
    final hasLike =
        likeController != null &&
        likeController.stateFor(track) !=
            AuthoritativeTrackLikeState.unavailable;
    final visibleUtilityCount = (hasQuality ? 1 : 0) + (hasLike ? 1 : 0) + 2;

    return IconButtonTheme(
      data: const IconButtonThemeData(
        style: ButtonStyle(
          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          visualDensity: VisualDensity.standard,
        ),
      ),
      child: SizedBox(
        key: const ValueKey('now-playing-desktop-layout'),
        height: innerBarHeight,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.center,
          children: [
            Expanded(flex: 3, child: interactiveTrackIdentity),
            Expanded(
              flex: 5,
              child: LayoutBuilder(
                builder: (context, transportConstraints) {
                  final controls = _transportControls(
                    context,
                    controller,
                    authenticationFailure,
                    onSignInAgain,
                    prominentPrimary: true,
                    prominentPrimarySize: _primaryControlExtent,
                    buttonSize: _secondaryControlExtent,
                  );
                  final gapCount = math.max(1, controls.length - 1);
                  final baseExtent =
                      ((controls.length - 1) * _secondaryControlExtent) +
                      _primaryControlExtent;
                  final transportSpacing =
                      ((transportConstraints.maxWidth - baseExtent) / gapCount)
                          .clamp(0.0, _preferredControlGap)
                          .toDouble();
                  final spacedTransport = <Widget>[];
                  for (final control in controls) {
                    if (spacedTransport.isNotEmpty) {
                      spacedTransport.add(SizedBox(width: transportSpacing));
                    }
                    spacedTransport.add(control);
                  }
                  final maxTransportHeight = playback.durationMs != null
                      ? _primaryControlExtent
                      : innerBarHeight;
                  return Column(
                    key: const ValueKey('now-playing-transport-zone'),
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxWidth: transportConstraints.maxWidth,
                          maxHeight: maxTransportHeight,
                        ),
                        child: FittedBox(
                          fit: BoxFit.scaleDown,
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            crossAxisAlignment: CrossAxisAlignment.center,
                            children: spacedTransport,
                          ),
                        ),
                      ),
                      _PlaybackProgress(
                        controller: playback,
                        track: track,
                        dense: true,
                      ),
                    ],
                  );
                },
              ),
            ),
            Expanded(
              flex: 3,
              child: LayoutBuilder(
                builder: (context, utilityConstraints) {
                  final utilityGapCount = math.max(1, visibleUtilityCount - 1);
                  final utilityBaseExtent =
                      visibleUtilityCount * _secondaryControlExtent;
                  final utilitySpacing =
                      ((utilityConstraints.maxWidth - utilityBaseExtent) /
                              utilityGapCount)
                          .clamp(0.0, _preferredControlGap)
                          .toDouble();
                  return Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: FittedBox(
                      fit: BoxFit.scaleDown,
                      alignment: AlignmentDirectional.centerEnd,
                      child: Row(
                        key: const ValueKey('now-playing-utility-zone'),
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (qualityPreference case final preference?)
                            if (onQualityPreferenceChanged
                                case final onChanged?)
                              Padding(
                                padding: EdgeInsetsDirectional.only(
                                  end: utilitySpacing,
                                ),
                                child: _PlaybackQualityButton(
                                  preference: preference,
                                  actualQuality: playback.resolvedQuality,
                                  onChanged: onChanged,
                                  dimension: _secondaryControlExtent,
                                ),
                              ),
                          _TrackLikeButton(
                            track: track,
                            dimension: _secondaryControlExtent,
                            trailingSpacing: utilitySpacing,
                          ),
                          _VolumeButton(
                            controller: controller,
                            dimension: _secondaryControlExtent,
                          ),
                          SizedBox(width: utilitySpacing),
                          _QueueButton(
                            controller: controller,
                            dimension: _secondaryControlExtent,
                          ),
                        ],
                      ),
                    ),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ExpandedPlaybackControls extends StatelessWidget {
  const _ExpandedPlaybackControls({
    required this.controller,
    required this.track,
    required this.authenticationFailure,
    required this.onSignInAgain,
    required this.qualityPreference,
    required this.onQualityPreferenceChanged,
    required this.lyricAuxiliaryMode,
    required this.onLyricAuxiliaryModeChanged,
  });

  final QueuePlaybackController controller;
  final PlaylistTrackSummary track;
  final bool authenticationFailure;
  final VoidCallback onSignInAgain;
  final AppPlaybackQualityPreference? qualityPreference;
  final PlaybackQualityPreferenceChanged? onQualityPreferenceChanged;
  final LyricAuxiliaryMode? lyricAuxiliaryMode;
  final LyricAuxiliaryModeChanged? onLyricAuxiliaryModeChanged;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final playback = controller.playback;
    final status = _statusCopy(context.l10n, controller);
    final error =
        controller.failure != null ||
        playback.stage == TrackPlaybackStage.resolutionError ||
        playback.stage == TrackPlaybackStage.engineError;
    final statusWidget = Semantics(
      container: true,
      liveRegion: true,
      label: status,
      excludeSemantics: true,
      child: Text(
        status,
        key: const ValueKey('now-playing-status'),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: theme.textTheme.bodySmall?.copyWith(
          color: error
              ? theme.colorScheme.error
              : theme.colorScheme.onSurfaceVariant,
        ),
      ),
    );
    final editorial = context.editorialTheme;
    return SafeArea(
      top: false,
      child: Material(
        key: const ValueKey('expanded-now-playing-controls'),
        color: editorial.isEditorial
            ? editorial.paperCanvas
            : theme.colorScheme.surfaceContainer,
        elevation: editorial.isEditorial ? 0 : 3,
        shape: editorial.isEditorial
            ? Border(top: BorderSide(color: editorial.hairline))
            : null,
        child: Padding(
          padding: const EdgeInsets.only(top: 6, bottom: 8),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 16, end: 12),
                child: _PlaybackProgress(controller: playback, track: track),
              ),
              const SizedBox(height: 2),
              LayoutBuilder(
                builder: (context, constraints) {
                  if (constraints.maxWidth < 600) {
                    return Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Padding(
                          padding: const EdgeInsetsDirectional.only(
                            start: 16,
                            end: 12,
                          ),
                          child: Row(
                            children: [
                              Expanded(child: statusWidget),
                              _TrackLikeButton(track: track),
                            ],
                          ),
                        ),
                        _CompactExpandedPlaybackControls(
                          controller: controller,
                          track: track,
                          authenticationFailure: authenticationFailure,
                          onSignInAgain: onSignInAgain,
                          qualityPreference: qualityPreference,
                          onQualityPreferenceChanged:
                              onQualityPreferenceChanged,
                          lyricAuxiliaryMode: lyricAuxiliaryMode,
                          onLyricAuxiliaryModeChanged:
                              onLyricAuxiliaryModeChanged,
                        ),
                      ],
                    );
                  }
                  final innerWidth = constraints.maxWidth - 28;
                  final secondaryButtonSize = innerWidth < 680 ? 40.0 : 48.0;
                  final primaryButtonSize = innerWidth < 680 ? 48.0 : 56.0;
                  final transport = _transportControls(
                    context,
                    controller,
                    authenticationFailure,
                    onSignInAgain,
                    prominentPrimary: true,
                    prominentPrimarySize: primaryButtonSize,
                    buttonSize: secondaryButtonSize,
                  );
                  final utilities = <Widget>[
                    if (lyricAuxiliaryMode case final mode?)
                      if (onLyricAuxiliaryModeChanged case final onChanged?)
                        _LyricAuxiliaryButton(
                          mode: mode,
                          hasTranslation:
                              controller.lyrics?.lyrics?.hasTranslation ??
                              false,
                          hasRomanization:
                              controller.lyrics?.lyrics?.hasRomanization ??
                              false,
                          onChanged: onChanged,
                          dimension: secondaryButtonSize,
                        ),
                    if (qualityPreference case final preference?)
                      if (onQualityPreferenceChanged case final onChanged?)
                        _PlaybackQualityButton(
                          preference: preference,
                          actualQuality: playback.resolvedQuality,
                          onChanged: onChanged,
                          dimension: secondaryButtonSize,
                        ),
                    _VolumeButton(
                      controller: controller,
                      dimension: secondaryButtonSize,
                    ),
                    _QueueButton(
                      controller: controller,
                      dimension: secondaryButtonSize,
                    ),
                  ];
                  final transportWidth =
                      ((transport.length - 1) * secondaryButtonSize) +
                      primaryButtonSize;
                  final maxLeadingWidth = math
                      .max(0.0, (innerWidth - transportWidth) / 2 - 8)
                      .toDouble();
                  return Padding(
                    padding: const EdgeInsetsDirectional.only(
                      start: 16,
                      end: 12,
                    ),
                    child: IconButtonTheme(
                      data: const IconButtonThemeData(
                        style: ButtonStyle(
                          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                        ),
                      ),
                      child: SizedBox(
                        key: const ValueKey(
                          'expanded-now-playing-wide-controls',
                        ),
                        height: 56,
                        child: Stack(
                          alignment: Alignment.center,
                          children: [
                            Align(
                              alignment: AlignmentDirectional.centerStart,
                              child: ConstrainedBox(
                                constraints: BoxConstraints(
                                  maxWidth: maxLeadingWidth,
                                ),
                                child: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    _TrackLikeButton(
                                      track: track,
                                      dimension: secondaryButtonSize,
                                    ),
                                    const SizedBox(width: 4),
                                    Flexible(child: statusWidget),
                                  ],
                                ),
                              ),
                            ),
                            Row(
                              mainAxisSize: MainAxisSize.min,
                              children: transport,
                            ),
                            Align(
                              alignment: AlignmentDirectional.centerEnd,
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: utilities,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  );
                },
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _CompactExpandedPlaybackControls extends StatelessWidget {
  const _CompactExpandedPlaybackControls({
    required this.controller,
    required this.track,
    required this.authenticationFailure,
    required this.onSignInAgain,
    required this.qualityPreference,
    required this.onQualityPreferenceChanged,
    required this.lyricAuxiliaryMode,
    required this.onLyricAuxiliaryModeChanged,
  });

  static const _secondaryExtent = 40.0;
  static const _primaryExtent = 48.0;
  static const _minimumGap = 2.0;
  static const _preferredGap = 4.0;
  static const _horizontalInset = 4.0;

  final QueuePlaybackController controller;
  final PlaylistTrackSummary track;
  final bool authenticationFailure;
  final VoidCallback onSignInAgain;
  final AppPlaybackQualityPreference? qualityPreference;
  final PlaybackQualityPreferenceChanged? onQualityPreferenceChanged;
  final LyricAuxiliaryMode? lyricAuxiliaryMode;
  final LyricAuxiliaryModeChanged? onLyricAuxiliaryModeChanged;

  @override
  Widget build(BuildContext context) => SizedBox(
    key: const ValueKey('expanded-now-playing-compact-controls'),
    height: 56,
    child: LayoutBuilder(
      builder: (context, constraints) {
        final transport = _transportControls(
          context,
          controller,
          authenticationFailure,
          onSignInAgain,
          prominentPrimary: true,
          prominentPrimarySize: _primaryExtent,
          includeStop: false,
          buttonSize: _secondaryExtent,
        );
        final quality = switch ((
          qualityPreference,
          onQualityPreferenceChanged,
        )) {
          (final preference?, final onChanged?) => _PlaybackQualityButton(
            preference: preference,
            actualQuality: controller.playback.resolvedQuality,
            onChanged: onChanged,
            dimension: _secondaryExtent,
          ),
          _ => null,
        };
        final auxiliary = switch ((
          lyricAuxiliaryMode,
          onLyricAuxiliaryModeChanged,
        )) {
          (final mode?, final onChanged?) => _LyricAuxiliaryButton(
            mode: mode,
            hasTranslation: controller.lyrics?.lyrics?.hasTranslation ?? false,
            hasRomanization:
                controller.lyrics?.lyrics?.hasRomanization ?? false,
            onChanged: onChanged,
            dimension: _secondaryExtent,
          ),
          _ => null,
        };
        final combineOptions =
            constraints.maxWidth <= 360 && quality != null && auxiliary != null;
        final combinedOptions = combineOptions
            ? _PlaybackOptionsButton(
                key: constraints.maxWidth > 320
                    ? const ValueKey('now-playing-quality')
                    : const ValueKey('now-playing-lyric-auxiliary'),
                preference: qualityPreference!,
                actualQuality: controller.playback.resolvedQuality,
                onQualityChanged: onQualityPreferenceChanged!,
                lyricMode: lyricAuxiliaryMode!,
                hasTranslation:
                    controller.lyrics?.lyrics?.hasTranslation ?? false,
                hasRomanization:
                    controller.lyrics?.lyrics?.hasRomanization ?? false,
                onLyricChanged: onLyricAuxiliaryModeChanged!,
                exposeLyricKey: constraints.maxWidth > 320,
                dimension: _secondaryExtent,
              )
            : null;
        final primary = authenticationFailure
            ? IconButton.filled(
                key: const ValueKey('now-playing-sign-in-again'),
                tooltip: context.l10n.playbackSignIn,
                onPressed: onSignInAgain,
                constraints: const BoxConstraints.tightFor(
                  width: _primaryExtent,
                  height: _primaryExtent,
                ),
                icon: const Icon(Icons.login_rounded),
              )
            : transport[2];
        final leadingControls = <Widget>[
          ?combinedOptions,
          if (!combineOptions && auxiliary != null) auxiliary,
          ...transport.take(2),
        ];
        final trailingControls = <Widget>[
          transport[3],
          transport[4],
          if (!combineOptions && quality != null) quality,
          _QueueButton(controller: controller, dimension: _secondaryExtent),
        ];
        final secondaryCount = leadingControls.length + trailingControls.length;
        final gapCount = secondaryCount;
        final baseStripExtent =
            (secondaryCount * _secondaryExtent) + _primaryExtent;
        final centeredGapCapacity =
            ((constraints.maxWidth / 2) -
                _horizontalInset -
                (_primaryExtent / 2) -
                (trailingControls.length * _secondaryExtent)) /
            trailingControls.length;
        final fitGapCapacity =
            (constraints.maxWidth - (2 * _horizontalInset) - baseStripExtent) /
            gapCount;
        final gapCapacity = centeredGapCapacity < fitGapCapacity
            ? centeredGapCapacity
            : fitGapCapacity;
        final gap = gapCapacity.clamp(_minimumGap, _preferredGap).toDouble();
        final stripExtent = baseStripExtent + (gapCount * gap);
        final primaryCenterInsideStrip =
            (leadingControls.length * _secondaryExtent) +
            (leadingControls.length * gap) +
            (_primaryExtent / 2);
        final idealStart =
            (constraints.maxWidth / 2) - primaryCenterInsideStrip;
        const minimumStart = _horizontalInset;
        final maximumStart =
            constraints.maxWidth - _horizontalInset - stripExtent;
        final stripStart = idealStart
            .clamp(
              minimumStart,
              maximumStart < minimumStart ? minimumStart : maximumStart,
            )
            .toDouble();
        final controls = <Widget>[
          ...leadingControls,
          primary,
          ...trailingControls,
        ];
        final spacedControls = <Widget>[];
        for (final control in controls) {
          if (spacedControls.isNotEmpty) {
            spacedControls.add(SizedBox(width: gap));
          }
          spacedControls.add(control);
        }
        return IconButtonTheme(
          data: const IconButtonThemeData(
            style: ButtonStyle(tapTargetSize: MaterialTapTargetSize.shrinkWrap),
          ),
          child: Stack(
            key: const ValueKey('expanded-now-playing-compact-control-row'),
            clipBehavior: Clip.none,
            children: [
              PositionedDirectional(
                start: stripStart,
                top: 4,
                child: Row(
                  key: const ValueKey(
                    'expanded-now-playing-compact-control-strip',
                  ),
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: spacedControls,
                ),
              ),
            ],
          ),
        );
      },
    ),
  );
}

class _PlaybackQualityButton extends StatefulWidget {
  const _PlaybackQualityButton({
    required this.preference,
    required this.actualQuality,
    required this.onChanged,
    this.dimension = 48,
  });

  final AppPlaybackQualityPreference preference;
  final PlaybackAudioQuality? actualQuality;
  final PlaybackQualityPreferenceChanged onChanged;
  final double dimension;

  @override
  State<_PlaybackQualityButton> createState() => _PlaybackQualityButtonState();
}

class _PlaybackQualityButtonState extends State<_PlaybackQualityButton> {
  bool _saving = false;

  Future<void> _select(AppPlaybackQualityPreference preference) async {
    if (_saving || preference == widget.preference) return;
    setState(() => _saving = true);
    try {
      await widget.onChanged(preference);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tooltip = localizedPlaybackQualityTooltip(
      context.l10n,
      widget.preference,
      widget.actualQuality,
    );
    return Semantics(
      button: true,
      enabled: !_saving,
      label: tooltip,
      excludeSemantics: true,
      child: PopupMenuButton<AppPlaybackQualityPreference>(
        key: const ValueKey('now-playing-quality'),
        enabled: !_saving,
        tooltip: tooltip,
        onSelected: (value) => unawaited(_select(value)),
        itemBuilder: (context) => [
          for (final preference in AppPlaybackQualityPreference.values)
            CheckedPopupMenuItem(
              key: ValueKey('now-playing-quality-${preference.name}'),
              value: preference,
              checked: preference == widget.preference,
              child: Text(preference.localizedMenuLabel(context.l10n)),
            ),
        ],
        child: SizedBox.square(
          dimension: widget.dimension,
          child: Center(
            child: _saving
                ? const SizedBox.square(
                    dimension: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : Text(
                    widget.preference.shortLabel,
                    style: Theme.of(context).textTheme.labelLarge?.copyWith(
                      color: Theme.of(context).colorScheme.primary,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
          ),
        ),
      ),
    );
  }
}

String _lyricAuxiliaryModeLabel(
  AppLocalizations l10n,
  LyricAuxiliaryMode mode,
) => switch (mode) {
  LyricAuxiliaryMode.auto => l10n.lyricsAuxiliaryAuto,
  LyricAuxiliaryMode.translation => l10n.lyricsAuxiliaryTranslation,
  LyricAuxiliaryMode.romanization => l10n.lyricsAuxiliaryPronunciation,
  LyricAuxiliaryMode.off => l10n.lyricsAuxiliaryOff,
};

IconData _lyricAuxiliaryModeIcon(LyricAuxiliaryMode mode) => switch (mode) {
  LyricAuxiliaryMode.auto => Icons.auto_awesome_rounded,
  LyricAuxiliaryMode.translation => Icons.translate_rounded,
  LyricAuxiliaryMode.romanization => Icons.record_voice_over_rounded,
  LyricAuxiliaryMode.off => Icons.subtitles_off_rounded,
};

bool _lyricAuxiliaryModeAvailable(
  LyricAuxiliaryMode mode, {
  required bool hasTranslation,
  required bool hasRomanization,
}) => switch (mode) {
  LyricAuxiliaryMode.auto || LyricAuxiliaryMode.off => true,
  LyricAuxiliaryMode.translation => hasTranslation,
  LyricAuxiliaryMode.romanization => hasRomanization,
};

Future<void> _announceLyricAuxiliaryMode(
  BuildContext context,
  LyricAuxiliaryMode mode,
) async {
  final l10n = context.l10n;
  final message = l10n.lyricsAuxiliaryChanged(
    _lyricAuxiliaryModeLabel(l10n, mode),
  );
  final view = View.of(context);
  final direction = Directionality.of(context);
  try {
    await SemanticsService.sendAnnouncement(view, message, direction);
  } on Object {
    // Accessibility announcements are best effort and must never roll back a
    // setting that has already been persisted.
  }
}

class _LyricAuxiliaryButton extends StatefulWidget {
  const _LyricAuxiliaryButton({
    required this.mode,
    required this.hasTranslation,
    required this.hasRomanization,
    required this.onChanged,
    this.dimension = 48,
  });

  final LyricAuxiliaryMode mode;
  final bool hasTranslation;
  final bool hasRomanization;
  final LyricAuxiliaryModeChanged onChanged;
  final double dimension;

  @override
  State<_LyricAuxiliaryButton> createState() => _LyricAuxiliaryButtonState();
}

class _LyricAuxiliaryButtonState extends State<_LyricAuxiliaryButton> {
  bool _saving = false;

  Future<void> _select(LyricAuxiliaryMode mode) async {
    if (_saving || mode == widget.mode) return;
    setState(() => _saving = true);
    var saved = false;
    try {
      saved = await widget.onChanged(mode);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
    if (saved && mounted) await _announceLyricAuxiliaryMode(context, mode);
  }

  @override
  Widget build(BuildContext context) {
    final label = _lyricAuxiliaryModeLabel(context.l10n, widget.mode);
    final tooltip = context.l10n.lyricsAuxiliaryTooltip(label);
    return Semantics(
      button: true,
      enabled: !_saving,
      label: tooltip,
      excludeSemantics: true,
      child: PopupMenuButton<LyricAuxiliaryMode>(
        key: const ValueKey('now-playing-lyric-auxiliary'),
        enabled: !_saving,
        tooltip: tooltip,
        onSelected: (mode) => unawaited(_select(mode)),
        itemBuilder: (context) => [
          for (final mode in LyricAuxiliaryMode.values)
            CheckedPopupMenuItem(
              key: ValueKey('now-playing-lyric-auxiliary-${mode.name}'),
              value: mode,
              checked: mode == widget.mode,
              enabled: _lyricAuxiliaryModeAvailable(
                mode,
                hasTranslation: widget.hasTranslation,
                hasRomanization: widget.hasRomanization,
              ),
              child: ListTile(
                contentPadding: EdgeInsets.zero,
                leading: Icon(_lyricAuxiliaryModeIcon(mode)),
                title: Text(_lyricAuxiliaryModeLabel(context.l10n, mode)),
              ),
            ),
        ],
        child: SizedBox.square(
          dimension: widget.dimension,
          child: Center(
            child: _saving
                ? const SizedBox.square(
                    dimension: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : Icon(
                    _lyricAuxiliaryModeIcon(widget.mode),
                    color: Theme.of(context).colorScheme.primary,
                  ),
          ),
        ),
      ),
    );
  }
}

enum _PlaybackOptionChoice {
  qualityStandard,
  qualityHigh,
  qualityLossless,
  lyricAuto,
  lyricTranslation,
  lyricRomanization,
  lyricOff,
}

extension on _PlaybackOptionChoice {
  AppPlaybackQualityPreference? get quality => switch (this) {
    _PlaybackOptionChoice.qualityStandard =>
      AppPlaybackQualityPreference.standard,
    _PlaybackOptionChoice.qualityHigh => AppPlaybackQualityPreference.high,
    _PlaybackOptionChoice.qualityLossless =>
      AppPlaybackQualityPreference.lossless,
    _ => null,
  };

  LyricAuxiliaryMode? get lyricMode => switch (this) {
    _PlaybackOptionChoice.lyricAuto => LyricAuxiliaryMode.auto,
    _PlaybackOptionChoice.lyricTranslation => LyricAuxiliaryMode.translation,
    _PlaybackOptionChoice.lyricRomanization => LyricAuxiliaryMode.romanization,
    _PlaybackOptionChoice.lyricOff => LyricAuxiliaryMode.off,
    _ => null,
  };
}

class _PlaybackOptionsButton extends StatefulWidget {
  const _PlaybackOptionsButton({
    required this.preference,
    required this.actualQuality,
    required this.onQualityChanged,
    required this.lyricMode,
    required this.hasTranslation,
    required this.hasRomanization,
    required this.onLyricChanged,
    required this.exposeLyricKey,
    required this.dimension,
    super.key,
  });

  final AppPlaybackQualityPreference preference;
  final PlaybackAudioQuality? actualQuality;
  final PlaybackQualityPreferenceChanged onQualityChanged;
  final LyricAuxiliaryMode lyricMode;
  final bool hasTranslation;
  final bool hasRomanization;
  final LyricAuxiliaryModeChanged onLyricChanged;
  final bool exposeLyricKey;
  final double dimension;

  @override
  State<_PlaybackOptionsButton> createState() => _PlaybackOptionsButtonState();
}

class _PlaybackOptionsButtonState extends State<_PlaybackOptionsButton> {
  bool _saving = false;

  Future<void> _select(_PlaybackOptionChoice choice) async {
    if (_saving) return;
    if (choice.quality case final quality?) {
      if (quality == widget.preference) return;
      setState(() => _saving = true);
      try {
        await widget.onQualityChanged(quality);
      } finally {
        if (mounted) setState(() => _saving = false);
      }
      return;
    }
    final mode = choice.lyricMode;
    if (mode == null || mode == widget.lyricMode) return;
    setState(() => _saving = true);
    var saved = false;
    try {
      saved = await widget.onLyricChanged(mode);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
    if (saved && mounted) await _announceLyricAuxiliaryMode(context, mode);
  }

  @override
  Widget build(BuildContext context) {
    final lyricLabel = _lyricAuxiliaryModeLabel(context.l10n, widget.lyricMode);
    final tooltip = context.l10n.playbackOptionsTooltip(
      widget.preference.shortLabel,
      lyricLabel,
    );
    return Semantics(
      button: true,
      enabled: !_saving,
      label: tooltip,
      excludeSemantics: true,
      child: PopupMenuButton<_PlaybackOptionChoice>(
        enabled: !_saving,
        tooltip: tooltip,
        onSelected: (choice) => unawaited(_select(choice)),
        itemBuilder: (context) => [
          for (final preference in AppPlaybackQualityPreference.values)
            CheckedPopupMenuItem(
              key: ValueKey('now-playing-quality-${preference.name}'),
              value: _qualityChoice(preference),
              checked: preference == widget.preference,
              child: Text(preference.localizedMenuLabel(context.l10n)),
            ),
          const PopupMenuDivider(),
          for (final mode in LyricAuxiliaryMode.values)
            CheckedPopupMenuItem(
              key: ValueKey('now-playing-lyric-auxiliary-${mode.name}'),
              value: _lyricChoice(mode),
              checked: mode == widget.lyricMode,
              enabled: _lyricAuxiliaryModeAvailable(
                mode,
                hasTranslation: widget.hasTranslation,
                hasRomanization: widget.hasRomanization,
              ),
              child: Text(_lyricAuxiliaryModeLabel(context.l10n, mode)),
            ),
        ],
        child: SizedBox.square(
          key: widget.exposeLyricKey
              ? const ValueKey('now-playing-lyric-auxiliary')
              : null,
          dimension: widget.dimension,
          child: Center(
            child: _saving
                ? const SizedBox.square(
                    dimension: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : const Icon(Icons.tune_rounded),
          ),
        ),
      ),
    );
  }

  _PlaybackOptionChoice _qualityChoice(
    AppPlaybackQualityPreference preference,
  ) => switch (preference) {
    AppPlaybackQualityPreference.standard =>
      _PlaybackOptionChoice.qualityStandard,
    AppPlaybackQualityPreference.high => _PlaybackOptionChoice.qualityHigh,
    AppPlaybackQualityPreference.lossless =>
      _PlaybackOptionChoice.qualityLossless,
  };

  _PlaybackOptionChoice _lyricChoice(LyricAuxiliaryMode mode) => switch (mode) {
    LyricAuxiliaryMode.auto => _PlaybackOptionChoice.lyricAuto,
    LyricAuxiliaryMode.translation => _PlaybackOptionChoice.lyricTranslation,
    LyricAuxiliaryMode.romanization => _PlaybackOptionChoice.lyricRomanization,
    LyricAuxiliaryMode.off => _PlaybackOptionChoice.lyricOff,
  };
}

List<Widget> _transportControls(
  BuildContext context,
  QueuePlaybackController controller,
  bool authenticationFailure,
  VoidCallback onSignInAgain, {
  bool prominentPrimary = false,
  double prominentPrimarySize = 56,
  bool includeStop = true,
  double buttonSize = 48,
}) {
  final playback = controller.playback;
  final primaryAction = authenticationFailure
      ? TextButton(
          key: const ValueKey('now-playing-sign-in-again'),
          onPressed: onSignInAgain,
          child: Text(
            context.l10n.playbackSignIn,
            maxLines: 1,
            softWrap: false,
          ),
        )
      : prominentPrimary
      ? IconButton.filled(
          key: const ValueKey('now-playing-primary-action'),
          tooltip: _primaryTooltip(context.l10n, playback.stage),
          onPressed: playback.canActivate
              ? () => unawaited(controller.activateCurrent())
              : null,
          style: IconButton.styleFrom(
            minimumSize: Size.square(prominentPrimarySize),
            fixedSize: Size.square(prominentPrimarySize),
            padding: EdgeInsets.zero,
          ),
          icon: Icon(
            _primaryIcon(playback.stage),
            size: prominentPrimarySize == 48 ? 28 : 30,
          ),
        )
      : IconButton(
          key: const ValueKey('now-playing-primary-action'),
          tooltip: _primaryTooltip(context.l10n, playback.stage),
          onPressed: playback.canActivate
              ? () => unawaited(controller.activateCurrent())
              : null,
          icon: Icon(_primaryIcon(playback.stage)),
        );
  return [
    _ShuffleButton(controller: controller, dimension: buttonSize),
    IconButton(
      key: const ValueKey('now-playing-previous'),
      tooltip: context.l10n.playbackPrevious,
      onPressed: !authenticationFailure && controller.hasPrevious
          ? () => unawaited(controller.rewind())
          : null,
      constraints: BoxConstraints.tightFor(
        width: buttonSize,
        height: buttonSize,
      ),
      padding: EdgeInsets.zero,
      icon: const Icon(Icons.skip_previous_rounded),
    ),
    primaryAction,
    IconButton(
      key: const ValueKey('now-playing-next'),
      tooltip: context.l10n.playbackNext,
      onPressed: !authenticationFailure && controller.hasNext
          ? () => unawaited(controller.advance())
          : null,
      constraints: BoxConstraints.tightFor(
        width: buttonSize,
        height: buttonSize,
      ),
      padding: EdgeInsets.zero,
      icon: const Icon(Icons.skip_next_rounded),
    ),
    _RepeatButton(controller: controller, dimension: buttonSize),
    if (includeStop && _canStop(playback.stage))
      IconButton(
        key: const ValueKey('now-playing-stop'),
        tooltip: context.l10n.playbackStop,
        onPressed: () => unawaited(controller.stop()),
        constraints: BoxConstraints.tightFor(
          width: buttonSize,
          height: buttonSize,
        ),
        padding: EdgeInsets.zero,
        icon: const Icon(Icons.stop_rounded),
      ),
  ];
}

ButtonStyle _toggleControlButtonStyle(
  BuildContext context, {
  required bool selected,
}) {
  final colors = Theme.of(context).colorScheme;
  final editorial = context.editorialTheme;
  final shape = RoundedRectangleBorder(
    borderRadius: editorial.isEditorial
        ? editorial.controlRadius
        : const BorderRadius.all(Radius.circular(14)),
  );
  if (!selected) {
    return IconButton.styleFrom(
      foregroundColor: editorial.isEditorial
          ? editorial.inkSecondary
          : colors.onSurfaceVariant,
      backgroundColor: Colors.transparent,
      side: BorderSide.none,
      shape: shape,
    );
  }
  return IconButton.styleFrom(
    foregroundColor: editorial.isEditorial
        ? editorial.inkPrimary
        : colors.primary,
    backgroundColor: editorial.isEditorial
        ? editorial.inkPrimary.withValues(alpha: 0.08)
        : colors.primary.withValues(alpha: 0.16),
    side: editorial.isEditorial
        ? BorderSide(color: editorial.hairline)
        : BorderSide.none,
    shape: shape,
  );
}

class _ShuffleButton extends StatelessWidget {
  const _ShuffleButton({required this.controller, this.dimension = 48});

  final QueuePlaybackController controller;
  final double dimension;

  @override
  Widget build(BuildContext context) {
    final enabled = controller.order == PlaybackOrder.shuffle;
    final label = enabled
        ? context.l10n.playbackShuffleOn
        : context.l10n.playbackShuffleOff;
    return Semantics(
      button: true,
      toggled: enabled,
      label: label,
      excludeSemantics: true,
      child: IconButton(
        key: const ValueKey('now-playing-shuffle'),
        tooltip: label,
        isSelected: enabled,
        style: _toggleControlButtonStyle(context, selected: enabled),
        onPressed: () => unawaited(controller.toggleShuffle()),
        constraints: BoxConstraints.tightFor(
          width: dimension,
          height: dimension,
        ),
        padding: EdgeInsets.zero,
        icon: const Icon(Icons.shuffle_rounded),
        selectedIcon: const Icon(Icons.shuffle_rounded),
      ),
    );
  }
}

class _RepeatButton extends StatelessWidget {
  const _RepeatButton({required this.controller, this.dimension = 48});

  final QueuePlaybackController controller;
  final double dimension;

  @override
  Widget build(BuildContext context) {
    final mode = controller.repeatMode;
    final enabled = mode != PlaybackRepeatMode.off;
    final label = switch (mode) {
      PlaybackRepeatMode.off => context.l10n.playbackRepeatOff,
      PlaybackRepeatMode.all => context.l10n.playbackRepeatAll,
      PlaybackRepeatMode.one => context.l10n.playbackRepeatOne,
    };
    return Semantics(
      button: true,
      selected: enabled,
      label: label,
      excludeSemantics: true,
      child: IconButton(
        key: const ValueKey('now-playing-repeat'),
        tooltip: label,
        isSelected: enabled,
        style: _toggleControlButtonStyle(context, selected: enabled),
        onPressed: () => unawaited(controller.cycleRepeatMode()),
        constraints: BoxConstraints.tightFor(
          width: dimension,
          height: dimension,
        ),
        padding: EdgeInsets.zero,
        icon: const Icon(Icons.repeat_rounded),
        selectedIcon: Icon(
          mode == PlaybackRepeatMode.one
              ? Icons.repeat_one_rounded
              : Icons.repeat_rounded,
        ),
      ),
    );
  }
}

String? nowPlayingCatalogContextLabel(
  BuildContext context,
  PlaylistTrackSummary track,
) {
  if (NowPlayingCatalogNavigation.maybeOf(context) == null) return null;
  final actions = _catalogActions(track);
  return actions.isEmpty
      ? null
      : _catalogActionLabel(context.l10n, track, actions);
}

Future<void> openNowPlayingCatalogContext({
  required BuildContext context,
  required QueuePlaybackController controller,
  required PlaylistTrackSummary expectedTrack,
  required int? expectedIndex,
}) async {
  final navigation = NowPlayingCatalogNavigation.maybeOf(context);
  if (navigation == null ||
      !_isCurrentTrack(controller, expectedTrack, expectedIndex)) {
    return;
  }
  final actions = _catalogActions(expectedTrack);
  if (actions.isEmpty) return;
  if (actions.length == 1) {
    final action = actions.single;
    if (_currentTrackHasAction(controller, action)) {
      _dispatchCatalogAction(navigation, action);
    }
    return;
  }
  final compact = MediaQuery.sizeOf(context).width < 600;
  final selected = compact
      ? await showModalBottomSheet<_NowPlayingCatalogAction>(
          context: context,
          showDragHandle: true,
          builder: (context) => SafeArea(
            top: false,
            child: PlaybackShortcuts(
              controller: controller,
              child: _NowPlayingCatalogSelection(
                actions: actions,
                compact: true,
              ),
            ),
          ),
        )
      : await showDialog<_NowPlayingCatalogAction>(
          context: context,
          animationStyle: furaDialogAnimationStyle(context),
          builder: (context) => FuraDialogTransition(
            child: PlaybackShortcuts(
              controller: controller,
              child: AlertDialog(
                title: Text(context.l10n.playbackBrowseCurrentTrack),
                content: _NowPlayingCatalogSelection(
                  actions: actions,
                  compact: false,
                ),
                actions: [
                  TextButton(
                    onPressed: () => Navigator.pop(context),
                    child: Text(context.l10n.commonCancel),
                  ),
                ],
              ),
            ),
          ),
        );
  if (!context.mounted ||
      selected == null ||
      !_isCurrentTrack(controller, expectedTrack, expectedIndex) ||
      !_currentTrackHasAction(controller, selected)) {
    return;
  }
  _dispatchCatalogAction(navigation, selected);
}

bool _isCurrentTrack(
  QueuePlaybackController controller,
  PlaylistTrackSummary expectedTrack,
  int? expectedIndex,
) {
  final current = controller.current;
  return controller.currentIndex == expectedIndex &&
      current?.providerId == expectedTrack.providerId &&
      current?.opaqueId == expectedTrack.opaqueId;
}

bool _currentTrackHasAction(
  QueuePlaybackController controller,
  _NowPlayingCatalogAction expectedAction,
) {
  final current = controller.current;
  if (current == null) return false;
  return _catalogActions(current).any(
    (action) =>
        action.album?.providerId == expectedAction.album?.providerId &&
        action.album?.opaqueId == expectedAction.album?.opaqueId &&
        action.artist?.providerId == expectedAction.artist?.providerId &&
        action.artist?.opaqueId == expectedAction.artist?.opaqueId,
  );
}

void _dispatchCatalogAction(
  NowPlayingCatalogNavigation navigation,
  _NowPlayingCatalogAction action,
) {
  final album = action.album;
  if (album != null) {
    navigation.onOpenAlbum(album);
    return;
  }
  navigation.onOpenArtist(action.artist!);
}

List<_NowPlayingCatalogAction> _catalogActions(PlaylistTrackSummary track) {
  final actions = <_NowPlayingCatalogAction>[];
  final album = track.album;
  if (album != null &&
      album.providerId == track.providerId &&
      album.opaqueId.trim().isNotEmpty &&
      album.title.trim().isNotEmpty) {
    actions.add(_NowPlayingCatalogAction.album(album));
  }
  final seenArtists = <String>{};
  for (final artist in track.artists) {
    if (artist.providerId != track.providerId ||
        artist.opaqueId.trim().isEmpty ||
        artist.name.trim().isEmpty ||
        !seenArtists.add('${artist.providerId}\u0000${artist.opaqueId}')) {
      continue;
    }
    actions.add(_NowPlayingCatalogAction.artist(artist));
  }
  return List.unmodifiable(actions);
}

String _catalogActionLabel(
  AppLocalizations l10n,
  PlaylistTrackSummary track,
  List<_NowPlayingCatalogAction> actions,
) {
  if (actions.length == 1) {
    return actions.single.album == null
        ? l10n.playbackOpenCreditedArtist(track.title)
        : l10n.playbackOpenAlbum(track.title);
  }
  final hasAlbum = actions.any((action) => action.album != null);
  return hasAlbum
      ? l10n.playbackBrowseAlbumArtists(track.title)
      : l10n.playbackChooseCreditedArtist(track.title);
}

class _NowPlayingCatalogAction {
  const _NowPlayingCatalogAction.album(this.album) : artist = null;
  const _NowPlayingCatalogAction.artist(this.artist) : album = null;

  final AlbumSummary? album;
  final ArtistSummary? artist;
}

class _NowPlayingCatalogSelection extends StatelessWidget {
  const _NowPlayingCatalogSelection({
    required this.actions,
    required this.compact,
  });

  final List<_NowPlayingCatalogAction> actions;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final height = (actions.length * 72.0).clamp(72.0, 420.0).toDouble();
    return SizedBox(
      width: compact ? double.infinity : 440,
      height: height,
      child: ListView.builder(
        key: const ValueKey('now-playing-catalog-selection'),
        itemCount: actions.length,
        itemBuilder: (context, index) {
          final action = actions[index];
          final album = action.album;
          final title = album?.title ?? action.artist!.name;
          final kind = album == null
              ? context.l10n.artistType
              : context.l10n.albumType;
          return ListTile(
            key: ValueKey(
              album == null
                  ? 'now-playing-open-artist-$index'
                  : 'now-playing-open-album',
            ),
            leading: Icon(
              album == null ? Icons.person_rounded : Icons.album_rounded,
            ),
            title: Text(title, maxLines: 2, overflow: TextOverflow.ellipsis),
            subtitle: Text(kind),
            onTap: () => Navigator.pop(context, action),
          );
        },
      ),
    );
  }
}

class _PlaybackProgress extends StatefulWidget {
  const _PlaybackProgress({
    required this.controller,
    required this.track,
    this.dense = false,
  });

  final TrackPlaybackController controller;
  final PlaylistTrackSummary track;
  final bool dense;

  @override
  State<_PlaybackProgress> createState() => _PlaybackProgressState();
}

class _PlaybackProgressState extends State<_PlaybackProgress> {
  double? _previewMs;
  int _seekAttempt = 0;

  @override
  void didUpdateWidget(covariant _PlaybackProgress oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.track.providerId != widget.track.providerId ||
        oldWidget.track.opaqueId != widget.track.opaqueId) {
      _seekAttempt += 1;
      _previewMs = null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final durationMs = widget.controller.durationMs;
    if (durationMs == null) return const SizedBox.shrink();
    return ValueListenableBuilder<int>(
      valueListenable: widget.controller.positionMsListenable,
      builder: (context, positionMs, _) {
        final rawPosition = _previewMs ?? positionMs.toDouble();
        final position = rawPosition.clamp(0, durationMs.toDouble()).toDouble();
        final colors = Theme.of(context).colorScheme;
        final textStyle = Theme.of(context).textTheme.labelSmall?.copyWith(
          color: colors.onSurfaceVariant,
          fontFeatures: const [FontFeature.tabularFigures()],
        );
        final progress = Row(
          children: [
            SizedBox(
              width: 42,
              child: Text(
                _playbackTime(position.round()),
                key: const ValueKey('now-playing-position'),
                style: textStyle,
                textAlign: TextAlign.end,
              ),
            ),
            Expanded(
              child: SliderTheme(
                data: () {
                  final editorial = context.editorialTheme;
                  return SliderTheme.of(context).copyWith(
                    trackHeight: 2,
                    activeTrackColor: editorial.isEditorial
                        ? editorial.inkPrimary
                        : null,
                    inactiveTrackColor: editorial.isEditorial
                        ? editorial.hairline
                        : null,
                    thumbColor: editorial.isEditorial
                        ? editorial.inkPrimary
                        : null,
                    thumbShape: RoundSliderThumbShape(
                      enabledThumbRadius: editorial.isEditorial
                          ? (widget.dense ? 3.5 : 4.5)
                          : (widget.dense ? 5 : 6),
                    ),
                    overlayShape: RoundSliderOverlayShape(
                      overlayRadius: widget.dense ? 11 : 14,
                    ),
                  );
                }(),
                child: Slider(
                  key: const ValueKey('now-playing-progress'),
                  value: position,
                  max: durationMs.toDouble(),
                  semanticFormatterCallback: (value) =>
                      context.l10n.playbackProgressSemantics(
                        _playbackTime(durationMs),
                        _playbackTime(value.round()),
                      ),
                  onChangeStart: widget.controller.canSeek
                      ? (value) => setState(() => _previewMs = value)
                      : null,
                  onChanged: widget.controller.canSeek
                      ? (value) => setState(() => _previewMs = value)
                      : null,
                  onChangeEnd: widget.controller.canSeek ? _commitSeek : null,
                ),
              ),
            ),
            SizedBox(
              width: 42,
              child: Text(
                _playbackTime(durationMs),
                key: const ValueKey('now-playing-duration'),
                style: textStyle,
              ),
            ),
          ],
        );
        return widget.dense
            ? SizedBox(
                key: const ValueKey('now-playing-desktop-progress-row'),
                height: 24,
                child: progress,
              )
            : progress;
      },
    );
  }

  void _commitSeek(double value) {
    final attempt = ++_seekAttempt;
    setState(() => _previewMs = value);
    unawaited(() async {
      await widget.controller.seekToMs(value.round());
      if (!mounted || attempt != _seekAttempt) return;
      setState(() => _previewMs = null);
    }());
  }
}

String _playbackTime(int milliseconds) {
  final totalSeconds = milliseconds ~/ 1000;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds.remainder(60).toString().padLeft(2, '0');
  return '$minutes:$seconds';
}

class _TrackInfo extends StatelessWidget {
  const _TrackInfo({
    required this.track,
    required this.status,
    required this.error,
    this.compact = false,
  });

  final PlaylistTrackSummary track;
  final String status;
  final bool error;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final artist = track.artistNames.isEmpty
        ? context.l10n.trackUnknownArtist
        : track.artistNames.join(' · ');
    final semantics = context.l10n.playbackTrackStatusSemantics(artist, status);
    final titleStyle = theme.textTheme.titleSmall?.copyWith(
      fontWeight: FontWeight.w700,
    );
    final statusStyle = theme.textTheme.bodySmall?.copyWith(
      color: error
          ? theme.colorScheme.error
          : theme.colorScheme.onSurfaceVariant,
    );
    final textScaler = MediaQuery.textScalerOf(context);
    final textDirection = Directionality.of(context);

    return LayoutBuilder(
      builder: (context, constraints) {
        var statusMaxLines = compact ? 1 : 2;
        var scaleDown = false;
        if (constraints.hasBoundedHeight &&
            constraints.maxWidth.isFinite &&
            constraints.maxWidth > 0) {
          final titleHeight = _measureTextHeight(
            text: track.title,
            style: titleStyle,
            maxLines: 1,
            maxWidth: constraints.maxWidth,
            textScaler: textScaler,
            textDirection: textDirection,
          );
          if (statusMaxLines == 2) {
            final twoLineStatusHeight = _measureTextHeight(
              text: semantics,
              style: statusStyle,
              maxLines: 2,
              maxWidth: constraints.maxWidth,
              textScaler: textScaler,
              textDirection: textDirection,
            );
            if (titleHeight + 2 + twoLineStatusHeight > constraints.maxHeight) {
              statusMaxLines = 1;
            }
          }
          final singleLineStatusHeight = _measureTextHeight(
            text: semantics,
            style: statusStyle,
            maxLines: 1,
            maxWidth: constraints.maxWidth,
            textScaler: textScaler,
            textDirection: textDirection,
          );
          if (titleHeight + 2 + singleLineStatusHeight >
              constraints.maxHeight) {
            scaleDown = true;
          }
        }

        final column = Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Text(
              track.title,
              key: const ValueKey('now-playing-title'),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: titleStyle,
            ),
            SizedBox(height: scaleDown ? 0 : 2),
            Semantics(
              container: true,
              liveRegion: true,
              label: semantics,
              excludeSemantics: true,
              child: Text(
                semantics,
                key: const ValueKey('now-playing-status'),
                maxLines: statusMaxLines,
                overflow: TextOverflow.ellipsis,
                style: statusStyle,
              ),
            ),
          ],
        );
        if (!scaleDown) return column;
        return FittedBox(
          fit: BoxFit.scaleDown,
          alignment: AlignmentDirectional.centerStart,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: constraints.maxWidth),
            child: column,
          ),
        );
      },
    );
  }

  static double _measureTextHeight({
    required String text,
    required TextStyle? style,
    required int maxLines,
    required double maxWidth,
    required TextScaler textScaler,
    required TextDirection textDirection,
  }) {
    final painter = TextPainter(
      text: TextSpan(text: text, style: style),
      maxLines: maxLines,
      ellipsis: '…',
      textScaler: textScaler,
      textDirection: textDirection,
    );
    try {
      painter.layout(maxWidth: maxWidth);
      return painter.height;
    } finally {
      painter.dispose();
    }
  }
}

class _QueueButton extends StatelessWidget {
  const _QueueButton({required this.controller, this.dimension = 48});

  final QueuePlaybackController controller;
  final double dimension;

  @override
  Widget build(BuildContext context) => IconButton(
    key: const ValueKey('now-playing-show-queue'),
    tooltip: context.l10n.playbackShowQueue,
    onPressed: () => unawaited(showPlaybackQueue(context, controller)),
    constraints: BoxConstraints.tightFor(width: dimension, height: dimension),
    padding: EdgeInsets.zero,
    icon: const Icon(Icons.queue_music_rounded),
  );
}

final Expando<BuildContext> _activeVolumeButtonContexts = Expando<BuildContext>(
  'activeVolumeButtonContext',
);

class _VolumeButton extends StatefulWidget {
  const _VolumeButton({required this.controller, this.dimension = 48});

  final QueuePlaybackController controller;
  final double dimension;

  @override
  State<_VolumeButton> createState() => _VolumeButtonState();
}

class _VolumeButtonState extends State<_VolumeButton> {
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _activeVolumeButtonContexts[widget.controller.playback] = context;
  }

  @override
  void didUpdateWidget(_VolumeButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller.playback != widget.controller.playback &&
        _activeVolumeButtonContexts[oldWidget.controller.playback] == context) {
      _activeVolumeButtonContexts[oldWidget.controller.playback] = null;
    }
    _activeVolumeButtonContexts[widget.controller.playback] = context;
  }

  @override
  void dispose() {
    if (_activeVolumeButtonContexts[widget.controller.playback] == context) {
      _activeVolumeButtonContexts[widget.controller.playback] = null;
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    _activeVolumeButtonContexts[widget.controller.playback] = context;
    return AnimatedBuilder(
      animation: widget.controller.playback.stateListenable,
      builder: (context, _) => IconButton(
        key: const ValueKey('now-playing-volume'),
        tooltip: context.l10n.playbackVolume,
        onPressed: () =>
            unawaited(_showVolumeControl(context, widget.controller)),
        constraints: BoxConstraints.tightFor(
          width: widget.dimension,
          height: widget.dimension,
        ),
        padding: EdgeInsets.zero,
        icon: Icon(
          widget.controller.playback.volume == 0
              ? Icons.volume_off_rounded
              : widget.controller.playback.volume < 0.5
              ? Icons.volume_down_rounded
              : Icons.volume_up_rounded,
        ),
      ),
    );
  }
}

Future<void> _showVolumeControl(
  BuildContext context,
  QueuePlaybackController controller,
) async {
  if (MediaQuery.sizeOf(context).width < 600) {
    await showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      builder: (context) => SafeArea(
        top: false,
        child: PlaybackShortcuts(
          controller: controller,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
            child: _VolumePanel(controller: controller.playback),
          ),
        ),
      ),
    );
    return;
  }
  Rect? initialAnchorRect;
  final buttonObject = context.findRenderObject();
  final overlayObject = Overlay.of(context).context.findRenderObject();
  if (buttonObject is RenderBox &&
      buttonObject.hasSize &&
      overlayObject is RenderBox &&
      overlayObject.hasSize) {
    final topLeft = buttonObject.localToGlobal(
      Offset.zero,
      ancestor: overlayObject,
    );
    initialAnchorRect = topLeft & buttonObject.size;
  }
  const popoverWidth = 296.0;
  final initialPlaceAbove =
      initialAnchorRect == null || initialAnchorRect.top >= 156;
  final disableAnimations =
      MediaQuery.disableAnimationsOf(context) ||
      MediaQuery.accessibleNavigationOf(context);
  var dismissScheduled = false;
  late final RawDialogRoute<void> route;
  route = RawDialogRoute<void>(
    barrierDismissible: true,
    barrierColor: Colors.transparent,
    barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
    transitionDuration: disableAnimations
        ? Duration.zero
        : const Duration(milliseconds: 160),
    transitionBuilder: (context, animation, secondaryAnimation, child) {
      if (disableAnimations) return child;
      final curved = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInCubic,
      );
      return FadeTransition(
        opacity: curved,
        child: ScaleTransition(
          scale: Tween<double>(begin: 0.94, end: 1.0).animate(curved),
          alignment: initialPlaceAbove
              ? Alignment.bottomCenter
              : Alignment.topCenter,
          child: child,
        ),
      );
    },
    pageBuilder: (routeContext, _, _) {
      final viewportSize = MediaQuery.sizeOf(routeContext);
      if (viewportSize.width < 600) {
        if (!dismissScheduled) {
          dismissScheduled = true;
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (route.isActive && routeContext.mounted) {
              Navigator.of(routeContext).removeRoute(route);
            }
          });
        }
        return const SizedBox.shrink();
      }
      final theme = Theme.of(routeContext);
      final colors = theme.colorScheme;
      final editorial = routeContext.editorialTheme;
      final surface = Material(
        key: const ValueKey('volume-popover'),
        color: editorial.isEditorial
            ? editorial.paperCanvas
            : colors.surfaceContainerHigh,
        surfaceTintColor: Colors.transparent,
        elevation: editorial.isEditorial ? 2 : 3,
        shadowColor: colors.shadow.withValues(alpha: 0.28),
        shape: editorial.isEditorial
            ? RoundedRectangleBorder(
                borderRadius: editorial.cardRadius,
                side: BorderSide(color: editorial.hairline),
              )
            : null,
        borderRadius: editorial.isEditorial ? null : BorderRadius.circular(18),
        child: ConstrainedBox(
          constraints: const BoxConstraints.tightFor(width: popoverWidth),
          child: PlaybackShortcuts(
            controller: controller,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(16, 14, 16, 10),
              child: _VolumePanel(
                controller: controller.playback,
                showHeader: true,
              ),
            ),
          ),
        ),
      );
      return _VolumePopoverPositioner(
        buttonContext: context,
        playbackController: controller.playback,
        initialAnchorRect: initialAnchorRect,
        viewportSize: viewportSize,
        onButtonLost: () {
          if (dismissScheduled) return;
          dismissScheduled = true;
          if (route.isActive && routeContext.mounted) {
            Navigator.of(routeContext).removeRoute(route);
          }
        },
        child: surface,
      );
    },
  );
  await Navigator.of(context).push<void>(route);
}

class _VolumePopoverPositioner extends StatefulWidget {
  const _VolumePopoverPositioner({
    required this.buttonContext,
    required this.playbackController,
    required this.initialAnchorRect,
    required this.viewportSize,
    required this.onButtonLost,
    required this.child,
  });

  final BuildContext buttonContext;
  final TrackPlaybackController playbackController;
  final Rect? initialAnchorRect;
  final Size viewportSize;
  final VoidCallback onButtonLost;
  final Widget child;

  @override
  State<_VolumePopoverPositioner> createState() =>
      _VolumePopoverPositionerState();
}

class _VolumePopoverPositionerState extends State<_VolumePopoverPositioner> {
  Rect? _anchorRect;
  bool _measureScheduled = false;

  @override
  void initState() {
    super.initState();
    _anchorRect = widget.initialAnchorRect;
    _scheduleAnchorMeasurement();
  }

  @override
  void didUpdateWidget(_VolumePopoverPositioner oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.viewportSize != widget.viewportSize) {
      _scheduleAnchorMeasurement();
    }
  }

  void _scheduleAnchorMeasurement() {
    if (_measureScheduled) return;
    _measureScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _measureScheduled = false;
      if (!mounted) return;
      final activeButton = widget.buttonContext.mounted
          ? widget.buttonContext
          : _activeVolumeButtonContexts[widget.playbackController];
      if (activeButton == null || !activeButton.mounted) {
        widget.onButtonLost();
        return;
      }
      final overlayState = Overlay.maybeOf(context);
      if (overlayState == null || !overlayState.mounted) return;
      final buttonObject = activeButton.findRenderObject();
      final overlayObject = overlayState.context.findRenderObject();
      if (buttonObject is! RenderBox ||
          !buttonObject.hasSize ||
          !buttonObject.attached ||
          overlayObject is! RenderBox ||
          !overlayObject.hasSize ||
          !overlayObject.attached) {
        return;
      }
      final nextRect =
          buttonObject.localToGlobal(Offset.zero, ancestor: overlayObject) &
          buttonObject.size;
      if (_anchorRect != nextRect) {
        setState(() => _anchorRect = nextRect);
      }
    });
  }

  @override
  Widget build(BuildContext context) => CustomSingleChildLayout(
    delegate: _VolumePopoverLayoutDelegate(
      anchorRect: _anchorRect,
      viewportSize: widget.viewportSize,
    ),
    child: widget.child,
  );
}

class _VolumePopoverLayoutDelegate extends SingleChildLayoutDelegate {
  const _VolumePopoverLayoutDelegate({
    required this.anchorRect,
    required this.viewportSize,
  });

  static const double _edgeMargin = 12.0;
  static const double _anchorGap = 8.0;

  final Rect? anchorRect;
  final Size viewportSize;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen();

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final resolvedAnchor = anchorRect;
    if (resolvedAnchor == null) {
      return Offset(
        math.max(0.0, (size.width - childSize.width) / 2),
        math.max(0.0, (size.height - childSize.height) / 2),
      );
    }
    final maxLeft = math.max(
      _edgeMargin,
      size.width - childSize.width - _edgeMargin,
    );
    final left = (resolvedAnchor.center.dx - childSize.width / 2).clamp(
      _edgeMargin,
      maxLeft,
    );
    final placeAbove =
        resolvedAnchor.top >= childSize.height + _edgeMargin + _anchorGap;
    final maxTop = math.max(
      _edgeMargin,
      size.height - childSize.height - _edgeMargin,
    );
    final rawTop = placeAbove
        ? resolvedAnchor.top - childSize.height - _anchorGap
        : resolvedAnchor.bottom + _anchorGap;
    final top = rawTop.clamp(_edgeMargin, maxTop);
    return Offset(left, top);
  }

  @override
  bool shouldRelayout(_VolumePopoverLayoutDelegate oldDelegate) =>
      anchorRect != oldDelegate.anchorRect ||
      viewportSize != oldDelegate.viewportSize;
}

class _VolumePanel extends StatefulWidget {
  const _VolumePanel({required this.controller, this.showHeader = false});

  final TrackPlaybackController controller;
  final bool showHeader;

  @override
  State<_VolumePanel> createState() => _VolumePanelState();
}

class _VolumePanelState extends State<_VolumePanel> {
  double? _preview;
  int _attempt = 0;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: widget.controller.stateListenable,
    builder: (context, _) {
      final theme = Theme.of(context);
      final colors = theme.colorScheme;
      final value = (_preview ?? widget.controller.volume)
          .clamp(0, 1)
          .toDouble();
      final percentLabel = Text(
        '${(value * 100).round()}%',
        key: const ValueKey('volume-percent'),
        style: theme.textTheme.labelLarge?.copyWith(
          fontFeatures: const [FontFeature.tabularFigures()],
        ),
      );
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (widget.showHeader)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 4),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    context.l10n.playbackVolume,
                    style: theme.textTheme.labelLarge?.copyWith(
                      color: colors.onSurfaceVariant,
                    ),
                  ),
                  percentLabel,
                ],
              ),
            ),
          Row(
            children: [
              Icon(
                Icons.volume_mute_rounded,
                size: 20,
                color: colors.onSurfaceVariant,
              ),
              Expanded(
                child: Slider(
                  key: const ValueKey('volume-slider'),
                  value: value,
                  semanticFormatterCallback: (value) =>
                      context.l10n.playbackVolumePercent((value * 100).round()),
                  onChangeStart: (value) => setState(() => _preview = value),
                  onChanged: (value) => setState(() => _preview = value),
                  onChangeEnd: _commit,
                ),
              ),
              Icon(
                Icons.volume_up_rounded,
                size: 20,
                color: colors.onSurfaceVariant,
              ),
            ],
          ),
          if (!widget.showHeader) percentLabel,
        ],
      );
    },
  );

  void _commit(double value) {
    final attempt = ++_attempt;
    setState(() => _preview = value);
    unawaited(() async {
      await widget.controller.setVolume(value);
      if (!mounted || attempt != _attempt) return;
      setState(() => _preview = null);
    }());
  }
}

class _NowPlayingArtwork extends StatelessWidget {
  const _NowPlayingArtwork({
    required this.track,
    required this.stage,
    required this.dimension,
  });

  final PlaylistTrackSummary track;
  final TrackPlaybackStage stage;
  final double dimension;

  @override
  Widget build(BuildContext context) {
    final artworkUri = track.artworkUri;
    final editorial = context.editorialTheme;
    final radius = editorial.isEditorial
        ? editorial.artworkRadius
        : BorderRadius.circular(12);
    final busy =
        stage == TrackPlaybackStage.resolving ||
        stage == TrackPlaybackStage.loading;
    final error =
        stage == TrackPlaybackStage.resolutionError ||
        stage == TrackPlaybackStage.engineError;
    final clipped = ClipRRect(
      borderRadius: radius,
      child: Stack(
        fit: StackFit.expand,
        children: [
          artworkUri == null
              ? const _NowPlayingArtworkPlaceholder()
              : Image.network(
                  artworkUri,
                  key: ValueKey((track.providerId, track.opaqueId)),
                  headers: musicArtworkRequestHeaders(artworkUri),
                  fit: BoxFit.cover,
                  excludeFromSemantics: true,
                  gaplessPlayback: true,
                  frameBuilder: musicArtworkFrameBuilder(
                    const _NowPlayingArtworkPlaceholder(),
                    preservePreviousFrame: true,
                  ),
                  errorBuilder: musicArtworkErrorBuilder(
                    artworkUri,
                    const _NowPlayingArtworkPlaceholder(),
                  ),
                ),
          if (busy || error)
            ColoredBox(
              key: const ValueKey('now-playing-artwork-state'),
              color: Colors.black.withValues(alpha: 0.44),
              child: Center(
                child: busy
                    ? const SizedBox.square(
                        dimension: 20,
                        child: CircularProgressIndicator(
                          strokeWidth: 2.5,
                          color: Colors.white,
                        ),
                      )
                    : Icon(
                        Icons.error_outline_rounded,
                        color: Theme.of(context).colorScheme.errorContainer,
                        size: 24,
                      ),
              ),
            ),
        ],
      ),
    );
    final artwork = SizedBox.square(
      key: const ValueKey('now-playing-artwork'),
      dimension: dimension,
      child: editorial.isEditorial
          ? DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                borderRadius: radius,
                border: Border.all(color: editorial.hairline),
              ),
              child: clipped,
            )
          : clipped,
    );
    return Semantics(
      container: true,
      image: true,
      label: context.l10n.playbackArtworkSemantics(track.title),
      child: artwork,
    );
  }
}

class _NowPlayingArtworkPlaceholder extends StatelessWidget {
  const _NowPlayingArtworkPlaceholder();

  @override
  Widget build(BuildContext context) => const MusicArtworkPlaceholder(
    key: ValueKey('now-playing-artwork-placeholder'),
    kind: MusicArtworkKind.album,
  );
}

bool _canStop(TrackPlaybackStage stage) => switch (stage) {
  TrackPlaybackStage.resolving ||
  TrackPlaybackStage.loading ||
  TrackPlaybackStage.playing ||
  TrackPlaybackStage.paused => true,
  _ => false,
};

String _primaryTooltip(AppLocalizations l10n, TrackPlaybackStage stage) =>
    switch (stage) {
      TrackPlaybackStage.playing => l10n.playbackPause,
      TrackPlaybackStage.paused => l10n.playbackResume,
      TrackPlaybackStage.resolutionError ||
      TrackPlaybackStage.engineError => l10n.playbackRetry,
      _ => l10n.commonPlay,
    };

IconData _primaryIcon(TrackPlaybackStage stage) => switch (stage) {
  TrackPlaybackStage.playing => Icons.pause_rounded,
  TrackPlaybackStage.resolutionError ||
  TrackPlaybackStage.engineError => Icons.refresh_rounded,
  _ => Icons.play_arrow_rounded,
};

String _statusCopy(AppLocalizations l10n, QueuePlaybackController controller) {
  final queueFailure = controller.failure;
  if (queueFailure != null) return _queueFailureCopy(l10n, queueFailure);
  final playback = controller.playback;
  final providerDisplayName = builtInProviderDisplayName(
    controller.currentTrackListenable.value?.providerId ?? '',
    l10n,
  );
  return switch (playback.stage) {
    TrackPlaybackStage.idle => l10n.playbackReady,
    TrackPlaybackStage.resolving => l10n.playbackFindingSource,
    TrackPlaybackStage.loading => l10n.playbackLoadingAudio,
    TrackPlaybackStage.playing => l10n.playbackPlaying,
    TrackPlaybackStage.paused => l10n.playbackPaused,
    TrackPlaybackStage.stopped => l10n.playbackStopped,
    TrackPlaybackStage.completed => l10n.playbackFinished,
    TrackPlaybackStage.resolutionError => _resolutionFailureCopy(
      l10n,
      playback.resolutionFailure,
      providerDisplayName,
    ),
    TrackPlaybackStage.engineError => l10n.playbackEngineFailure,
  };
}

String _queueFailureCopy(AppLocalizations l10n, PlaybackQueueFailure failure) =>
    switch (failure) {
      PlaybackQueueFailure.invalidTrack => l10n.playbackQueueInvalidTrack,
      PlaybackQueueFailure.invalidPosition => l10n.queueFailureInvalidPosition,
      PlaybackQueueFailure.coreUnavailable => l10n.queueFailureCore,
      PlaybackQueueFailure.invalidResponse => l10n.queueFailureInvalidResponse,
    };

String _resolutionFailureCopy(
  AppLocalizations l10n,
  MediaResolutionFailure? failure,
  String providerDisplayName,
) => switch (failure) {
  MediaResolutionFailure.authenticationRequired ||
  MediaResolutionFailure.replaced ||
  MediaResolutionFailure.cancelled => l10n.playbackAuthRequired,
  MediaResolutionFailure.credentialRejected => l10n.playbackCredentialRejected(
    providerDisplayName,
  ),
  MediaResolutionFailure.credentialRejectedStorageCleanupFailed =>
    l10n.playbackCredentialCleanupFailure,
  MediaResolutionFailure.unavailable => l10n.playbackSourceUnavailable(
    providerDisplayName,
  ),
  MediaResolutionFailure.network => l10n.playbackNetworkFailure(
    providerDisplayName,
  ),
  MediaResolutionFailure.serviceUnavailable => l10n.playbackServiceUnavailable(
    providerDisplayName,
  ),
  MediaResolutionFailure.invalidResponse => l10n.playbackInvalidResponse(
    providerDisplayName,
  ),
  MediaResolutionFailure.coreUnavailable => l10n.playbackCoreUnavailable,
  MediaResolutionFailure.alreadyRunning => l10n.playbackRequestRunning,
  null => l10n.playbackResolutionFailure,
};
