import 'dart:async';
import 'dart:convert';
import 'dart:ui' as ui;

import 'package:file_picker/file_picker.dart';
import 'package:file_saver/file_saver.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localizations.dart';
import '../models/engine_failure.dart';
import '../utils/unconverted_tex.dart';
import 'dialogs/connection_dialog.dart';
import 'dialogs/document_import_dialog.dart';
import 'dialogs/illustration_dialog.dart';
import 'dialogs/image_source_sheet.dart';
import 'dialogs/pdf_import_dialog.dart';
import 'pdf_workbench.dart';
import '../services/pdf_pages.dart';
import 'dialogs/local_font_dialog.dart';
import '../services/local_fonts.dart';
import 'dialogs/paper_area_dialog.dart';
import '../utils/editor_literal_text.dart';
import '../utils/image_data.dart';
import '../utils/image_markers.dart';
import '../utils/rgba_png.dart' show trimTransparentPng;
import 'dialogs/text_tools_dialogs.dart';
import 'dialogs/tex_packages_dialog.dart';
import 'dialogs/tex_packages/guide_dialog.dart';
import 'dialogs/text_preview_dialog.dart';
import '../models/upload.dart';
import '../services/illustration_import.dart';
import '../services/image_picker.dart';
import '../services/document_picker.dart';
import '../services/workspace.dart';
import '../models/fine_edit.dart';
import '../services/desktop_exit.dart';
import '../services/workspace_documents.dart';
import '../utils/text_tools.dart';
import 'editor_preparation.dart';
import 'live_preview_scheduler.dart';
import '../widgets/app_notice.dart';
import '../widgets/workbench_controls.dart';
import '../widgets/fine_preview.dart';
import '../widgets/workbench_editor.dart';
import '../widgets/workbench_preview.dart';
import '../widgets/zoomable_preview_page.dart' show PreviewPageImage;
import '../widgets/workbench_layout.dart';
import '../widgets/workbench_information.dart';
import '../widgets/workbench_guide.dart';
import '../models/settings.dart' show ScenarioPreset, ScenarioPresetMeta;
import '../widgets/workbench_settings.dart';
import '../widgets/settings/scenario_preset_cards.dart' show scenarioPresetTitle;
import '../widgets/settings/validation_message.dart';
import '../widgets/workbench_shell.dart';
import '../theme/handwriting_theme.dart';
import '../services/updates/update_controller.dart';
import '../services/updates/update_prompt_coordinator.dart';
import 'dialogs/app_update_dialog.dart';
import 'dialogs/writerstudio_dialog.dart';

class Workbench extends StatefulWidget {
  const Workbench({
    super.key,
    this.workspace,
    this.updates,
    this.themeColor = defaultThemeColor,
    this.secondaryThemeColor = defaultSecondaryThemeColor,
    this.onPaletteChanged,
    this.themeMode = ThemeMode.system,
    this.onThemeModeChanged,
    this.reduceMotion = false,
    this.onReduceMotionChanged,
    this.initialDestination = 0,
    this.guideUnread = false,
    this.onGuideOpened,
    this.paneWidth,
    this.onPaneWidthChanged,
    required this.toggleLocale,
    required this.toggleTheme,
  });
  final Workspace? workspace;
  final UpdateController? updates;
  final Color themeColor, secondaryThemeColor;
  final ThemeMode themeMode;
  final Future<bool> Function(ThemeMode)? onThemeModeChanged;
  final bool reduceMotion;
  final Future<bool> Function(bool)? onReduceMotionChanged;
  final Future<bool> Function(Color, Color)? onPaletteChanged;
  final int initialDestination;
  final bool guideUnread;
  final VoidCallback? onGuideOpened;
  final double? paneWidth;
  final ValueChanged<double?>? onPaneWidthChanged;
  final VoidCallback toggleLocale, toggleTheme;
  @override
  State<Workbench> createState() => _WorkbenchState();
}

class _WorkbenchState extends State<Workbench> with WidgetsBindingObserver {
  late final Workspace w;
  final editor = TextEditingController();
  late EditorLiteralText editorProjection;
  bool editingPreparedCode = false;
  TextEditingValue? lastEditorSelection;
  final editorFocus = FocusNode();
  final editorPane = GlobalKey();
  final previewPane = GlobalKey();
  final form = GlobalKey<FormState>();
  final undo = UndoHistoryController();
  int destination = 0, mobileTab = 0;
  SettingsSection settingsSection = SettingsSection.presets;
  bool applyScenarioRecommendedFont = true;
  late final LivePreviewScheduler livePreview;
  bool fineFullscreen = false;
  bool composing = false;
  int navigationRevision = 0;
  bool operation = false;
  int settingsRevision = 0;
  bool restored = false;
  bool firstFrameReady = false;
  bool recoveryShown = false;
  UpdatePromptCoordinator? updatePrompts;
  late final EditorPreparation preparation;
  List<UnconvertedTexSpan> _unconvertedTexSpans = const [];
  WorkspaceDocuments get documents => WorkspaceDocuments(w);
  AppLocalizations get l => AppLocalizations.of(context)!;
  bool get english => Localizations.localeOf(context).languageCode == 'en';
  bool get locked => w.busy || editingLocked;
  bool get documentToolsLocked =>
      editingLocked || (w.busy && !w.generation.livePreviewRunning);
  bool get editingLocked =>
      operation ||
      preparation.running ||
      {
        UpdatePhase.preparing,
        UpdatePhase.restarting,
      }.contains(widget.updates?.phase);
  // This context is above Scaffold, before it consumes body keyboard insets.
  bool get keyboardVisible => MediaQuery.viewInsetsOf(context).bottom > 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    destination = widget.initialDestination;
    w = widget.workspace ?? Workspace();
    preparation = EditorPreparation(
      readText: () => w.text,
      applyText: (text) => replace(text, keepPreparation: true),
      onFailure: () => notify(l.prepareTextFailed, kind: NoticeKind.error),
    )..addListener(refreshPreparation);
    livePreview = LivePreviewScheduler(
      canSubmit: () => w.generation.available,
      readDraft: () {
        if (destination != 0 ||
            editingLocked ||
            composing ||
            editor.text.trim().isEmpty) {
          return null;
        }
        return (
          revision: w.editRevision,
          previewRevision: w.generation.previewRevision,
          full: w.settings.fullPreview,
        );
      },
      submit: (allowRetry) =>
          unawaited(w.generate(live: true, onRateLimited: allowRetry)),
      sample: (stillDragging, allowRetry) {
        if (!w.api.supportsPreviewPage) return;
        final page = w.page;
        final text = w.text;
        unawaited(
          w.generate(
            live: true,
            samplePage: page,
            onRateLimited: allowRetry,
            acceptSample: () =>
                stillDragging() &&
                page == w.page &&
                destination == 0 &&
                w.text == text,
          ),
        );
      },
    );
    showPreparedDraft(w.text);
    editor.addListener(rememberEditorSelection);
    w.addListener(refresh);
    widget.updates?.addListener(refreshUpdates);
    if (widget.updates case final updates?) {
      updatePrompts = UpdatePromptCoordinator(
        controller: updates,
        ready: () {
          final state = WidgetsBinding.instance.lifecycleState;
          return mounted &&
              firstFrameReady &&
              (state == null || state == AppLifecycleState.resumed) &&
              ModalRoute.of(context)?.isCurrent == true &&
              !locked &&
              !updates.busy &&
              !updates.opening;
        },
        present: (_) async {
          final accepted = await showAppUpdateDialog(context, updates);
          if (!mounted || accepted != true) return;
          if (updates.web) {
            await reloadUpdatedWeb();
          } else {
            await showAppUpdateProgress(
              context,
              updates,
              onReload: reloadUpdatedWeb,
              onRestart: updateDesktop,
            );
          }
        },
      );
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      firstFrameReady = true;
      if (mounted && destination == 1) widget.onGuideOpened?.call();
      updatePrompts?.evaluate();
    });
    if (widget.workspace == null) unawaited(w.initialize());
  }

  void refreshPreparation() {
    setState(() {});
    livePreview.refresh();
  }

  void refreshUpdates() {
    if (mounted &&
        !recoveryShown &&
        widget.updates?.installed?.recovered == true) {
      recoveryShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) notify(l.updateRolledBack);
      });
    }
    if (mounted) setState(() {});
  }

  void refresh() {
    if (!mounted) return;
    if (w.initialized && !restored) {
      restored = true;
      settingsRevision++;
    }
    if (editorProjection.prepared != w.text) {
      if (preparation.running) unawaited(preparation.stop());
      preparation.forgetFormatting();
      showPreparedDraft(w.text);
    }
    if (livePreview.enabled &&
        editor.text.trim().isEmpty &&
        w.pages.isNotEmpty) {
      w.pages = [];
      w.page = 0;
    }
    setState(() {});
    livePreview.refresh();
    updatePrompts?.evaluate();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) unawaited(w.persist());
    updatePrompts?.evaluate();
  }

  @override
  void dispose() {
    livePreview.dispose();
    preparation.dispose();
    WidgetsBinding.instance.removeObserver(this);
    w.removeListener(refresh);
    widget.updates?.removeListener(refreshUpdates);
    updatePrompts?.dispose();
    if (widget.workspace == null) w.dispose();
    editor.dispose();
    fineSource.dispose();
    fineInspector.dispose();
    editorFocus.dispose();
    undo.dispose();
    super.dispose();
  }

  void notify(String message, {NoticeKind kind = NoticeKind.info}) {
    if (mounted) AppNotice.show(context, message, kind: kind);
  }

  void notifyPreset(
    String title,
    String detail, {
    required String restored,
    required VoidCallback restore,
  }) {
    if (!mounted) return;
    AppNotice.show(
      context,
      title,
      detail: detail,
      kind: NoticeKind.success,
      action: (
        icon: Icons.undo_rounded,
        label: l.undo,
        onPressed: () {
          if (!mounted) return;
          restore();
          settingsRevision++;
          w.edit();
          notify(restored, kind: NoticeKind.success);
        },
      ),
    );
  }

  Future<void> action(
    Future<void> Function() work, {
    bool allowBusy = false,
  }) async {
    if (operation || (!allowBusy && w.busy)) return;
    setState(() => operation = true);
    try {
      await work();
    } catch (e) {
      notify('${l.errorTitle}: $e', kind: NoticeKind.error);
    } finally {
      if (mounted) {
        setState(() => operation = false);
        livePreview.refresh();
      }
    }
  }

  Future<Upload?> pick(List<String> extensions) async {
    try {
      final result = await FilePicker.platform.pickFiles(
        type: FileType.custom,
        allowedExtensions: extensions,
        withData: true,
      );
      if (result == null) return null;
      final file = result.files.single;
      final bytes = file.bytes;
      if (bytes != null && bytes.isNotEmpty) {
        return Upload.picked(file.name, bytes);
      }
    } on PlatformException {
      // Keep provider paths and platform diagnostics out of the UI.
    }
    if (mounted) notify(l.documentReadFailed, kind: NoticeKind.error);
    return null;
  }

  Future<void> importPaper({bool rotation = false}) => action(() async {
    final source = await chooseImageSource(
      context,
      title: rotation ? l.multiPaperAdd : l.paperBackground,
    );
    if (source == null || !mounted) return;
    try {
      final files = await pickPaperImages(
        source,
        limit: rotation ? Workspace.maxBackgrounds - w.backgrounds.length : 1,
      );
      if (files.isEmpty || !mounted) return;
      if (rotation) {
        await documents.addPaperBackgrounds(files);
      } else if (await documents.setPaperBackground(files.single) && mounted) {
        await detectPaper();
      }
    } on EngineFailure catch (error) {
      if (error.code != 'image_limit') rethrow;
      if (mounted) notify(l.paperImageTooLarge, kind: NoticeKind.error);
    } catch (_) {
      if (mounted) notify(l.imagePickFailed, kind: NoticeKind.error);
    }
  });

  Future<bool> saveBytes(
    Uint8List bytes,
    String extension, {
    String name = 'Panache',
  }) async {
    return await _saveLocation(bytes, extension, name: name) != null;
  }

  Future<String?> _saveLocation(
    Uint8List bytes,
    String extension, {
    String name = 'Panache',
  }) => FileSaver.instance.saveAs(
    name: name,
    bytes: bytes,
    fileExtension: extension,
    mimeType: switch (extension) {
      'pdf' => MimeType.pdf,
      'png' => MimeType.png,
      'json' => MimeType.json,
      'wsproj' => MimeType.other,
      'svg' => MimeType.svg,
      'gcode' => MimeType.text,
      'hpgl' => MimeType.text,
      _ => MimeType.zip,
    },
  );

  void rememberEditorSelection() {
    final value = editor.value;
    final selection = value.selection;
    if (selection.isValid &&
        !selection.isCollapsed &&
        selection.end <= value.text.length &&
        value.text == editorProjection.text) {
      final start = editorProjection.sourceOffset(selection.start);
      final end = editorProjection.sourceOffset(
        selection.end,
        selectionEnd: true,
      );
      fineSource.value = start < end ? (start: start, end: end) : null;
    } else {
      fineSource.value = null;
    }
    final composingNow =
        value.composing.isValid && !value.composing.isCollapsed;
    if (composing != composingNow) {
      composing = composingNow;
      livePreview.refresh();
    }
    if (value.selection.isValid && value.selection.end <= value.text.length) {
      lastEditorSelection = value;
    } else if (lastEditorSelection?.text != value.text) {
      lastEditorSelection = null;
    }
  }

  final fineSource = ValueNotifier<FineRange?>(null);
  final fineInspector = FineInspectorSlot();

  Future<bool> enterFineEdit() async {
    syncEditorText();
    final result = await w.enterFineEdit();
    if (mounted && result) livePreview.markSubmitted(w.editRevision);
    return result;
  }

  void insert(String value, {TextSelection? at}) {
    final selection = at ?? editor.selection;
    final start = selection.isValid ? selection.start : editor.text.length;
    final end = selection.isValid ? selection.end : start;
    editor.value = TextEditingValue(
      text: editor.text.replaceRange(start, end, value),
      selection: TextSelection.collapsed(offset: start + value.length),
    );
    syncEditorText();
    w.edit();
    editorFocus.requestFocus();
  }

  void replace(String value, {bool keepPreparation = false}) {
    if (!keepPreparation) preparation.forgetFormatting();
    w.text = value;
    showPreparedDraft(value);
    w.edit();
  }

  void showPreparedDraft(String prepared) {
    editorProjection = EditorLiteralText(prepared);
    editingPreparedCode = editorProjection.hasCode;
    final visible = editorProjection.text;
    editor.value = TextEditingValue(
      text: visible,
      selection: TextSelection.collapsed(offset: visible.length),
    );
  }

  String encodeEditorText(String visible) =>
      editingPreparedCode ? EditorLiteralText.encode(visible) : visible;

  void syncEditorText({bool collapseIllustrations = false}) {
    final visible = editor.text;
    if (visible == editorProjection.text) return;
    final value = collapseIllustrations
        ? collapseImages(visible, w.images)
        : visible;
    editorProjection = editingPreparedCode
        ? EditorLiteralText.fromVisible(value)
        : EditorLiteralText(value);
    w.text = editorProjection.prepared;
    if (value != visible) {
      showPreparedDraft(w.text);
    } else {
      rememberEditorSelection();
    }
  }

  Future<void> importText() => action(() async {
    final file = await pickImportDocument();
    if (file == null || !mounted) return;
    if (file.name.toLowerCase().endsWith('.doc')) {
      await showDialog<void>(
        context: context,
        builder: (context) => AlertDialog(
          icon: const Icon(Icons.description_outlined),
          title: Text(l.documentConvertDoc),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(l.close),
            ),
          ],
        ),
      );
      return;
    }
    if (file.name.toLowerCase().endsWith('.pdf')) {
      final mode = await choosePdfImport(context, w.api.base);
      if (!mounted || mode == null) return;
      if (mode != PdfImportMode.text) {
        await openPdf(file, mode);
        return;
      }
    }
    try {
      await documents.importText(
        file,
        confirmWarnings: (warnings) async {
          if (!mounted) return false;
          if (warnings.contains('pdf_partial_text') &&
              file.name.toLowerCase().endsWith('.pdf')) {
            final choice = await choosePartialPdfImport(context);
            if (!mounted) return false;
            if (choice == PdfImportMode.fill) {
              await openPdf(file, PdfImportMode.fill);
            }
            return choice == PdfImportMode.text;
          }
          return confirmDocumentImport(
            context,
            title:
                warnings.every((warning) => warning == 'unsupported_word_image')
                ? l.documentMissingImages
                : l.documentIncomplete,
            action: l.documentImportAvailable,
            icon: Icons.image_not_supported_outlined,
          );
        },
      );
    } on ApiException catch (error) {
      if (mounted && w.api.usesMobilePaperLimits) {
        final message = mobileDocumentLimitMessage(l, error.code);
        if (message != null) {
          notify(message, kind: NoticeKind.error);
          return;
        }
      }
      if (error.code != 'no_document_text' || !mounted) rethrow;
      final fill = await confirmDocumentImport(
        context,
        title: l.documentNoPdfText,
        action: l.pdfFill,
        icon: Icons.edit_note,
      );
      if (mounted && fill) await openPdf(file, PdfImportMode.fill);
    }
  });

  Future<Upload?> pickImportDocument() async {
    try {
      return await pickDocument();
    } on DocumentPickerException catch (error) {
      if (!mounted) return null;
      if (error.code != 'document_picker_recoverable') {
        notify(documentPickerMessage(error), kind: NoticeKind.error);
        return null;
      }
      final retry = await confirmDocumentImport(
        context,
        title: l.documentReadFailed,
        action: l.documentChooseAgain,
        icon: Icons.folder_open_outlined,
      );
      if (!mounted || !retry) return null;
    }
    try {
      return await recoverAndroidDocument();
    } on DocumentPickerException catch (error) {
      if (mounted) notify(documentPickerMessage(error), kind: NoticeKind.error);
      return null;
    }
  }

  String documentPickerMessage(DocumentPickerException error) =>
      switch (error.code) {
        'document_too_large' => l.documentTooLarge,
        'document_type_unsupported' => l.documentUnsupportedType,
        _ => l.documentReadFailed,
      };

  Future<void> openPdf(Upload file, PdfImportMode mode) async {
    final api = w.api;
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => PdfWorkbench(
          file: file,
          mode: mode,
          mobileLimits: api.usesMobilePaperLimits,
          ink: Color(w.settings.inkLook.color),
          fetch: (index) async => PdfSourcePage.fromJson(
            await api.pdfPage(file, index, mode.name),
            index,
          ),
          loadFont: () => loadPdfHandwritingFont(w.fontFile, w.settings.font),
          save: (bytes) => saveBytes(
            bytes,
            'pdf',
            name: '${file.name.substring(0, file.name.length - 4)}-Panache',
          ),
        ),
      ),
    );
  }

  Future<void> insertImage() => action(() async {
    // Capture before the native picker/dialog changes focus. No text edit is
    // committed until decoding and confirmation both succeed.
    final originalText = editor.text;
    final previous = lastEditorSelection;
    final selection = previous != null && previous.text == originalText
        ? previous.selection
        : TextSelection.collapsed(offset: originalText.length);
    String source;
    try {
      final choice = await chooseImageSource(context, title: l.insertImage);
      if (choice == null || !mounted) return;
      final file = await pickIllustration(source: choice);
      if (file == null || !mounted) return;
      source = await prepareIllustration(file.bytes);
    } catch (_) {
      if (mounted) notify(l.invalidIllustration, kind: NoticeKind.error);
      return;
    }
    if (!mounted) return;
    final value = await showIllustrationDialog(context, source: source);
    if (value == null || !mounted) return;
    if (editor.text != originalText) return;
    final existing = w.images.entries
        .where((entry) => entry.value == source)
        .firstOrNull;
    final id = existing?.key ?? nextIllustrationId(w.images, editor.text);
    w.images[id] = source;
    final before = originalText.substring(0, selection.start);
    final after = originalText.substring(selection.end);
    final leading = before.isEmpty || before.endsWith('\n') ? '' : '\n';
    final trailing = after.startsWith('\n') ? '' : '\n';
    insert('$leading![插图 $id|$value%]$trailing', at: selection);
  });

  Future<void> editImage(IllustrationMarker marker) => action(() async {
    final before = editor.text;
    final value = await showIllustrationDialog(
      context,
      source: w.images[marker.id],
      initialScale: marker.scale,
      removable: true,
    );
    if (value == null || !mounted || editor.text != before) return;
    editor.value = TextEditingValue(
      text: before.replaceRange(
        marker.start,
        marker.end,
        value == 0 ? '' : marker.resized(value),
      ),
      selection: TextSelection.collapsed(offset: marker.start),
    );
    syncEditorText();
    // Keep detached bytes for undo/redo; explicit draft reset clears assets.
    w.edit();
  });

  bool _validateGeneration({required bool pdf}) {
    syncEditorText();
    final formValid = form.currentState?.validate() ?? true;
    final issue = w.validationIssue(pdf: pdf);
    if (!formValid || issue != null) {
      notify(
        issue == null
            ? l.validation
            : formatSettingsIssue(
                l,
                Localizations.localeOf(context).languageCode,
                issue,
              ),
        kind: NoticeKind.error,
      );
      return false;
    }
    return true;
  }

  bool _writerStudioOpen = false;

  Future<void> openWriterStudio() async {
    if (editingLocked || !w.generation.available || !w.supportsWriterStudio) {
      return;
    }
    if (!_validateGeneration(pdf: true)) return;
    FocusScope.of(context).unfocus();
    await action(() async {
      _writerStudioOpen = true;
      final String? location;
      try {
        location = await showDialog<String>(
          context: context,
          barrierDismissible: false,
          builder: (_) => WriterStudioDialog(
            workspace: w,
            save: (bytes) => _saveLocation(bytes, 'wsproj'),
            saveSvg: (bytes, page) =>
                _saveLocation(bytes, 'svg', name: 'Panache-p$page'),
            saveExtra: (bytes, ext, name) =>
                _saveLocation(bytes, ext, name: name),
          ),
        );
      } finally {
        if (mounted) {
          setState(() => _writerStudioOpen = false);
        } else {
          _writerStudioOpen = false;
        }
      }
      if (mounted && location != null) {
        showWriterStudioSaveNotice(context, location);
      }
    });
  }

  Future<void> generate({bool preview = true, bool pdf = false}) async {
    // Recheck before marking a revision. A stale button callback can run
    // after a file picker starts or while a rejected preview is cooling down.
    if (editingLocked || !w.generation.available) return;
    if (!_validateGeneration(pdf: pdf)) return;
    // PDF renders the current layout and its keyed fine edits in one request.
    if (!preview && !pdf && w.finePreviewNeedsRefresh) {
      final refreshed = await w.generate(
        onRateLimited: livePreview.markSubmitted(w.editRevision),
      );
      if (!mounted || !refreshed || w.previewStale) return;
    }
    final navigation = navigationRevision;
    final succeeded = await w.generate(
      preview: preview,
      pdf: pdf,
      onRateLimited: preview ? livePreview.markSubmitted(w.editRevision) : null,
    );
    if (!mounted || !succeeded) return;
    if (!preview && w.exportBytes != null) {
      await action(() => saveBytes(w.exportBytes!, w.exportExtension));
      return;
    }
    if (preview && w.pages.isNotEmpty) {
      if (MediaQuery.sizeOf(context).width >= 900) return;
      if (navigation == navigationRevision &&
          destination == 0 &&
          !w.previewStale) {
        selectPane(2);
      }
    }
  }

  void setFineFullscreen(bool value) {
    if (fineFullscreen == value) return;
    if (value) FocusScope.of(context).unfocus();
    setState(() => fineFullscreen = value);
  }

  void selectPane(int index) {
    FocusScope.of(context).unfocus();
    setState(() {
      mobileTab = index;
      navigationRevision++;
    });
  }

  void selectDestination(int index) {
    FocusScope.of(context).unfocus();
    setState(() {
      destination = index;
      navigationRevision++;
    });
    if (index == 1) widget.onGuideOpened?.call();
    livePreview.refresh();
  }

  void openGuideTarget(GuideTarget target) {
    if (target != GuideTarget.preview) fineInspector.value?.close();
    setState(() {
      destination = 0;
      mobileTab = switch (target) {
        GuideTarget.editor => 0,
        GuideTarget.fonts ||
        GuideTarget.layout ||
        GuideTarget.paper ||
        GuideTarget.ink ||
        GuideTarget.output => 1,
        GuideTarget.preview => 2,
      };
      switch (target) {
        case GuideTarget.fonts:
          settingsSection = SettingsSection.fonts;
        case GuideTarget.layout:
          settingsSection = SettingsSection.layout;
        case GuideTarget.paper:
          settingsSection = SettingsSection.paper;
        case GuideTarget.ink:
          settingsSection = SettingsSection.ink;
        case GuideTarget.output:
          settingsSection = SettingsSection.output;
        case GuideTarget.editor || GuideTarget.preview:
          break;
      }
      navigationRevision++;
    });
    livePreview.refresh();
  }

  void applyPhotoHomeworkSuggestion({bool fromGuide = false}) {
    final previous = w.settings.photoHomeworkSnapshot();
    w.settings.applyPhotoHomeworkStyle();
    settingsRevision++;
    if (fromGuide) {
      fineInspector.value?.close();
      destination = 0;
      mobileTab = 1;
      settingsSection = w.background == null
          ? SettingsSection.paper
          : SettingsSection.ink;
      navigationRevision++;
    }
    w.edit();
    notifyPreset(
      l.photoWorkflowApplied,
      l.photoWorkflowKept,
      restored: l.photoWorkflowRestored,
      restore: () => w.settings.restorePhotoHomeworkSnapshot(previous),
    );
  }

  void applyScenarioPreset(ScenarioPreset preset) {
    final previous = w.settings.scenarioPresetSnapshot();
    final previousFontFile = w.fontFile;
    if (applyScenarioRecommendedFont && preset.canUseFont(w.fonts)) {
      w.fontFile = null;
    }
    w.settings.applyScenarioPreset(
      preset,
      hasBackground: w.background != null,
      applyRecommendedFont: applyScenarioRecommendedFont,
      availableFonts: w.fonts,
    );
    settingsRevision++;
    w.edit();
    notifyPreset(
      l.scenarioPresetApplied(scenarioPresetTitle(l, preset)),
      l.scenarioPresetKept,
      restored: l.scenarioPresetRestored,
      restore: () {
        w.settings.restoreScenarioPresetSnapshot(previous);
        w.fontFile = previousFontFile;
      },
    );
  }

  void openPaperAreaFromGuide() {
    openGuideTarget(GuideTarget.paper);
    unawaited(adjustPaperArea());
  }

  void selectSettingsSection(SettingsSection section) {
    FocusScope.of(context).unfocus();
    setState(() {
      settingsSection = section;
      mobileTab = 1;
      navigationRevision++;
    });
  }

  @override
  Widget build(BuildContext context) => Shortcuts(
    shortcuts: const {
      SingleActivator(LogicalKeyboardKey.enter, control: true):
          _PreviewIntent(),
      SingleActivator(LogicalKeyboardKey.enter, meta: true): _PreviewIntent(),
    },
    child: Actions(
      actions: {
        _PreviewIntent: CallbackAction<_PreviewIntent>(
          onInvoke: (_) {
            if (!locked && !fineFullscreen) unawaited(generate());
            return null;
          },
        ),
      },
      child: PopScope(
        canPop:
            !fineFullscreen &&
            destination == 0 &&
            (MediaQuery.sizeOf(context).width >= 900 || mobileTab == 0),
        onPopInvokedWithResult: (didPop, result) {
          if (didPop) return;
          if (fineFullscreen) {
            setFineFullscreen(false);
          } else if (destination != 0) {
            selectDestination(0);
          } else {
            selectPane(0);
          }
        },
        child: WorkbenchShell(
          fineFullscreen: fineFullscreen,
          guideUnread: widget.guideUnread,
          updateAvailable: widget.updates?.phase == UpdatePhase.available,
          version: w.version,
          destination: destination,
          onDestinationSelected: selectDestination,
          connected: w.connected,
          managedBackend: w.managedBackend,
          locked: locked,
          onConnection: connectionDialog,
          onToggleLocale: widget.toggleLocale,
          onToggleTheme: widget.toggleTheme,
          themeColor: widget.themeColor,
          themeMode: widget.themeMode,
          onThemeModeChanged: widget.onThemeModeChanged,
          secondaryThemeColor: widget.secondaryThemeColor,
          onPaletteChanged: widget.onPaletteChanged,
          reduceMotion: widget.reduceMotion,
          onReduceMotionChanged: widget.onReduceMotionChanged,
          workspaceBuilder: workspace,
          informationBuilder: information,
        ),
      ),
    ),
  );

  String _resolvedError() {
    if (writerStudioError(l, w) case final message?) return message;
    if (w.error != 'validation') return w.error;
    final issue = w.lastValidationIssue ?? w.validationIssue();
    if (issue == null) return 'validation';
    return formatSettingsIssue(
      l,
      Localizations.localeOf(context).languageCode,
      issue,
    );
  }

  Widget workspace(bool wide, double width) => WorkbenchLayout(
    wide: wide,
    paneWidth: widget.paneWidth,
    onPaneWidthChanged: widget.onPaneWidthChanged,
    fineFullscreen: fineFullscreen,
    keyboardVisible: keyboardVisible,
    width: width,
    error: _resolvedError(),
    queueWaitSeconds: w.generation.queueWaitSeconds,
    busy: editingLocked || !w.generation.available,
    generating:
        w.busy &&
        !w.generation.sampling &&
        !(w.generation.plotting && _writerStudioOpen),
    progress: w.progress,
    phase: w.phase,
    stage: w.generation.stage,
    pagesCompleted: w.generation.pagesCompleted,
    mobileTab: mobileTab,
    settingsSection: settingsSection,
    onSectionSelected: selectSettingsSection,
    livePreview: livePreview.enabled,
    onLivePreview: (value) => setState(() => livePreview.setEnabled(value)),
    fullPreview: w.settings.fullPreview,
    onFullPreview: (value) {
      w.settings.fullPreview = value;
      w.edit();
    },
    pageCount: w.pages.length,
    formKey: form,
    editorView: editorPanel(),
    settingsView: settingsPanel(wide),
    buildPreview: (toolbar) => previewPanel(toolbar, wide: wide),
    fineInspector: fineInspector,
    onDismissError: () {
      w.error = '';
      w.emit();
    },
    onTabChanged: selectPane,
    onPreview: generate,
    onPdf: () => generate(preview: false, pdf: true),
    onZip: () => generate(preview: false),
    onWriterStudio: w.supportsWriterStudio ? openWriterStudio : null,
    onCancel: w.busy && !w.stopping && w.api.supportsCancel
        ? () => action(w.cancel, allowBusy: true)
        : null,
  );

  Widget editorPanel() => WorkbenchEditor(
    key: editorPane,
    controller: editor,
    focusNode: editorFocus,
    undo: undo,
    locked: editingLocked,
    images: w.images,
    onEditImage: editImage,
    onOpenGuide: () => selectDestination(1),
    texPackagesLocked: w.busy,
    activeTexPackageCount: w.activeTexPackages.length,
    onOpenTexPackages: texPackagesDialog,
    onOpenTexGuide: texPackagesGuideDialog,
    guideUnread: widget.guideUnread,
    onUndoPreparation: () {
      final text = preparation.undoText(w.text);
      if (text == null) return false;
      replace(text, keepPreparation: true);
      return true;
    },
    onRedoPreparation: () {
      final text = preparation.redoText(w.text);
      if (text == null) return false;
      replace(text, keepPreparation: true);
      return true;
    },
    unconvertedTexSpans: _unconvertedTexSpans,
    onCopyUnconvertedTexAiPrompt: () {
      final prompt = buildUnconvertedTexAiPrompt(
        editor.text,
        _unconvertedTexSpans,
        chinese: Localizations.localeOf(context).languageCode != 'en',
      );
      unawaited(
        Clipboard.setData(ClipboardData(text: prompt)).then((_) {
          if (mounted) {
            notify(l.unconvertedTexAiPromptCopied, kind: NoticeKind.success);
          }
        }),
      );
    },
    onJumpToUnconvertedTex: (span) {
      final len = editor.text.length;
      final start = span.start.clamp(0, len);
      final end = span.end.clamp(start, len);
      editor.selection = TextSelection(baseOffset: start, extentOffset: end);
      editorFocus.requestFocus();
    },
    onDismissUnconvertedTex: () => setState(() => _unconvertedTexSpans = const []),
    onChanged: (_) {
      if (_unconvertedTexSpans.isNotEmpty) {
        setState(() => _unconvertedTexSpans = const []);
      }
      preparation.forgetFormatting();
      syncEditorText(collapseIllustrations: true);
      w.edit();
    },
    preparing: preparation.running,
    preparationStopping: preparation.stopping,
    onStopPreparation: preparation.stop,
    toolbar: EditorToolbar(
      moreLabel: l.editingTools,
      hint: l.editingToolsHint,
      actions: [
        EditorAction(
          l.importText,
          Icons.upload_file_outlined,
          locked ? null : importText,
          identifier: 'import-text',
          description: l.importTextHelp,
        ),
        EditorAction(
          l.insertImage,
          Icons.add_photo_alternate_outlined,
          locked ? null : insertImage,
          identifier: 'insert-image',
          description: l.insertImageHelp,
        ),
        EditorAction(
          l.pageBreak,
          Icons.insert_page_break_outlined,
          documentToolsLocked ? null : () => insert('\n---\n'),
          description: l.pageBreakHelp,
        ),
        EditorAction(
          l.prepareText,
          Icons.format_clear,
          documentToolsLocked ? null : prepareTextDialog,
          identifier: 'prepare-text',
          description: l.prepareTextHelp,
        ),
        EditorAction(
          l.texPackages,
          Icons.extension_outlined,
          locked ? null : texPackagesDialog,
          identifier: 'tex-packages',
          description: l.texPackagesHelp,
        ),
        EditorAction(
          l.letter,
          Icons.mail_outline,
          locked ? null : letterDialog,
        ),
        EditorAction(
          l.textPreview,
          Icons.preview_outlined,
          locked ? null : textPreview,
          description: l.textPreviewHelp,
        ),
      ],
    ),
  );

  Future<void> adjustPaperArea() async {
    final paper = w.background;
    if (paper == null || locked) return;
    late final Size size;
    try {
      final buffer = await ui.ImmutableBuffer.fromUint8List(paper.bytes);
      try {
        final image = await ui.ImageDescriptor.encoded(buffer);
        try {
          size = Size(image.width.toDouble(), image.height.toDouble());
        } finally {
          image.dispose();
        }
      } finally {
        buffer.dispose();
      }
    } catch (_) {
      if (mounted) notify(l.paperAreaLoadFailed, kind: NoticeKind.error);
      return;
    }
    if (!mounted || locked || !identical(w.background, paper)) return;
    if (size.shortestSide < 16) {
      notify(l.paperAreaLoadFailed, kind: NoticeKind.error);
      return;
    }
    final layout = await showDialog<Map<String, String>>(
      context: context,
      builder: (_) => PaperAreaDialog(
        bytes: paper.bytes,
        size: size,
        values: Map.of(w.settings.values),
      ),
    );
    if (!mounted ||
        locked ||
        layout == null ||
        !identical(w.background, paper)) {
      return;
    }
    settingsRevision++;
    if (documents.applyPaperArea(paper, layout)) {
      notify(l.paperAreaApplied, kind: NoticeKind.success);
    }
  }

  Future<void> detectPaper() async {
    try {
      if (await documents.detectBackground() && mounted) {
        setState(() => settingsRevision++);
        notify(l.paperIdentificationDone, kind: NoticeKind.success);
      }
    } on EngineFailure catch (error) {
      if (mounted) {
        notify(switch (error.code) {
          'image_limit' || 'upload_limit' => l.paperImageTooLarge,
          _ => l.paperIdentificationFailed,
        }, kind: NoticeKind.error);
      }
    } catch (_) {
      if (mounted) notify(l.paperIdentificationFailed, kind: NoticeKind.error);
    }
  }

  Widget compactLayoutPreview() {
    final bytes = w.pages.elementAtOrNull(w.page);
    if (bytes == null) return const SizedBox.shrink();
    final ink = w.inkPages.elementAtOrNull(w.page);
    return PreviewPageImage(
      key: ObjectKey(bytes),
      bytes: bytes,
      ink: ink,
      look: w.settings.inkLook,
      fineEdits: ink?.fine == null ? const {} : w.fineAdjustments(ink!.fine!),
    );
  }

  Widget settingsPanel(bool wide) => WorkbenchSettings(
    settings: w.settings,
    fonts: w.fonts,
    fontFile: w.fontFile,
    background: w.background,
    backgrounds: w.backgrounds,
    settingsRevision: settingsRevision,
    supportsPngBlur: w.api.supportsPngBlur,
    locked: editingLocked,
    activeSection: settingsSection,
    onSectionChanged: wide ? null : selectSettingsSection,
    onOpenSection: selectSettingsSection,
    onInkChanged: w.editInk,
    onEdited: w.edit,
    onLayoutDrag: livePreview.setDragging,
    layoutPreview:
        !wide &&
            mobileTab == 1 &&
            (settingsSection == SettingsSection.fonts ||
                settingsSection == SettingsSection.layout) &&
            livePreview.enabled &&
            !keyboardVisible &&
            w.text.trim().isNotEmpty
        ? compactLayoutPreview()
        : null,
    onSelectFont: (value) {
      w.settings.font = value;
      w.fontFile = null;
      w.edit();
    },
    onBrowseLocalFonts: w.managedBackend && w.api.supportsLocalFonts
        ? () => action(() async {
            final font = await showDialog<LocalFont>(
              context: context,
              builder: (_) => LocalFontDialog(api: w.api),
            );
            if (font == null || !mounted) return;
            final file = await w.api.readLocalFont(font);
            if (!mounted) return;
            w.fontFile = file;
            w.edit();
          })
        : null,
    onUploadFont: () => action(() async {
      final file = await pick(['ttf', 'otf', 'svg']);
      if (file != null) {
        w.fontFile = file;
        w.edit();
      }
    }),
    onRemoveFont: () {
      w.fontFile = null;
      w.edit();
    },
    onDefaultPreset: () {
      final font = w.settings.font;
      w.settings = w.createDefaultSettings()
        ..font = font
        ..uploadedFontHash = w.fontFile?.contentHash;
      settingsRevision++;
      w.edit();
    },
    onSmallPreset: () {
      w.settings.smallPreset();
      settingsRevision++;
      if (w.fonts.contains('云烟体.ttf')) w.settings.font = '云烟体.ttf';
      w.fontFile = null;
      w.edit();
    },
    onApplyScenarioPreset: applyScenarioPreset,
    applyScenarioRecommendedFont: applyScenarioRecommendedFont,
    onApplyScenarioRecommendedFontChanged: (value) =>
        setState(() => applyScenarioRecommendedFont = value),
    onSavePreset: () => action(() async {
      if (await w.savePreset()) notify(l.saved, kind: NoticeKind.success);
    }),
    onLoadPreset: () {
      settingsRevision++;
      if (!w.loadPreset()) notify(l.emptyPreset);
    },
    onExportPreset: () => action(
      () => saveBytes(documents.exportPreset(), 'json', name: 'Panache-preset'),
    ),
    onImportPreset: () => action(() async {
      final file = await pick(['json']);
      if (file != null) {
        settingsRevision++;
        documents.importPreset(file);
      }
    }),
    onUploadBackground: importPaper,
    onAddBackground: () => importPaper(rotation: true),
    onRemoveBackgroundAt: (index) {
      final promotedNext = index == 0 && w.backgrounds.length > 1;
      w.removeBackgroundAt(index);
      w.pages = [];
      w.page = 0;
      w.edit();
      if (promotedNext && mounted) notify(l.multiPaperPrimaryChanged);
    },
    onDetectBackground: () => action(detectPaper),
    onAdjustBackground: adjustPaperArea,
    onApplyPhotoHomework: applyPhotoHomeworkSuggestion,
    onRemoveBackground: () {
      w.background = null;
      w.pages = [];
      w.page = 0;
      w.edit();
    },
  );

  Widget previewPanel(Widget? toolbar, {required bool wide}) =>
      WorkbenchPreview(
        key: previewPane,
        toolbar: toolbar,
        pages: w.pages,
        inkPages: w.inkPages,
        inkLook: w.settings.inkLook,
        onFineEdit:
            !w.pngBlurActive &&
                w.api.supportsFineEdit &&
                editor.text.trim().isNotEmpty
            ? enterFineEdit
            : null,
        fineAdjustments: w.fineAdjustments,
        onFineChanged: w.applyFineEdits,
        onFineHistory: (redo) => w.stepFineHistory(redo: redo),
        canFineUndo: w.canFineUndo,
        canFineRedo: w.canFineRedo,
        fineSource: fineSource,
        fineInspector: wide ? fineInspector : null,
        onFineCanvasSelect: () => fineSource.value = null,
        fineFullscreen: fineFullscreen,
        onFineFullscreen: wide ? null : setFineFullscreen,
        stale: w.previewStale,
        page: w.page,
        version: '',
        locked: locked,
        backgroundBytes: w.background?.bytes,
        onAdjustBackground: w.background == null ? null : adjustPaperArea,
        onPageChanged: (page) {
          w.page = page;
          w.emit();
        },
        onSaveImage: () => action(
          () async => saveBytes(
            await w.currentPreviewImage(),
            'png',
            name: 'Panache-${w.page + 1}',
          ),
        ),
        onSaveTrimmedPng: w.settings.transparentBackground
            ? () => action(() async {
                final number = w.page + 1;
                final bytes = await trimTransparentPng(
                  await w.currentPreviewImage(),
                );
                if (!mounted) return;
                if (bytes == null) {
                  notify(l.noVisibleInk);
                  return;
                }
                await saveBytes(bytes, 'png', name: 'Panache-$number-trimmed');
              })
            : null,
        onSaveExport: w.exportBytes == null
            ? null
            : () => action(() => saveBytes(w.exportBytes!, w.exportExtension)),
      );

  Future<void> connectionDialog() async {
    final base = await showConnectionDialog(context, initialBase: w.api.base);
    if (mounted && base != null) await action(() => w.setBase(base));
  }

  void openTexPackagesFromGuide({int initialTabIndex = 0}) {
    if (locked) return;
    openGuideTarget(GuideTarget.editor);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(texPackagesDialog(initialTabIndex: initialTabIndex));
      }
    });
  }

  Future<void> texPackagesGuideDialog() async {
    if (locked) return;
    await showTexPackagesGuideDialog(context, w.allTexPackages);
  }

  Future<void> texPackagesDialog({int initialTabIndex = 0}) async {
    if (locked) return;
    await showTexPackagesDialog(
      context,
      workspace: w,
      initialTabIndex: initialTabIndex,
      onPickJsonFile: () async {
        final file = await pick(['json']);
        return file == null ? null : utf8.decode(file.bytes);
      },
      onSaveJsonFile: (filename, content) => saveBytes(
        utf8.encode(content),
        'json',
        name: filename.substring(0, filename.length - '.json'.length),
      ),
      onInsertText: insert,
    );
  }

  Future<void> prepareTextDialog() async {
    if (documentToolsLocked) return;
    final mode = await showPrepareTextDialog(
      context,
      initialMode: preparation.tableMode,
      activePackages: w.activeTexPackages,
      onManagePackages: () async {
        await texPackagesDialog();
        return w.activeTexPackages;
      },
    );
    if (!mounted || mode == null || documentToolsLocked) return;
    await preparation.run(
      mode,
      english: english,
      packages: w.activeTexPackages,
    );
    if (mounted) {
      setState(() => _unconvertedTexSpans = findUnconvertedTexSpans(editor.text));
    }
  }

  Future<void> letterDialog() async {
    final input = await showLetterDialog(
      context,
      initial: extractLetterEnding(editor.text),
    );
    if (mounted && input != null) {
      replace(
        encodeEditorText(formatLetter(input.body, input.signature, input.date)),
      );
    }
  }

  Future<void> textPreview() => showTextPreviewDialog(
    context,
    text: editor.text,
    packages: w.activeTexPackages,
    onOpenLink: (uri) => unawaited(launchUrl(uri)),
  );

  Future<void> reloadUpdatedWeb() async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(l.updateReload),
        content: Text(l.updateReloadConfirm),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(l.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(l.updateReload),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    try {
      if (!await w.persistDraft()) {
        if (mounted) notify(l.updateSaveFailed, kind: NoticeKind.error);
        return;
      }
    } catch (_) {
      if (mounted) notify(l.updateSaveFailed, kind: NoticeKind.error);
      return;
    }
    widget.updates?.host.reload();
  }

  Future<void> updateDesktop() async {
    final updates = widget.updates;
    if (updates == null) return;
    await updates.updateAndRestart(
      persist: () async {
        syncEditorText();
        return w.persistDraft();
      },
      canRestart: () => mounted && !w.busy && !operation,
      requestExit: requestDesktopUpdateExit,
    );
  }

  Widget information() => destination == 1
      ? WorkbenchGuide(
          onOpen: openGuideTarget,
          supportsPngBlur: w.api.supportsPngBlur,
          hasPaperBackground: w.background != null,
          onAdjustPaperArea: openPaperAreaFromGuide,
          onApplyPhotoHomework: editingLocked
              ? null
              : () => applyPhotoHomeworkSuggestion(fromGuide: true),
          activeTexPackageCount: w.activeTexPackages.length,
          onOpenTexPackages: () => openTexPackagesFromGuide(),
          onOpenTexPlayground: () =>
              openTexPackagesFromGuide(initialTabIndex: 2),
          onOpenTexGuide: texPackagesGuideDialog,
        )
      : WorkbenchInformation(
          updates: widget.updates,
          onReload: reloadUpdatedWeb,
          onRestart: updateDesktop,
        );
}

class _PreviewIntent extends Intent {
  const _PreviewIntent();
}
