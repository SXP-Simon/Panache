import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../models/ink_page.dart';
import '../models/settings.dart';
import '../models/upload.dart';
import 'settings/ink_settings.dart';
import 'settings/layout_settings.dart';
import 'settings/paper_settings.dart';
import 'settings/scenario_preset_cards.dart';
import 'settings/settings_fields.dart';
import 'workbench_controls.dart';

export 'settings/settings_fields.dart' show SettingsFieldLabel;

enum SettingsSection {
  presets,
  layout,
  paper,
  ink;

  String label(AppLocalizations l) => switch (this) {
    presets => l.presets,
    layout => l.fontAndLayout,
    paper => l.mobilePaper,
    ink => l.inkTools,
  };

  IconData get icon => switch (this) {
    presets => Icons.auto_awesome_outlined,
    layout => Icons.font_download_outlined,
    paper => Icons.description_outlined,
    ink => Icons.gesture,
  };
}

/// Parameter presentation only. File, network and preset actions are supplied
/// by the workbench so this widget never owns asynchronous business operations.
class WorkbenchSettings extends StatelessWidget {
  const WorkbenchSettings({
    super.key,
    required this.settings,
    required this.fonts,
    required this.fontFile,
    required this.background,
    this.backgrounds = const [],
    required this.settingsRevision,
    required this.locked,
    required this.onEdited,
    this.onLayoutDrag,
    this.layoutPreview,
    required this.onSelectFont,
    required this.onColorSelected,
    required this.onUploadFont,
    this.onBrowseLocalFonts,
    required this.onRemoveFont,
    required this.onDefaultPreset,
    required this.onSmallPreset,
    this.onApplyScenarioPreset,
    this.applyScenarioRecommendedFont = true,
    this.onApplyScenarioRecommendedFontChanged,
    required this.onSavePreset,
    required this.onLoadPreset,
    required this.onExportPreset,
    required this.onImportPreset,
    required this.onUploadBackground,
    this.onAddBackground,
    this.onRemoveBackgroundAt,
    required this.onDetectBackground,
    this.onAdjustBackground,
    this.onApplyPhotoHomework,
    required this.onRemoveBackground,
    this.activeSection,
    this.onSectionChanged,
    this.onOpenSection,
    this.onInkChanged,
    this.supportsPngBlur = false,
  });
  final Settings settings;
  final List<String> fonts;
  final Upload? fontFile, background;
  final List<Upload> backgrounds;
  final int settingsRevision;
  final bool locked;
  final VoidCallback onEdited,
      onUploadFont,
      onRemoveFont,
      onDefaultPreset,
      onSmallPreset,
      onSavePreset,
      onLoadPreset,
      onExportPreset,
      onImportPreset,
      onUploadBackground,
      onDetectBackground,
      onRemoveBackground;
  final ValueChanged<ScenarioPreset>? onApplyScenarioPreset;
  final bool applyScenarioRecommendedFont;
  final ValueChanged<bool>? onApplyScenarioRecommendedFontChanged;
  final ValueChanged<bool>? onLayoutDrag;
  final ValueChanged<String?> onSelectFont;
  final ValueChanged<Color> onColorSelected;
  final ValueChanged<int>? onRemoveBackgroundAt;
  final VoidCallback? onAddBackground,
      onAdjustBackground,
      onApplyPhotoHomework,
      onBrowseLocalFonts;
  final SettingsSection? activeSection;
  final ValueChanged<SettingsSection>? onSectionChanged, onOpenSection;
  final ValueChanged<InkLook>? onInkChanged;
  final Widget? layoutPreview;
  final bool supportsPngBlur;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final fields = SettingsFields(settings, settingsRevision, locked, onEdited);
    final openSection = onOpenSection ?? onSectionChanged;
    bool show(SettingsSection group) =>
        activeSection == null || activeSection == group;
    return WorkbenchPanel(
      title: onSectionChanged == null
          ? activeSection?.label(l) ?? l.parameters
          : l.parameters,
      icon: Icons.tune,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (onSectionChanged case final change?)
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: DropdownButtonFormField<SettingsSection>(
                key: const ValueKey('settings-section'),
                initialValue: activeSection,
                decoration: InputDecoration(
                  filled: true,
                  fillColor: Theme.of(context).colorScheme.secondaryContainer,
                  prefixIcon: Icon(activeSection?.icon ?? Icons.tune),
                ),
                borderRadius: BorderRadius.circular(24),
                isExpanded: true,
                items: [
                  for (final section in SettingsSection.values)
                    DropdownMenuItem(
                      key: ValueKey('settings-section-${section.name}'),
                      value: section,
                      child: Text(
                        section.label(l),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                ],
                onChanged: (value) {
                  if (value != null) change(value);
                },
              ),
            ),
          if (layoutPreview case final preview?)
            Flexible(
              child: SizedBox(
                key: const ValueKey('compact-layout-preview'),
                height: 144,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 4),
                  child: Center(child: preview),
                ),
              ),
            ),
          Expanded(
            flex: layoutPreview == null ? 1 : 3,
            child: ListView(
              key: PageStorageKey(activeSection),
              children: [
                if (show(SettingsSection.presets)) ...[
                  if (onApplyScenarioPreset case final applyScenario?)
                    scenarioPresetsGroup(
                      l,
                      settings: settings,
                      hasBackground: background != null,
                      locked: locked,
                      onApply: applyScenario,
                      applyRecommendedFont: applyScenarioRecommendedFont,
                      onApplyRecommendedFontChanged:
                          onApplyScenarioRecommendedFontChanged,
                    ),
                  settingsGroup(
                    'presets',
                    l.presets,
                    Icons.bookmarks_outlined,
                    [
                      Wrap(
                        spacing: 6,
                        children: [
                          for (final preset in [
                            (l.defaultPreset, onDefaultPreset),
                            (l.smallPreset, onSmallPreset),
                            (l.savePreset, onSavePreset),
                            (l.loadPreset, onLoadPreset),
                            (l.exportPreset, onExportPreset),
                            (l.importPreset, onImportPreset),
                          ])
                            ActionChip(
                              label: Text(preset.$1),
                              onPressed: locked ? null : preset.$2,
                            ),
                        ],
                      ),
                    ],
                    collapsible: false,
                  ),
                ],
                if (show(SettingsSection.layout)) ...[
                  fontSettings(
                    l,
                    fields,
                    fonts: fonts,
                    fontFile: fontFile,
                    showInkColor: activeSection == null,
                    onSelectFont: onSelectFont,
                    onColorSelected: onColorSelected,
                    onUploadFont: onUploadFont,
                    onRemoveFont: onRemoveFont,
                    onBrowseLocalFonts: onBrowseLocalFonts,
                  ),
                  layoutPresetSettings(context, l, fields),
                  spacingSettings(l, fields, onLayoutDrag),
                ],
                if (show(SettingsSection.paper))
                  ...paperSettings(
                    l,
                    fields,
                    background: background,
                    backgrounds: backgrounds,
                    supportsPngBlur: supportsPngBlur,
                    onUploadBackground: onUploadBackground,
                    onAddBackground: onAddBackground,
                    onRemoveBackgroundAt: onRemoveBackgroundAt,
                    onRemoveBackground: onRemoveBackground,
                    onDetectBackground: onDetectBackground,
                    onAdjustBackground: onAdjustBackground,
                    onApplyPhotoHomework: onApplyPhotoHomework,
                    onOpenLayout: openSection == null
                        ? null
                        : () => openSection(SettingsSection.layout),
                    onOpenInk: openSection == null
                        ? null
                        : () => openSection(SettingsSection.ink),
                  ),
                if (show(SettingsSection.ink))
                  ...inkSettings(l, fields, onInkChanged, fontFile: fontFile),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
