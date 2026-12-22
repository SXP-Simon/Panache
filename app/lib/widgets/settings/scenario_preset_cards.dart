import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../../services/font_preview_loader.dart' show formatFontDisplayName;
import 'settings_fields.dart';

String scenarioPresetTitle(AppLocalizations l, ScenarioPreset preset) =>
    switch (preset) {
      ScenarioPreset.photoHomework => l.scenarioPhotoHomeworkTitle,
      ScenarioPreset.stemExercises => l.scenarioStemExercisesTitle,
      ScenarioPreset.englishEssay => l.scenarioEnglishEssayTitle,
      ScenarioPreset.gridNotes => l.scenarioGridNotesTitle,
    };

String _scenarioPresetDesc(AppLocalizations l, ScenarioPreset preset) =>
    switch (preset) {
      ScenarioPreset.photoHomework => l.scenarioPhotoHomeworkDesc,
      ScenarioPreset.stemExercises => l.scenarioStemExercisesDesc,
      ScenarioPreset.englishEssay => l.scenarioEnglishEssayDesc,
      ScenarioPreset.gridNotes => l.scenarioGridNotesDesc,
    };

String _scenarioPresetTags(AppLocalizations l, ScenarioPreset preset) =>
    switch (preset) {
      ScenarioPreset.photoHomework => l.scenarioPhotoHomeworkTags,
      ScenarioPreset.stemExercises => l.scenarioStemExercisesTags,
      ScenarioPreset.englishEssay => l.scenarioEnglishEssayTags,
      ScenarioPreset.gridNotes => l.scenarioGridNotesTags,
    };

String _scenarioFontPair(ScenarioPreset preset) {
  final primary = formatFontDisplayName(preset.recommendedFont);
  final latin = latinFonts[preset.recommendedLatinFont];
  return latin == null ? primary : '$primary + $latin';
}

IconData _scenarioPresetIcon(ScenarioPreset preset) => switch (preset) {
  ScenarioPreset.photoHomework => Icons.photo_camera_outlined,
  ScenarioPreset.stemExercises => Icons.functions,
  ScenarioPreset.englishEssay => Icons.edit_note_outlined,
  ScenarioPreset.gridNotes => Icons.grid_on_outlined,
};

/// One-tap scenario cards shown first inside the Presets settings section.
/// Applies matched handwritten fonts (when enabled, default on) and layout/ink
/// settings without altering aligned paper geometry or font size.
Widget scenarioPresetsGroup(
  AppLocalizations l, {
  required Settings settings,
  required bool hasBackground,
  required bool locked,
  required ValueChanged<ScenarioPreset> onApply,
  bool applyRecommendedFont = true,
  ValueChanged<bool>? onApplyRecommendedFontChanged,
}) => settingsGroup(
  'scenario-presets',
  l.scenarioPresetsTitle,
  Icons.auto_awesome_outlined,
  [
    Builder(
      builder: (context) {
        final theme = Theme.of(context);
        final colors = theme.colorScheme;
        final textScale = MediaQuery.textScalerOf(context).scale(1);
        return Column(
          key: const ValueKey('scenario-presets-group'),
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 10,
          children: [
            Text(
              l.scenarioPresetsHint,
              style: theme.textTheme.bodySmall?.copyWith(
                color: colors.onSurfaceVariant,
              ),
            ),
            if (onApplyRecommendedFontChanged != null)
              SwitchListTile(
                key: const ValueKey('scenario-apply-recommended-font'),
                contentPadding: EdgeInsets.zero,
                dense: true,
                title: Text(
                  l.scenarioApplyRecommendedFont,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
                subtitle: Text(
                  l.scenarioApplyRecommendedFontHint,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: colors.onSurfaceVariant,
                  ),
                ),
                value: applyRecommendedFont,
                onChanged: locked ? null : onApplyRecommendedFontChanged,
              ),
            LayoutBuilder(
              builder: (context, constraints) {
                final twoColumns =
                    constraints.maxWidth >= 380 && textScale <= 1.35;
                if (!twoColumns) {
                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 8,
                    children: [
                      for (final preset in ScenarioPreset.values)
                        _ScenarioPresetCard(
                          preset: preset,
                          active: settings.matchesScenarioPreset(
                            preset,
                            hasBackground: hasBackground,
                          ),
                          showRecommendedFont: applyRecommendedFont,
                          locked: locked,
                          onTap: () => onApply(preset),
                        ),
                    ],
                  );
                }
                const spacing = 8.0;
                final presets = ScenarioPreset.values;
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: spacing,
                  children: [
                    for (var i = 0; i < presets.length; i += 2)
                      IntrinsicHeight(
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          spacing: spacing,
                          children: [
                            for (var j = i; j < i + 2 && j < presets.length; j++)
                              Expanded(
                                child: _ScenarioPresetCard(
                                  preset: presets[j],
                                  active: settings.matchesScenarioPreset(
                                    presets[j],
                                    hasBackground: hasBackground,
                                  ),
                                  showRecommendedFont: applyRecommendedFont,
                                  locked: locked,
                                  onTap: () => onApply(presets[j]),
                                ),
                              ),
                          ],
                        ),
                      ),
                  ],
                );
              },
            ),
          ],
        );
      },
    ),
  ],
  collapsible: false,
);

class _ScenarioPresetCard extends StatelessWidget {
  const _ScenarioPresetCard({
    required this.preset,
    required this.active,
    required this.showRecommendedFont,
    required this.locked,
    required this.onTap,
  });

  final ScenarioPreset preset;
  final bool active;
  final bool showRecommendedFont;
  final bool locked;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final fill = active
        ? colors.secondaryContainer.withValues(alpha: 0.62)
        : colors.surfaceContainerLow;
    final border = active
        ? colors.secondary
        : colors.outlineVariant.withValues(alpha: 0.7);

    return Material(
      color: fill,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: border, width: active ? 1.5 : 1),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        key: ValueKey('scenario-preset-${preset.name}'),
        onTap: locked ? null : onTap,
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 6,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 8,
                children: [
                  Container(
                    width: 30,
                    height: 30,
                    decoration: BoxDecoration(
                      color: active
                          ? colors.secondary.withValues(alpha: 0.16)
                          : colors.secondaryContainer.withValues(alpha: 0.7),
                      shape: BoxShape.circle,
                    ),
                    child: Icon(
                      _scenarioPresetIcon(preset),
                      size: 16,
                      color: active ? colors.secondary : colors.onSecondaryContainer,
                    ),
                  ),
                  Expanded(
                    child: Padding(
                      padding: const EdgeInsets.only(top: 4),
                      child: Wrap(
                        spacing: 6,
                        runSpacing: 4,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          Text(
                            scenarioPresetTitle(l, preset),
                            style: theme.textTheme.titleSmall?.copyWith(
                              fontWeight: FontWeight.w700,
                              color: colors.onSurface,
                            ),
                          ),
                          if (active)
                            Container(
                              key: ValueKey('scenario-preset-active-${preset.name}'),
                              padding: const EdgeInsets.symmetric(
                                horizontal: 7,
                                vertical: 1,
                              ),
                              decoration: BoxDecoration(
                                color: colors.secondary,
                                borderRadius: BorderRadius.circular(12),
                              ),
                              child: Text(
                                l.scenarioPresetActive,
                                style: theme.textTheme.labelSmall?.copyWith(
                                  color: colors.onSecondary,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
              Text(
                _scenarioPresetDesc(l, preset),
                style: theme.textTheme.bodySmall?.copyWith(
                  color: colors.onSurfaceVariant,
                  height: 1.35,
                ),
              ),
              if (showRecommendedFont)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 4,
                  children: [
                    Padding(
                      padding: const EdgeInsets.only(top: 1),
                      child: Icon(
                        Icons.font_download_outlined,
                        size: 13,
                        color: colors.secondary,
                      ),
                    ),
                    Expanded(
                      child: Text(
                        l.scenarioPresetFontLabel(_scenarioFontPair(preset)),
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: colors.secondary,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                decoration: BoxDecoration(
                  color: colors.surface.withValues(alpha: 0.72),
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(
                    color: colors.outlineVariant.withValues(alpha: 0.55),
                  ),
                ),
                child: Text(
                  _scenarioPresetTags(l, preset),
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: colors.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
