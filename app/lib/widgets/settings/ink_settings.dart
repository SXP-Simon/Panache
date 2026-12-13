import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import 'hand_sample_controls.dart';
import 'settings_fields.dart';

List<Widget> inkSettings(
  AppLocalizations l,
  SettingsFields fields,
  Widget? inkControls,
  VoidCallback? onOpenProfiles,
) {
  final settings = fields.settings;
  return [
    if (onOpenProfiles != null)
      Card(
        child: ListTile(
          leading: const Icon(Icons.history_edu_outlined),
          title: Text(l.myHandwriting),
          subtitle: Text(l.profileHint),
          trailing: const Icon(Icons.chevron_right),
          onTap: fields.locked ? null : onOpenProfiles,
        ),
      ),
    if (inkControls case final controls?)
      settingsGroup('ink', l.inkEffects, Icons.tune, [
        controls,
      ], collapsible: false),
    settingsGroup('samples', l.handTitle, Icons.draw_outlined, [
      HandSampleControls(fields: fields),
    ]),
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
