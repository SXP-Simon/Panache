import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_builtins.dart';
import '../tex_packages/tex_package_validator.dart';
import '../utils/prepare_text.dart';

const _maxPackages = 32;
const _maxRules = 512;

int _ruleCount(TexPackage package) =>
    package.macros.length + package.drawings.length + package.transforms.length;

String _message(TexPackageDiagnostic diagnostic) {
  final command = diagnostic.command ?? '';
  final id = diagnostic.packageId ?? '';
  return [
    diagnostic.code,
    if (RegExp(r'^[a-z0-9][a-z0-9._-]{0,63}$').hasMatch(id)) id,
    if (command.isNotEmpty)
      command.length > 64 ? '${command.substring(0, 64)}…' : command,
  ].join(' ');
}

Map<String, TexPackage> _customPackages(
  String? catalog,
  Map<String, TexPackage> builtIns,
) {
  if (catalog == null) return {};
  var packageCount = 0;
  var ruleCount = 0;
  final parsed = parseTexPackageBundleJson(
    catalog,
    validate: (package) {
      packageCount++;
      ruleCount += _ruleCount(package);
      if (packageCount > _maxPackages || ruleCount > _maxRules) {
        return const [
          TexPackageDiagnostic(
            code: 'catalog_limit',
            message: 'Catalog exceeds 32 packages or 512 rules',
            severity: TexDiagnosticSeverity.error,
          ),
        ];
      }
      return validateTexPackage(package);
    },
  );
  for (final diagnostic in parsed.diagnostics) {
    if (diagnostic.severity == TexDiagnosticSeverity.error) {
      throw FormatException(
        'Custom TeX package catalog: ${_message(diagnostic)}',
      );
    }
  }
  final custom = <String, TexPackage>{};
  for (final package in parsed.packages) {
    if (builtIns.containsKey(package.id)) {
      throw FormatException(
        'Built-in TeX package ID is reserved: ${package.id}',
      );
    }
    if (custom.containsKey(package.id)) {
      throw FormatException('Duplicate custom TeX package ID: ${package.id}');
    }
    custom[package.id] = package.copyWith(
      builtIn: false,
      defaultEnabled: false,
    );
  }
  return custom;
}

List<TexPackageDiagnostic> _validateSelection(List<TexPackage> selected) {
  if (selected.length > _maxPackages ||
      selected.fold(0, (total, p) => total + _ruleCount(p)) > _maxRules) {
    throw const FormatException(
      'Selection exceeds 32 TeX packages or 512 rules',
    );
  }
  final diagnostics = validatePackageSet(selected);
  for (final diagnostic in diagnostics) {
    if (diagnostic.severity == TexDiagnosticSeverity.error) {
      throw FormatException('TeX package selection: ${_message(diagnostic)}');
    }
  }
  return diagnostics;
}

Map<String, Object?> handleMcpTex(
  Map<String, dynamic> request,
  String source,
  Iterable<TexPackage> saved,
) {
  try {
    final action = request['action'];
    if (action == 'prepare_saved') {
      final selected = saved.toList();
      _validateSelection(selected);
      return {
        'result': prepareHandwritingText(source, packages: selected),
        'saved_packages_validated': true,
      };
    }
    final builtIns = {for (final p in builtInTexPackages()) p.id: p};
    final custom = _customPackages(request['catalog'] as String?, builtIns);
    if (action == 'list') {
      final query = (request['query'] as String).toLowerCase();
      final command = texCommand(query);
      bool matches(TexPackage p) =>
          p.id.contains(query) ||
          p.macros.any((m) => m.command.toLowerCase() == command) ||
          p.drawings.any((d) => d.command.toLowerCase() == command);
      return {
        'catalog': {
          'builtins': [
            for (final p in builtIns.values.where(matches))
              {'id': p.id, 'default_enabled': p.defaultEnabled},
          ],
          'custom_ids': [for (final p in custom.values.where(matches)) p.id],
        },
      };
    }
    if (action != 'prepare') {
      throw const FormatException('Unknown Markdown worker TeX action');
    }
    final choices = request['choices'] as List?;
    final selected = <TexPackage>[];
    if (choices == null) {
      selected.addAll(builtIns.values.where((p) => p.defaultEnabled));
    } else {
      final seen = <String>{};
      for (final choice in choices) {
        final (id, available) = switch (choice) {
          String id => (id, builtIns),
          {'custom': String id} => (id, custom),
          _ => throw const FormatException('Invalid TeX package selector'),
        };
        final package = available[id];
        if (package == null) {
          throw FormatException('Unknown TeX package ID: $id');
        }
        if (!seen.add(id)) {
          throw FormatException('Duplicate TeX package ID: $id');
        }
        selected.add(package);
      }
    }
    final warnings = _validateSelection(selected)
        .where((d) => d.severity == TexDiagnosticSeverity.warning)
        .toList();
    return {
      'result': prepareHandwritingText(source, packages: selected),
      'packages': selected.map((p) => p.toJson()).toList(),
      'warnings': warnings.take(8).map(_message).toList(),
      'warning_count': warnings.length,
    };
  } on FormatException catch (error) {
    return {'message': error.message};
  }
}
