import 'dart:async';

typedef LivePreviewDraft = ({int revision, int? previewRevision, bool full});

/// Debounces automatic previews. The editor supplies a draft only while
/// live submission is possible; the engine owns every job once submitted.
class LivePreviewScheduler {
  LivePreviewScheduler({
    required this.readDraft,
    required this.submit,
    this.sample,
  });

  final LivePreviewDraft? Function() readDraft;
  final void Function() submit;
  // A completed sample may lag the thumb within one gesture. It may never
  // publish after release, disable, or the start of a different gesture.
  final void Function(bool Function() stillDragging)? sample;
  int _gesture = 0;
  int? _sampledRevision;
  bool _dragging = false, _settle = false;
  Timer? _pending;
  int? _submitted;
  bool _enabled = false;
  bool get enabled => _enabled;

  void setEnabled(bool enabled) {
    _gesture++;
    _dragging = _settle = false;
    _enabled = enabled;
    _submitted = null;
    refresh();
  }

  /// Manual previews and fine editing can submit this same revision.
  void markSubmitted(int revision) => _submitted = revision;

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
    _settle = !value;
    refresh();
  }

  void refresh() {
    if (_dragging) {
      if (sample == null || _pending?.isActive == true) return;
      final draft = _nextDraft();
      if (draft == null || draft.revision == _sampledRevision) return;
      final gesture = _gesture;
      _pending = Timer(const Duration(milliseconds: 100), () {
        final latest = _nextDraft();
        if (latest == null || latest.revision == _sampledRevision) return;
        _sampledRevision = latest.revision;
        sample!(() => _gesture == gesture && _dragging);
      });
      return;
    }
    _pending?.cancel();
    final draft = _nextDraft();
    if (draft == null) return;
    final delay = _settle
        ? Duration.zero
        : Duration(milliseconds: draft.full ? 750 : 350);
    _pending = Timer(delay, () {
      // Locks and manual submissions may change during the debounce.
      if (_nextDraft()?.revision != draft.revision) return;
      _settle = false;
      _submitted = draft.revision;
      submit();
    });
  }

  void dispose() {
    _enabled = _dragging = false;
    _gesture++;
    _pending?.cancel();
  }
}
