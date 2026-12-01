import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';
import '../../../tex_packages/tex_package_validator.dart';
import '../../../tex_packages/tex_package_syntax.dart';
import 'diagnostic_text.dart';
import 'starter_templates.dart';

class EditorTab extends StatefulWidget {
  const EditorTab({
    super.key,
    required this.initial,
    required this.unavailableIds,
    required this.onTemplate,
    required this.onDraft,
    required this.onSave,
    required this.onTry,
  });
  final TexPackage initial;
  final Set<String> unavailableIds;
  final ValueChanged<TexPackage> onTemplate, onSave, onTry;
  final ValueChanged<TexPackage?> onDraft;
  @override
  State<EditorTab> createState() => _EditorTabState();
}

class _EditorTabState extends State<EditorTab> {
  late Map<String, dynamic> data = widget.initial.toJson();
  final source = TextEditingController();
  bool jsonMode = false;
  AppLocalizations get l => AppLocalizations.of(context)!;
  @override
  void dispose() {
    source.dispose();
    super.dispose();
  }

  ({TexPackage? package, List<String> errors, bool malformed}) validate() {
    try {
      final p = TexPackage.fromJson(
        jsonMode ? jsonDecode(source.text) as Map<String, dynamic> : data,
      );
      final errors = [
        ...validateTexPackage(p).map((issue) => diagnosticText(l, issue)),
        if (widget.unavailableIds.contains(p.id)) l.texReserved,
        for (final m in p.macros)
          if (m.template.trim().isEmpty) '${m.command} · ${l.texMissing}',
      ];
      return (package: p, errors: errors, malformed: false);
    } catch (e) {
      return (
        package: null,
        errors: ['${l.texIssueJson} ? $e'],
        malformed: true,
      );
    }
  }

  void change(VoidCallback mutation) {
    setState(mutation);
    final result = validate();
    widget.onDraft(result.errors.isEmpty ? result.package : null);
  }

  Widget field(
    Map<String, dynamic> target,
    String key,
    String label, {
    String? hint,
    bool tags = false,
    bool numeric = false,
  }) {
    final value = target[key];
    return Padding(
      key: ValueKey(key),
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: TextFormField(
        initialValue: tags
            ? (value as List).join(', ')
            : value?.toString() ?? '',
        decoration: InputDecoration(
          labelText: label,
          helperText: hint,
          helperMaxLines: 3,
        ),
        keyboardType: numeric ? TextInputType.number : null,
        onChanged: (v) => change(() {
          if (v.isEmpty &&
              const {
                'bodyTemplate',
                'aboveTemplate',
                'belowTemplate',
                'previewTemplate',
              }.contains(key)) {
            target.remove(key);
            return;
          }
          target[key] = tags
              ? v
                    .split(RegExp('[,，]'))
                    .map((s) => s.trim())
                    .where((s) => s.isNotEmpty)
                    .toList()
              : numeric
              ? int.tryParse(v) ?? -1
              : v;
        }),
      ),
    );
  }

  Widget choice(
    Map<String, dynamic> row,
    String key,
    String label,
    List<String> options,
    String fallback,
  ) {
    final value = row[key] as String? ?? fallback;
    return DropdownButtonFormField<String>(
      key: ValueKey('$key/$value'),
      initialValue: value,
      isExpanded: true,
      decoration: InputDecoration(labelText: label),
      items: [
        for (final v in {...options, value})
          DropdownMenuItem(value: v, child: Text(v)),
      ],
      onChanged: (v) => change(() {
        row[key] = v;
        if (key == 'primitive' && v == 'arrow') row['arrowKind'] ??= '->';
      }),
    );
  }

  Widget rules(
    String key,
    String title,
    Map<String, dynamic> Function() create,
  ) {
    final rows = data[key] as List;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Divider(),
        Text(title, style: Theme.of(context).textTheme.titleMedium),
        for (final row in rows.cast<Map<String, dynamic>>())
          Card(
            key: ObjectKey(row),
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                children: [
                  if (key == 'macros' || key == 'drawings') ...[
                    field(row, 'command', l.texCommand),
                    field(row, 'args', l.texArgs, numeric: true),
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      title: Text(l.texOptional),
                      value: row['optionalArgDefault'] != null,
                      onChanged: (v) => change(() {
                        if (v) {
                          row['optionalArgDefault'] = '';
                        } else {
                          row.remove('optionalArgDefault');
                        }
                      }),
                    ),
                    if (row['optionalArgDefault'] != null)
                      field(row, 'optionalArgDefault', l.texDefault),
                    if (key == 'macros') field(row, 'template', l.texTemplate),
                    if (key == 'drawings') ...[
                      choice(row, 'primitive', l.texPrimitive, [
                        'arrow',
                        'box',
                        'stack',
                      ], 'arrow'),
                      if (row['primitive'] == 'arrow')
                        choice(row, 'arrowKind', l.texKind, [
                          ...arrowSymbols.keys,
                          '#1',
                        ], '->'),
                      if (row['primitive'] == 'box')
                        choice(row, 'boxStyle', l.texStyle, [
                          'solid',
                          'dashed',
                          'double',
                        ], 'solid'),
                      field(row, 'bodyTemplate', l.texBody),
                      field(row, 'aboveTemplate', l.texAbove),
                      field(row, 'belowTemplate', l.texBelow),
                      field(row, 'previewTemplate', l.texPreviewTemplate),
                    ],
                    field(row, 'example', l.texExample),
                  ],
                  if (key == 'transforms') ...[
                    field(row, 'name', l.texName),
                    field(row, 'pattern', l.texPattern),
                    field(row, 'replacement', l.texReplacement),
                  ],
                  if (key == 'examples') ...[
                    field(row, 'input', l.texInput),
                    field(row, 'note', l.texNote),
                  ],
                  Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: TextButton.icon(
                      onPressed: () => change(() => rows.remove(row)),
                      icon: const Icon(Icons.remove_circle_outline),
                      label: Text(l.texDelete),
                    ),
                  ),
                ],
              ),
            ),
          ),
        TextButton.icon(
          onPressed: () => change(() => rows.add(create())),
          icon: const Icon(Icons.add),
          label: Text('${l.texAdd} · $title'),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final result = validate();
    final valid = result.errors.isEmpty;
    final fields = <Widget>[
      Wrap(
        spacing: 8,
        children: [
          for (final template in starterTemplates(l))
            ActionChip(
              avatar: const Icon(Icons.post_add),
              label: Text(template.name),
              onPressed: () => widget.onTemplate(template),
            ),
        ],
      ),
      Align(
        alignment: AlignmentDirectional.centerStart,
        child: SegmentedButton<bool>(
          showSelectedIcon: false,
          segments: [
            ButtonSegment(
              value: false,
              label: Text(l.texForm),
              icon: const Icon(Icons.edit_note),
            ),
            ButtonSegment(
              value: true,
              label: Text(l.texJson),
              icon: const Icon(Icons.code),
            ),
          ],
          selected: {jsonMode},
          onSelectionChanged: (values) {
            if (!values.single && result.malformed) return;
            change(() {
              if (values.single) {
                source.text = const JsonEncoder.withIndent('  ').convert(data);
              } else {
                data = result.package!.toJson();
              }
              jsonMode = values.single;
            });
          },
        ),
      ),
      if (jsonMode) ...[
        TextField(
          controller: source,
          minLines: 8,
          maxLines: 18,
          style: const TextStyle(fontFamily: 'monospace'),
          decoration: InputDecoration(
            labelText: l.texJson,
            errorText: result.malformed ? result.errors.first : null,
            errorMaxLines: 4,
          ),
          onChanged: (_) => change(() {}),
        ),
        Wrap(
          children: [
            TextButton.icon(
              onPressed: result.malformed
                  ? null
                  : () => change(
                      () =>
                          source.text = const JsonEncoder.withIndent('  ')
                              .convert(jsonDecode(source.text)),
                    ),
              icon: const Icon(Icons.format_align_left),
              label: Text(l.texFormat),
            ),
            TextButton.icon(
              onPressed: () =>
                  Clipboard.setData(ClipboardData(text: source.text)),
              icon: const Icon(Icons.copy),
              label: Text(l.texCopy),
            ),
          ],
        ),
      ] else ...[
        field(data, 'id', l.texId, hint: l.texIdHint),
        field(data, 'name', l.texName),
        field(data, 'version', l.texVersion),
        field(data, 'author', l.texAuthor),
        field(data, 'description', l.texDesc),
        field(data, 'tags', l.texTags, tags: true),
        rules(
          'macros',
          l.texMacros,
          () => {'command': '', 'args': 0, 'template': ''},
        ),
        rules(
          'drawings',
          l.texDrawings,
          () => {
            'command': '',
            'args': 0,
            'primitive': 'arrow',
            'arrowKind': '->',
          },
        ),
        rules(
          'transforms',
          l.texTransforms,
          () => {'name': '', 'pattern': '', 'replacement': ''},
        ),
        rules('examples', l.texExamples, () => {'input': '', 'note': ''}),
      ],
    ];
    final footer = Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          const Divider(),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(
                valid ? Icons.check_circle : Icons.error_outline,
                color: valid
                    ? ColorScheme.fromSeed(
                        seedColor: Colors.green,
                        brightness: Theme.of(context).brightness,
                      ).primary
                    : Theme.of(context).colorScheme.error,
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Text(valid ? l.texValid : result.errors.join('\n')),
              ),
            ],
          ),
          Wrap(
            spacing: 8,
            children: [
              FilledButton.icon(
                onPressed: valid ? () => widget.onSave(result.package!) : null,
                icon: const Icon(Icons.save),
                label: Text(l.texSave),
              ),
              TextButton.icon(
                onPressed: valid ? () => widget.onTry(result.package!) : null,
                icon: const Icon(Icons.science_outlined),
                label: Text(l.texDraftTry),
              ),
            ],
          ),
        ],
      ),
    );
    return LayoutBuilder(
      builder: (context, bounds) {
        if (bounds.maxHeight < 320) {
          return ListView(
            padding: const EdgeInsets.all(12),
            children: [...fields, footer],
          );
        }
        return Column(
          children: [
            Expanded(
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: fields,
              ),
            ),
            ConstrainedBox(
              constraints: BoxConstraints(maxHeight: bounds.maxHeight * 0.35),
              child: SingleChildScrollView(child: footer),
            ),
          ],
        );
      },
    );
  }
}
