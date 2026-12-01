import 'package:flutter/material.dart';

import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';
import '../../../tex_packages/tex_package_ai_prompt.dart';
import 'studio_widgets.dart';

String studioAiPrompt(BuildContext context, List<TexPackage> packages) =>
    buildTexPackageAiPrompt(
      zh: Localizations.localeOf(context).languageCode == 'zh',
      installedPackages: packages,
    );

Future<void> showTexPackagesGuideDialog(
  BuildContext context,
  List<TexPackage> installedPackages,
) {
  final prompt = studioAiPrompt(context, installedPackages);
  return showDialog<void>(
    context: context,
    builder: (context) => Dialog(
      clipBehavior: Clip.antiAlias,
      insetPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 20),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 820, maxHeight: 760),
        child: ScaffoldMessenger(
          child: Scaffold(
            backgroundColor: Theme.of(context).colorScheme.surface,
            body: _Guide(prompt),
          ),
        ),
      ),
    ),
  );
}

class _Guide extends StatelessWidget {
  const _Guide(this.prompt);
  final String prompt;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final cards = [
      for (final (title, body) in [
        (l.texMacros, l.texMacroHelp(r'\expect{X} → \mathbb{E}[X]')),
        (l.texDrawings, l.texDrawingHelp),
        (l.texTransforms, l.texTransformHelp),
      ])
        StudioCard(title, [Text(body, style: theme.textTheme.bodySmall)]),
    ];
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 8, 10),
          child: Row(
            spacing: 10,
            children: [
              Icon(
                Icons.auto_awesome_outlined,
                color: theme.colorScheme.primary,
              ),
              Expanded(
                child: Text(l.texGuideTitle, style: theme.textTheme.titleLarge),
              ),
              IconButton(
                tooltip: l.close,
                icon: const Icon(Icons.close),
                onPressed: () => Navigator.pop(context),
              ),
            ],
          ),
        ),
        const Divider(height: 1),
        Expanded(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 12,
              children: [
                Text(l.texQuickstart, style: theme.textTheme.titleMedium),
                for (final (index, step) in [
                  l.texGuideEnable,
                  l.texGuideEdit,
                  l.texGuideAuthor,
                ].indexed)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 10,
                    children: [
                      StudioBadge((index + 1).toString()),
                      Expanded(child: Text(step)),
                    ],
                  ),
                const Divider(),
                Text(l.texRulesGuide, style: theme.textTheme.titleMedium),
                if (MediaQuery.sizeOf(context).width >= 640)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 8,
                    children: [for (final card in cards) Expanded(child: card)],
                  )
                else
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 8,
                    children: cards,
                  ),
                const Divider(),
                Text(l.texPromptSection, style: theme.textTheme.titleMedium),
                SizedBox(
                  height: 210,
                  child: PaperWell(
                    SingleChildScrollView(
                      primary: false,
                      child: SelectableText(prompt, style: mono),
                    ),
                  ),
                ),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    FilledButton.icon(
                      icon: const Icon(Icons.copy_outlined),
                      label: Text(l.texCopyPrompt),
                      onPressed: () => copyStudioText(
                        context,
                        prompt,
                        feedback: l.texPromptCopied,
                      ),
                    ),
                    OutlinedButton.icon(
                      icon: const Icon(Icons.data_object),
                      label: Text(l.texCopyTemplate),
                      onPressed: () => copyStudioText(
                        context,
                        minimalTexPackageTemplateJson(),
                        feedback: l.texTemplateCopied,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
