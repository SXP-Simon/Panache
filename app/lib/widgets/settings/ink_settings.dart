import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../ink_parameter_controls.dart';
import 'settings_fields.dart';

List<Widget> inkSettings(
  AppLocalizations l,
  SettingsFields fields,
  Widget? inkControls,
) {
  final settings = fields.settings;
  return [
    if (inkControls case final controls?)
      settingsGroup('ink', l.inkEffects, Icons.tune, [
        controls,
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
    ], collapsible: false),
    settingsGroup('variation', l.variation, Icons.gesture, [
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
