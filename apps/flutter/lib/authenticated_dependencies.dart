import 'package:flutter/foundation.dart';
import 'package:flutterustmusic/album/album_details_gateway.dart';
import 'package:flutterustmusic/album/album_gateway.dart';
import 'package:flutterustmusic/artist/artist_album_gateway.dart';
import 'package:flutterustmusic/artist/artist_gateway.dart';
import 'package:flutterustmusic/authentication/account_summary_gateway.dart';
import 'package:flutterustmusic/authentication/login_gateway.dart';
import 'package:flutterustmusic/comments/track_comment_gateway.dart';
import 'package:flutterustmusic/discover/new_album_gateway.dart';
import 'package:flutterustmusic/discover/new_song_gateway.dart';
import 'package:flutterustmusic/discover/radar_gateway.dart';
import 'package:flutterustmusic/discover/ranking_gateway.dart';
import 'package:flutterustmusic/discover/recommended_playlist_gateway.dart';
import 'package:flutterustmusic/home/daily_recommendation_gateway.dart';
import 'package:flutterustmusic/home/official_playlist_gateway.dart';
import 'package:flutterustmusic/home/personalized_playlist_gateway.dart';
import 'package:flutterustmusic/home/personalized_track_gateway.dart';
import 'package:flutterustmusic/home/related_track_gateway.dart';
import 'package:flutterustmusic/home/recent_listening_gateway.dart';
import 'package:flutterustmusic/library/favorite_album_gateway.dart';
import 'package:flutterustmusic/library/favorite_artist_gateway.dart';
import 'package:flutterustmusic/library/library_gateway.dart';
import 'package:flutterustmusic/library/album_favorite_gateway.dart';
import 'package:flutterustmusic/library/playlist_creation_gateway.dart';
import 'package:flutterustmusic/library/playlist_deletion_gateway.dart';
import 'package:flutterustmusic/library/playlist_detail_gateway.dart';
import 'package:flutterustmusic/library/playlist_track_gateway.dart';
import 'package:flutterustmusic/library/recent_plays_gateway.dart';
import 'package:flutterustmusic/library/track_like_gateway.dart';
import 'package:flutterustmusic/playback/system_playback_service.dart';
import 'package:flutterustmusic/search/album_search_gateway.dart';
import 'package:flutterustmusic/search/artist_search_gateway.dart';
import 'package:flutterustmusic/search/playlist_search_gateway.dart';
import 'package:flutterustmusic/search/track_search_gateway.dart';
import 'package:flutterustmusic/settings/app_settings.dart';

@immutable
class MusicProviderCapabilities {
  const MusicProviderCapabilities({
    required this.radar,
    required this.recentHistory,
    required this.trackLike,
    required this.albumFavorite,
    required this.artistFavorite,
    required this.playlistSave,
    required this.playlistTrackMutation,
    required this.playlistCreate,
    required this.playlistDelete,
    required this.dailyPlaylist,
    required this.dailyTracks,
    required this.personalFm,
    required this.supportedNewAlbumRegions,
    required this.supportedNewSongCategories,
  });

  static const qqMusic = MusicProviderCapabilities(
    radar: true,
    recentHistory: true,
    trackLike: true,
    albumFavorite: true,
    artistFavorite: false,
    playlistSave: false,
    playlistTrackMutation: true,
    playlistCreate: true,
    playlistDelete: true,
    dailyPlaylist: true,
    dailyTracks: false,
    personalFm: false,
    supportedNewAlbumRegions: NewAlbumRegion.values,
    supportedNewSongCategories: NewSongCategory.values,
  );

  static const netEaseCloudMusic = MusicProviderCapabilities(
    radar: false,
    recentHistory: true,
    trackLike: true,
    albumFavorite: false,
    artistFavorite: false,
    playlistSave: false,
    playlistTrackMutation: true,
    playlistCreate: true,
    playlistDelete: false,
    dailyPlaylist: false,
    dailyTracks: true,
    personalFm: true,
    supportedNewAlbumRegions: [
      NewAlbumRegion.western,
      NewAlbumRegion.korea,
      NewAlbumRegion.japan,
    ],
    supportedNewSongCategories: [
      NewSongCategory.western,
      NewSongCategory.japan,
      NewSongCategory.korea,
      NewSongCategory.latest,
    ],
  );

  final bool radar;
  final bool recentHistory;
  final bool trackLike;
  final bool albumFavorite;
  final bool artistFavorite;
  final bool playlistSave;
  final bool playlistTrackMutation;
  final bool playlistCreate;
  final bool playlistDelete;

  /// Compatibility summary for callers that only need to know whether any
  /// library write exists. Presentation must gate individual actions above.
  bool get libraryMutations =>
      trackLike ||
      albumFavorite ||
      artistFavorite ||
      playlistSave ||
      playlistTrackMutation ||
      playlistCreate ||
      playlistDelete;
  final bool dailyPlaylist;
  final bool dailyTracks;
  final bool personalFm;
  final List<NewAlbumRegion> supportedNewAlbumRegions;
  final List<NewSongCategory> supportedNewSongCategories;

  /// Intersects Flutter product policy with the Core descriptor actually
  /// shipped in this process. An absent Core capability always fails closed;
  /// an extra Core capability never opts a Provider into an unapproved UI.
  MusicProviderCapabilities constrainedByCore(
    Iterable<String> implementedCapabilities,
  ) {
    final core = implementedCapabilities.toSet();
    bool has(String capability) => core.contains(capability);
    return MusicProviderCapabilities(
      radar: radar && has('Recommendations'),
      recentHistory: recentHistory && has('RecentHistoryRead'),
      trackLike: trackLike && has('TrackLikeMutation'),
      albumFavorite: albumFavorite && has('AlbumFavoriteMutation'),
      artistFavorite: artistFavorite && has('ArtistFavoriteMutation'),
      playlistSave: playlistSave && has('PlaylistSaveMutation'),
      playlistTrackMutation:
          playlistTrackMutation && has('PlaylistTrackMutation'),
      playlistCreate: playlistCreate && has('PlaylistCreation'),
      playlistDelete: playlistDelete && has('PlaylistDeletion'),
      dailyPlaylist: dailyPlaylist && has('Recommendations'),
      dailyTracks: dailyTracks && has('Recommendations'),
      personalFm: personalFm && has('Recommendations'),
      supportedNewAlbumRegions: has('Catalog')
          ? supportedNewAlbumRegions
          : const [],
      supportedNewSongCategories: has('Catalog')
          ? supportedNewSongCategories
          : const [],
    );
  }
}

@immutable
class MusicProviderDependencies {
  const MusicProviderDependencies({
    required this.authenticationGateway,
    required this.home,
    required this.library,
    required this.discovery,
    required this.capabilities,
    required this.initialCredentialRestore,
    this.desktopQuickLoginEnabled = false,
  });

  final QqMusicAuthenticationGateway authenticationGateway;
  final AuthenticatedHomeDependencies home;
  final AuthenticatedLibraryDependencies library;
  final AuthenticatedDiscoveryDependencies discovery;
  final MusicProviderCapabilities capabilities;
  final CredentialRestoreResult initialCredentialRestore;
  final bool desktopQuickLoginEnabled;
}

@immutable
class BuiltInProviderDependencies {
  const BuiltInProviderDependencies({
    required this.qqMusic,
    required this.netEase,
  });

  final MusicProviderDependencies qqMusic;
  final MusicProviderDependencies netEase;

  MusicProviderDependencies select(AppMusicProvider provider) =>
      switch (provider) {
        AppMusicProvider.qqMusic => qqMusic,
        AppMusicProvider.netEaseCloudMusic => netEase,
      };
}

@immutable
class AuthenticatedHomeDependencies {
  const AuthenticatedHomeDependencies({
    required this.accountSummaryGateway,
    required this.dailyRecommendationGateway,
    this.officialPlaylistGateway = const UnsupportedOfficialPlaylistGateway(),
    required this.personalizedPlaylistsGateway,
    required this.personalizedTracksGateway,
    required this.relatedTracksGateway,
    this.recentListeningFactory,
  });

  final AccountSummaryGateway accountSummaryGateway;
  final DailyRecommendationGateway dailyRecommendationGateway;
  final OfficialPlaylistGateway officialPlaylistGateway;
  final PersonalizedPlaylistsGateway personalizedPlaylistsGateway;
  final PersonalizedTracksGateway personalizedTracksGateway;
  final RelatedTracksGateway relatedTracksGateway;
  final RecentListeningGateway Function()? recentListeningFactory;
}

@immutable
class AuthenticatedLibraryDependencies {
  const AuthenticatedLibraryDependencies({
    required this.libraryGateway,
    required this.playlistDetailGateway,
    required this.albumTrackGateway,
    required this.albumDetailsGateway,
    required this.artistTrackGateway,
    required this.artistAlbumGateway,
    required this.favoriteAlbumGateway,
    required this.favoriteArtistGateway,
    this.recentPlaysGateway,
    this.trackLikeGateway,
    this.trackLikeStatusGateway,
    this.albumFavoriteGateway,
    this.playlistTrackGateway,
    this.playlistCreationGateway,
    this.playlistDeletionGateway,
  });

  final UserLibraryGateway libraryGateway;
  final PlaylistDetailGateway playlistDetailGateway;
  final AlbumTrackGateway albumTrackGateway;
  final AlbumDetailsGateway albumDetailsGateway;
  final ArtistTrackGateway artistTrackGateway;
  final ArtistAlbumGateway artistAlbumGateway;
  final FavoriteAlbumGateway favoriteAlbumGateway;
  final FavoriteArtistGateway favoriteArtistGateway;
  final RecentPlaysGateway? recentPlaysGateway;
  final TrackLikeGateway? trackLikeGateway;
  final TrackLikeStatusGateway? trackLikeStatusGateway;
  final AlbumFavoriteGateway? albumFavoriteGateway;
  final PlaylistTrackGateway? playlistTrackGateway;
  final PlaylistCreationGateway? playlistCreationGateway;
  final PlaylistDeletionGateway? playlistDeletionGateway;
}

@immutable
class AuthenticatedDiscoveryDependencies {
  const AuthenticatedDiscoveryDependencies({
    required this.trackSearchGateway,
    required this.artistSearchGateway,
    required this.albumSearchGateway,
    required this.playlistSearchGateway,
    required this.recommendedPlaylistGateway,
    required this.newAlbumGateway,
    required this.newSongGateway,
    required this.rankingGateway,
    required this.radarGateway,
    this.trackSuggestionGateway,
  });

  final TrackSearchGateway trackSearchGateway;
  final TrackSearchGateway? trackSuggestionGateway;
  final ArtistSearchGateway artistSearchGateway;
  final AlbumSearchGateway albumSearchGateway;
  final PlaylistSearchGateway playlistSearchGateway;
  final RecommendedPlaylistGateway recommendedPlaylistGateway;
  final NewAlbumGateway newAlbumGateway;
  final NewSongGateway newSongGateway;
  final RankingGateway rankingGateway;
  final RadarGateway radarGateway;
}

@immutable
class AuthenticatedPlaybackDependencies {
  const AuthenticatedPlaybackDependencies({
    required this.playbackHost,
    required this.trackCommentGateway,
  });

  final AppPlaybackHost playbackHost;
  final TrackCommentGateway trackCommentGateway;
}
