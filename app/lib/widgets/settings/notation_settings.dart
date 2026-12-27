import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import 'settings_fields.dart';

List<Widget> notationSettings(AppLocalizations l, SettingsFields fields) {
  final settings = fields.settings;
  return [
    settingsGroup('math', l.mathSymbols, Icons.functions, [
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
    ], collapsible: false),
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
