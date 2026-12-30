import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../models/settings.dart';
import '../models/ink_page.dart';
import '../models/fine_edit.dart';
import '../models/fine_edit_history.dart';
import '../utils/ink_effects.dart';
import '../utils/fine_raster.dart';
import '../utils/text_tools.dart';
import '../utils/image_data.dart';
import 'api.dart';
import 'engine_gateway.dart';
import 'fine_draft.dart';
import 'font_preview_loader.dart';
import '../view_models/generation_view_model.dart';
import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_engine.dart';
import 'tex_package_store.dart';
import 'workspace_storage.dart';
import 'uploaded_font_storage.dart';
import 'legacy_stub.dart' if (dart.library.js_interop) 'legacy_web.dart';

class Workspace extends ChangeNotifier {
  Workspace({
    HandwritingApi? api,
    this.managedBackend = false,
    this.storage,
    UploadedFontStorage? fontStorage,
    Settings Function()? settingsFactory,
  }) : fontStorage = fontStorage ?? createUploadedFontStorage(),
       api = api ?? HandwritingApi(defaultBase),
       _settingsFactory = settingsFactory ?? Settings.new,
       settings = (settingsFactory ?? Settings.new)() {
    generation.addListener(emit);
  }
  final Settings Function() _settingsFactory;

  /// Platform adapters inject defaults; restored user settings take priority.
  Settings createDefaultSettings() => _settingsFactory();
  final bool managedBackend;
  static String get defaultBase {
    const configured = String.fromEnvironment('API_BASE_URL');
    if (configured.isNotEmpty) return configured.replaceAll(RegExp(r'/$'), '');
    return kIsWeb ? Uri.base.origin : 'http://127.0.0.1:5006';
  }

  HandwritingApi api;
  Settings settings;
  String text = '', version = '';
  bool fineEnabled = false;
  bool get supportsWriterStudio =>
      api.supportsWriterStudio && (!fineEnabled || api.supportsFineEdit);
  bool get pngBlurActive => api.supportsPngBlur && settings.pngBlur.active;
  final _fineHistory = FineEditHistory();
  String? get _finePageKey => inkPages.elementAtOrNull(page)?.fine?.key;
  bool get canFineUndo => _fineHistory.canStep(text, _finePageKey, redo: false);
  bool get canFineRedo => _fineHistory.canStep(text, _finePageKey, redo: true);

  Map<int, FineAdjustment> fineAdjustments(FinePage page) =>
      _fineHistory.adjustmentsFor(page.key);

  Future<bool> enterFineEdit() async {
    if (!api.supportsFineEdit || !generation.available) return false;
    if (fineEnabled &&
        !previewStale &&
        inkPages.elementAtOrNull(page)?.fine != null) {
      return true;
    }
    fineEnabled = true;
    ++_editRevision;
    return generate(live: true);
  }

  void applyFineEdits(FinePage page, List<FineAdjustment> values) {
    if (busy || previewStale || _finePageKey != page.key) return;
    if (_fineHistory.apply(
      text,
      page.key,
      values,
      rollbackKey: page.rollbackKey,
    )) {
      edit(inkOnly: true);
    }
  }

  void stepFineHistory({required bool redo}) {
    if (busy || previewStale) return;
    if (_fineHistory.step(text, _finePageKey, redo: redo)) edit(inkOnly: true);
  }

  final generation = GenerationViewModel();
  List<String> fonts = [];
  Map<String, String> images = {};
  static const maxBackgrounds = 4;
  final List<Upload> _backgrounds = [];
  int _backgroundRevision = 0;
  int get backgroundRevision => _backgroundRevision;
  bool backgroundRuled = false;
  Upload? get background => _backgrounds.isEmpty ? null : _backgrounds.first;
  List<Upload> get backgrounds => List.unmodifiable(_backgrounds);
  set background(Upload? value) {
    ++_backgroundRevision;
    final previous = background;
    if (!identical(value, previous)) backgroundRuled = false;
    if (value == null) {
      _backgrounds.clear();
    } else if (_backgrounds.isEmpty) {
      _backgrounds.add(value);
    } else {
      _backgrounds[0] = value;
    }
  }

  void addBackground(Upload sheet) {
    if (_backgrounds.length >= maxBackgrounds) return;
    ++_backgroundRevision;
    if (_backgrounds.isEmpty) backgroundRuled = false;
    _backgrounds.add(sheet);
  }

  int addBackgrounds(Iterable<Upload> sheets) {
    var added = 0;
    for (final sheet in sheets) {
      if (_backgrounds.length >= maxBackgrounds) break;
      if (_backgrounds.isEmpty) backgroundRuled = false;
      _backgrounds.add(sheet);
      added++;
    }
    if (added > 0) ++_backgroundRevision;
    return added;
  }

  void removeBackgroundAt(int index) {
    if (index < 0 || index >= _backgrounds.length) return;
    ++_backgroundRevision;
    if (index == 0) backgroundRuled = false;
    _backgrounds.removeAt(index);
  }

  Upload? _fontFile;
  // Draft edits must not cancel an in-flight font restore; font choices must.
  int _fontRevision = 0;
  bool _fontRestorePending = false;
  Upload? get fontFile => _fontFile;
  set fontFile(Upload? value) {
    _fontFile = value;
    settings.uploadedFontHash = value?.contentHash;
    ++_fontRevision;
    _fontRestorePending = false;
  }

  final UploadedFontStorage fontStorage;
  Upload? _savedFont;
  bool connected = false, disposed = false, initialized = false;
  WorkspaceStorage? storage;
  Future<void> _writes = Future<void>.value();
  String? _confirmedFineExtension;
  int _connection = 0, _editRevision = 0;
  int get editRevision => _editRevision;

  // Layered ink and fine edits leave the ordinary layout revision unchanged.
  // Each counter is monotonic, so any of these changes invalidates a plot.
  int _inkRevision = 0;
  int get writerStudioRevision =>
      _editRevision +
      _inkRevision +
      _backgroundRevision +
      _fontRevision +
      _connection;
  String? get previewTaskId => generation.previewTaskId;
  bool get previewStale =>
      pages.isNotEmpty && generation.previewRevision != _editRevision;
  bool get finePreviewNeedsRefresh => fineEnabled && previewStale;
  bool _initializing = false;
  bool get stopping => generation.stopping;
  Timer? saveTimer;
  int? legacyFontIndex;

  String get phase => generation.phase;
  set phase(String value) => generation.phase = value;
  String get error => generation.error;
  SettingsValidationIssue? lastValidationIssue;
  set error(String value) {
    if (value != 'validation') lastValidationIssue = null;
    generation.error = value;
    generation.errorCode = null;
    generation.queueWaitSeconds = null;
  }

  SettingsValidationIssue? validationIssue({bool pdf = false}) {
    if (text.trim().isEmpty) {
      return const SettingsValidationIssue(SettingsIssueKind.emptyText);
    }
    if (fontFile == null && settings.font == null) {
      return const SettingsValidationIssue(SettingsIssueKind.missingFont);
    }
    if (settings.firstIssue(hasBackground: background != null)
        case final issue?) {
      return issue;
    }
    if (!pdf && api.supportsPngBlur && !settings.pngBlur.valid) {
      return const SettingsValidationIssue(SettingsIssueKind.invalidPngBlur);
    }
    return null;
  }

  String get taskId => generation.taskId;
  set taskId(String value) => generation.taskId = value;
  int get progress => generation.progress;
  set progress(int value) => generation.progress = value;
  int get page => generation.page;
  set page(int value) => generation.page = value;
  DateTime? get retryAt => generation.retryAt;
  set retryAt(DateTime? value) => generation.retryAt = value;
  bool get busy => generation.busy;
  set busy(bool value) => generation.busy = value;
  List<Uint8List> get pages => generation.pages;
  List<InkPage?> get inkPages => generation.inkPages;
  set pages(List<Uint8List> value) {
    generation.pages = value;
    generation.inkPages = [];
  }

  Future<Uint8List> currentPreviewImage() async {
    final ink = page < inkPages.length ? inkPages[page] : null;
    if (ink?.fine case final fine?) {
      return compositeFinePage(ink!, fineAdjustments(fine), settings.inkLook);
    }
    return ink == null ? pages[page] : compositeInkPage(ink, settings.inkLook);
  }

  Uint8List? get exportBytes => generation.exportBytes;
  set exportBytes(Uint8List? value) => generation.exportBytes = value;
  String get exportExtension => generation.exportExtension;
  set exportExtension(String value) => generation.exportExtension = value;

  final _texPackages = TexPackageStore();
  List<TexPackage> get allTexPackages => _texPackages.allPackages;
  List<TexPackage> get activeTexPackages => _texPackages.activePackages;
  Set<String> get enabledTexPackageIds => _texPackages.enabledIds;
  CompiledTexPackages get compiledTexPackages => _texPackages.compiled;
  TexPackageSnapshot get texPackageSnapshot => _texPackages.captureSnapshot();
  bool _texPackagesDirty = false;

  void _packagesChanged() {
    _texPackagesDirty = true;
    edit();
    unawaited(persist());
  }

  void setTexPackageEnabled(String id, bool enabled) {
    if (_texPackages.setEnabled(id, enabled)) _packagesChanged();
  }

  List<TexPackageDiagnostic> saveCustomTexPackage(
    TexPackage pkg, {
    bool? enabled,
  }) {
    final issues = _texPackages.upsertCustomPackage(pkg, enabled: enabled);
    if (issues.every((d) => d.severity != TexDiagnosticSeverity.error)) {
      _packagesChanged();
    }
    return issues;
  }

  void deleteCustomTexPackage(String id) {
    if (_texPackages.deleteCustomPackage(id)) _packagesChanged();
  }

  TexPackageImport importTexPackagesJson(
    String source, {
    bool enableImported = true,
  }) {
    final result = _texPackages.importJson(
      source,
      enableImported: enableImported,
    );
    if (result.imported.isNotEmpty) _packagesChanged();
    return result;
  }

  void resetTexPackagesToDefaults() {
    _texPackages.resetToDefaults();
    _packagesChanged();
  }

  String exportTexPackagesJson({Iterable<String>? ids}) =>
      _texPackages.exportJson(ids: ids);

  Future<void> initialize() async {
    if (initialized || _initializing || disposed) return;
    final revision = _editRevision;
    _initializing = true;
    try {
      storage ??= PreferencesWorkspaceStorage(
        await SharedPreferences.getInstance(),
      );
    } finally {
      _initializing = false;
    }
    if (disposed) return;
    final packages = storage!.read('flutter.tex_packages');
    if (packages != null && !_texPackagesDirty) {
      _texPackages.restoreStorageJson(packages);
    }
    final saved = storage!.read('flutter.workspace');
    var restoreUploadedFont = false;
    if (saved != null && revision == _editRevision) {
      restoreUploadedFont = _restoreSavedDraft(saved);
    }
    if (restoreUploadedFont) {
      final fontRevision = _fontRevision;
      _fontRestorePending = true;
      try {
        final restoredFont = await fontStorage.read();
        _savedFont = restoredFont;
        if (fontRevision == _fontRevision && !disposed) {
          _fontFile = restoredFont;
          settings.uploadedFontHash = restoredFont?.contentHash;
        }
      } catch (_) {
        // Missing or damaged uploaded fonts fall back to the selected bundled font.
      } finally {
        _fontRestorePending = false;
      }
    }
    if (disposed) return;
    if (saved == null && revision == _editRevision) {
      _restoreLegacyDraft();
    }
    if (_texPackagesDirty) await _saveTexPackages();
    if (disposed) return;
    final base = storage!.read('flutter.api');
    if (base != null && base != api.base && !kIsWeb && !managedBackend) {
      api.close();
      api = HandwritingApi(base);
    }
    initialized = true;
    if (revision != _editRevision) await persist();
    emit();
    await connect();
  }

  /// Restores readable draft fields and reports whether the binary font needs loading.
  bool _restoreSavedDraft(String saved) {
    var restoreUploadedFont = false;
    try {
      final data = jsonDecode(saved) as Map<String, dynamic>;
      if (data['text'] case final String draftText) text = draftText;
      if (data['settings'] case final Map<String, dynamic> values) {
        settings.restore(values);
        settings.restoreStrokeMemory(data['strokeMemory']);
      }
      restoreUploadedFont = data['uploadedFont'] == true;
      if (data['images'] case final Map<String, dynamic> entries) {
        images = {
          for (final MapEntry(:key, :value) in entries.entries)
            if (int.tryParse(key) != null &&
                value is String &&
                decodeImageData(value) != null)
              key: value,
        };
      }
      if (data['fineEdits'] case final Map<String, dynamic> edits) {
        final restored = FineDraft.read(
          edits,
          storage?.read(FineDraft.extensionSlot),
        );
        if (restored != null) {
          _fineHistory.restore(text, restored);
          fineEnabled = true;
        }
      }
      if (data['texPackages'] case final Map<String, dynamic> snapshot) {
        final previous = _texPackages.toStorageJson();
        _texPackages.applyDocumentSnapshot(snapshot);
        _texPackagesDirty = previous != _texPackages.toStorageJson();
      }
    } catch (_) {
      // Leave invalid drafts untouched until the next edit.
    }
    return restoreUploadedFont;
  }

  void _restoreLegacyDraft() {
    final legacy = readLegacyDraft();
    if (legacy.isEmpty) return;
    settings.restore(legacy);
    text = collapseImages('${legacy['text'] ?? ''}', images);
    legacyFontIndex = int.tryParse('${legacy['selectedOption']}');
  }

  Future<void> connect() async {
    if (disposed) return;
    final connection = ++_connection;
    // An old or unreachable engine must not inherit a previous capability.
    api.supportsWriterStudio = false;
    final engine = ApiEngineGateway(api);
    error = '';
    try {
      final loadedFonts = await engine.loadFonts();
      if (disposed || connection != _connection) return;
      fonts = loadedFonts;
      final outlineFonts = fonts
          .where((f) => !isSingleLineSvgFont(fontName: f))
          .toList(growable: false);
      if (legacyFontIndex != null && legacyFontIndex! > 0) {
        final legacyPool = outlineFonts.isNotEmpty ? outlineFonts : fonts;
        if (legacyFontIndex! <= legacyPool.length) {
          settings.font = legacyPool[legacyFontIndex! - 1];
          legacyFontIndex = null;
        }
      }
      if (!fonts.contains(settings.font)) {
        settings.font = outlineFonts.firstOrNull ?? fonts.firstOrNull;
      }
      connected = true;
      try {
        final info = await engine.loadInfo();
        if (disposed || connection != _connection) return;
        version = info.version;
        engine.configure(info);
      } catch (_) {
        if (disposed || connection != _connection) return;
        version = '';
      }
    } catch (e) {
      if (disposed || connection != _connection) return;
      connected = false;
      error = '$e';
    }
    emit();
  }

  Future<void> setBase(String base) async {
    if (managedBackend || disposed || busy) return;
    ++_connection;
    api.close();
    api = HandwritingApi(base.replaceAll(RegExp(r'/$'), ''));
    await _write('flutter.api', api.base);
    await connect();
  }

  void edit({bool inkOnly = false}) {
    if (disposed) return;
    if (!inkOnly || pngBlurActive || !initialized) ++_editRevision;
    if (inkOnly) {
      ++_inkRevision;
      exportBytes = null;
    }
    saveTimer?.cancel();
    saveTimer = Timer(const Duration(milliseconds: 400), persist);
    emit();
  }

  void editInk(InkLook look) {
    settings.values['ink_opacity'] = '${look.opacity}';
    settings.values['ink_thickness'] = '${look.thickness}';
    settings.values['ink_softness'] = '${look.softness}';
    final color = look.color;
    settings.fill =
        '(${(color >> 16) & 255}, ${(color >> 8) & 255}, ${color & 255}, ${(color >> 24) & 255})';
    edit(inkOnly: true);
  }

  /// Flush immediately when the app becomes inactive or goes to background.
  Future<void> persist() => disposed ? _writes : persistDraft().then((_) {});

  /// Reports persistence success before a user-confirmed page reload.
  Future<bool> persistDraft() {
    if (disposed) return Future.value(false);
    saveTimer?.cancel();
    final font = fontFile;
    final fineEdits = _fineHistory.forText(text);
    final fineDraft = fineEdits != null && fineEdits.glyphs.isNotEmpty
        ? FineDraft.encode(
            fineEdits,
            page: inkPages.elementAtOrNull(page)?.fine,
          )
        : null;
    final snapshot = jsonEncode({
      'text': text,
      'settings': settings.toJson(),
      'strokeMemory': settings.strokeMemory,
      'texPackages': texPackageSnapshot.toJson(),
      'images': images,
      'uploadedFont': font != null || _fontRestorePending,
      if (fineDraft != null) 'fineEdits': fineDraft.edits,
    });
    final packageWrite = _texPackagesDirty
        ? _saveTexPackages()
        : Future.value(true);
    final draftWrite = _write(
      'flutter.workspace',
      snapshot,
      font: font,
      saveFont: !_fontRestorePending,
      fineExtension: fineDraft?.extension,
    );
    return Future.wait([packageWrite, draftWrite])
        .then((results) => results.every((ok) => ok));
  }

  Future<bool> _saveTexPackages() async {
    final value = _texPackages.toStorageJson();
    final saved = await _write('flutter.tex_packages', value);
    if (saved && value == _texPackages.toStorageJson()) {
      _texPackagesDirty = false;
    }
    return saved;
  }

  Future<bool> _write(
    String key,
    String value, {
    Upload? font,
    bool saveFont = false,
    String? fineExtension,
  }) {
    final storage = this.storage;
    if (storage == null) return Future<bool>.value(false);
    // Serialize snapshots and recover the queue after a failed write, while
    // preserving an explicit success outcome for user-initiated saves.
    final operation = _writes
        .then((_) async {
          if (saveFont && !identical(font, _savedFont)) {
            await fontStorage.write(font);
            _savedFont = font;
          }
          await storage.write(key, value);
          if (key == 'flutter.workspace') {
            final extension = fineExtension ?? '';
            final cached = storage.read(FineDraft.extensionSlot);
            // SharedPreferences updates its cache before the platform write.
            // A cached value alone cannot confirm a failed write or clear.
            if (!(cached == null && extension.isEmpty) &&
                (_confirmedFineExtension != extension || cached != extension)) {
              _confirmedFineExtension = null;
              await storage.write(FineDraft.extensionSlot, extension);
            }
            _confirmedFineExtension = extension;
          }
        })
        .then(
          (_) => true,
          onError: (Object e, StackTrace stackTrace) {
            error = '$e';
            emit();
            return false;
          },
        );
    _writes = operation.then((_) {});
    return operation;
  }

  Future<bool> savePreset() =>
      _write('flutter.preset', jsonEncode(settings.toJson()));

  bool loadPreset() {
    final saved = storage?.read('flutter.preset');
    if (saved == null) return false;
    try {
      settings.restore(Map<String, dynamic>.from(jsonDecode(saved)));
      edit();
      return true;
    } catch (_) {
      return false;
    }
  }

  Future<bool> generate({
    bool preview = true,
    bool pdf = false,
    bool live = false,
    int? samplePage,
    bool Function()? acceptSample,
    VoidCallback? onRateLimited,
  }) async {
    if (disposed ||
        busy ||
        (retryAt != null && DateTime.now().isBefore(retryAt!))) {
      return false;
    }
    final issue = validationIssue(pdf: pdf);
    if (issue != null) {
      if (!live) {
        lastValidationIssue = issue;
        error = 'validation';
        emit();
      }
      return false;
    }
    lastValidationIssue = null;
    final revision = _editRevision;
    assert(samplePage == null || (preview && live && acceptSample != null));
    final request = _request(
      preview: preview,
      pdf: pdf,
      samplePage: samplePage,
    );
    return generation.generate(
      request,
      ApiEngineGateway(api),
      revision: revision,
      preview: preview,
      pdf: pdf,
      onSubmitted: samplePage == null ? persist : null,
      samplePage: samplePage,
      livePreview: live,
      onRateLimited: onRateLimited,
      acceptPreview:
          acceptSample ?? (live ? () => revision == _editRevision : null),
    );
  }

  /// Return only the bytes the plotter preview will display and save.
  /// A generation cannot replace the main preview, PDF or image archive.
  Future<Uint8List?> generateWriterStudio({
    required double widthMm,
    required double penMm,
    required String compensation,
    required String mode,
    int? page,
  }) async {
    if (!generation.available || !supportsWriterStudio) return null;
    // Ignore PNG-only finishing settings for a physical pen.
    final issue = validationIssue(pdf: true);
    if (issue != null) {
      lastValidationIssue = issue;
      error = 'validation';
      emit();
      return null;
    }
    if (!widthMm.isFinite || !penMm.isFinite) return null;
    lastValidationIssue = null;
    final revision = writerStudioRevision;
    final submittedText = text;
    final request = _request(
      preview: false,
      pdf: false,
      writerStudio: {
        'width_mm': widthMm,
        'pen_mm': penMm,
        'compensation': compensation,
        'mode': mode,
        'page': ?page,
      },
    );
    Uint8List? result;
    final completed = await generation.generate(
      request,
      ApiEngineGateway(api),
      revision: revision,
      preview: false,
      pdf: false,
      deliverExport: (bytes) {
        // Refuse ZIP/PDF fallbacks even if an engine changed after negotiation.
        // The preview decoder validates the complete geometry before saving.
        if (bytes.isEmpty ||
            bytes.length > 24 * 1024 * 1024 ||
            bytes.first != 0x7b) {
          throw ApiException(
            'Invalid WriterStudio project',
            code: 'writerstudio_format',
          );
        }
        result = bytes;
      },
    );
    if (!completed ||
        disposed ||
        revision != writerStudioRevision ||
        text != submittedText ||
        !supportsWriterStudio) {
      return null;
    }
    return result;
  }

  GenerationRequest _request({
    required bool preview,
    required bool pdf,
    int? samplePage,
    Map<String, Object>? writerStudio,
  }) {
    final fields = settings.form(
      expandImages(text, images),
      preview: preview,
      pdf: pdf,
      supportsPngBlur: writerStudio == null && api.supportsPngBlur,
    );
    // All deliveries from a page-preview-capable engine should reproduce
    // the line breaks seen while adjusting the layout, including PDF.
    if (api.supportsPreviewPage || writerStudio != null) fields['seed'] = '0';
    if (writerStudio != null) fields['writerstudio'] = jsonEncode(writerStudio);
    if (samplePage != null) {
      fields['preview_page'] = (samplePage + 1).toString();
      fields['full_preview'] = 'true';
    }
    if (fineEnabled && api.supportsFineEdit) {
      fields['fine_edit'] = 'true';
      fields['seed'] = '0';
      final fineEdits = _fineHistory.forText(text);
      if (fineEdits != null) {
        // 普通预览由客户端合成；只传排版键，确保新旧渲染路径的底图相同。
        fields['fine_edits'] = jsonEncode(
          preview && !pngBlurActive
              ? {'key': fineEdits.key, 'glyphs': const []}
              : fineEdits.toJson(),
        );
      }
    }
    if (background != null) {
      fields.remove('width');
      fields.remove('height');
      fields.remove('paper_pattern');
      fields['background_ruled'] = '$backgroundRuled';
    }
    return GenerationRequest(fields, {
      'font_file': ?fontFile,
      'background_image': ?background,
      for (var i = 1; i < _backgrounds.length; i++)
        'background_image_$i': _backgrounds[i],
    });
  }

  Future<void> cancel() => generation.cancel();

  void emit() {
    if (!disposed) notifyListeners();
  }

  @override
  void dispose() {
    ++_connection;
    saveTimer?.cancel();
    unawaited(persist());
    disposed = true;
    generation.removeListener(emit);
    generation.shutdown(api.close);
    pages = [];
    images = {};
    fontFile = null;
    background = null;
    exportBytes = null;
    super.dispose();
  }
}
