import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_engine.dart';
import 'latex.dart';
import 'preamble_latex.dart';
import 'text_tools.dart';

/// Prepare pasted Markdown and math in a fixed order without interpreting code.
String prepareHandwritingText(
  String source, {
  String tableMode = 'latex',
  bool english = false,
  Iterable<TexPackage> packages = const [],
}) {
  final preamble = extractLatexPreamble(source, basePackages: packages);
  return cleanMarkdown(
    preamble.body,
    tableMode: tableMode,
    carryLiteralCode: true,
    english: english,
    transformMath: (text) => convertLatexWithoutPreamble(
      text,
      packages: preamble.packages,
      normalizeAlgorithms: false,
    ),
  );
}

TexConversionReport prepareHandwritingTextDetailed(
  String source, {
  String tableMode = 'latex',
  bool english = false,
  Iterable<TexPackage> packages = const [],
}) {
  final preamble = extractLatexPreamble(source, basePackages: packages);
  late TexConversionReport report;
  final output = cleanMarkdown(
    preamble.body,
    tableMode: tableMode,
    english: english,
    carryLiteralCode: true,
    transformMath: (text) {
      report = convertLatexDetailedWithoutPreamble(
        text,
        packages: preamble.packages,
        normalizeAlgorithms: false,
      );
      return report.output;
    },
  );
  return TexConversionReport(
    output: output,
    diagnostics: report.diagnostics,
    usedCommands: report.usedCommands,
    formulasConverted: report.formulasConverted,
    formulasFallback: report.formulasFallback,
  );
}
