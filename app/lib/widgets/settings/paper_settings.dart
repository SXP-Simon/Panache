import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../../models/upload.dart';
import '../../services/image_picker.dart';
import '../paper_style_picker.dart';
import 'settings_fields.dart';

List<Widget> paperSettings(
  AppLocalizations l,
  SettingsFields fields, {
  required Upload? background,
  List<Upload> backgrounds = const [],
  required VoidCallback onUploadBackground,
  VoidCallback? onAddBackground,
  ValueChanged<int>? onRemoveBackgroundAt,
  required VoidCallback onRemoveBackground,
  required VoidCallback onDetectBackground,
  required VoidCallback? onAdjustBackground,
  VoidCallback? onApplyPhotoHomework,
  VoidCallback? onOpenFonts,
  VoidCallback? onOpenLayout,
  VoidCallback? onOpenInk,
}) {
  final settings = fields.settings;
  final sheets = backgrounds.isNotEmpty ? backgrounds : [?background];
  return [
    settingsGroup('paper', l.paperBackground, Icons.description_outlined, [
      if (background == null) ...[
        SettingsFieldLabel(
          label: l.paperStyle,
          child: PaperStylePicker(
            value: settings.paperStyle,
            onChanged: fields.edited((style) => settings.paperStyle = style),
          ),
        ),
        const SizedBox(height: 8),
      ],
      if (background != null)
        ClipRRect(
          borderRadius: BorderRadius.circular(12),
          child: Image.memory(
            background.bytes,
            height: 120,
            fit: BoxFit.contain,
          ),
        ),
      FilledButton.tonalIcon(
        onPressed: fields.locked ? null : onUploadBackground,
        icon: const Icon(Icons.image_outlined),
        label: Text(
          background == null
              ? l.uploadBackground
              : usesMobileImagePicker
              ? l.replaceBackground
              : background.name,
          overflow: TextOverflow.ellipsis,
        ),
      ),
      if (background == null)
        Builder(
          builder: (context) {
            final theme = Theme.of(context);
            return Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(
                l.paperUploadTip,
                key: const ValueKey('paper-upload-tip'),
                style: theme.textTheme.bodySmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                ),
              ),
            );
          },
        ),
      if (background != null) ...[
        Wrap(
          spacing: 6,
          runSpacing: 4,
          children: [
            if (onAdjustBackground != null)
              FilledButton.tonalIcon(
                key: const ValueKey('adjust-paper-area'),
                onPressed: fields.locked ? null : onAdjustBackground,
                icon: const Icon(Icons.crop_free),
                label: Text(l.paperAreaAction),
              ),
            TextButton.icon(
              key: const ValueKey('identify-paper'),
              onPressed: fields.locked ? null : onDetectBackground,
              icon: const Icon(Icons.format_line_spacing),
              label: Text(l.detectBackground),
            ),
            TextButton(
              onPressed: fields.locked ? null : onRemoveBackground,
              child: Text(l.remove),
            ),
          ],
        ),
        if (onAddBackground != null || sheets.length > 1)
          Builder(
            builder: (context) {
              final theme = Theme.of(context);
              final colors = theme.colorScheme;
              return Padding(
                key: const ValueKey('multi-paper-strip'),
                padding: const EdgeInsets.only(top: 8),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 6,
                  children: [
                    Text(
                      l.multiPaperHint,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: colors.onSurfaceVariant,
                      ),
                    ),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        for (var i = 0; i < sheets.length; i++)
                          Container(
                            key: ValueKey('multi-paper-sheet-$i'),
                            width: 68,
                            padding: const EdgeInsets.all(4),
                            decoration: BoxDecoration(
                              color: colors.surfaceContainerLow,
                              borderRadius: BorderRadius.circular(12),
                              border: Border.all(
                                color: i == 0
                                    ? colors.primary.withValues(alpha: 0.65)
                                    : colors.outlineVariant,
                              ),
                            ),
                            child: Column(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Stack(
                                  children: [
                                    ClipRRect(
                                      borderRadius: BorderRadius.circular(8),
                                      child: Image.memory(
                                        sheets[i].bytes,
                                        width: 58,
                                        height: 62,
                                        fit: BoxFit.cover,
                                      ),
                                    ),
                                    if (onRemoveBackgroundAt != null &&
                                        sheets.length > 1)
                                      Positioned(
                                        top: 0,
                                        right: 0,
                                        child: Material(
                                          color: colors.surface.withValues(
                                            alpha: 0.85,
                                          ),
                                          shape: const CircleBorder(),
                                          child: InkWell(
                                            key: ValueKey(
                                              'remove-paper-sheet-$i',
                                            ),
                                            customBorder: const CircleBorder(),
                                            onTap: fields.locked
                                                ? null
                                                : () => onRemoveBackgroundAt(i),
                                            child: Tooltip(
                                              message:
                                                  l.multiPaperRemoveTooltip,
                                              child: const Padding(
                                                padding: EdgeInsets.all(2),
                                                child: Icon(
                                                  Icons.close,
                                                  size: 14,
                                                ),
                                              ),
                                            ),
                                          ),
                                        ),
                                      ),
                                  ],
                                ),
                                const SizedBox(height: 2),
                                Text(
                                  l.multiPaperSheetLabel(i + 1),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: theme.textTheme.labelSmall,
                                ),
                              ],
                            ),
                          ),
                        if (onAddBackground != null && sheets.length < 4)
                          OutlinedButton.icon(
                            key: const ValueKey('add-rotation-paper'),
                            onPressed: fields.locked ? null : onAddBackground,
                            icon: const Icon(Icons.add_photo_alternate_outlined, size: 18),
                            label: Text('${l.multiPaperAdd} (${sheets.length}/4)'),
                          ),
                      ],
                    ),
                  ],
                ),
              );
            },
          ),
      ],
      if (background != null &&
          (onApplyPhotoHomework != null ||
              onOpenFonts != null ||
              onOpenLayout != null ||
              onOpenInk != null))
        Builder(
          builder: (context) {
            final theme = Theme.of(context);
            final colors = theme.colorScheme;
            return Container(
              key: const ValueKey('photo-homework-workflow-card'),
              margin: const EdgeInsets.only(top: 8, bottom: 4),
              padding: const EdgeInsets.all(14),
              decoration: BoxDecoration(
                color: colors.secondaryContainer.withValues(alpha: 0.45),
                borderRadius: BorderRadius.circular(20),
                border: Border.all(
                  color: colors.outlineVariant.withValues(alpha: 0.5),
                ),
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
                          Icons.auto_fix_high_outlined,
                          size: 18,
                          color: colors.secondary,
                        ),
                      ),
                      Expanded(
                        child: Text(
                          l.photoWorkflowTitle,
                          style: theme.textTheme.titleSmall,
                        ),
                      ),
                    ],
                  ),
                  Text(l.photoWorkflowSummary, style: theme.textTheme.bodySmall),
                  if (onApplyPhotoHomework != null)
                    FilledButton.tonalIcon(
                      key: const ValueKey('apply-photo-homework-preset'),
                      onPressed: fields.locked ? null : onApplyPhotoHomework,
                      icon: const Icon(Icons.auto_fix_high_outlined, size: 18),
                      label: Text(l.photoWorkflowApply),
                    ),
                  if (onOpenFonts != null || onOpenLayout != null || onOpenInk != null)
                    Wrap(
                      spacing: 4,
                      runSpacing: 2,
                      children: [
                        for (final (id, label, icon, open) in [
                          ('fonts', l.photoWorkflowGoFonts, Icons.font_download_outlined, onOpenFonts),
                          ('layout', l.photoWorkflowGoLayout, Icons.format_line_spacing, onOpenLayout),
                          ('ink', l.photoWorkflowGoInk, Icons.gesture, onOpenInk),
                        ])
                          if (open != null)
                            TextButton.icon(
                              key: ValueKey('photo-workflow-go-$id'),
                              style: TextButton.styleFrom(
                                visualDensity: VisualDensity.compact,
                              ),
                              onPressed: open,
                              icon: Icon(icon, size: 16),
                              label: Text(label),
                            ),
                      ],
                    ),
                ],
              ),
            );
          },
        ),
    ], collapsible: false),
    settingsGroup('dimensions', l.paperSizeAndMargins, Icons.space_bar, [
      fields.parameterGrid(
        parameters.where(
          (p) =>
              p.key == 'width' ||
              p.key == 'height' ||
              p.key.endsWith('_margin'),
        ),
      ),
    ], collapsible: false),
  ];
}
