import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../../models/upload.dart';
import '../../screens/dialogs/font_picker_dialog.dart';
import '../../services/font_preview_loader.dart';
import '../font_specimen_preview.dart';
import '../ink_color_control.dart';
import '../ink_parameter_controls.dart';
import 'settings_fields.dart';

Widget fontSettings(
  AppLocalizations l,
  SettingsFields fields, {
  required List<String> fonts,
  required Upload? fontFile,
  required bool showInkColor,
  required ValueChanged<String?> onSelectFont,
  required ValueChanged<Color> onColorSelected,
  required VoidCallback onUploadFont,
  required VoidCallback onRemoveFont,
  required VoidCallback? onBrowseLocalFonts,
}) {
  final settings = fields.settings;
  final name = formatFontDisplayName(fontFile?.name ?? settings.font ?? '');
  return settingsGroup('font', l.fontChoices, Icons.font_download_outlined, [
    Semantics(
      identifier: 'font-select',
      button: true,
      child: SettingsFieldLabel(
        label: l.font,
        child: Builder(
          builder: (context) {
            final theme = Theme.of(context);
            return InkWell(
              key: const ValueKey('font-picker-trigger'),
              borderRadius: BorderRadius.circular(12),
              onTap: fields.locked
                  ? null
                  : () async {
                      final picked = await showFontPickerDialog(
                        context,
                        fonts: fonts,
                        selectedFont: fontFile == null ? settings.font : null,
                        latinFont: settings.latinFont,
                        latinScale: settings.latinScale,
                        latinDigits: settings.latinDigits,
                        inkColor: Color(settings.inkLook.color),
                        onUploadFont: onUploadFont,
                        onBrowseLocalFonts: onBrowseLocalFonts,
                      );
                      if (context.mounted && picked != null) {
                        onSelectFont(picked);
                      }
                    },
              child: InputDecorator(
                decoration: InputDecoration(enabled: !fields.locked),
                child: Row(
                  children: [
                    Expanded(
                      child: Wrap(
                        spacing: 6,
                        runSpacing: 2,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          PreviewFontFamilies(
                            fontName: settings.font,
                            fontFile: fontFile,
                            builder: (primary, _, _) => Text(
                              name.isEmpty ? l.chooseBundledFont : name,
                              style: TextStyle(
                                fontFamily: primary,
                                fontFamilyFallback: const [wenKaiFamily],
                              ),
                            ),
                          ),
                          if (name.isNotEmpty)
                            DecoratedBox(
                              decoration: BoxDecoration(
                                color: theme.colorScheme.secondaryContainer,
                                borderRadius: BorderRadius.circular(20),
                              ),
                              child: Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 7,
                                  vertical: 2,
                                ),
                                child: Text(
                                  fontFile == null
                                      ? l.fontSourceBundled
                                      : l.fontSourceCustom,
                                  style: theme.textTheme.labelSmall?.copyWith(
                                    color:
                                        theme.colorScheme.onSecondaryContainer,
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                    Text(
                      l.fontBrowseAction,
                      style: theme.textTheme.labelMedium,
                    ),
                    const Icon(Icons.chevron_right, size: 18),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    ),
    if (fontFile != null)
      ListTile(
        dense: true,
        contentPadding: EdgeInsets.zero,
        leading: const Icon(Icons.font_download_outlined),
        title: Text(fontFile.name, overflow: TextOverflow.ellipsis),
        trailing: IconButton(
          tooltip: l.remove,
          onPressed: fields.locked ? null : onRemoveFont,
          icon: const Icon(Icons.close),
        ),
      ),
    if (onBrowseLocalFonts != null)
      FilledButton.tonalIcon(
        onPressed: fields.locked ? null : onBrowseLocalFonts,
        icon: const Icon(Icons.font_download_outlined),
        label: Text(l.localFonts),
      ),
    OutlinedButton.icon(
      onPressed: fields.locked ? null : onUploadFont,
      icon: const Icon(Icons.file_open_outlined),
      label: Text(l.importFontFile),
    ),
    const SizedBox(height: 10),
    SettingsFieldLabel(
      label: l.latinFont,
      child: DropdownButtonFormField<String>(
        key: ValueKey('latin-font-${fields.settingsRevision}'),
        isExpanded: true,
        initialValue: settings.latinFont ?? '',
        selectedItemBuilder: (_) => [
          Text(l.inheritLatinFont, overflow: TextOverflow.ellipsis),
          for (final entry in latinFonts.entries)
            if (settings.latinFont == entry.key)
              _LatinFontMenuItem(entry.key, entry.value)
            else
              Text(entry.value, overflow: TextOverflow.ellipsis),
        ],
        items: [
          DropdownMenuItem(value: '', child: Text(l.inheritLatinFont)),
          for (final entry in latinFonts.entries)
            DropdownMenuItem(
              value: entry.key,
              child: _LatinFontMenuItem(entry.key, entry.value),
            ),
        ],
        onChanged: fields.edited(
          (value) => settings.latinFont = value == '' ? null : value,
        ),
      ),
    ),
    NumericSlider(
      label: l.latinFontScale,
      id: 'latin-font-scale',
      value: settings.latinScale.toDouble(),
      parameter: latinScaleParameter,
      unit: '%',
      onChanged: fields.edited((value) => settings.latinScale = value.round()),
    ),
    fields.settingSwitch(
      l.digitsLatin,
      settings.latinDigits,
      (value) => settings.latinDigits = value,
    ),
    FontSpecimenPreview(
      key: const ValueKey('font-specimen-preview'),
      fontName: settings.font,
      fontFile: fontFile,
      latinFont: settings.latinFont,
      latinScale: settings.latinScale,
      latinDigits: settings.latinDigits,
      latinThickness: settings.latinThickness,
      digitThickness: settings.digitThickness,
      paperFontSize: double.tryParse(settings.values['font_size'] ?? '') ?? 70,
      inkColor: Color(settings.inkLook.color),
    ),
    const SizedBox(height: 6),
    NumericSlider(
      label: l.latinThickness,
      id: 'latin-thickness',
      value: settings.latinThickness,
      parameter: inkThicknessParameter,
      unit: 'px',
      onChanged: fields.edited((value) => settings.latinThickness = value),
    ),
    NumericSlider(
      label: l.digitThickness,
      id: 'digit-thickness',
      value: settings.digitThickness,
      parameter: inkThicknessParameter,
      unit: 'px',
      onChanged: fields.edited((value) => settings.digitThickness = value),
    ),
    Builder(
      builder: (context) => Text(
        l.scriptThicknessHint,
        style: Theme.of(context).textTheme.bodySmall,
      ),
    ),
    const SizedBox(height: 12),
    DropdownButtonFormField<MathWritingStyle>(
      key: ValueKey('math-writing-style-${fields.settingsRevision}'),
      initialValue: settings.mathWritingStyle,
      isExpanded: true,
      decoration: InputDecoration(
        labelText: l.mathWritingStyle,
        prefixIcon: const Icon(Icons.functions),
        helperText: l.mathWritingStyleHint,
        helperMaxLines: 3,
      ),
      items: [
        DropdownMenuItem(
          value: MathWritingStyle.neat,
          child: Text(l.mathWritingNeat),
        ),
        DropdownMenuItem(
          value: MathWritingStyle.loose,
          child: Text(l.mathWritingLoose),
        ),
      ],
      onChanged: fields.edited<MathWritingStyle?>((value) {
        if (value != null) settings.mathWritingStyle = value;
      }),
    ),
    SwitchListTile(
      key: const ValueKey('math-pen-dynamics'),
      contentPadding: EdgeInsets.zero,
      secondary: const Icon(Icons.draw_outlined),
      title: Text(l.mathPenDynamics),
      subtitle: Text(l.mathPenDynamicsHint),
      value: settings.mathPenDynamics,
      onChanged: fields.edited((value) => settings.mathPenDynamics = value),
    ),
    if (showInkColor)
      Align(
        alignment: AlignmentDirectional.centerStart,
        child: InkColorControl(
          key: const ValueKey('settings-ink-color'),
          color: Color(settings.inkLook.color),
          onChanged: fields.locked ? null : onColorSelected,
        ),
      ),
  ], collapsible: false);
}

class _LatinFontMenuItem extends StatelessWidget {
  const _LatinFontMenuItem(this.fontKey, this.name);
  final String fontKey, name;

  @override
  Widget build(BuildContext context) => PreviewFontFamilies(
    latinFont: fontKey,
    builder: (_, latin, _) => Row(
      children: [
        Flexible(
          child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
        ),
        const SizedBox(width: 8),
        Flexible(
          child: Text(
            AppLocalizations.of(context)!.latinFontSpecimen,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(fontFamily: latin, fontSize: 18),
          ),
        ),
      ],
    ),
  );
}

Widget layoutPresetSettings(
  BuildContext context,
  AppLocalizations l,
  SettingsFields fields,
) {
  final settings = fields.settings;
  return settingsGroup('layout', l.layoutPreset, Icons.space_bar, [
    LayoutBuilder(
      builder: (context, constraints) => SegmentedButton<String>(
        key: const ValueKey('layout-style'),
        showSelectedIcon: false,
        direction:
            constraints.maxWidth < MediaQuery.textScalerOf(context).scale(170)
            ? Axis.vertical
            : Axis.horizontal,
        segments: [
          for (final (value, label) in [
            ('standard', l.layoutStandard),
            ('homework', l.layoutHomework),
          ])
            ButtonSegment(
              value: value,
              label: Text(
                label,
                style: settings.layoutStyle == value
                    ? const TextStyle(fontWeight: FontWeight.w700)
                    : null,
              ),
            ),
        ],
        selected: {settings.layoutStyle},
        onSelectionChanged: fields.edited(
          (selection) => settings.layoutStyle = selection.single,
        ),
      ),
    ),
    Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Text(
        l.layoutPresetHint,
        style: Theme.of(context).textTheme.bodySmall,
      ),
    ),
  ], collapsible: false);
}

Widget spacingSettings(
  AppLocalizations l,
  SettingsFields fields,
  ValueChanged<bool>? onLayoutDrag,
) {
  final settings = fields.settings;
  return settingsGroup('spacing', l.sizeSpacing, Icons.format_size, [
    fields.parameterGrid(
      parameters.take(3),
      layoutSliders: true,
      onDrag: onLayoutDrag,
    ),
    fields.settingSwitch(
      l.indentFirstLine,
      settings.firstLineIndent,
      (value) => settings.firstLineIndent = value,
    ),
    fields.settingSwitch(
      l.fixedWidthText,
      settings.monospaced,
      (value) => settings.monospaced = value,
    ),
    SwitchListTile(
      contentPadding: EdgeInsets.zero,
      title: Text(l.englishSpacing),
      value: settings.englishSpacing,
      onChanged: fields.edited((v) => settings.englishSpacing = v),
    ),
  ], collapsible: false);
}
