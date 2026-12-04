import 'dart:async';

typedef LivePreviewDraft = ({int revision, int? previewRevision, bool full});

/// Debounces automatic previews. The editor supplies a draft only while
/// live submission is possible; the engine owns every job once submitted.
class LivePreviewScheduler {
  LivePreviewScheduler({
    required this.readDraft,
    required this.submit,
    this.canSubmit,
    this.sample,
  });

  final LivePreviewDraft? Function() readDraft;
  final bool Function()? canSubmit;
  final void Function(void Function() allowRetry) submit;
  // A completed sample may lag the thumb within one gesture. It may never
  // publish after release, disable, or the start of a different gesture.
  final void Function(bool Function() stillDragging, void Function() allowRetry)?
      sample;
  int _gesture = 0;
  int? _sampledRevision;
  bool _dragging = false;
  int? _settleRevision;
  Timer? _pending;
  int? _submitted;
  Object? _attempt;
  bool _enabled = false;
  bool get enabled => _enabled;

  void setEnabled(bool enabled) {
    _gesture++;
    _dragging = false;
    _settleRevision = null;
    _attempt = null;
    _enabled = enabled;
    _submitted = null;
    refresh();
  }

  /// Manual previews and fine editing can submit this same revision.
  void Function() markSubmitted(int revision) {
    final attempt = _attempt = Object();
    _submitted = revision;
    return () {
      if (!identical(_attempt, attempt)) return;
      _attempt = null;
      _submitted = null;
    };
  }

  LivePreviewDraft? _nextDraft() {
    final draft = _enabled ? readDraft() : null;
    if (draft == null ||
        draft.previewRevision == draft.revision ||
        _submitted == draft.revision) {
      return null;
    }
    return draft;
  }

  void setDragging(bool value) {
    if (!_enabled || value == _dragging) return;
    _pending?.cancel();
    _gesture++;
    _dragging = value;
    _sampledRevision = null;
    _settleRevision = value ? null : _nextDraft()?.revision;
    refresh();
  }

  void refresh() {
    if (canSubmit?.call() == false) {
      _pending?.cancel();
      return;
    }
    if (_dragging) {
      if (sample == null || _pending?.isActive == true) return;
      final draft = _nextDraft();
      if (draft == null || draft.revision == _sampledRevision) return;
      final gesture = _gesture;
      _pending = Timer(const Duration(milliseconds: 100), () {
        if (canSubmit?.call() == false) return;
        final latest = _nextDraft();
        if (latest == null || latest.revision == _sampledRevision) return;
        _sampledRevision = latest.revision;
        bool stillDragging() => _gesture == gesture && _dragging;
        sample!(stillDragging, () {
          if (stillDragging() && _sampledRevision == latest.revision) {
            _sampledRevision = null;
          }
        });
      });
      return;
    }
    _pending?.cancel();
    final draft = _nextDraft();
    if (draft == null) return;
    final delay = _settleRevision == draft.revision
        ? Duration.zero
        : Duration(milliseconds: draft.full ? 750 : 350);
    _pending = Timer(delay, () {
      // Locks and manual submissions may change during the debounce.
      if (canSubmit?.call() == false ||
          _nextDraft()?.revision != draft.revision) {
        return;
      }
      _settleRevision = null;
      submit(markSubmitted(draft.revision));
    });
  }

  void dispose() {
    _enabled = _dragging = false;
    _attempt = null;
    _gesture++;
    _pending?.cancel();
  }
}
