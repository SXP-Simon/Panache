import 'dart:convert';

import 'tex_package_validator.dart';

const int texPackageSchemaVersion = 1;

enum TexDrawingPrimitive { arrow, box, stack }
enum TexBoxStyle { solid, dashed, doubleLine }
enum TexDiagnosticSeverity { error, warning, info }

String texCommand(String name) => name.startsWith(r'\') ? name : '\\$name';

class TexPackageDiagnostic {
  const TexPackageDiagnostic({required this.code, required this.severity,
    required this.message, this.packageId, this.command, this.detail});

  final String code;
  final TexDiagnosticSeverity severity;
  final String message;
  final String? packageId;
  final String? command;
  final String? detail;
}

/// [args] counts all parameters, including optional parameter #1 when present.
class TexMacroRule {
  const TexMacroRule({
    required this._command,
    required this.args,
    this.optionalArgDefault,
    required this.template,
    this.description = '',
    this.example = '',
  });

  final String _command;
  String get command => texCommand(_command);
  final int args;
  final String? optionalArgDefault;
  final String template;
  final String description;
  final String example;

  factory TexMacroRule.fromJson(Map<String, dynamic> json) => TexMacroRule(
    command: json['command'] as String,
    args: json['args'] as int,
    optionalArgDefault: json['optionalArgDefault'] as String?,
    template: json['template'] as String,
    description: json['description'] as String? ?? '',
    example: json['example'] as String? ?? '',
  );

  Map<String, dynamic> toJson() => {
    'command': command,
    'args': args,
    if (optionalArgDefault != null) 'optionalArgDefault': optionalArgDefault,
    'template': template,
    'description': description,
    'example': example,
  };
}

/// Uses the same optional-first parameter convention as [TexMacroRule].
class TexDrawingRule {
  const TexDrawingRule({
    required this._command,
    required this.args,
    this.optionalArgDefault,
    required this.primitive,
    this.arrowKind,
    this.boxStyle = TexBoxStyle.solid,
    this.bodyTemplate,
    this.aboveTemplate,
    this.belowTemplate,
    this.previewTemplate,
    this.description = '',
    this.example = '',
  });

  final String _command;
  String get command => texCommand(_command);
  final int args;
  final String? optionalArgDefault;
  final TexDrawingPrimitive primitive;
  final String? arrowKind;
  final TexBoxStyle boxStyle;
  final String? bodyTemplate;
  final String? aboveTemplate;
  final String? belowTemplate;
  final String? previewTemplate;
  final String description;
  final String example;

  factory TexDrawingRule.fromJson(Map<String, dynamic> json) => TexDrawingRule(
    command: json['command'] as String,
    args: json['args'] as int,
    optionalArgDefault: json['optionalArgDefault'] as String?,
    primitive: TexDrawingPrimitive.values.byName(json['primitive'] as String),
    arrowKind: json['arrowKind'] as String?,
    boxStyle: json['boxStyle'] == 'double' ? TexBoxStyle.doubleLine : TexBoxStyle.values.byName(json['boxStyle'] as String? ?? 'solid'),
    bodyTemplate: json['bodyTemplate'] as String?,
    aboveTemplate: json['aboveTemplate'] as String?,
    belowTemplate: json['belowTemplate'] as String?,
    previewTemplate: json['previewTemplate'] as String?,
    description: json['description'] as String? ?? '',
    example: json['example'] as String? ?? '',
  );

  Map<String, dynamic> toJson() => {
    'command': command,
    'args': args,
    if (optionalArgDefault != null) 'optionalArgDefault': optionalArgDefault,
    'primitive': primitive.name,
    if (arrowKind != null) 'arrowKind': arrowKind,
    'boxStyle': boxStyle == TexBoxStyle.doubleLine ? 'double' : boxStyle.name,
    if (bodyTemplate != null) 'bodyTemplate': bodyTemplate,
    if (aboveTemplate != null) 'aboveTemplate': aboveTemplate,
    if (belowTemplate != null) 'belowTemplate': belowTemplate,
    if (previewTemplate != null) 'previewTemplate': previewTemplate,
    'description': description,
    'example': example,
  };
}

class TexTransformRule {
  const TexTransformRule({
    required this.name,
    required this.pattern,
    required this.replacement,
    this.description = '',
  });

  final String name;
  final String pattern;
  final String replacement;
  final String description;

  factory TexTransformRule.fromJson(Map<String, dynamic> json) => TexTransformRule(
    name: json['name'] as String,
    pattern: json['pattern'] as String,
    replacement: json['replacement'] as String,
    description: json['description'] as String? ?? '',
  );

  Map<String, dynamic> toJson() => {
    'name': name,
    'pattern': pattern,
    'replacement': replacement,
    'description': description,
  };
}

class TexPackageExample {
  const TexPackageExample({
    required this.input,
    this.expected,
    this.note = '',
  });

  final String input;
  final String? expected;
  final String note;

  factory TexPackageExample.fromJson(Map<String, dynamic> json) => TexPackageExample(
    input: json['input'] as String,
    expected: json['expected'] as String?,
    note: json['note'] as String? ?? '',
  );

  Map<String, dynamic> toJson() => {
    'input': input,
    if (expected != null) 'expected': expected,
    'note': note,
  };
}

class TexPackage {
  const TexPackage({
    this.schemaVersion = texPackageSchemaVersion,
    required this.id,
    required this.name,
    this.version = '1.0.0',
    this.description = '',
    this.author = '',
    this.tags = const [],
    this.builtIn = false,
    this.defaultEnabled = false,
    this.capabilities = const [],
    this.macros = const [],
    this.drawings = const [],
    this.transforms = const [],
    this.examples = const [],
  });

  final int schemaVersion;
  final String id;
  final String name;
  final String version;
  final String description;
  final String author;
  final List<String> tags;
  final bool builtIn;
  final bool defaultEnabled;
  final List<String> capabilities;
  final List<TexMacroRule> macros;
  final List<TexDrawingRule> drawings;
  final List<TexTransformRule> transforms;
  final List<TexPackageExample> examples;

  factory TexPackage.fromJson(Map<String, dynamic> json) => TexPackage(
    schemaVersion: json['schemaVersion'] as int? ?? texPackageSchemaVersion,
    id: json['id'] as String,
    name: json['name'] as String,
    version: json['version'] as String? ?? '1.0.0',
    description: json['description'] as String? ?? '',
    author: json['author'] as String? ?? '',
    tags: (json['tags'] as List? ?? const []).map((e) => e as String).toList(),
    builtIn: json['builtIn'] as bool? ?? false,
    defaultEnabled: json['defaultEnabled'] as bool? ?? false,
    capabilities: (json['capabilities'] as List? ?? const []).map((e) => e as String).toList(),
    macros: (json['macros'] as List? ?? const []).map((e) => TexMacroRule.fromJson(e as Map<String, dynamic>)).toList(),
    drawings: (json['drawings'] as List? ?? const []).map((e) => TexDrawingRule.fromJson(e as Map<String, dynamic>)).toList(),
    transforms: (json['transforms'] as List? ?? const []).map((e) => TexTransformRule.fromJson(e as Map<String, dynamic>)).toList(),
    examples: (json['examples'] as List? ?? const []).map((e) => TexPackageExample.fromJson(e as Map<String, dynamic>)).toList(),
  );

  Map<String, dynamic> toJson() => {
    'schemaVersion': schemaVersion,
    'id': id,
    'name': name,
    'version': version,
    'description': description,
    'author': author,
    'tags': tags,
    'builtIn': builtIn,
    'defaultEnabled': defaultEnabled,
    'capabilities': capabilities,
    'macros': macros.map((e) => e.toJson()).toList(),
    'drawings': drawings.map((e) => e.toJson()).toList(),
    'transforms': transforms.map((e) => e.toJson()).toList(),
    'examples': examples.map((e) => e.toJson()).toList(),
  };

  String toPrettyJson() => const JsonEncoder.withIndent('  ').convert(toJson());

  TexPackage copyWith({
    int? schemaVersion,
    String? id,
    String? name,
    String? version,
    String? description,
    String? author,
    List<String>? tags,
    bool? builtIn,
    bool? defaultEnabled,
    List<String>? capabilities,
    List<TexMacroRule>? macros,
    List<TexDrawingRule>? drawings,
    List<TexTransformRule>? transforms,
    List<TexPackageExample>? examples,
  }) => TexPackage(
    schemaVersion: schemaVersion ?? this.schemaVersion,
    id: id ?? this.id,
    name: name ?? this.name,
    version: version ?? this.version,
    description: description ?? this.description,
    author: author ?? this.author,
    tags: tags ?? this.tags,
    builtIn: builtIn ?? this.builtIn,
    defaultEnabled: defaultEnabled ?? this.defaultEnabled,
    capabilities: capabilities ?? this.capabilities,
    macros: macros ?? this.macros,
    drawings: drawings ?? this.drawings,
    transforms: transforms ?? this.transforms,
    examples: examples ?? this.examples,
  );
}

class TexPackageSnapshot {
  TexPackageSnapshot({
    Iterable<String> enabledIds = const [],
    Iterable<TexPackage> packages = const [],
  }) : enabledIds = List.unmodifiable(enabledIds),
       packages = List.unmodifiable(packages.map((p) => p.copyWith(
         tags: List.unmodifiable(p.tags),
         capabilities: List.unmodifiable(p.capabilities),
         macros: List.unmodifiable(p.macros),
         drawings: List.unmodifiable(p.drawings),
         transforms: List.unmodifiable(p.transforms),
         examples: List.unmodifiable(p.examples),
       )));

  factory TexPackageSnapshot.capture(Iterable<TexPackage> enabled) {
    final packages = enabled.toList();
    return TexPackageSnapshot(enabledIds: packages.map((p) => p.id), packages: packages);
  }

  final List<String> enabledIds;
  final List<TexPackage> packages;

  factory TexPackageSnapshot.fromJson(Map<String, dynamic> json) => TexPackageSnapshot(
    enabledIds: (json['enabledIds'] as List? ?? const []).map((e) => e as String).toList(),
    packages: (json['packages'] as List? ?? const []).map((e) => TexPackage.fromJson(e as Map<String, dynamic>)).toList(),
  );

  Map<String, dynamic> toJson() => {
    'enabledIds': enabledIds,
    'packages': packages.map((e) => e.toJson()).toList(),
  };
}

/// Accepts either a package or an ordered bundle. Invalid entries have diagnostics.
({List<TexPackage> packages, List<TexPackageDiagnostic> diagnostics})
parseTexPackageBundleJson(String source, {
  List<TexPackageDiagnostic> Function(TexPackage) validate = validateTexPackage,
}) {
  final packages = <TexPackage>[];
  final diagnostics = <TexPackageDiagnostic>[];
  void malformed(Object error) => diagnostics.add(TexPackageDiagnostic(
    code: 'invalid_json', severity: TexDiagnosticSeverity.error,
    message: 'Invalid TeX package JSON', detail: error.toString(),
  ));
  try {
    final root = jsonDecode(source);
    final entries = switch (root) {
      List entries => entries,
      {'packages': final entries} => entries as List,
      _ => [root],
    };
    for (final entry in entries) {
      try {
        final package = TexPackage.fromJson(entry as Map<String, dynamic>);
        final issues = validate(package);
        diagnostics.addAll(issues);
        if (issues.every((d) => d.severity != TexDiagnosticSeverity.error)) {
          packages.add(package);
        }
      } on Object catch (error) {
        malformed(error);
      }
    }
  } on Object catch (error) {
    malformed(error);
  }
  return (packages: packages, diagnostics: diagnostics);
}

/// For multi-package imports use [parseTexPackageBundleJson] to retain all entries.
({TexPackage? package, List<TexPackageDiagnostic> diagnostics})
parseTexPackageJson(String source) {
  final bundle = parseTexPackageBundleJson(source);
  return (
    package: bundle.packages.firstOrNull,
    diagnostics: [
      ...bundle.diagnostics,
      if (bundle.packages.isEmpty && bundle.diagnostics.isEmpty)
        const TexPackageDiagnostic(code: 'invalid_json', severity: TexDiagnosticSeverity.error,
          message: 'Expected a TeX package'),
      if (bundle.packages.length > 1)
        const TexPackageDiagnostic(
          code: 'multiple_packages',
          severity: TexDiagnosticSeverity.info,
          message: 'Selected the first package. Use parseTexPackageBundleJson to import all entries.',
        ),
    ],
  );
}
