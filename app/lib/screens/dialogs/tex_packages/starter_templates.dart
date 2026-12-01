import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';

List<TexPackage> starterTemplates(AppLocalizations l) => [
  TexPackage(
    id: 'custom.course',
    name: l.texCourse,
    macros: const [
      TexMacroRule(
        command: r'\course',
        args: 1,
        template: r'\mathrm{#1}',
        example: r'\course{CS}',
      ),
    ],
    examples: const [TexPackageExample(input: r'\course{CS}')],
  ),
  TexPackage(
    id: 'custom.reaction',
    name: l.texArrow,
    drawings: const [
      TexDrawingRule(
        command: r'\reaction',
        args: 2,
        optionalArgDefault: '',
        primitive: TexDrawingPrimitive.arrow,
        arrowKind: '->',
        aboveTemplate: '#2',
        belowTemplate: '#1',
        previewTemplate: r'\xrightarrow[#1]{#2}',
      ),
    ],
    examples: const [TexPackageExample(input: r'$A \reaction[Pt]{T} B$')],
  ),
  TexPackage(
    id: 'custom.annotations',
    name: l.texBox,
    drawings: const [
      TexDrawingRule(
        command: r'\inkbox',
        args: 1,
        primitive: TexDrawingPrimitive.box,
        bodyTemplate: '#1',
      ),
      TexDrawingRule(
        command: r'\inkstack',
        args: 3,
        primitive: TexDrawingPrimitive.stack,
        bodyTemplate: '#1',
        aboveTemplate: '#2',
        belowTemplate: '#3',
      ),
    ],
    examples: const [
      TexPackageExample(input: r'\inkbox{x}'),
      TexPackageExample(input: r'\inkstack{A}{n}{i}'),
    ],
  ),
];

TexPackage customCopy(TexPackage source, Iterable<String> ids) {
  var slug = source.id
      .split('.')
      .last
      .toLowerCase()
      .replaceAll(RegExp('[^a-z0-9_-]'), '-');
  if (slug.isEmpty) slug = 'package';
  final base = 'custom.${slug.substring(0, slug.length.clamp(0, 46))}';
  var id = base;
  for (var i = 2; ids.contains(id); i++) {
    id = '$base-$i';
  }
  return source.copyWith(id: id, builtIn: false, defaultEnabled: false);
}
