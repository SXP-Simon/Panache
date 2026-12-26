import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/ink_page.dart';
import '../../models/settings.dart';
import '../../models/upload.dart';
import '../font_specimen_preview.dart';
import '../ink_parameter_controls.dart';
import 'settings_fields.dart';

List<Widget> inkSettings(
  AppLocalizations l,
  SettingsFields fields,
  ValueChanged<InkLook>? onInkChanged, {
  Upload? fontFile,
}) {
  final settings = fields.settings;
  Widget mutedHint(String text, Key key) => Builder(
    builder: (context) {
      final theme = Theme.of(context);
      return Text(
        text,
        key: key,
        style: theme.textTheme.bodySmall?.copyWith(
          color: theme.colorScheme.onSurfaceVariant,
        ),
      );
    },
  );

  Widget strokeOffset(
    String id,
    String label,
    double value,
    ValueChanged<double> apply,
  ) => NumericSlider(
    label: label,
    id: id,
    value: value,
    parameter: inkThicknessParameter,
    unit: 'px',
    onChanged: fields.edited(apply),
  );

  return [
    if (onInkChanged != null)
      settingsGroup('ink', l.inkEffects, Icons.tune, [
        Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: mutedHint(
            l.inkEffectsHint,
            const ValueKey('ink-effects-hint'),
          ),
        ),
        InkParameterControls(
          look: settings.inkLook,
          colorKey: const ValueKey('settings-ink-color'),
          onChanged: fields.locked ? null : onInkChanged,
          thicknessAdjustments: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              strokeOffset(
                'han-thickness',
                l.hanThickness,
                settings.hanThickness,
                (value) => settings.hanThickness = value,
              ),
              strokeOffset(
                'latin-thickness',
                l.latinThickness,
                settings.latinThickness,
                (value) => settings.latinThickness = value,
              ),
              strokeOffset(
                'digit-thickness',
                l.digitThickness,
                settings.digitThickness,
                (value) => settings.digitThickness = value,
              ),
              mutedHint(
                l.scriptThicknessHint,
                const ValueKey('script-thickness-hint'),
              ),
              FontSpecimenPreview.fromSettings(
                key: const ValueKey('ink-specimen-preview'),
                settings: settings,
                fontFile: fontFile,
              ),
              const SizedBox(height: 8),
            ],
          ),
        ),
      ], collapsible: false),
    settingsGroup('writing_rhythm', l.writingRhythm, Icons.draw_outlined, [
      Text(l.writingRhythmHint),
      NumericSlider(
        label: l.writingRhythmStrength,
        id: 'writing_rhythm',
        unit: '%',
        value: settings.writingRhythm.toDouble(),
        parameter: const Parameter(
          'writing_rhythm',
          '连续书写节奏',
          'Writing rhythm',
          0,
          maximum: 100,
        ),
        onChanged: fields.edited<double>(
          (value) => settings.writingRhythm = value.round(),
        ),
      ),
      const SizedBox(height: 10),
      Text(l.latinFlowHint),
      NumericSlider(
        label: l.latinFlowLabel,
        id: 'latin_flow',
        unit: '%',
        value: (double.tryParse(settings.values['latin_flow'] ?? '0') ?? 0)
            .clamp(0, 100),
        parameter: parameters.singleWhere((p) => p.key == 'latin_flow'),
        onChanged: fields.edited<double>(
          (value) => settings.values['latin_flow'] = '${value.round()}',
        ),
      ),
    ], collapsible: false),
    settingsGroup('optical_spacing', l.opticalSpacing, Icons.format_size, [
      Text(l.opticalSpacingHint),
      NumericSlider(
        label: l.opticalSpacingStrength,
        id: 'optical_spacing',
        unit: '%',
        value: settings.opticalSpacing.toDouble(),
        parameter: const Parameter(
          'optical_spacing',
          '光学字距',
          'Optical spacing',
          0,
          maximum: 100,
        ),
        onChanged: fields.edited<double>(
          (value) => settings.opticalSpacing = value.round(),
        ),
      ),
    ], collapsible: false),
    settingsGroup('variation', l.variation, Icons.gesture, [
      Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: mutedHint(l.variationHint, const ValueKey('variation-hint')),
      ),
      fields.parameterGrid(
        parameters.where(
          (p) =>
              p.key == 'han_variation' ||
              (p.key.endsWith('_sigma') && !p.key.startsWith('strikethrough_')),
        ),
      ),
      const SizedBox(height: 10),
      Text(l.hanVariationHint),
    ], expanded: false),
    settingsGroup('strike', l.strike, Icons.strikethrough_s, [
      SwitchListTile(
        key: const ValueKey('enable-strikethrough'),
        contentPadding: EdgeInsets.zero,
        title: Text(l.enableStrikethrough),
        value: settings.strikethroughEnabled,
        onChanged: fields.edited(
          (enabled) => settings.setStrikethroughEnabled(enabled),
        ),
      ),
      fields.parameterGrid(
        parameters.where((p) => p.key.startsWith('strikethrough_')),
      ),
    ], expanded: false),
    settingsGroup('tables', l.markdownTables, Icons.table_chart_outlined, [
      SwitchListTile(
        key: const ValueKey('hand-drawn-tables'),
        contentPadding: EdgeInsets.zero,
        title: Text(l.handDrawnTables),
        subtitle: Text(l.handDrawnTablesHint),
        value: settings.handDrawnTables,
        onChanged: fields.edited(
          (enabled) => settings.handDrawnTables = enabled,
        ),
      ),
    ], collapsible: false),
  ];
}
