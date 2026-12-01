import 'tex_package.dart';
import 'tex_package_syntax.dart';

List<TexPackageDiagnostic> validateTexPackage(TexPackage pkg) {
  final issues = <TexPackageDiagnostic>[];
  void error(String code, String message, [String? command]) {
    issues.add(TexPackageDiagnostic(code: code, message: message,
      severity: TexDiagnosticSeverity.error, packageId: pkg.id, command: command));
  }
  if (pkg.schemaVersion != texPackageSchemaVersion) {
    error('schema_version', 'Unsupported package schema version');
  }
  if (!RegExp(r'^[a-z0-9][a-z0-9._-]{0,63}$').hasMatch(pkg.id)) {
    error('invalid_id', 'Invalid package identifier');
  }
  if (pkg.name.trim().isEmpty) error('empty_name', 'Package name is required');
  final commands = <String>{};
  void rule(String command, int args, String? optional, List<String?> templates) {
    if (!RegExp(r'^\\[A-Za-z]+$').hasMatch(command)) {
      error('invalid_command', 'Expected a TeX control word', command);
    }
    if (!commands.add(command)) error('duplicate_command', 'Duplicate definition', command);
    if (args < 0 || args > 9 || (optional != null && args < 1)) {
      error('invalid_args', 'Invalid parameter count', command);
    }
    for (final template in templates.nonNulls) {
      for (final m in RegExp(r'#(\d+)').allMatches(template)) {
        if (m[1]!.length != 1 || int.parse(m[1]!) < 1 || int.parse(m[1]!) > args) {
          error('invalid_placeholder', 'Undefined parameter ${m[0]}', command);
        }
      }
    }
  }
  for (final m in pkg.macros) {
    rule(m.command, m.args, m.optionalArgDefault, [m.template]);
  }
  for (final d in pkg.drawings) {
    rule(d.command, d.args, d.optionalArgDefault, [d.arrowKind, d.bodyTemplate,
      d.aboveTemplate, d.belowTemplate, d.previewTemplate]);
    if (d.primitive == TexDrawingPrimitive.arrow) {
      if (!arrowSymbols.containsKey(d.arrowKind) && !parameter.hasMatch(d.arrowKind ?? '')) {
        error('invalid_arrow', 'Unsupported arrow kind', d.command);
      }
    } else if ((d.bodyTemplate ?? '').trim().isEmpty) {
      error('empty_body', 'Drawing requires a body', d.command);
    }
    if (d.primitive == TexDrawingPrimitive.stack &&
        (d.aboveTemplate ?? '').trim().isEmpty && (d.belowTemplate ?? '').trim().isEmpty) {
      error('empty_stack', 'Stack requires a label', d.command);
    }
  }
  for (final t in pkg.transforms) {
    try {
      if (t.pattern.length > 256) throw const FormatException('Pattern exceeds 256 characters');
      RegExp(t.pattern);
    } on FormatException catch (e) {
      error('invalid_regex', e.message);
    }
  }
  issues.addAll(_macroCycles({for (final m in pkg.macros) m.command: m}, pkg.id,
      enterChemistry: pkg.capabilities.contains('mhchem-reaction-arrows')));
  return issues;
}

List<TexPackageDiagnostic> _macroCycles(Map<String, TexMacroRule> macros, String id,
    {required bool enterChemistry}) {
  final finished = <String>{}, path = <String>{};
  final issues = <TexPackageDiagnostic>[];
  void visit(String name) {
    if (finished.contains(name)) return;
    if (!path.add(name)) {
      issues.add(TexPackageDiagnostic(code: 'macro_cycle', severity: TexDiagnosticSeverity.error,
        message: 'Recursive macro definition', packageId: id, command: name,
        detail: [...path.skipWhile((n) => n != name), name].join(' -> ')));
      return;
    }
    final macro = macros[name]!;
    for (final source in [macro.template, ?macro.optionalArgDefault]) {
      for (final token in expandableCommands(source, enterChemistry: enterChemistry)) {
        if (macros.containsKey(token[0])) visit(token[0]!);
      }
    }
    path.remove(name);
    finished.add(name);
  }
  macros.keys.forEach(visit);
  return issues;
}

/// Validate in registration order. Reject a whole package atomically when its
/// definitions introduce a cycle, retaining previously accepted definitions.
List<TexPackageDiagnostic> validatePackageSet(List<TexPackage> packages,
    {void Function(TexPackage)? onAccepted}) {
  final issues = <TexPackageDiagnostic>[];
  final owners = <String, String>{};
  var macros = <String, TexMacroRule>{};
  var chemistry = false;
  for (final pkg in packages) {
    final local = validateTexPackage(pkg);
    issues.addAll(local);
    if (local.any((d) => d.severity == TexDiagnosticSeverity.error)) continue;
    final next = {...macros, for (final m in pkg.macros) m.command: m};
    for (final d in pkg.drawings) {
      next.remove(d.command);
    }
    final nextChemistry = chemistry || pkg.capabilities.contains('mhchem-reaction-arrows');
    final cycles = _macroCycles(next, pkg.id, enterChemistry: nextChemistry);
    issues.addAll(cycles);
    if (cycles.isNotEmpty) continue;
    macros = next;
    chemistry = nextChemistry;
    for (final command in [...pkg.macros.map((m) => m.command),
        ...pkg.drawings.map((d) => d.command)]) {
      final earlier = owners[command];
      if (earlier != null) {
        issues.add(TexPackageDiagnostic(code: 'command_conflict', packageId: pkg.id,
          command: command, severity: TexDiagnosticSeverity.warning,
          message: '${pkg.id} overrides $earlier for $command'));
      }
      owners[command] = pkg.id;
    }
    onAccepted?.call(pkg);
  }
  return issues;
}
