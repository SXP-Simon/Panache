import 'dart:convert';

import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_builtins.dart';
import '../tex_packages/tex_package_engine.dart';
import '../tex_packages/tex_package_validator.dart';

typedef TexPackageImport = ({
  List<TexPackage> imported,
  List<TexPackageDiagnostic> diagnostics,
});

class TexPackageStore {
  final _builtIns = {for (final p in builtInTexPackages()) p.id: p};
  final _custom = <String, TexPackage>{};
  late final _enabled = {
    for (final p in _builtIns.values)
      if (p.defaultEnabled) p.id,
  };
  CompiledTexPackages? _compiled;

  List<TexPackage> get customPackages => List.unmodifiable(_custom.values);
  Set<String> get enabledIds => Set.unmodifiable(_enabled);
  List<TexPackage> get allPackages => [..._builtIns.values, ..._custom.values];
  List<TexPackage> get activePackages => [
    for (final id in _enabled) (_builtIns[id] ?? _custom[id])!,
  ];
  CompiledTexPackages get compiled =>
      _compiled ??= CompiledTexPackages.compile(activePackages);

  String toStorageJson() => jsonEncode({
    'customPackages': _custom.values.map((p) => p.toJson()).toList(),
    'enabledIds': _enabled.toList(),
  });

  void restoreStorageJson(String source) {
    try {
      final data = jsonDecode(source) as Map<String, dynamic>;
      final snapshot = TexPackageSnapshot.fromJson({
        'packages': data['customPackages'] as List,
        'enabledIds': data['enabledIds'] as List,
      });
      resetToDefaults();
      _restoreSnapshot(snapshot);
    } on Object {
      // Retain the current registry if the saved record cannot be decoded.
    }
  }

  TexPackageSnapshot captureSnapshot() =>
      TexPackageSnapshot.capture(activePackages);

  void applyDocumentSnapshot(Map<String, dynamic> json) =>
      _restoreSnapshot(TexPackageSnapshot.fromJson(json));

  void _restoreSnapshot(TexPackageSnapshot snapshot) {
    for (final p in snapshot.packages) {
      if (!_builtIns.containsKey(p.id) && !_custom.containsKey(p.id)) {
        upsertCustomPackage(p);
      }
    }
    _enabled
      ..clear()
      ..addAll(
        snapshot.enabledIds.where(
          (id) => _builtIns.containsKey(id) || _custom.containsKey(id),
        ),
      );
    _compiled = null;
  }

  TexPackageImport importJson(String source, {bool enableImported = true}) {
    final parsed = parseTexPackageBundleJson(source, validate: _validateCustom);
    final imported = <TexPackage>[];
    for (final p in parsed.packages) {
      imported.add(_install(p, enabled: enableImported));
    }
    return (imported: imported, diagnostics: parsed.diagnostics);
  }

  List<TexPackageDiagnostic> _validateCustom(TexPackage pkg) {
    if (_builtIns.containsKey(pkg.id)) {
      return [
        TexPackageDiagnostic(
          code: 'builtin_id_reserved',
          severity: TexDiagnosticSeverity.error,
          message: 'Built-in package ID is reserved',
          packageId: pkg.id,
        ),
      ];
    }
    return validateTexPackage(pkg);
  }

  List<TexPackageDiagnostic> upsertCustomPackage(
    TexPackage pkg, {
    bool? enabled,
  }) {
    final issues = _validateCustom(pkg);
    if (issues.any((d) => d.severity == TexDiagnosticSeverity.error)) {
      return issues;
    }
    _install(pkg, enabled: enabled);
    return issues;
  }

  TexPackage _install(TexPackage pkg, {bool? enabled}) {
    final installed = TexPackageSnapshot.capture([pkg.copyWith(builtIn: false)])
        .packages
        .single;
    _custom[pkg.id] = installed;
    if (enabled != null) setEnabled(pkg.id, enabled);
    _compiled = null;
    return installed;
  }

  bool deleteCustomPackage(String id) {
    if (_custom.remove(id) == null) return false;
    _enabled.remove(id);
    _compiled = null;
    return true;
  }

  bool setEnabled(String id, bool enabled) {
    if (!_builtIns.containsKey(id) && !_custom.containsKey(id)) return false;
    final changed = enabled ? _enabled.add(id) : _enabled.remove(id);
    if (changed) _compiled = null;
    return changed;
  }

  void resetToDefaults() {
    _custom.clear();
    _enabled
      ..clear()
      ..addAll(
        _builtIns.values.where((p) => p.defaultEnabled).map((p) => p.id),
      );
    _compiled = null;
  }

  String exportJson({Iterable<String>? ids}) {
    final selected = allPackages
        .where((p) => ids == null || ids.contains(p.id))
        .toList();
    if (selected.length == 1) return selected.single.toPrettyJson();
    return const JsonEncoder.withIndent('  ')
        .convert({'packages': selected.map((p) => p.toJson()).toList()});
  }
}
