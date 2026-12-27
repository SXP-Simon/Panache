import 'package:flutter/material.dart';

import 'workbench_card.dart';

import '../l10n/app_localizations.dart';
import '../theme/nouveau_ornament.dart';
import 'workbench_chapter_heading.dart';

enum GuideTarget { editor, fonts, layout, paper, ink, output, preview }

class GuideUnreadBadge extends StatelessWidget {
  const GuideUnreadBadge({
    super.key,
    required this.unread,
    required this.child,
  });

  final bool unread;
  final Widget child;

  @override
  Widget build(BuildContext context) => Badge(
    smallSize: 8,
    backgroundColor: Theme.of(context).brightness == Brightness.dark
        ? Theme.of(context).colorScheme.primary
        : const Color(0xFF4BC542),
    isLabelVisible: unread,
    child: child,
  );
}

class WorkbenchGuide extends StatelessWidget {
  const WorkbenchGuide({
    super.key,
    required this.onOpen,
    this.hasPaperBackground = false,
    this.supportsPngBlur = false,
    this.onAdjustPaperArea,
    this.onApplyPhotoHomework,
    this.activeTexPackageCount = 0,
    this.onOpenTexPackages,
    this.onOpenTexPlayground,
    this.onOpenTexGuide,
  });

  final ValueChanged<GuideTarget> onOpen;
  final bool hasPaperBackground, supportsPngBlur;
  final VoidCallback? onAdjustPaperArea, onApplyPhotoHomework;
  final int activeTexPackageCount;
  final VoidCallback? onOpenTexPackages, onOpenTexPlayground, onOpenTexGuide;

  Widget _photoCaseCard(ThemeData theme, AppLocalizations l) {
    final steps = [
      (
        l.guidePhotoStep1Title,
        l.guidePhotoStep1Hint,
        () => onOpen(GuideTarget.paper),
      ),
      (
        l.guidePhotoStep2Title,
        l.guidePhotoStep2Hint,
        () => hasPaperBackground && onAdjustPaperArea != null
            ? onAdjustPaperArea!()
            : onOpen(GuideTarget.paper),
      ),
      (
        l.guidePhotoStep3Title,
        l.guidePhotoStep3Hint,
        () => onOpen(GuideTarget.layout),
      ),
      (
        l.guidePhotoStep4Title,
        l.guidePhotoStep4Hint,
        () => onOpen(GuideTarget.ink),
      ),
      if (supportsPngBlur)
        (
          l.guidePhotoStep5Title,
          l.guidePhotoStep5Hint,
          () => onOpen(GuideTarget.output),
        )
      else
        (
          l.guideExportTitle,
          l.guideExportHint,
          () => onOpen(GuideTarget.preview),
        ),
    ];

    return WorkbenchCard(
      key: const ValueKey('guide-photo-homework-card'),
      margin: EdgeInsets.zero,
      clipBehavior: Clip.antiAlias,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 10,
              children: [
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 10,
                  children: [
                    const NouveauIconSeal(Icons.photo_camera_outlined),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 6,
                        children: [
                          Text(
                            l.guidePhotoCaseTitle,
                            style: theme.textTheme.titleMedium,
                          ),
                          Badge(
                            backgroundColor:
                                theme.colorScheme.secondaryContainer,
                            textColor: theme.colorScheme.onSecondaryContainer,
                            label: Text(l.guidePhotoCaseBadge),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
                Text(l.guidePhotoCaseIntro, style: theme.textTheme.bodyMedium),
              ],
            ),
          ),
          const NouveauWaveDivider(height: 8),
          for (final (index, (title, hint, action)) in steps.indexed) ...[
            if (index > 0) const NouveauWaveDivider(height: 8),
            ListTile(
              key: ValueKey('guide-photo-step-${index + 1}'),
              contentPadding: const EdgeInsets.symmetric(
                horizontal: 16,
                vertical: 2,
              ),
              leading: CircleAvatar(
                radius: 15,
                backgroundColor: theme.colorScheme.secondaryContainer,
                foregroundColor: theme.colorScheme.onSecondaryContainer,
                child: Text(
                  '${index + 1}',
                  style: theme.textTheme.titleSmall?.copyWith(
                    color: theme.colorScheme.onSecondaryContainer,
                  ),
                ),
              ),
              title: Text(title),
              subtitle: Text(hint),
              trailing: const Icon(Icons.chevron_right, size: 20),
              onTap: action,
            ),
          ],
          if (onApplyPhotoHomework != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
              child: Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  FilledButton.tonalIcon(
                    key: const ValueKey('guide-apply-photo-homework'),
                    onPressed: onApplyPhotoHomework,
                    icon: const Icon(Icons.auto_fix_high_outlined),
                    label: Text(l.guidePhotoCaseAction),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _texPackagesCard(ThemeData theme, AppLocalizations l) => WorkbenchCard(
    key: const ValueKey('guide-tex-packages-card'),
    margin: EdgeInsets.zero,
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 10,
        children: [
          Row(
            spacing: 10,
            children: [
              const NouveauIconSeal(Icons.extension_outlined),
              Expanded(
                child: Text(
                  l.guideTexPackagesTitle,
                  style: theme.textTheme.titleMedium,
                ),
              ),
              if (activeTexPackageCount > 0)
                Badge(
                  backgroundColor: theme.colorScheme.secondaryContainer,
                  textColor: theme.colorScheme.onSecondaryContainer,
                  label: Text(l.guideTexPackagesCount(activeTexPackageCount)),
                ),
            ],
          ),
          Text(l.guideTexPackagesHint, style: theme.textTheme.bodyMedium),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              FilledButton.tonalIcon(
                key: const ValueKey('guide-open-tex-packages'),
                onPressed: onOpenTexPackages,
                icon: const Icon(Icons.extension_outlined),
                label: Text(l.guideTexPackagesOpen),
              ),
              OutlinedButton.icon(
                key: const ValueKey('guide-open-tex-playground'),
                onPressed: onOpenTexPlayground,
                icon: const Icon(Icons.science_outlined),
                label: Text(l.guideTexPackagesPlayground),
              ),
              TextButton.icon(
                key: const ValueKey('guide-open-tex-guide'),
                onPressed: onOpenTexGuide,
                icon: const Icon(Icons.auto_awesome_outlined),
                label: Text(l.guideTexPackagesAiGuide),
              ),
            ],
          ),
        ],
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final steps = [
      (l.guideWriteTitle, l.guideWriteHint, GuideTarget.editor),
      (l.guideFontTitle, l.guideFontHint, GuideTarget.fonts),
      (l.guidePreviewTitle, l.guidePreviewHint, GuideTarget.preview),
      (l.guideExportTitle, l.guideExportHint, GuideTarget.preview),
    ];
    final topics = [
      (
        'preview',
        Icons.visibility_outlined,
        l.guidePreviewOptionsTitle,
        l.guidePreviewOptionsHint,
      ),
      ('math', Icons.functions, l.guideMathTitle, l.guideMathHint),
      (
        'table',
        Icons.table_chart_outlined,
        l.guideTableTitle,
        l.guideTableHint,
      ),
      ('image', Icons.image_outlined, l.guideImageTitle, l.guideImageHint),
      (
        'paper',
        Icons.description_outlined,
        l.guidePaperTitle,
        l.guidePaperHint,
      ),
      ('fine', Icons.select_all, l.guideFineTitle, l.guideFineHint),
    ];

    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680),
        child: SingleChildScrollView(
          key: const ValueKey('beginner-guide'),
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              WorkbenchChapterHeading(
                title: l.guideBeginner,
                introduction: l.guideIntro,
                emblem: const NouveauIconSeal(Icons.menu_book_outlined),
              ),
              const SizedBox(height: 16),
              _photoCaseCard(theme, l),
              const SizedBox(height: 16),
              WorkbenchCard(
                margin: EdgeInsets.zero,
                clipBehavior: Clip.antiAlias,
                child: Column(
                  children: [
                    for (final (index, (title, hint, target))
                        in steps.indexed) ...[
                      if (index > 0) const NouveauWaveDivider(height: 8),
                      ListTile(
                        key: ValueKey('guide-step-${index + 1}'),
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: 16,
                        ),
                        leading: CircleAvatar(
                          radius: 16,
                          backgroundColor: theme.colorScheme.primaryContainer,
                          foregroundColor: theme.colorScheme.onPrimaryContainer,
                          child: Text(
                            '${index + 1}',
                            style: theme.textTheme.titleMedium?.copyWith(
                              color: theme.colorScheme.onPrimaryContainer,
                            ),
                          ),
                        ),
                        title: Text(title),
                        subtitle: Text(hint),
                        trailing: const Icon(Icons.chevron_right, size: 20),
                        onTap: () => onOpen(target),
                      ),
                    ],
                  ],
                ),
              ),
              if (onOpenTexPackages != null ||
                  onOpenTexPlayground != null ||
                  onOpenTexGuide != null) ...[
                const SizedBox(height: 16),
                _texPackagesCard(theme, l),
              ],
              const SizedBox(height: 20),
              Semantics(
                header: true,
                child: Text(l.guidePractice, style: theme.textTheme.titleLarge),
              ),
              const SizedBox(height: 8),
              for (final (id, icon, title, hint) in topics)
                ExpansionTile(
                  key: PageStorageKey('guide-topic-$id'),
                  tilePadding: const EdgeInsets.symmetric(horizontal: 8),
                  childrenPadding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                  leading: NouveauIconSeal(icon),
                  title: Text(title),
                  expandedCrossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [Text(hint, style: theme.textTheme.bodyMedium)],
                ),
            ],
          ),
        ),
      ),
    );
  }
}
