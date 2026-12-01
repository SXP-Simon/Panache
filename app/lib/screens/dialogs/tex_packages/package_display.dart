import 'package:flutter/widgets.dart';
import '../../../tex_packages/tex_package.dart';

String displayPackageName(TexPackage package, Locale locale) {
  final parts = package.name.split(' / ');
  return parts.length == 2 && parts.every((part) => part.trim().isNotEmpty)
      ? parts[locale.languageCode == 'zh' ? 0 : 1].trim()
      : package.name;
}

String primaryExampleInput(TexPackage p) =>
    [
      ...p.examples.map((e) => e.input),
      ...p.macros.map((m) => m.example),
      ...p.drawings.map((d) => d.example),
    ].map((s) => s.trim()).where((s) => s.isNotEmpty).firstOrNull ??
    '';
