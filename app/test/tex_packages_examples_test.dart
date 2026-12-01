import 'dart:io';

import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final files = Directory('../examples/tex-packages')
      .listSync()
      .whereType<File>()
      .where((file) => file.path.endsWith('.panache-tex.json'))
      .toList();
  test('community package directory contains examples', () {
    expect(files, isNotEmpty);
  });
  for (final file in files) {
    test(file.uri.pathSegments.last, () {
      final bundle = parseTexPackageBundleJson(file.readAsStringSync());
      final errors = bundle.diagnostics.where(
        (issue) => issue.severity == TexDiagnosticSeverity.error,
      );
      expect(errors.map((issue) => issue.detail ?? issue.message), isEmpty);
      expect(bundle.packages, isNotEmpty);
      for (final package in bundle.packages) {
        expect(package.examples, isNotEmpty);
        for (final example in package.examples) {
          final input = example.input;
          final result = convertLatexDetailed(
            '\$$input\$',
            packages: [package],
          );
          expect(result.formulasFallback, 0, reason: input);
          expect(result.formulasConverted, 1, reason: input);
          expect(result.output, isNot(contains('PNCHDRW')), reason: input);
          final preview = prepareFormulaForPreview(input, packages: [package]);
          expect(
            () => TexParser(
              preview,
              const TexParserSettings(
                throwOnError: true,
                strict: Strict.ignore,
              ),
            ).parse(),
            returnsNormally,
            reason: input,
          );
        }
      }
    });
  }
}
