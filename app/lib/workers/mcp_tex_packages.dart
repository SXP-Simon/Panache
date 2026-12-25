import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_builtins.dart';
import '../tex_packages/tex_package_validator.dart';
import '../utils/prepare_text.dart';
import 'mcp_standard_tex.dart';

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

typedef _CommandHelp = ({String command, String syntax, String example});

_CommandHelp _commandHelp(
  String command,
  int args,
  String? optional,
  String example,
) {
  final syntax = StringBuffer(command);
  for (var i = 1; i <= args; i++) {
    syntax.write(i == 1 && optional != null ? '[arg$i]' : '{arg$i}');
  }
  return (command: command, syntax: syntax.toString(), example: example);
}

_CommandHelp? _findCommand(TexPackage package, String query) {
  final command = texCommand(query);
  if (command.toLowerCase() == r'\ce' &&
      package.capabilities.contains('mhchem-reaction-arrows')) {
    return _commandHelp(
      r'\ce',
      1,
      null,
      package.examples.firstOrNull?.input ?? '',
    );
  }
  final rules = [
    for (final m in package.macros)
      (m.command, m.args, m.optionalArgDefault, m.example),
    for (final d in package.drawings)
      (d.command, d.args, d.optionalArgDefault, d.example),
  ];
  final rule =
      rules.where((r) => r.$1 == command).firstOrNull ??
      rules
          .where((r) => r.$1.toLowerCase() == command.toLowerCase())
          .firstOrNull;
  return rule == null ? null : _commandHelp(rule.$1, rule.$2, rule.$3, rule.$4);
}

// Search-only synonyms for MCP discovery; package definitions and draft snapshots stay unchanged.
const _builtinKeywords = <String, List<String>>{
  'panache.mhchem-arrows': [
    'chemistry',
    'chemical equation',
    'catalyst',
    '化学方程式',
    '催化剂',
  ],
  'panache.boxed': ['final answer', 'annotation', '答案'],
  'panache.probability': [
    'expectation',
    'variance',
    'covariance',
    'distribution',
    '方差',
    '分布',
  ],
  'panache.linear-algebra': ['matrix', 'inner product', '矩阵'],
  'panache.calculus-physics': [
    'derivative',
    'gradient',
    'divergence',
    'curl',
    'nabla',
    '导数',
    '梯度',
    '散度',
    '旋度',
  ],
  'panache.logic-sets': ['set theory', 'cardinality', 'proof', '证明'],
  'panache.siunitx-extra': [
    'units',
    'uncertainty',
    'scientific notation',
    '单位',
    '误差',
  ],
  'panache.thermochem': [
    'enthalpy',
    'gibbs',
    'equilibrium constant',
    'electrochemistry',
    '焓',
    '吉布斯',
    '平衡常数',
    '电化学',
  ],
  'panache.ee-signals': [
    'circuit',
    'laplace',
    'fourier',
    'z-transform',
    'transform pair arrow',
    'phasor',
    '拉普拉斯',
    '傅里叶',
    'z 变换',
  ],
  'panache.quantum-dirac': [
    'dirac',
    'bra-ket',
    'spin',
    'qubit',
    'quantum gate',
    '狄拉克',
    '自旋',
    '量子门',
  ],
};

Map<String, Object?> _listPackages(
  String query,
  Iterable<TexPackage> builtIns,
  Iterable<TexPackage> custom,
) {
  final terms = query
      .toLowerCase()
      .split(RegExp(r'\s+'))
      .where((term) => term.isNotEmpty)
      .toList();
  bool matchesTopic(TexPackage p) {
    final fields = [
      p.id,
      p.name,
      p.description,
      ...p.tags,
      if (p.builtIn) ...?_builtinKeywords[p.id],
    ].map((field) => field.toLowerCase()).toList();
    return terms.every((term) => fields.any((field) => field.contains(term)));
  }

  // An exact command hit is more specific than topic fragments such as "ce" in "Processing".
  final commandQuery = terms.length == 1 ? query : null;
  final builtInHelp = {
    for (final p in builtIns)
      if (commandQuery != null) p.id: _findCommand(p, commandQuery),
  };
  final customHelp = {
    for (final p in custom)
      if (commandQuery != null) p.id: _findCommand(p, commandQuery),
  };
  final commandOnly = [
    ...builtInHelp.values,
    ...customHelp.values,
  ].any((help) => help != null);
  bool include(TexPackage p, _CommandHelp? help) =>
      help != null || (!commandOnly && matchesTopic(p));

  final builtinRows = <Map<String, Object?>>[];
  for (final package in builtIns) {
    final help = builtInHelp[package.id];
    if (!include(package, help)) continue;
    final example = help == null
        ? package.examples.firstOrNull?.input
        : (help.example.isNotEmpty ? help.example : help.syntax);
    builtinRows.add({
      'id': package.id,
      'default_enabled': package.defaultEnabled,
      'summary': package.description,
      if (query.isNotEmpty && example != null) 'example': example,
      if (help != null) 'command': help.command,
    });
  }
  final customIds = <String>[];
  final customCommands = <Map<String, String>>[];
  for (final package in custom) {
    final help = customHelp[package.id];
    if (!include(package, help)) continue;
    customIds.add(package.id);
    // Show syntax from validated arity. Author-supplied examples and templates stay in the file.
    if (help != null) {
      customCommands.add({
        'package_id': package.id,
        'command': help.command,
        'syntax': help.syntax,
      });
    }
  }
  final standard = customCommands.isNotEmpty
      ? const []
      : standardTexMatches(query, exactOnly: commandOnly);
  return {
    'builtins': builtinRows,
    if (standard.isNotEmpty) 'standard_examples': standard,
    'custom_ids': customIds,
    if (customCommands.isNotEmpty) 'custom_commands': customCommands,
    if (query.isNotEmpty &&
        builtinRows.isEmpty &&
        customIds.isEmpty &&
        standard.isEmpty)
      'note':
          'No package matches. Standard TeX needs no package; '
          'otherwise try one topic word or a command name.',
  };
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
      return {
        'catalog': _listPackages(
          request['query'] as String,
          builtIns.values,
          custom.values,
        ),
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
