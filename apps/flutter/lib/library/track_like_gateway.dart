import 'package:flutter/foundation.dart';
import 'package:flutterustmusic/authentication/credential_vault.dart';
import 'package:flutterustmusic/authentication/qq_session_continuation.dart';
import 'package:flutterustmusic/library/remote_mutation_support.dart';
import 'package:flutterustmusic/src/rust/api/track_likes.dart' as bridge;

enum TrackLikeState { liked, notLiked }

enum TrackLikeDirectStatus { liked, notLiked, unknown }

enum TrackLikeStatusFailure {
  coreUnavailable,
  unsupported,
  authenticationRequired,
  credentialRejected,
  credentialRejectedStorageCleanupFailed,
  rateLimited,
  network,
  serviceUnavailable,
  invalidRequest,
  invalidResponse,
  replaced,
  cancelled,
  alreadyRunning,
}

class TrackLikeStatusResult {
  const TrackLikeStatusResult({this.status, this.failure});

  final TrackLikeDirectStatus? status;
  final TrackLikeStatusFailure? failure;
}

abstract interface class TrackLikeStatusGateway {
  TrackLikeStatusOperation beginLookup({
    required String providerId,
    required String opaqueTrackId,
    bool bypassCache = false,
  });
}

abstract interface class TrackLikeStatusOperation {
  Future<TrackLikeStatusResult> run();
  bool cancel();
}

typedef TrackLikeStatusOperationFactory = TrackLikeStatusOperation Function(
  String providerId,
  String opaqueTrackId,
  bool bypassCache,
);

class RustTrackLikeStatusGateway implements TrackLikeStatusGateway {
  RustTrackLikeStatusGateway({
    CredentialVault? credentialVault,
    this.sessionContinuation,
    TrackLikeStatusOperationFactory? operationFactory,
  }) : _operationFactory = operationFactory ?? _beginRustStatusLookup,
       _credentialVault = SerializedCredentialVault(
         credentialVault ?? PlatformCredentialVault(),
       );

  final CredentialVault _credentialVault;
  final SessionContinuationCoordinator? sessionContinuation;
  final TrackLikeStatusOperationFactory _operationFactory;

  @override
  TrackLikeStatusOperation beginLookup({
    required String providerId,
    required String opaqueTrackId,
    bool bypassCache = false,
  }) => _VaultCleaningTrackLikeStatusOperation(
    () => _operationFactory(providerId, opaqueTrackId, bypassCache),
    _credentialVault,
    sessionContinuation,
  );
}

TrackLikeStatusOperation _beginRustStatusLookup(
  String providerId,
  String opaqueTrackId,
  bool bypassCache,
) => _RustTrackLikeStatusOperation(
  bridge.beginTrackLikeStatusLookup(
    providerId: providerId,
    opaqueTrackId: opaqueTrackId,
    bypassCache: bypassCache,
  ),
);

class _RustTrackLikeStatusOperation implements TrackLikeStatusOperation {
  const _RustTrackLikeStatusOperation(this._handle);

  final bridge.TrackLikeStatusHandle _handle;

  @override
  bool cancel() => _handle.cancel();

  @override
  Future<TrackLikeStatusResult> run() async {
    try {
      return mapBridgeTrackLikeStatus(await _handle.run());
    } on Object {
      return const TrackLikeStatusResult(
        failure: TrackLikeStatusFailure.coreUnavailable,
      );
    }
  }
}

class _VaultCleaningTrackLikeStatusOperation
    implements TrackLikeStatusOperation {
  _VaultCleaningTrackLikeStatusOperation(
    this._factory,
    this._vault,
    this._continuation,
  ) : _inner = _factory();

  final TrackLikeStatusOperation Function() _factory;
  TrackLikeStatusOperation _inner;
  final CredentialVault _vault;
  final SessionContinuationCoordinator? _continuation;
  bool _cancelled = false;

  @override
  bool cancel() {
    _cancelled = true;
    return _inner.cancel();
  }

  @override
  Future<TrackLikeStatusResult> run() async {
    final result = await _inner.run();
    if (result.failure != TrackLikeStatusFailure.credentialRejected) {
      return result;
    }
    if (_continuation != null) {
      final outcome = await _continuation.continueAfterReadRejection();
      if (_cancelled) {
        return const TrackLikeStatusResult(
          failure: TrackLikeStatusFailure.cancelled,
        );
      }
      if (outcome == QqSessionContinuationResult.continued) {
        _inner = _factory();
        return _inner.run();
      }
      if (outcome != QqSessionContinuationResult.reauthenticationRequired) {
        return const TrackLikeStatusResult(
          failure: TrackLikeStatusFailure.serviceUnavailable,
        );
      }
      return result;
    }
    try {
      await _vault.delete();
      return result;
    } on Object {
      return const TrackLikeStatusResult(
        failure: TrackLikeStatusFailure.credentialRejectedStorageCleanupFailed,
      );
    }
  }
}

@visibleForTesting
TrackLikeStatusResult mapBridgeTrackLikeStatus(
  bridge.TrackLikeStatusResult result,
) {
  final failure = result.failure;
  final status = result.status;
  if ((failure == null) == (status == null)) {
    return const TrackLikeStatusResult(
      failure: TrackLikeStatusFailure.invalidResponse,
    );
  }
  if (failure != null) {
    return TrackLikeStatusResult(
      failure: mapBridgeTrackLikeStatusFailure(failure),
    );
  }
  return TrackLikeStatusResult(
    status: switch (status!) {
      bridge.TrackLikeStatusValue.liked => TrackLikeDirectStatus.liked,
      bridge.TrackLikeStatusValue.notLiked => TrackLikeDirectStatus.notLiked,
      bridge.TrackLikeStatusValue.unknown => TrackLikeDirectStatus.unknown,
    },
  );
}

@visibleForTesting
TrackLikeStatusFailure mapBridgeTrackLikeStatusFailure(
  bridge.TrackLikeStatusFailure failure,
) => switch (failure) {
  bridge.TrackLikeStatusFailure.coreUnavailable =>
    TrackLikeStatusFailure.coreUnavailable,
  bridge.TrackLikeStatusFailure.unsupported =>
    TrackLikeStatusFailure.unsupported,
  bridge.TrackLikeStatusFailure.authenticationRequired =>
    TrackLikeStatusFailure.authenticationRequired,
  bridge.TrackLikeStatusFailure.credentialRejected =>
    TrackLikeStatusFailure.credentialRejected,
  bridge.TrackLikeStatusFailure.rateLimited =>
    TrackLikeStatusFailure.rateLimited,
  bridge.TrackLikeStatusFailure.network => TrackLikeStatusFailure.network,
  bridge.TrackLikeStatusFailure.serviceUnavailable =>
    TrackLikeStatusFailure.serviceUnavailable,
  bridge.TrackLikeStatusFailure.invalidRequest =>
    TrackLikeStatusFailure.invalidRequest,
  bridge.TrackLikeStatusFailure.invalidResponse =>
    TrackLikeStatusFailure.invalidResponse,
  bridge.TrackLikeStatusFailure.replaced => TrackLikeStatusFailure.replaced,
  bridge.TrackLikeStatusFailure.cancelled => TrackLikeStatusFailure.cancelled,
  bridge.TrackLikeStatusFailure.alreadyRunning =>
    TrackLikeStatusFailure.alreadyRunning,
};

enum TrackLikeMutationFailure {
  coreUnavailable,
  authenticationRequired,
  credentialRejected,
  credentialRejectedStorageCleanupFailed,
  networkOutcomeUnknown,
  serviceUnavailable,
  invalidRequest,
  invalidResponseOutcomeUnknown,
  replacedOutcomeUnknown,
  cancelledOutcomeUnknown,
  alreadyRunning,
}

class TrackLikeMutationResult {
  const TrackLikeMutationResult({this.confirmedState, this.failure});

  final TrackLikeState? confirmedState;
  final TrackLikeMutationFailure? failure;
}

abstract interface class TrackLikeGateway {
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  });
}

abstract interface class TrackLikeMutationOperation {
  Future<TrackLikeMutationResult> run();
  bool cancel();
}

typedef TrackLikeMutationOperationFactory = TrackLikeMutationOperation Function(
  String providerId,
  String opaqueTrackId,
  TrackLikeState desiredState,
);

class RustTrackLikeGateway implements TrackLikeGateway {
  RustTrackLikeGateway({
    CredentialVault? credentialVault,
    CredentialVault? netEaseCredentialVault,
    this.qqSessionContinuation,
    this.neteaseSessionContinuation,
    TrackLikeMutationOperationFactory? operationFactory,
  }) : _operationFactory = operationFactory ?? _beginRustMutation,
       _qqCredentialVault = SerializedCredentialVault(
         credentialVault ?? PlatformCredentialVault(),
       ),
       _netEaseCredentialVault = SerializedCredentialVault(
         netEaseCredentialVault ??
             PlatformCredentialVault(
               credentialKey: PlatformCredentialVault.netEaseCredentialKey,
             ),
       );

  final CredentialVault _qqCredentialVault;
  final CredentialVault _netEaseCredentialVault;
  final CredentialRejectionContinuation? qqSessionContinuation;
  final CredentialRejectionContinuation? neteaseSessionContinuation;
  final TrackLikeMutationOperationFactory _operationFactory;

  @override
  TrackLikeMutationOperation beginMutation({
    required String providerId,
    required String opaqueTrackId,
    required TrackLikeState desiredState,
  }) {
    final operation = _operationFactory(
      providerId,
      opaqueTrackId,
      desiredState,
    );
    final vault = switch (providerId) {
      'qq-music' => _qqCredentialVault,
      'netease-cloud-music' => _netEaseCredentialVault,
      _ => null,
    };
    return vault == null
        ? operation
        : _VaultCleaningTrackLikeMutationOperation(
            operation,
            vault,
            continueSession: switch (providerId) {
              'qq-music' => qqSessionContinuation,
              'netease-cloud-music' => neteaseSessionContinuation,
              _ => null,
            },
          );
  }
}

TrackLikeMutationOperation _beginRustMutation(
  String providerId,
  String opaqueTrackId,
  TrackLikeState desiredState,
) => _RustTrackLikeMutationOperation(
  bridge.beginTrackLikeMutation(
    providerId: providerId,
    opaqueTrackId: opaqueTrackId,
    desiredState: switch (desiredState) {
      TrackLikeState.liked => bridge.TrackLikeState.liked,
      TrackLikeState.notLiked => bridge.TrackLikeState.notLiked,
    },
  ),
);

class _RustTrackLikeMutationOperation implements TrackLikeMutationOperation {
  const _RustTrackLikeMutationOperation(this._handle);

  final bridge.TrackLikeMutationHandle _handle;

  @override
  bool cancel() => _handle.cancel();

  @override
  Future<TrackLikeMutationResult> run() async {
    try {
      return mapBridgeTrackLikeMutation(await _handle.run());
    } on Object {
      return const TrackLikeMutationResult(
        failure: TrackLikeMutationFailure.coreUnavailable,
      );
    }
  }
}

class _VaultCleaningTrackLikeMutationOperation
    implements TrackLikeMutationOperation {
  const _VaultCleaningTrackLikeMutationOperation(
    this._inner,
    this._credentialVault, {
    this.continueSession,
  });

  final TrackLikeMutationOperation _inner;
  final CredentialVault _credentialVault;
  final CredentialRejectionContinuation? continueSession;

  @override
  bool cancel() => _inner.cancel();

  @override
  Future<TrackLikeMutationResult> run() async {
    final result = await _inner.run();
    return finishRemoteMutationCredentialRejection(
      result: result,
      credentialRejected:
          result.failure == TrackLikeMutationFailure.credentialRejected,
      credentialVault: _credentialVault,
      cleanupFailureResult: const TrackLikeMutationResult(
        failure:
            TrackLikeMutationFailure.credentialRejectedStorageCleanupFailed,
      ),
      continueSession: continueSession,
    );
  }
}

@visibleForTesting
TrackLikeMutationResult mapBridgeTrackLikeMutation(
  bridge.TrackLikeMutationResult result,
) {
  final failure = result.failure;
  final confirmedState = result.confirmedState;
  if ((failure == null) == (confirmedState == null)) {
    return const TrackLikeMutationResult(
      failure: TrackLikeMutationFailure.invalidResponseOutcomeUnknown,
    );
  }
  if (failure != null) {
    return TrackLikeMutationResult(
      failure: mapBridgeTrackLikeMutationFailure(failure),
    );
  }
  return TrackLikeMutationResult(
    confirmedState: switch (confirmedState!) {
      bridge.TrackLikeState.liked => TrackLikeState.liked,
      bridge.TrackLikeState.notLiked => TrackLikeState.notLiked,
    },
  );
}

@visibleForTesting
TrackLikeMutationFailure mapBridgeTrackLikeMutationFailure(
  bridge.TrackLikeMutationFailure failure,
) => switch (failure) {
  bridge.TrackLikeMutationFailure.coreUnavailable =>
    TrackLikeMutationFailure.coreUnavailable,
  bridge.TrackLikeMutationFailure.authenticationRequired =>
    TrackLikeMutationFailure.authenticationRequired,
  bridge.TrackLikeMutationFailure.credentialRejected =>
    TrackLikeMutationFailure.credentialRejected,
  bridge.TrackLikeMutationFailure.networkOutcomeUnknown =>
    TrackLikeMutationFailure.networkOutcomeUnknown,
  bridge.TrackLikeMutationFailure.serviceUnavailable =>
    TrackLikeMutationFailure.serviceUnavailable,
  bridge.TrackLikeMutationFailure.invalidRequest =>
    TrackLikeMutationFailure.invalidRequest,
  bridge.TrackLikeMutationFailure.invalidResponseOutcomeUnknown =>
    TrackLikeMutationFailure.invalidResponseOutcomeUnknown,
  bridge.TrackLikeMutationFailure.replacedOutcomeUnknown =>
    TrackLikeMutationFailure.replacedOutcomeUnknown,
  bridge.TrackLikeMutationFailure.cancelledOutcomeUnknown =>
    TrackLikeMutationFailure.cancelledOutcomeUnknown,
  bridge.TrackLikeMutationFailure.alreadyRunning =>
    TrackLikeMutationFailure.alreadyRunning,
};
