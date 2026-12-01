import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_math_fork/flutter_math.dart';

import '../../../l10n/app_localizations.dart';
import '../../../theme/handwriting_palette.dart';
import '../../../tex_packages/tex_package.dart';
import '../../../tex_packages/tex_package_engine.dart';
import '../../../utils/latex.dart';
import '../../../utils/math_segments.dart';
import 'package_display.dart';

const mono = TextStyle(fontFamily: 'monospace', fontSize: 13);
Future<void> copyStudioText(
  BuildContext context,
  String text, {
  String? feedback,
}) async {
  await Clipboard.setData(ClipboardData(text: text));
  if (context.mounted) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(feedback ?? AppLocalizations.of(context)!.texCopied),
        ),
      );
  }
}

class StudioBadge extends StatelessWidget {
  const StudioBadge(this.text, {this.code = false, super.key});
  final String text;
  final bool code;
  @override
  Widget build(BuildContext context) {
    final s = Theme.of(context).colorScheme;
    return Container(
      padding: EdgeInsets.symmetric(horizontal: 7, vertical: code ? 3 : 2),
      decoration: BoxDecoration(
        color: code ? s.surfaceContainerHigh : s.secondaryContainer,
        borderRadius: BorderRadius.circular(6),
      ),
      child: Text(
        text,
        style: TextStyle(
          fontSize: code ? 11.5 : 11,
          fontFamily: code ? 'monospace' : null,
          color: code ? s.onSurfaceVariant : s.onSecondaryContainer,
        ),
      ),
    );
  }
}

class StudioCard extends StatelessWidget {
  const StudioCard(
    this.title,
    this.children, {
    this.action,
    this.color,
    super.key,
  });
  final String title;
  final List<Widget> children;
  final Widget? action;
  final Color? color;
  @override
  Widget build(BuildContext context) => Card(
    color: color,
    child: Padding(
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  title,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              ?action,
            ],
          ),
          ...children,
        ],
      ),
    ),
  );
}

class PaperWell extends StatelessWidget {
  const PaperWell(
    this.child, {
    this.height = 50,
    this.center = false,
    super.key,
  });
  final Widget child;
  final double height;
  final bool center;
  @override
  Widget build(BuildContext context) {
    final s = Theme.of(context).colorScheme;
    return Container(
      alignment: center ? Alignment.center : Alignment.centerLeft,
      constraints: BoxConstraints(minHeight: height),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      decoration: BoxDecoration(
        color: s.brightness == Brightness.dark
            ? NightSurfaces.writing
            : s.surfaceContainerLowest,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: s.outlineVariant),
      ),
      child: child,
    );
  }
}

class FormulaLine extends StatelessWidget {
  const FormulaLine(this.formula, this.size, {super.key});
  final String formula;
  final double size;
  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    child: Math.tex(
      formula,
      textStyle: TextStyle(fontSize: size),
      onErrorFallback: (_) => Text(formula, style: mono),
    ),
  );
}

class PackageSpecimen extends StatelessWidget {
  const PackageSpecimen(this.package, {this.size = 16, super.key});
  final TexPackage package;
  final double size;
  @override
  Widget build(BuildContext context) {
    final sample = primaryExampleInput(package);
    if (sample.isEmpty) {
      return PaperWell(Text(AppLocalizations.of(context)!.texNoExamples));
    }
    final compiled = CompiledTexPackages.compile([package]);
    final formula =
        scanMathSegments(
          sample,
          packageCommandEnd: compiled.bareCommandEnd,
          includeBareCommands: true,
        ).where((s) => s.math).firstOrNull?.body ??
        sample;
    return Tooltip(
      message: sample,
      child: PaperWell(
        FormulaLine(compiled.prepareFormulaForPreview(formula), size),
      ),
    );
  }
}
