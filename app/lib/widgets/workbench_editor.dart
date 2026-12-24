import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../utils/image_markers.dart';
import '../utils/unconverted_tex.dart';
import 'editor_illustration_strip.dart';
import 'manuscript_text_field.dart';
import 'workbench_controls.dart';
import 'workbench_guide.dart';

// Inspect only the text near the caret, even for a long report.
final _ratioInput = RegExp(
  r'(?:^|[\s，。；：、（(=])([a-zA-Z0-9]+ */ *[a-zA-Z0-9]*)(?=$|[\s，。；：、）).,;!?])',
);

bool _editingRatio(TextEditingValue value) {
  final selection = value.selection;
  if (!selection.isCollapsed || !selection.isValid) return false;
  final offset = selection.extentOffset;
  final start = math.max(0, offset - 100);
  final end = math.min(value.text.length, offset + 100);
  final window = value.text.substring(start, end);
  for (final match in _ratioInput.allMatches(window)) {
    final tokenStart = match.end - match[1]!.length;
    if (offset - start > tokenStart && offset - start <= match.end) return true;
  }
  return false;
}

class WorkbenchEditor extends StatelessWidget {
  const WorkbenchEditor({
    super.key,
    required this.controller,
    required this.focusNode,
    required this.undo,
    required this.locked,
    required this.toolbar,
    required this.images,
    required this.onChanged,
    this.onEditImage,
    this.onOpenGuide,
    this.activeTexPackageCount = 0,
    this.texPackagesLocked = false,
    this.onOpenTexPackages,
    this.onOpenTexGuide,
    this.guideUnread = false,
    this.onUndoPreparation,
    this.onRedoPreparation,
    this.preparing = false,
    this.preparationStopping = false,
    this.onStopPreparation,
    this.unconvertedTexSpans = const [],
    this.onCopyUnconvertedTexAiPrompt,
    this.onJumpToUnconvertedTex,
    this.onDismissUnconvertedTex,
  });
  final TextEditingController controller;
  final FocusNode focusNode;
  final UndoHistoryController undo;
  final bool locked;
  final bool preparing, preparationStopping;
  final VoidCallback? onStopPreparation;
  final Widget toolbar;
  final Map<String, String> images;
  final ValueChanged<String> onChanged;
  final ValueChanged<IllustrationMarker>? onEditImage;
  final bool Function()? onUndoPreparation, onRedoPreparation;
  final VoidCallback? onOpenGuide;
  final bool guideUnread;
  final int activeTexPackageCount;
  final bool texPackagesLocked;
  final VoidCallback? onOpenTexPackages, onOpenTexGuide;
  final List<UnconvertedTexSpan> unconvertedTexSpans;
  final VoidCallback? onCopyUnconvertedTexAiPrompt;
  final ValueChanged<UnconvertedTexSpan>? onJumpToUnconvertedTex;
  final VoidCallback? onDismissUnconvertedTex;

  Widget _unconvertedTexBanner(ThemeData theme, AppLocalizations l) {
    final colors = theme.colorScheme;
    final shown = unconvertedTexSpans.take(6).toList();
    final extra = unconvertedTexSpans.length - shown.length;
    final kinds = unconvertedTexKinds(unconvertedTexSpans);
    final hints = <String>[
      if (kinds.contains(UnconvertedTexKind.unknownEnvironment))
        l.unconvertedTexHintEnv,
      if (kinds.contains(UnconvertedTexKind.unknownCommand))
        l.unconvertedTexHintCommand,
      if (kinds.contains(UnconvertedTexKind.unmatchedDelimiter))
        l.unconvertedTexHintDelimiter,
    ];
    final sep = l.localeName.startsWith('zh') ? '；' : '; ';
    return Container(
      key: const ValueKey('unconverted-tex-banner'),
      width: double.infinity,
      margin: const EdgeInsets.only(top: 10),
      padding: const EdgeInsets.fromLTRB(12, 10, 10, 10),
      decoration: BoxDecoration(
        color: colors.tertiaryContainer.withValues(alpha: 0.52),
        border: Border.all(
          color: colors.tertiary.withValues(alpha: 0.45),
        ),
        borderRadius: BorderRadius.circular(14),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 8,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: 2),
                child: Icon(
                  Icons.warning_amber_rounded,
                  size: 18,
                  color: colors.tertiary,
                ),
              ),
              Expanded(
                child: Text(
                  l.unconvertedTexBannerTitle(unconvertedTexSpans.length),
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: colors.onTertiaryContainer,
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
              if (onDismissUnconvertedTex != null)
                TextButton(
                  key: const ValueKey('dismiss-unconverted-tex'),
                  style: TextButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                  ),
                  onPressed: onDismissUnconvertedTex,
                  child: Text(l.unconvertedTexDismiss),
                ),
            ],
          ),
          if (hints.isNotEmpty)
            Text(
              '${l.unconvertedTexFixHintPrefix}${hints.join(sep)}',
              key: const ValueKey('unconverted-tex-fix-hints'),
              style: theme.textTheme.bodySmall?.copyWith(
                color: colors.onTertiaryContainer,
                height: 1.35,
              ),
            ),
          if (onCopyUnconvertedTexAiPrompt != null)
            Wrap(
              spacing: 8,
              runSpacing: 6,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                FilledButton.tonalIcon(
                  key: const ValueKey('copy-unconverted-tex-ai-prompt'),
                  onPressed: locked ? null : onCopyUnconvertedTexAiPrompt,
                  icon: const Icon(Icons.auto_awesome_outlined, size: 17),
                  label: Text(l.unconvertedTexCopyAiPrompt),
                ),
                Text(
                  l.unconvertedTexChipHint,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: colors.onTertiaryContainer.withValues(alpha: 0.85),
                  ),
                ),
              ],
            ),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (var i = 0; i < shown.length; i++)
                ActionChip(
                  key: ValueKey('unconverted-tex-chip-$i'),
                  visualDensity: VisualDensity.compact,
                  avatar: Icon(
                    Icons.my_location,
                    size: 14,
                    color: colors.tertiary,
                  ),
                  label: Text(
                    shown[i].snippet,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelMedium?.copyWith(
                      fontFamily: 'monospace',
                    ),
                  ),
                  onPressed: locked || onJumpToUnconvertedTex == null
                      ? null
                      : () => onJumpToUnconvertedTex!(shown[i]),
                ),
              if (extra > 0)
                Text(
                  l.unconvertedTexMoreCount(extra),
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: colors.onTertiaryContainer,
                  ),
                ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _texPackagesHint(ThemeData theme, AppLocalizations l) {
    final colors = theme.colorScheme;
    final compact = TextButton.styleFrom(visualDensity: VisualDensity.compact);
    return Container(
      key: const ValueKey('home-tex-packages-hint'),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        border: Border.all(color: colors.outlineVariant),
        borderRadius: BorderRadius.circular(10),
      ),
      child: Wrap(
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 8,
        runSpacing: 4,
        children: [
          Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8,
            children: [
              Icon(Icons.extension_outlined, size: 16, color: colors.primary),
              Flexible(
                child: Text(
                  l.homeTexPackagesBanner(activeTexPackageCount),
                  style: theme.textTheme.bodySmall,
                ),
              ),
            ],
          ),
          TextButton.icon(
            key: const ValueKey('home-open-tex-packages'),
            style: compact,
            onPressed: locked || texPackagesLocked ? null : onOpenTexPackages,
            icon: const Icon(Icons.extension_outlined, size: 16),
            label: Text(l.homeTexPackagesManage),
          ),
          TextButton.icon(
            key: const ValueKey('home-open-tex-guide'),
            style: compact,
            onPressed: locked || texPackagesLocked ? null : onOpenTexGuide,
            icon: const Icon(Icons.auto_awesome_outlined, size: 16),
            label: Text(l.homeTexPackagesAiGuide),
          ),
        ],
      ),
    );
  }

  Widget _historyControls(ThemeData theme, AppLocalizations l) => Wrap(
    alignment: WrapAlignment.spaceBetween,
    crossAxisAlignment: WrapCrossAlignment.center,
    children: [
      Text(
        '${controller.text.runes.length} ${l.characters}',
        style: theme.textTheme.labelMedium?.copyWith(
          color: theme.colorScheme.onSurfaceVariant,
        ),
      ),
      TextButton.icon(
        label: Text(l.undo),
        onPressed: locked
            ? null
            : () {
                if (onUndoPreparation?.call() != true) undo.undo();
              },
        icon: const Icon(Icons.undo),
      ),
      TextButton.icon(
        label: Text(l.redo),
        onPressed: locked
            ? null
            : () {
                if (onRedoPreparation?.call() != true) undo.redo();
              },
        icon: const Icon(Icons.redo),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final markers = illustrationMarkers(controller.text);
    final showTexPackages = onOpenTexPackages != null || onOpenTexGuide != null;
    final showTexWarning = unconvertedTexSpans.isNotEmpty;
    return WorkbenchPanel(
      title: l.editor,
      icon: Icons.edit_outlined,
      actions: [
        if (controller.text.isEmpty && onOpenGuide != null)
          Semantics(
            hint: guideUnread ? l.guideUnread : null,
            child: FilledButton.tonalIcon(
              key: const ValueKey('open-beginner-guide'),
              style: FilledButton.styleFrom(
                visualDensity: VisualDensity.compact,
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 8,
                ),
              ),
              onPressed: onOpenGuide,
              icon: GuideUnreadBadge(
                unread: guideUnread,
                child: const Icon(Icons.menu_book_outlined, size: 18),
              ),
              label: Text(l.guideBeginner),
            ),
          ),
      ],
      child: LayoutBuilder(
        builder: (context, constraints) => SingleChildScrollView(
          child: Column(
            children: [
              if (preparing) ...[
                const LinearProgressIndicator(),
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        preparationStopping ? l.stoppingTask : l.preparingText,
                      ),
                    ),
                    TextButton.icon(
                      key: const ValueKey('stop-text-preparation'),
                      onPressed: preparationStopping ? null : onStopPreparation,
                      icon: const Icon(Icons.stop_circle_outlined),
                      label: Text(l.stopTextPreparation),
                    ),
                  ],
                ),
              ],
              toolbar,
              if (showTexWarning) _unconvertedTexBanner(theme, l),
              const SizedBox(height: 12),
              SizedBox(
                width: double.infinity,
                height: math.max(
                  152,
                  constraints.maxHeight -
                      (markers.isEmpty ? 168 : 248) -
                      (showTexPackages ? 44 : 0) -
                      (showTexWarning ? 92 : 0),
                ),
                child: Actions(
                  actions: {
                    if (onUndoPreparation case final callback?)
                      UndoTextIntent: _HistoryAction<UndoTextIntent>(
                        locked,
                        callback,
                      ),
                    if (onRedoPreparation case final callback?)
                      RedoTextIntent: _HistoryAction<RedoTextIntent>(
                        locked,
                        callback,
                      ),
                  },
                  child: ManuscriptTextField(
                    controller: controller,
                    focusNode: focusNode,
                    undo: undo,
                    enabled: !locked,
                    onChanged: onChanged,
                  ),
                ),
              ),
              const SizedBox(height: 8),
              _historyControls(theme, l),
              ListenableBuilder(
                listenable: Listenable.merge([controller, focusNode]),
                builder: (context, _) {
                  final showHint =
                      focusNode.hasFocus && _editingRatio(controller.value);
                  if (!showHint && markers.isNotEmpty) {
                    return const SizedBox.shrink();
                  }
                  return Text(
                    showHint ? l.editorSlashHint : l.editorNote,
                    style: theme.textTheme.bodySmall,
                  );
                },
              ),
              if (showTexPackages) ...[
                const SizedBox(height: 8),
                _texPackagesHint(theme, l),
              ],
              if (markers.isNotEmpty) ...[
                Text(
                  l.editIllustrationHelp,
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                EditorIllustrationStrip(
                  markers: markers,
                  images: images,
                  onEditImage: locked ? null : onEditImage,
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

// Keep Flutter's native history timing for ordinary typing, while sharing the
// document's formatting step between the focused keyboard and toolbar.
class _HistoryAction<T extends Intent> extends Action<T> {
  _HistoryAction(this.locked, this.applyPreparation);

  final bool locked;
  final bool Function() applyPreparation;

  @override
  Object? invoke(T intent) {
    if (locked || applyPreparation()) return null;
    return callingAction?.invoke(intent);
  }
}
