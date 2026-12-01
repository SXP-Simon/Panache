import 'dart:convert';

import 'package:flutter/material.dart';

import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';
import '../../../tex_packages/tex_package_validator.dart';
import '../../../tex_packages/tex_package_syntax.dart';
import '../../../utils/latex.dart';
import 'diagnostic_text.dart';
import 'package_display.dart';
import 'studio_widgets.dart';
import 'guide_dialog.dart';
import 'starter_templates.dart';

class EditorTab extends StatefulWidget {
  const EditorTab({
    super.key,
    required this.initial,
    required this.installedPackages,
    required this.unavailableIds,
    required this.onTemplate,
    required this.onDraft,
    required this.onSave,
    required this.onTry,
  });
  final TexPackage initial;
  final List<TexPackage> installedPackages;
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
        errors: ['${l.texIssueJson} · $e'],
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
        style:
            const {
              'id',
              'command',
              'template',
              'input',
              'pattern',
              'replacement',
              'example',
              'bodyTemplate',
              'aboveTemplate',
              'belowTemplate',
              'previewTemplate',
            }.contains(key)
            ? mono
            : null,
        initialValue: tags
            ? (value as List).join(', ')
            : value?.toString() ?? '',
        decoration: InputDecoration(
          labelText: label,
          helperText: hint,
          helperMaxLines: 4,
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

  Widget fields(List<(Widget, int)> items, {double breakpoint = 480}) =>
      LayoutBuilder(
        builder: (_, box) {
          if (box.maxWidth < breakpoint) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 2,
              children: [for (final item in items) item.$1],
            );
          }
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 12,
            children: [
              for (final (child, flex) in items)
                Expanded(flex: flex, child: child),
            ],
          );
        },
      );

  Widget optional(Map<String, dynamic> row) {
    final enabled = row['optionalArgDefault'] != null;
    return fields([
      (
        Tooltip(
          message: l.texOptionalHint(r'\cmd[…]{…}'),
          child: Row(
            children: [
              Switch(
                value: enabled,
                onChanged: (v) => change(() {
                  if (v) {
                    row['optionalArgDefault'] = '';
                  } else {
                    row.remove('optionalArgDefault');
                  }
                }),
              ),
              const SizedBox(width: 6),
              Flexible(child: Text(l.texOptional)),
            ],
          ),
        ),
        1,
      ),
      if (enabled) (field(row, 'optionalArgDefault', l.texDefault), 1),
    ], breakpoint: 300);
  }

  List<Widget> ruleFields(String key, Map<String, dynamic> row) {
    if (key == 'examples') {
      return [
        fields([
          (field(row, 'input', l.texInput), 2),
          (field(row, 'note', l.texNote), 1),
        ]),
      ];
    }
    if (key == 'transforms') {
      return [
        fields([
          (field(row, 'name', l.texName), 1),
          (field(row, 'pattern', l.texPattern), 2),
        ]),
        field(row, 'replacement', l.texReplacement),
      ];
    }
    final drawing = key == 'drawings';
    return [
      fields([
        (field(row, 'command', l.texCommand), drawing ? 2 : 3),
        (field(row, 'args', l.texArgs, numeric: true), 1),
        if (drawing)
          (
            choice(row, 'primitive', l.texPrimitive, [
              'arrow',
              'box',
              'stack',
            ], 'arrow'),
            2,
          ),
      ]),
      if (!drawing)
        field(row, 'template', l.texTemplate, hint: l.texMacroTemplateHint),
      fields([
        if (drawing && row['primitive'] == 'arrow')
          (
            choice(row, 'arrowKind', l.texKind, [
              ...arrowSymbols.keys,
              '#1',
            ], '->'),
            1,
          ),
        if (drawing && row['primitive'] == 'box')
          (
            choice(row, 'boxStyle', l.texStyle, [
              'solid',
              'dashed',
              'double',
            ], 'solid'),
            1,
          ),
        (optional(row), 2),
      ]),
      if (drawing) ...[
        fields([
          (field(row, 'bodyTemplate', l.texBody), 1),
          (field(row, 'aboveTemplate', l.texAbove), 1),
        ]),
        fields([
          (field(row, 'belowTemplate', l.texBelow), 1),
          (
            field(
              row,
              'previewTemplate',
              l.texPreviewTemplate,
              hint: l.texPreviewTemplateHint,
            ),
            1,
          ),
        ]),
      ],
      field(row, 'example', l.texExample),
    ];
  }

  Widget rules(
    String key,
    String title,
    Map<String, dynamic> Function() create, {
    String? help,
  }) {
    final rows = (data[key] as List).cast<Map<String, dynamic>>();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [
        Row(
          children: [
            Expanded(
              child: Wrap(
                spacing: 6,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Text(title, style: Theme.of(context).textTheme.titleMedium),
                  StudioBadge('${rows.length}'),
                ],
              ),
            ),
            Flexible(
              child: OutlinedButton.icon(
                onPressed: () => change(() => rows.add(create())),
                icon: const Icon(Icons.add, size: 16),
                label: Text('${l.texAdd} · $title'),
              ),
            ),
          ],
        ),
        if (help != null)
          Text(
            help,
            style: Theme.of(context).textTheme.bodySmall?.copyWith(
              color: Theme.of(context).colorScheme.onSurfaceVariant,
            ),
          ),
        for (final (i, row) in rows.indexed)
          Card(
            key: ObjectKey(row),
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 6,
                children: [
                  Row(
                    children: [
                      StudioBadge('#${i + 1}'),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          (row['command'] ?? row['name'] ?? row['input'] ?? '')
                              .toString(),
                          style: mono,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      TextButton.icon(
                        style: TextButton.styleFrom(
                          foregroundColor: Theme.of(context).colorScheme.error,
                          visualDensity: VisualDensity.compact,
                        ),
                        onPressed: () => change(() => rows.remove(row)),
                        icon: const Icon(Icons.delete_outline, size: 16),
                        label: Text(l.texDelete),
                      ),
                    ],
                  ),
                  ...ruleFields(key, row),
                ],
              ),
            ),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final result = validate(), scheme = Theme.of(context).colorScheme;
    final valid = result.errors.isEmpty, p = result.package;
    final status = valid
        ? l.texValid
        : l.texPackageIssues(result.errors.length);
    final statusColor = valid
        ? ColorScheme.fromSeed(
            seedColor: Colors.green,
            brightness: scheme.brightness,
          ).primary
        : scheme.error;
    final icon = Icon(
      valid ? Icons.check_circle : Icons.error_outline,
      color: statusColor,
      size: 18,
    );
    final statusBadge = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        icon,
        const SizedBox(width: 6),
        Flexible(child: Text(status)),
      ],
    );
    final mode = SegmentedButton<bool>(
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
    );
    final templates = Wrap(
      spacing: 8,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(l.texTemplates, style: Theme.of(context).textTheme.labelMedium),
        ActionChip(
          avatar: const Icon(Icons.auto_awesome_outlined, size: 16),
          label: Text(l.texStudioPrompt),
          onPressed: () => copyStudioText(
            context,
            studioAiPrompt(context, widget.installedPackages),
            feedback: l.texPromptCopied,
          ),
        ),
        for (final template in starterTemplates(l))
          ActionChip(
            label: Text(template.name),
            onPressed: () => widget.onTemplate(template),
          ),
      ],
    );
    final bar = Padding(
      padding: const EdgeInsets.fromLTRB(20, 12, 20, 12),
      child: OverflowBar(
        alignment: MainAxisAlignment.spaceBetween,
        spacing: 12,
        overflowSpacing: 8,
        children: [
          if (MediaQuery.sizeOf(context).width < 640)
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: templates,
            )
          else
            templates,
          mode,
        ],
      ),
    );
    final actions = Wrap(
      spacing: 10,
      runSpacing: 6,
      children: [
        OutlinedButton.icon(
          icon: const Icon(Icons.science_outlined),
          label: Text(l.texDraftTry),
          onPressed: valid ? () => widget.onTry(p!) : null,
        ),
        FilledButton.icon(
          icon: const Icon(Icons.save),
          label: Text(l.texSave),
          onPressed: valid ? () => widget.onSave(p!) : null,
        ),
      ],
    );
    final body = <Widget>[
      if (jsonMode) ...[
        Wrap(
          spacing: 8,
          runSpacing: 6,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            OutlinedButton.icon(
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
            OutlinedButton.icon(
              onPressed: () => copyStudioText(context, source.text),
              icon: const Icon(Icons.copy),
              label: Text(l.texCopy),
            ),
            StudioBadge(status),
          ],
        ),
        TextField(
          controller: source,
          minLines: 14,
          maxLines: 24,
          style: mono.copyWith(height: 1.5),
          decoration: InputDecoration(labelText: l.texJson),
          onChanged: (_) => change(() {}),
        ),
      ] else ...[
        StudioCard(l.texPackageInfo, [
          fields([
            (field(data, 'id', l.texId, hint: l.texIdHint), 3),
            (field(data, 'version', l.texVersion), 1),
          ], breakpoint: 520),
          fields([
            (field(data, 'name', l.texName), 2),
            (field(data, 'author', l.texAuthor), 1),
          ], breakpoint: 520),
          field(data, 'description', l.texDesc),
          field(data, 'tags', l.texTags, tags: true),
        ]),
        rules(
          'macros',
          l.texMacros,
          () => {'command': '', 'args': 0, 'template': ''},
          help: l.texMacroShort,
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
          help: l.texDrawingShort,
        ),
        rules(
          'transforms',
          l.texTransforms,
          () => {'name': '', 'pattern': '', 'replacement': ''},
          help: l.texTransformShort,
        ),
        rules('examples', l.texExamples, () => {'input': '', 'note': ''}),
      ],
    ];
    final errorList = Text(
      result.errors.map((s) => '• $s').join('\n'),
      style: TextStyle(color: scheme.error),
    );
    const padding = EdgeInsets.fromLTRB(20, 18, 20, 20);
    return LayoutBuilder(
      builder: (context, bounds) {
        final split = bounds.maxWidth >= 860 && !jsonMode;
        final footer = Padding(
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 6,
            children: [
              if (!split && !valid) errorList,
              OverflowBar(
                alignment: MainAxisAlignment.spaceBetween,
                overflowSpacing: 6,
                children: [statusBadge, actions],
              ),
            ],
          ),
        );
        final compact = bounds.maxHeight < 520;
        final form = ListView(
          primary: false,
          padding: padding,
          children: [
            if (compact) ...[
              bar,
              const Divider(height: 1),
              const SizedBox(height: 18),
            ],
            for (final item in body)
              Padding(padding: const EdgeInsets.only(bottom: 14), child: item),
            if (bounds.maxHeight < 320) footer,
          ],
        );
        final sample = p == null ? '' : primaryExampleInput(p);
        return Column(
          children: [
            if (!compact) ...[bar, const Divider(height: 1)],
            Expanded(
              child: split
                  ? Row(
                      children: [
                        Expanded(flex: 13, child: form),
                        const VerticalDivider(width: 1),
                        Expanded(
                          flex: 8,
                          child: ListView(
                            primary: false,
                            padding: const EdgeInsets.fromLTRB(16, 18, 20, 20),
                            children: [
                              StudioCard(l.texLivePreview, [
                                Text(
                                  l.texFormula,
                                  style: Theme.of(context).textTheme.labelSmall
                                      ?.copyWith(
                                        color: scheme.onSurfaceVariant,
                                      ),
                                ),
                                if (p != null)
                                  PackageSpecimen(p, size: 18)
                                else
                                  Text(l.texNoExamples),
                                if (p != null && sample.isNotEmpty)
                                  Text(
                                    l.texOutput,
                                    style: Theme.of(context)
                                        .textTheme
                                        .labelSmall
                                        ?.copyWith(
                                          color: scheme.onSurfaceVariant,
                                        ),
                                  ),
                                if (p != null && sample.isNotEmpty)
                                  PaperWell(
                                    SelectableText(
                                      convertLatexDetailed(
                                        sample,
                                        packages: [p],
                                      ).output,
                                      style: mono,
                                    ),
                                  ),
                              ]),
                              const SizedBox(height: 14),
                              StudioCard(
                                l.texValidation,
                                [
                                  statusBadge,
                                  if (!valid) errorList,
                                  if (valid && p != null)
                                    Text(
                                      l.texStats(
                                        p.macros.length,
                                        p.drawings.length,
                                        p.transforms.length,
                                        p.examples.length,
                                      ),
                                    ),
                                ],
                                color: Color.alphaBlend(
                                  statusColor.withValues(alpha: .09),
                                  scheme.surface,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    )
                  : form,
            ),
            if (bounds.maxHeight >= 320) ...[
              const Divider(height: 1),
              ConstrainedBox(
                constraints: BoxConstraints(maxHeight: bounds.maxHeight * .35),
                child: SingleChildScrollView(child: footer),
              ),
            ],
          ],
        );
      },
    );
  }
}
