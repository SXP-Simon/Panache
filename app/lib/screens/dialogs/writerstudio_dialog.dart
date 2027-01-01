import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show defaultTargetPlatform, kIsWeb;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart' show Clipboard, ClipboardData;
import 'package:path/path.dart' as p;

import '../../l10n/app_localizations.dart';
import '../../models/writerstudio_project.dart';
import '../../services/workspace.dart';
import '../../theme/nouveau_ornament.dart';
import '../../widgets/writerstudio_preview.dart';

enum _Correction { width, pen, page }

class _Notice {
  const _Notice(
    this.message, {
    this.help,
    this.icon = Icons.error_outline,
    this.correction,
    this.neutral = false,
  });

  final String message;
  final String? help;
  final IconData icon;
  final _Correction? correction;
  final bool neutral;
}

/// Preserve the engine's localized page number. Remediation depends on the
/// error code, never on matching text supplied by an engine.
_Notice? _engineNotice(AppLocalizations l, Workspace workspace) {
  final code = workspace.generation.errorCode;
  if (code == null || !code.startsWith('writerstudio')) return null;
  String reason(String fallback) =>
      l.localeName.startsWith('zh') && workspace.error.isNotEmpty
      ? workspace.error
      : fallback;
  return switch (code) {
    'writerstudio_format' => _Notice(l.plotInvalid, help: l.plotInvalidHelp),
    'writerstudio_size' => _Notice(
      reason(l.plotSizeError),
      help: l.plotSizeFix,
      icon: Icons.straighten,
      correction: _Correction.width,
    ),
    'writerstudio_blank' => _Notice(
      reason(l.plotBlank),
      help: l.plotBlankHelp,
      icon: Icons.note_outlined,
      correction: _Correction.page,
    ),
    'writerstudio_page' => _Notice(
      reason(l.plotMissingPage),
      help: l.plotMissingHelp,
      icon: Icons.find_in_page_outlined,
      correction: _Correction.page,
    ),
    'writerstudio_limit' => _Notice(
      reason(l.plotLimit),
      help: l.plotLimitHelp,
      correction: _Correction.page,
    ),
    _ => _Notice(reason(l.plotFailed), help: l.plotFailedHelp),
  };
}

// file_saver returns a native path on Windows, a file URL on macOS and
// either a path or a provider URI on Linux. A browser only confirms dispatch.
String? writerStudioDesktopPath(String location, TargetPlatform platform) {
  if (platform == TargetPlatform.windows) {
    return p.windows.isAbsolute(location) && !p.windows.isRootRelative(location)
        ? location
        : null;
  }
  if (platform != TargetPlatform.linux && platform != TargetPlatform.macOS) {
    return null;
  }
  if (p.posix.isAbsolute(location)) return location;
  final uri = Uri.tryParse(location);
  if (uri == null ||
      !uri.isScheme('file') ||
      uri.authority.isNotEmpty ||
      uri.hasQuery ||
      uri.hasFragment ||
      !uri.hasAbsolutePath) {
    return null;
  }
  try {
    return uri.toFilePath(windows: false);
  } on UnsupportedError {
    return null;
  } on FormatException {
    return null;
  }
}

void showWriterStudioSaveNotice(
  BuildContext context,
  String location, {
  bool web = kIsWeb,
  bool svg = false,
  String? customSavedNotice,
  String? customWebNotice,
  bool replaceSnackBar = false,
}) {
  final l = AppLocalizations.of(context)!;
  final messenger = ScaffoldMessenger.of(context);
  final path = web
      ? null
      : writerStudioDesktopPath(location, defaultTargetPlatform);
  final notice = web
      ? (customWebNotice ??
            (svg ? l.plotSvgDownloadRequested : l.plotDownloadRequested))
      : (customSavedNotice ?? (svg ? l.plotSvgSaved : l.plotSaved));
  if (svg || replaceSnackBar) messenger.removeCurrentSnackBar();
  messenger.showSnackBar(
    SnackBar(
      content: Text(notice),
      duration: const Duration(seconds: 8),
      persist: false,
      action: path == null
          ? null
          : SnackBarAction(
              label: l.plotCopyPath,
              onPressed: () async {
                String message;
                try {
                  await Clipboard.setData(ClipboardData(text: path));
                  message = svg ? l.plotSvgPathCopied : l.plotPathCopied;
                } catch (_) {
                  message = l.plotPathCopyFailed;
                }
                if (messenger.mounted) {
                  messenger.showSnackBar(SnackBar(content: Text(message)));
                }
              },
            ),
    ),
  );
}

String? writerStudioError(AppLocalizations l, Workspace workspace) {
  final notice = _engineNotice(l, workspace);
  if (notice == null) return null;
  return [notice.message, ?notice.help].join('\n');
}

class WriterStudioDialog extends StatefulWidget {
  const WriterStudioDialog({
    super.key,
    required this.workspace,
    required this.save,
    this.saveSvg,
    this.saveExtra,
  });

  final Workspace workspace;
  final Future<String?> Function(Uint8List bytes) save;
  final Future<String?> Function(Uint8List bytes, int page)? saveSvg;
  final Future<String?> Function(
    Uint8List bytes,
    String extension,
    String fileName,
  )?
  saveExtra;

  @override
  State<WriterStudioDialog> createState() => _WriterStudioDialogState();
}

class _WriterStudioDialogState extends State<WriterStudioDialog> {
  Workspace get _w => widget.workspace;
  AppLocalizations get _l => AppLocalizations.of(context)!;
  final _width = TextEditingController(text: '210');
  final _pen = TextEditingController(text: '0.35');
  late final _page = TextEditingController(text: '${_w.page + 1}');
  bool _all = false;
  String _compensation = 'off', _mode = 'hybrid';
  bool _generating = false, _saving = false, _settingsOpen = false;
  // Polling can finish before the engine confirms a stop. Until it does,
  // keep the stop control available, including after a failed attempt.
  bool get _awaitingStop => _w.busy && _w.phase == 'cancelling';
  bool get _working => _generating || _awaitingStop;
  final _widthFocus = FocusNode(),
      _penFocus = FocusNode(),
      _pageFocus = FocusNode();
  _Notice? _error;
  ({
    WriterStudioRequest request,
    int revision,
    String text,
    Uint8List bytes,
    WriterStudioProject project,
    GlobalKey<WriterStudioPreviewState> key,
    WriterStudioInspection? inspection,
    bool calibration,
  })?
  _preview;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_generate());
    });
  }

  @override
  void dispose() {
    _width.dispose();
    _pen.dispose();
    _page.dispose();
    _widthFocus.dispose();
    _penFocus.dispose();
    _pageFocus.dispose();
    super.dispose();
  }

  int get _maxPage => _w.api.usesMobilePaperLimits ? 20 : 200;

  double? _millimetres(TextEditingController input, double min, double max) {
    final text = input.text.trim().replaceAll(RegExp('[,，。．]'), '.');
    final value = double.tryParse(text);
    return value != null && value >= min && value <= max ? value : null;
  }

  int? get _pageNumber {
    final number = int.tryParse(_page.text.trim(), radix: 10);
    return number != null && number >= 1 && number <= _maxPage ? number : null;
  }

  WriterStudioRequest? get _request {
    final width = _millimetres(_width, 10, 1000);
    final pen = _millimetres(_pen, .1, 2);
    final page = _all ? null : _pageNumber;
    if (width == null || pen == null || !_all && page == null) return null;
    return (
      widthMm: width,
      penMm: pen,
      page: page,
      mode: _mode,
      compensation: _compensation,
    );
  }

  bool get _current {
    final preview = _preview;
    if (preview == null || !_w.supportsWriterStudio) return false;
    if (preview.calibration) {
      return preview.request.widthMm == _millimetres(_width, 10, 1000) &&
          preview.request.penMm == _millimetres(_pen, .1, 2) &&
          preview.request.mode == _mode &&
          preview.request.compensation == _compensation;
    }
    return preview.revision == _w.writerStudioRevision &&
        preview.text == _w.text &&
        preview.request == _request;
  }

  _Notice get _stale =>
      _Notice(_l.plotStale, icon: Icons.refresh, neutral: true);

  void _changed(void Function() change) {
    setState(() {
      _error = _preview == null ? _stale : null;
      change();
    });
  }

  void _correct(_Correction correction, bool narrow) {
    final page = correction == _Correction.page;
    _changed(() {
      if (page) _all = false;
      _settingsOpen = narrow;
    });
    // A page field may just have been inserted by changing All to One.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final (focus, input) = switch (correction) {
        _Correction.page => (_pageFocus, _page),
        _Correction.pen => (_penFocus, _pen),
        _Correction.width => (_widthFocus, _width),
      };
      focus.requestFocus();
      input.selection = TextSelection(
        baseOffset: 0,
        extentOffset: input.text.length,
      );
      if (focus.context case final target?) {
        unawaited(Scrollable.ensureVisible(target, alignment: .5));
      }
    });
  }

  _Notice _failure() {
    if (_engineNotice(_l, _w) case final notice?) return notice;
    if (_w.generation.errorCode == 'page_limit') {
      return _Notice(_l.plotPageRange(_maxPage), correction: _Correction.page);
    }
    if (_w.error == 'validation') return _Notice(_l.validation);
    final wait = _w.generation.queueWaitSeconds;
    if (wait != null) {
      return _Notice(
        '${_l.queueFull} ${wait}s',
        icon: Icons.schedule,
        neutral: true,
      );
    }
    if (_w.error.isNotEmpty) return _Notice(_w.error);
    if (_w.phase == 'cancelled') {
      return _Notice(
        _l.plotCancelled,
        help: _l.plotCancelledHelp,
        icon: Icons.stop_circle_outlined,
        neutral: true,
      );
    }
    return _Notice(_l.plotFailed, help: _l.plotFailedHelp);
  }

  WriterStudioInspection? _comparison(WriterStudioRequest request) {
    final previous = _preview;
    if (previous == null ||
        previous.revision != _w.writerStudioRevision ||
        previous.text != _w.text ||
        previous.request.widthMm != request.widthMm ||
        previous.request.page != request.page) {
      return null;
    }
    return previous.key.currentState?.inspection;
  }

  Future<void> _generate() async {
    if (_working ||
        _saving ||
        !_w.generation.available ||
        !_w.supportsWriterStudio) {
      return;
    }
    final request = _request;
    if (request == null) return;
    FocusScope.of(context).unfocus();
    final inspection = _comparison(request);
    final revision = _w.writerStudioRevision;
    final text = _w.text;
    bool stale() => revision != _w.writerStudioRevision || text != _w.text;
    setState(() {
      _generating = true;
      _settingsOpen = false;
      _error = null;
      _preview = null;
    });
    try {
      final bytes = await _w.generateWriterStudio(
        widthMm: request.widthMm,
        penMm: request.penMm,
        compensation: request.compensation,
        mode: request.mode,
        page: request.page,
      );
      if (!mounted) return;
      if (bytes == null || stale()) {
        if (stale()) {
          _error = _stale;
        } else if (!_awaitingStop) {
          _error = _failure();
        }
        return;
      }
      final project = await WriterStudioProject.read(
        bytes,
        request,
        maxPages: _maxPage,
      );
      if (mounted && stale()) {
        _error = _stale;
      } else if (mounted) {
        _preview = (
          request: request,
          revision: revision,
          text: text,
          bytes: bytes,
          project: project,
          key: GlobalKey<WriterStudioPreviewState>(),
          inspection: inspection,
          calibration: false,
        );
      }
    } on FormatException {
      if (mounted) _error = _Notice(_l.plotInvalid, help: _l.plotInvalidHelp);
    } catch (_) {
      if (mounted) _error = _Notice(_l.plotFailed, help: _l.plotFailedHelp);
    } finally {
      if (mounted) setState(() => _generating = false);
    }
  }

  Future<void> _loadCalibration() async {
    if (_working || _saving || !_w.supportsWriterStudio) return;
    final width = _millimetres(_width, 10, 1000);
    if (width == null) {
      setState(
        () => _error = _Notice(
          _l.plotCalibrationSizeError,
          help: _l.plotSizeFix,
          icon: Icons.straighten,
          correction: _Correction.width,
        ),
      );
      return;
    }
    final pen = _millimetres(_pen, .1, 2);
    if (pen == null) {
      setState(
        () => _error = _Notice(
          _l.plotPenRangeError,
          icon: Icons.edit_outlined,
          correction: _Correction.pen,
        ),
      );
      return;
    }
    final previousPage = _preview?.project.pages.firstOrNull;
    final aspect = previousPage != null && previousPage.widthMm > 0
        ? previousPage.heightMm / previousPage.widthMm
        : 297.0 / 210.0;
    final height = (width * aspect * 10000).roundToDouble() / 10000;
    if (width < 80 || height < 80 || height > 1000) {
      setState(
        () => _error = _Notice(
          _l.plotCalibrationSizeError,
          help: _l.plotSizeFix,
          icon: Icons.straighten,
          correction: _Correction.width,
        ),
      );
      return;
    }
    FocusScope.of(context).unfocus();
    final revision = _w.writerStudioRevision;
    final text = _w.text;
    final request = (
      widthMm: width,
      penMm: pen,
      page: 1,
      mode: _mode,
      compensation: _compensation,
    );
    setState(() {
      _generating = true;
      _settingsOpen = false;
      _error = null;
    });
    try {
      final bytes = WriterStudioProject.calibrationBytes(
        widthMm: width,
        heightMm: height,
        penMm: pen,
        mode: _mode,
        compensation: _compensation,
        page: 1,
      );
      final project = await WriterStudioProject.read(
        bytes,
        request,
        maxPages: _maxPage,
      );
      if (!mounted) return;
      if (revision != _w.writerStudioRevision || text != _w.text) {
        _error = _stale;
        return;
      }
      _preview = (
        request: request,
        revision: revision,
        text: text,
        bytes: bytes,
        project: project,
        key: GlobalKey<WriterStudioPreviewState>(),
        inspection: null,
        calibration: true,
      );
    } on ArgumentError {
      if (mounted) {
        _error = _Notice(
          _l.plotCalibrationSizeError,
          help: _l.plotSizeFix,
          icon: Icons.straighten,
          correction: _Correction.width,
        );
      }
    } catch (_) {
      if (mounted) _error = _Notice(_l.plotFailed, help: _l.plotFailedHelp);
    } finally {
      if (mounted) setState(() => _generating = false);
    }
  }

  Future<void> _save() async {
    if (_working || _saving || !_current) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      // Use the bytes that produced this preview, even on Web. The click can
      // open the file picker immediately and no second render can differ.
      final location = await widget.save(_preview!.bytes);
      if (mounted && location != null) Navigator.pop(context, location);
    } catch (_) {
      if (mounted) _error = _Notice(_l.plotSaveFailed);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _saveSvg() async {
    final saveSvg = widget.saveSvg;
    if (_working || _saving || !_current || saveSvg == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final preview = _preview!;
      final page =
          preview.key.currentState?.currentPage ?? preview.project.pages.first;
      final bytes = utf8.encode(page.toSvg(penMm: preview.request.penMm));
      final location = await saveSvg(bytes, page.number);
      final drawing = preview.key.currentContext;
      if (drawing != null && drawing.mounted && location != null) {
        showWriterStudioSaveNotice(drawing, location, svg: true);
      }
    } catch (_) {
      if (mounted) _error = _Notice(_l.plotSaveFailed);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _saveExtraFormat(String kind) async {
    final saveExtra = widget.saveExtra;
    if (_working || _saving || !_current || saveExtra == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final preview = _preview!;
      final page =
          preview.key.currentState?.currentPage ?? preview.project.pages.first;
      final (bytes, ext, name, savedNotice, webNotice) = switch (kind) {
        'gcode-frame' => (
          utf8.encode(page.toFramingGcode(penMm: preview.request.penMm)),
          'gcode',
          'Panache-p${page.number}-frame',
          _l.plotFrameGcodeSaved,
          _l.plotGcodeDownloadRequested,
        ),
        'gcode-z' => (
          utf8.encode(page.toGcode(penMm: preview.request.penMm)),
          'gcode',
          'Panache-p${page.number}',
          _l.plotGcodeSaved,
          _l.plotGcodeDownloadRequested,
        ),
        'gcode-servo' => (
          utf8.encode(page.toGcode(penMm: preview.request.penMm, servo: true)),
          'gcode',
          'Panache-p${page.number}-servo',
          _l.plotGcodeSaved,
          _l.plotGcodeDownloadRequested,
        ),
        'hpgl' => (
          utf8.encode(page.toHpgl(penMm: preview.request.penMm)),
          'hpgl',
          'Panache-p${page.number}',
          _l.plotHpglSaved,
          _l.plotHpglDownloadRequested,
        ),
        _ => (
          utf8.encode(
            preview.project.toPlotterJson(
              penMm: preview.request.penMm,
              mode: preview.request.mode,
              compensation: preview.request.compensation,
            ),
          ),
          'json',
          'Panache.plotter',
          _l.plotJsonSaved,
          _l.plotJsonDownloadRequested,
        ),
      };
      final location = await saveExtra(bytes, ext, name);
      final drawing = preview.key.currentContext;
      if (drawing != null && drawing.mounted && location != null) {
        showWriterStudioSaveNotice(
          drawing,
          location,
          customSavedNotice: savedNotice,
          customWebNotice: webNotice,
          replaceSnackBar: true,
        );
      }
    } catch (_) {
      if (mounted) _error = _Notice(_l.plotSaveFailed);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Widget _choices<T extends Object>(
    String key,
    T value,
    Map<T, String> labels,
    ValueChanged<T> choose,
  ) {
    final enabled = !_working && !_saving;
    return LayoutBuilder(
      builder: (context, constraints) {
        final vertical =
            labels.length > 3 &&
            constraints.maxWidth < MediaQuery.textScalerOf(context).scale(280);
        final button = SegmentedButton<T>(
          key: ValueKey('plot-$key'),
          expandedInsets: vertical ? null : EdgeInsets.zero,
          showSelectedIcon: false,
          direction: vertical ? Axis.vertical : Axis.horizontal,
          segments: [
            for (final item in labels.entries)
              ButtonSegment(
                value: item.key,
                label: Text(
                  item.value,
                  key: ValueKey('plot-$key-${item.key}'),
                  textAlign: TextAlign.center,
                ),
              ),
          ],
          selected: {value},
          onSelectionChanged: enabled
              ? (values) => _changed(() => choose(values.single))
              : null,
        );
        return vertical
            ? SizedBox(width: double.infinity, child: button)
            : button;
      },
    );
  }

  Widget _field(
    String key,
    TextEditingController input,
    String label, {
    double? min,
    double? max,
  }) {
    final invalid = min == null
        ? _pageNumber == null
        : _millimetres(input, min, max!) == null;
    return TextField(
      key: ValueKey('plot-$key'),
      controller: input,
      focusNode: switch (key) {
        'page' => _pageFocus,
        'width' => _widthFocus,
        'pen' => _penFocus,
        _ => null,
      },
      enabled: !_working && !_saving,
      keyboardType: TextInputType.numberWithOptions(decimal: min != null),
      onChanged: (_) => _changed(() {}),
      decoration: InputDecoration(
        labelText: label,
        suffixText: min == null ? null : 'mm',
        errorMaxLines: 4,
        errorText: !invalid
            ? null
            : min == null
            ? _l.plotPageRange(_maxPage)
            : _l.validationParamRange(label, '$min', '$max'),
      ),
    );
  }

  Widget _fields(Widget first, Widget second, {int flex = 1}) => LayoutBuilder(
    builder: (context, box) {
      if (box.maxWidth < 280 ||
          MediaQuery.textScalerOf(context).scale(16) > 20) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: [first, second],
        );
      }
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Expanded(flex: flex, child: first),
          Expanded(child: second),
        ],
      );
    },
  );

  Widget _settings() {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    Widget heading(IconData icon, String label) => Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Row(
        children: [
          Icon(icon, color: colors.secondary, size: 19),
          const SizedBox(width: 8),
          Expanded(child: Text(label, style: theme.textTheme.titleMedium)),
        ],
      ),
    );
    Widget help(String text) => Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Text(
        text,
        style: theme.textTheme.bodyMedium?.copyWith(
          color: colors.onSurfaceVariant,
        ),
      ),
    );
    final range = _choices('range', _all, {
      false: _l.plotOne,
      true: _l.plotAll,
    }, (v) => _all = v);
    return SingleChildScrollView(
      key: const ValueKey('plot-settings'),
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: const EdgeInsets.fromLTRB(4, 4, 12, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          heading(Icons.description_outlined, _l.plotPaper),
          const SizedBox(height: 6),
          _fields(
            _field('width', _width, _l.plotPaperWidth, min: 10, max: 1000),
            _field('pen', _pen, _l.plotPenWidth, min: .1, max: 2),
          ),
          const SizedBox(height: 4),
          Wrap(
            spacing: 8,
            children: [
              for (final (size, width) in [('A4', 210), ('A5', 148)])
                ChoiceChip(
                  key: ValueKey('plot-paper-$size'),
                  label: Text('$size · $width mm'),
                  tooltip: _l.plotWidthPreset(width),
                  showCheckmark: false,
                  selected: _millimetres(_width, 10, 1000) == width,
                  onSelected: _working || _saving
                      ? null
                      : (_) => _changed(() => _width.text = '$width'),
                ),
            ],
          ),
          help(_l.plotSizeHelp),
          const SizedBox(height: 16),
          heading(Icons.auto_stories_outlined, _l.plotRange),
          if (_all)
            range
          else
            _fields(range, _field('page', _page, _l.plotPage), flex: 2),
          const SizedBox(height: 16),
          heading(Icons.gesture, _l.plotPaths),
          _choices('mode', _mode, {
            'hybrid': _l.plotHybrid,
            'centerline': _l.plotCenterline,
          }, (v) => _mode = v),
          help(_mode == 'hybrid' ? _l.plotHybridHelp : _l.plotCenterlineHelp),
          const SizedBox(height: 16),
          heading(Icons.line_weight, _l.plotWeight),
          _choices('compensation', _compensation, {
            'off': _l.plotOff,
            'light': _l.plotLight,
            'full': _l.plotFull,
            'pressure': _l.plotPressure,
          }, (v) => _compensation = v),
          help(switch (_compensation) {
            'light' => _l.plotLightHelp,
            'full' => _l.plotFullHelp,
            'pressure' => _l.plotPressureHelp,
            _ => _l.plotOffHelp,
          }),
          const SizedBox(height: 16),
          heading(Icons.straighten_outlined, _l.plotCalibration),
          SizedBox(
            width: double.infinity,
            child: _preview?.calibration == true && _current
                ? OutlinedButton.icon(
                    key: const ValueKey('plot-back-to-manuscript'),
                    onPressed: !_working && !_saving && _w.generation.available
                        ? () => unawaited(_generate())
                        : null,
                    icon: const Icon(Icons.article_outlined),
                    label: Text(_l.plotBackToManuscript),
                  )
                : OutlinedButton.icon(
                    key: const ValueKey('plot-load-calibration'),
                    onPressed: !_working && !_saving && _w.supportsWriterStudio
                        ? () => unawaited(_loadCalibration())
                        : null,
                    icon: const Icon(Icons.straighten_outlined),
                    label: Text(_l.plotLoadCalibration),
                  ),
          ),
          help(_l.plotCalibrationHelp),
        ],
      ),
    );
  }

  Widget _notice(_Notice notice, bool narrow) {
    final theme = Theme.of(context);
    final c = theme.colorScheme;
    final action = notice.correction;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.surfaceContainerLow,
        borderRadius: BorderRadius.circular(20),
      ),
      child: Center(
        child: SingleChildScrollView(
          key: const ValueKey('plot-feedback'),
          padding: EdgeInsets.all(narrow ? 16 : 24),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 440),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                CircleAvatar(
                  radius: 32,
                  backgroundColor: notice.neutral
                      ? c.secondaryContainer
                      : c.errorContainer,
                  foregroundColor: notice.neutral
                      ? c.onSecondaryContainer
                      : c.onErrorContainer,
                  child: Icon(notice.icon, size: 32),
                ),
                const SizedBox(height: 16),
                Semantics(
                  key: const ValueKey('plot-announcement'),
                  liveRegion: true,
                  container: true,
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        notice.message,
                        key: const ValueKey('plot-message'),
                        textAlign: TextAlign.center,
                        style: narrow
                            ? theme.textTheme.titleMedium
                            : theme.textTheme.titleLarge,
                      ),
                      if (notice.help case final help?) ...[
                        const SizedBox(height: 10),
                        Text(
                          help,
                          key: const ValueKey('plot-advice'),
                          textAlign: TextAlign.center,
                          style: theme.textTheme.bodyLarge?.copyWith(
                            color: c.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
                if (action != null) ...[
                  const SizedBox(height: 18),
                  FilledButton.tonalIcon(
                    key: const ValueKey('plot-correct'),
                    onPressed: () => _correct(action, narrow),
                    icon: Icon(switch (action) {
                      _Correction.width => Icons.straighten,
                      _Correction.pen => Icons.edit_outlined,
                      _Correction.page => Icons.description_outlined,
                    }),
                    label: Text(switch (action) {
                      _Correction.width => _l.plotChangeWidth,
                      _Correction.pen => _l.plotChangePen,
                      _Correction.page => _l.plotChoosePage,
                    }),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _drawing(bool narrow, _Notice? error) {
    final preview = _preview;
    if (_working) {
      final completed = _w.generation.pagesCompleted;
      final retry = _awaitingStop && !_w.stopping;
      return Center(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (retry)
                const Icon(Icons.warning_amber_rounded)
              else
                const CircularProgressIndicator(),
              const SizedBox(height: 12),
              Semantics(
                liveRegion: true,
                child: Text(
                  retry
                      ? _l.plotStopUnconfirmed
                      : _w.stopping
                      ? _l.stoppingTask
                      : _l.plotWorking,
                  textAlign: TextAlign.center,
                ),
              ),
              if (!_awaitingStop && completed > 0)
                Text(_l.generatedPages(completed)),
              if (_w.busy && _w.api.supportsCancel)
                TextButton.icon(
                  key: const ValueKey('plot-cancel'),
                  onPressed: _w.stopping ? null : _w.cancel,
                  icon: const Icon(Icons.cancel_outlined),
                  label: Text(_l.stopGeneration),
                ),
            ],
          ),
        ),
      );
    }
    if (preview == null) {
      final notice = error ?? (_w.phase == 'cancelled' ? _failure() : null);
      return notice == null ? const SizedBox.shrink() : _notice(notice, narrow);
    }
    // SVG export leaves the dialog open. Show its result over the drawing
    // so that the fullscreen phone dialog cannot hide it or the copy action.
    return ScaffoldMessenger(
      child: Scaffold(
        backgroundColor: Colors.transparent,
        resizeToAvoidBottomInset: false,
        body: WriterStudioPreview(
          // Preserve the inspection point when the pane changes parents.
          key: preview.key,
          inspection: preview.inspection,
          project: preview.project,
          penMm: preview.request.penMm,
          initialPage: _w.page.clamp(0, preview.project.pages.length - 1),
        ),
      ),
    );
  }

  Widget _primary(bool settings) {
    final enabled = !_working && !_saving && _w.supportsWriterStudio;
    if (_current && !settings) {
      return FilledButton.icon(
        key: const ValueKey('plot-save'),
        onPressed: enabled ? _save : null,
        icon: const Icon(Icons.save_alt),
        label: Text(_l.plotSave),
      );
    }
    if (_current) {
      return FilledButton.icon(
        key: const ValueKey('plot-return'),
        onPressed: enabled
            ? () {
                FocusScope.of(context).unfocus();
                setState(() => _settingsOpen = false);
              }
            : null,
        icon: const Icon(Icons.visibility_outlined),
        label: Text(_l.preview),
      );
    }
    return FilledButton.icon(
      key: const ValueKey('plot-refresh'),
      onPressed: enabled && _request != null && _w.generation.available
          ? _generate
          : null,
      icon: const Icon(Icons.refresh),
      label: Text(_l.plotRefresh),
    );
  }

  Widget _contents(bool narrow) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final settings = narrow && _settingsOpen;
    final stale = _preview != null && !_current;
    final error = _w.supportsWriterStudio
        ? _error ?? (stale ? _stale : null)
        : _Notice(_l.plotInvalid, help: _l.plotInvalidHelp);
    return Column(
      children: [
        Padding(
          padding: EdgeInsets.fromLTRB(narrow ? 12 : 24, 12, 10, 10),
          child: Row(
            children: [
              const NouveauIconSeal(Icons.draw_outlined),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  _l.plotTitle,
                  style:
                      narrow && MediaQuery.textScalerOf(context).scale(16) > 20
                      ? theme.textTheme.titleMedium
                      : theme.textTheme.titleLarge,
                ),
              ),
              if (!narrow)
                Text(
                  'WriterStudio',
                  style: theme.textTheme.titleMedium?.copyWith(
                    color: colors.secondary,
                  ),
                ),
              IconButton(
                key: const ValueKey('plot-close'),
                tooltip: _l.close,
                icon: const Icon(Icons.close),
                onPressed: _saving ? null : () => Navigator.of(context).pop(),
              ),
            ],
          ),
        ),
        const Divider(height: 1),
        Expanded(
          child: Padding(
            padding: EdgeInsets.fromLTRB(
              narrow ? 12 : 22,
              12,
              narrow ? 12 : 22,
              8,
            ),
            child: narrow
                ? IndexedStack(
                    index: settings ? 1 : 0,
                    sizing: StackFit.expand,
                    children: [_drawing(true, error), _settings()],
                  )
                : Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      SizedBox(width: 338, child: _settings()),
                      const VerticalDivider(width: 24),
                      Expanded(child: _drawing(false, error)),
                    ],
                  ),
          ),
        ),
        if (_preview != null && error != null)
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 84),
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(18, 3, 18, 10),
              child: Text(
                error.message,
                key: const ValueKey('plot-message'),
                textAlign: TextAlign.center,
                style: TextStyle(
                  color: error.neutral ? colors.secondary : colors.error,
                ),
              ),
            ),
          ),
        const Divider(height: 1),
        Padding(
          padding: EdgeInsets.symmetric(
            horizontal: narrow ? 12 : 22,
            vertical: 12,
          ),
          child: Flex(
            direction: narrow ? Axis.vertical : Axis.horizontal,
            mainAxisAlignment: _preview == null
                ? MainAxisAlignment.end
                : MainAxisAlignment.spaceBetween,
            children: [
              if (_preview != null) ...[
                Flexible(
                  flex: narrow ? 0 : 1,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxHeight: 88),
                    child: SingleChildScrollView(
                      child: Text(
                        _l.plotCheck,
                        textAlign: narrow ? TextAlign.center : TextAlign.start,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: colors.onSurfaceVariant,
                        ),
                      ),
                    ),
                  ),
                ),
                SizedBox(height: narrow ? 6 : 0, width: 10),
              ],
              Wrap(
                spacing: 8,
                runSpacing: 8,
                alignment: WrapAlignment.center,
                children: [
                  if (narrow && !settings)
                    TextButton.icon(
                      key: const ValueKey('plot-open-settings'),
                      onPressed: _working || _saving
                          ? null
                          : () => setState(() => _settingsOpen = true),
                      icon: const Icon(Icons.settings_outlined),
                      label: Text(_l.plotSettings),
                    ),
                  if (_current && !settings && widget.saveSvg != null)
                    Tooltip(
                      message: _l.plotSaveSvgHint,
                      child: OutlinedButton.icon(
                        key: const ValueKey('plot-save-svg'),
                        onPressed:
                            !_working && !_saving && _w.supportsWriterStudio
                            ? _saveSvg
                            : null,
                        icon: const Icon(Icons.polyline_outlined),
                        label: Text(_l.plotSaveSvg),
                      ),
                    ),
                  if (_current && !settings && widget.saveExtra != null)
                    MenuAnchor(
                      menuChildren: [
                        MenuItemButton(
                          key: const ValueKey('plot-save-gcode-frame'),
                          leadingIcon: const Icon(Icons.crop_free),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () => unawaited(_saveExtraFormat('gcode-frame'))
                              : null,
                          child: Text(_l.plotSaveGcodeFrame),
                        ),
                        MenuItemButton(
                          key: const ValueKey('plot-save-gcode-z'),
                          leadingIcon: const Icon(Icons.vertical_align_center),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () => unawaited(_saveExtraFormat('gcode-z'))
                              : null,
                          child: Text(_l.plotSaveGcodeZ),
                        ),
                        MenuItemButton(
                          key: const ValueKey('plot-save-gcode-servo'),
                          leadingIcon: const Icon(Icons.settings_input_svideo),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () => unawaited(_saveExtraFormat('gcode-servo'))
                              : null,
                          child: Text(_l.plotSaveGcodeServo),
                        ),
                        MenuItemButton(
                          key: const ValueKey('plot-save-hpgl'),
                          leadingIcon: const Icon(Icons.draw_outlined),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () => unawaited(_saveExtraFormat('hpgl'))
                              : null,
                          child: Text(_l.plotSaveHpgl),
                        ),
                        MenuItemButton(
                          key: const ValueKey('plot-save-json'),
                          leadingIcon: const Icon(Icons.data_object_outlined),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () => unawaited(_saveExtraFormat('json'))
                              : null,
                          child: Text(_l.plotSavePlotterJson),
                        ),
                      ],
                      builder: (context, controller, _) => Tooltip(
                        message: _l.plotMoreFormatsHint,
                        child: OutlinedButton.icon(
                          key: const ValueKey('plot-more-formats'),
                          onPressed:
                              !_working && !_saving && _w.supportsWriterStudio
                              ? () {
                                  if (controller.isOpen) {
                                    controller.close();
                                  } else {
                                    controller.open();
                                  }
                                }
                              : null,
                          icon: const Icon(
                            Icons.integration_instructions_outlined,
                          ),
                          label: Text(_l.plotMoreFormats),
                        ),
                      ),
                    ),
                  _primary(settings),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final narrow =
        MediaQuery.sizeOf(context).width < 900 ||
        MediaQuery.textScalerOf(context).scale(16) > 22;
    final content = ListenableBuilder(
      listenable: _w,
      builder: (context, _) => LayoutBuilder(
        builder: (context, box) {
          // Landscape phones can keep actions visible while the drawing or
          // feedback scrolls. Reserve more room on narrow, multi-line layouts.
          final landscape = narrow && box.maxWidth >= 650;
          final minHeight =
              (landscape ? 125 : 450) +
              MediaQuery.textScalerOf(context).scale(180);
          final body = _contents(narrow);
          if (box.maxHeight >= minHeight) return body;
          return SingleChildScrollView(
            child: SizedBox(height: minHeight, child: body),
          );
        },
      ),
    );
    return PopScope<String>(
      canPop: !_saving,
      onPopInvokedWithResult: (didPop, _) {
        if (didPop && _working && _w.busy && _w.api.supportsCancel) {
          unawaited(_w.cancel());
        }
      },
      child: narrow
          ? Dialog.fullscreen(child: SafeArea(child: content))
          : Dialog(
              constraints: const BoxConstraints(maxWidth: 1110, maxHeight: 840),
              insetPadding: const EdgeInsets.symmetric(
                horizontal: 28,
                vertical: 24,
              ),
              child: content,
            ),
    );
  }
}
