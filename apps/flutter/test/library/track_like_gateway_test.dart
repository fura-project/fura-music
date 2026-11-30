import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:flutterustmusic/authentication/credential_vault.dart';
import 'package:flutterustmusic/authentication/qq_session_continuation.dart';
import 'package:flutterustmusic/library/track_like_gateway.dart';
import 'package:flutterustmusic/src/rust/api/authentication.dart'
    as bridge_auth;
import 'package:flutterustmusic/src/rust/api/track_likes.dart' as bridge;

void main() {
  test('maps confirmed states and every typed failure', () {
    for (final pair in [
      (bridge.TrackLikeState.liked, TrackLikeState.liked),
      (bridge.TrackLikeState.notLiked, TrackLikeState.notLiked),
    ]) {
      final result = mapBridgeTrackLikeMutation(
        bridge.TrackLikeMutationResult(confirmedState: pair.$1),
      );
      expect(result.confirmedState, pair.$2);
      expect(result.failure, isNull);
    }

    final failures = {
      bridge.TrackLikeMutationFailure.coreUnavailable:
          TrackLikeMutationFailure.coreUnavailable,
      bridge.TrackLikeMutationFailure.authenticationRequired:
          TrackLikeMutationFailure.authenticationRequired,
      bridge.TrackLikeMutationFailure.credentialRejected:
          TrackLikeMutationFailure.credentialRejected,
      bridge.TrackLikeMutationFailure.networkOutcomeUnknown:
          TrackLikeMutationFailure.networkOutcomeUnknown,
      bridge.TrackLikeMutationFailure.serviceUnavailable:
          TrackLikeMutationFailure.serviceUnavailable,
      bridge.TrackLikeMutationFailure.invalidRequest:
          TrackLikeMutationFailure.invalidRequest,
      bridge.TrackLikeMutationFailure.invalidResponseOutcomeUnknown:
          TrackLikeMutationFailure.invalidResponseOutcomeUnknown,
      bridge.TrackLikeMutationFailure.replacedOutcomeUnknown:
          TrackLikeMutationFailure.replacedOutcomeUnknown,
      bridge.TrackLikeMutationFailure.cancelledOutcomeUnknown:
          TrackLikeMutationFailure.cancelledOutcomeUnknown,
      bridge.TrackLikeMutationFailure.alreadyRunning:
          TrackLikeMutationFailure.alreadyRunning,
    };
    for (final MapEntry(key: input, value: expected) in failures.entries) {
      final result = mapBridgeTrackLikeMutation(
        bridge.TrackLikeMutationResult(failure: input),
      );
      expect(result.confirmedState, isNull);
      expect(result.failure, expected);
    }
  });

  test('rejects contradictory or empty bridge results', () {
    for (final result in [
      const bridge.TrackLikeMutationResult(),
      const bridge.TrackLikeMutationResult(
        confirmedState: bridge.TrackLikeState.liked,
        failure: bridge.TrackLikeMutationFailure.serviceUnavailable,
      ),
    ]) {
      expect(
        mapBridgeTrackLikeMutation(result).failure,
        TrackLikeMutationFailure.invalidResponseOutcomeUnknown,
      );
    }
  });

  test('forwards opaque identity and desired state', () async {
    late String providerId;
    late String opaqueTrackId;
    late TrackLikeState desiredState;
    final gateway = RustTrackLikeGateway(
      credentialVault: _Vault(),
      operationFactory: (provider, opaque, desired) {
        providerId = provider;
        opaqueTrackId = opaque;
        desiredState = desired;
        return const _Operation(
          TrackLikeMutationResult(confirmedState: TrackLikeState.notLiked),
        );
      },
    );

    final result = await gateway
        .beginMutation(
          providerId: 'qq-music',
          opaqueTrackId: 'track:41001:7:fixtureTrackMid:fixtureFileMid',
          desiredState: TrackLikeState.notLiked,
        )
        .run();

    expect(providerId, 'qq-music');
    expect(opaqueTrackId, 'track:41001:7:fixtureTrackMid:fixtureFileMid');
    expect(desiredState, TrackLikeState.notLiked);
    expect(result.confirmedState, TrackLikeState.notLiked);
  });

  test('cleans rejected credentials only for the owning provider', () async {
    final qq = _Vault();
    final netease = _Vault();
    final gateway = RustTrackLikeGateway(
      credentialVault: qq,
      netEaseCredentialVault: netease,
      operationFactory: (_, _, _) => const _Operation(
        TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.credentialRejected,
        ),
      ),
    );

    await gateway
        .beginMutation(
          providerId: 'qq-music',
          opaqueTrackId: 'qq-track',
          desiredState: TrackLikeState.liked,
        )
        .run();
    expect(qq.deleteCount, 1);
    expect(netease.deleteCount, 0);

    await gateway
        .beginMutation(
          providerId: 'netease-cloud-music',
          opaqueTrackId: 'netease-track',
          desiredState: TrackLikeState.liked,
        )
        .run();
    expect(qq.deleteCount, 1);
    expect(netease.deleteCount, 1);
  });

  test('QQ rejection continues the session without replaying the mutation or deleting early', () async {
    final qq = _Vault();
    var continuationCount = 0;
    var mutationCount = 0;
    final gateway = RustTrackLikeGateway(
      credentialVault: qq,
      qqSessionContinuation: () async {
        continuationCount += 1;
      },
      operationFactory: (_, _, _) {
        mutationCount += 1;
        return const _Operation(
          TrackLikeMutationResult(
            failure: TrackLikeMutationFailure.credentialRejected,
          ),
        );
      },
    );

    final result = await gateway
        .beginMutation(
          providerId: 'qq-music',
          opaqueTrackId: 'opaque',
          desiredState: TrackLikeState.liked,
        )
        .run();

    expect(result.failure, TrackLikeMutationFailure.credentialRejected);
    expect(mutationCount, 1, reason: 'a remote write is never replayed');
    expect(continuationCount, 1);
    expect(qq.deleteCount, 0, reason: 'the continuation owns final cleanup');
  });

  test(
    'NetEase rejection continues the session without replaying the mutation',
    () async {
      final vault = _Vault();
      var continuationCount = 0;
      var mutationCount = 0;
      final gateway = RustTrackLikeGateway(
        netEaseCredentialVault: vault,
        neteaseSessionContinuation: () async {
          continuationCount += 1;
        },
        operationFactory: (_, _, _) {
          mutationCount += 1;
          return const _Operation(
            TrackLikeMutationResult(
              failure: TrackLikeMutationFailure.credentialRejected,
            ),
          );
        },
      );

      final result = await gateway
          .beginMutation(
            providerId: 'netease-cloud-music',
            opaqueTrackId: 'opaque',
            desiredState: TrackLikeState.liked,
          )
          .run();

      expect(result.failure, TrackLikeMutationFailure.credentialRejected);
      expect(mutationCount, 1, reason: 'a remote write is never replayed');
      expect(continuationCount, 1);
      expect(
        vault.deleteCount,
        0,
        reason: 'the continuation owns final cleanup',
      );
    },
  );

  test(
    'transient QQ continuation failure retains the durable credential',
    () async {
      final vault = _Vault();
      var mutationCount = 0;
      final gateway = RustTrackLikeGateway(
        credentialVault: vault,
        qqSessionContinuation: () async {
          throw StateError('synthetic transient continuation failure');
        },
        operationFactory: (_, _, _) {
          mutationCount += 1;
          return const _Operation(
            TrackLikeMutationResult(
              failure: TrackLikeMutationFailure.credentialRejected,
            ),
          );
        },
      );

      final result = await gateway
          .beginMutation(
            providerId: 'qq-music',
            opaqueTrackId: 'opaque',
            desiredState: TrackLikeState.liked,
          )
          .run();

      expect(result.failure, TrackLikeMutationFailure.credentialRejected);
      expect(mutationCount, 1);
      expect(vault.deleteCount, 0);
    },
  );

  test('cleans rejected credentials and exposes cleanup failure', () async {
    final deleted = _Vault();
    final rejected = RustTrackLikeGateway(
      credentialVault: deleted,
      operationFactory: (_, _, _) => const _Operation(
        TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.credentialRejected,
        ),
      ),
    );
    expect(
      (await rejected
              .beginMutation(
                providerId: 'qq-music',
                opaqueTrackId: 'opaque',
                desiredState: TrackLikeState.liked,
              )
              .run())
          .failure,
      TrackLikeMutationFailure.credentialRejected,
    );
    expect(deleted.deleteCount, 1);

    final cleanupFailure = RustTrackLikeGateway(
      credentialVault: _Vault(failDelete: true),
      operationFactory: (_, _, _) => const _Operation(
        TrackLikeMutationResult(
          failure: TrackLikeMutationFailure.credentialRejected,
        ),
      ),
    );
    expect(
      (await cleanupFailure
              .beginMutation(
                providerId: 'qq-music',
                opaqueTrackId: 'opaque',
                desiredState: TrackLikeState.liked,
              )
              .run())
          .failure,
      TrackLikeMutationFailure.credentialRejectedStorageCleanupFailed,
    );
  });

  test('maps direct status values and every typed failure', () {
    for (final pair in [
      (bridge.TrackLikeStatusValue.liked, TrackLikeDirectStatus.liked),
      (bridge.TrackLikeStatusValue.notLiked, TrackLikeDirectStatus.notLiked),
      (bridge.TrackLikeStatusValue.unknown, TrackLikeDirectStatus.unknown),
    ]) {
      final result = mapBridgeTrackLikeStatus(
        bridge.TrackLikeStatusResult(status: pair.$1),
      );
      expect(result.status, pair.$2);
      expect(result.failure, isNull);
    }

    final failures = {
      bridge.TrackLikeStatusFailure.coreUnavailable:
          TrackLikeStatusFailure.coreUnavailable,
      bridge.TrackLikeStatusFailure.unsupported:
          TrackLikeStatusFailure.unsupported,
      bridge.TrackLikeStatusFailure.authenticationRequired:
          TrackLikeStatusFailure.authenticationRequired,
      bridge.TrackLikeStatusFailure.credentialRejected:
          TrackLikeStatusFailure.credentialRejected,
      bridge.TrackLikeStatusFailure.rateLimited:
          TrackLikeStatusFailure.rateLimited,
      bridge.TrackLikeStatusFailure.network: TrackLikeStatusFailure.network,
      bridge.TrackLikeStatusFailure.serviceUnavailable:
          TrackLikeStatusFailure.serviceUnavailable,
      bridge.TrackLikeStatusFailure.invalidRequest:
          TrackLikeStatusFailure.invalidRequest,
      bridge.TrackLikeStatusFailure.invalidResponse:
          TrackLikeStatusFailure.invalidResponse,
      bridge.TrackLikeStatusFailure.replaced: TrackLikeStatusFailure.replaced,
      bridge.TrackLikeStatusFailure.cancelled: TrackLikeStatusFailure.cancelled,
      bridge.TrackLikeStatusFailure.alreadyRunning:
          TrackLikeStatusFailure.alreadyRunning,
    };
    for (final MapEntry(key: input, value: expected) in failures.entries) {
      final result = mapBridgeTrackLikeStatus(
        bridge.TrackLikeStatusResult(failure: input),
      );
      expect(result.status, isNull);
      expect(result.failure, expected);
    }

    for (final contradictory in [
      const bridge.TrackLikeStatusResult(),
      const bridge.TrackLikeStatusResult(
        status: bridge.TrackLikeStatusValue.liked,
        failure: bridge.TrackLikeStatusFailure.network,
      ),
    ]) {
      expect(
        mapBridgeTrackLikeStatus(contradictory).failure,
        TrackLikeStatusFailure.invalidResponse,
      );
    }
  });

  test('direct status gateway retries once after successful continuation and preserves vault on rate limit', () async {
    final vault = _Vault();
    var calls = 0;
    late bool sawBypassCache;
    final gateway = RustTrackLikeStatusGateway(
      credentialVault: vault,
      sessionContinuation: QqSessionContinuationCoordinator(
        SerializedCredentialVault(_Vault(), stagedVault: _Vault()),
        prepareAfterReadRejection: () async =>
            const bridge_auth.QqMusicRefreshPreparation(
              reusedNewGeneration: true,
            ),
      ),
      operationFactory: (provider, opaque, bypassCache) {
        calls += 1;
        sawBypassCache = bypassCache;
        return _StatusOperation(
          calls == 1
              ? const TrackLikeStatusResult(
                  failure: TrackLikeStatusFailure.credentialRejected,
                )
              : const TrackLikeStatusResult(
                  status: TrackLikeDirectStatus.liked,
                ),
        );
      },
    );

    final retried = await gateway
        .beginLookup(
          providerId: 'qq-music',
          opaqueTrackId: 'track:41001:0:fixtureMid:fixtureFileMid',
          bypassCache: true,
        )
        .run();
    expect(retried.status, TrackLikeDirectStatus.liked);
    expect(retried.failure, isNull);
    expect(calls, 2);
    expect(sawBypassCache, isTrue);
    expect(vault.deleteCount, 0);

    final rateLimitVault = _Vault();
    final rateLimitGateway = RustTrackLikeStatusGateway(
      credentialVault: rateLimitVault,
      operationFactory: (_, _, _) => const _StatusOperation(
        TrackLikeStatusResult(failure: TrackLikeStatusFailure.rateLimited),
      ),
    );
    final limited = await rateLimitGateway
        .beginLookup(
          providerId: 'qq-music',
          opaqueTrackId: 'track:41001:0:fixtureMid:fixtureFileMid',
        )
        .run();
    expect(limited.failure, TrackLikeStatusFailure.rateLimited);
    expect(rateLimitVault.deleteCount, 0);
  });

  test('direct status gateway returns cancelled when cancelled during session continuation', () async {
    final continuationGate = Completer<bridge_auth.QqMusicRefreshPreparation>();
    var calls = 0;
    final gateway = RustTrackLikeStatusGateway(
      credentialVault: _Vault(),
      sessionContinuation: QqSessionContinuationCoordinator(
        SerializedCredentialVault(_Vault(), stagedVault: _Vault()),
        prepareAfterReadRejection: () => continuationGate.future,
      ),
      operationFactory: (_, _, _) {
        calls += 1;
        return const _StatusOperation(
          TrackLikeStatusResult(
            failure: TrackLikeStatusFailure.credentialRejected,
          ),
        );
      },
    );

    final operation = gateway.beginLookup(
      providerId: 'qq-music',
      opaqueTrackId: 'track:41001:0:fixtureMid:fixtureFileMid',
    );
    final future = operation.run();
    await pumpEventQueue();
    expect(operation.cancel(), isTrue);
    continuationGate.complete(
      const bridge_auth.QqMusicRefreshPreparation(reusedNewGeneration: true),
    );
    final result = await future;
    expect(result.status, isNull);
    expect(result.failure, TrackLikeStatusFailure.cancelled);
    expect(calls, 1);
  });
}

class _StatusOperation implements TrackLikeStatusOperation {
  const _StatusOperation(this.result);

  final TrackLikeStatusResult result;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeStatusResult> run() async => result;
}

class _Operation implements TrackLikeMutationOperation {
  const _Operation(this.result);

  final TrackLikeMutationResult result;

  @override
  bool cancel() => true;

  @override
  Future<TrackLikeMutationResult> run() async => result;
}

class _Vault implements CredentialVault {
  _Vault({this.failDelete = false});

  final bool failDelete;
  int deleteCount = 0;

  @override
  Future<void> delete() async {
    deleteCount += 1;
    if (failDelete) {
      throw StateError('synthetic cleanup failure');
    }
  }

  @override
  Future<Uint8List?> read() async => null;

  @override
  Future<void> write(Uint8List document) async {}
}
