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
      fields.parameterGrid(
        parameters.where(
          (p) =>
              p.key.endsWith('_sigma') && !p.key.startsWith('strikethrough_'),
        ),
      ),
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
  ];
}
