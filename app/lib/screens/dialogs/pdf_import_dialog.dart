import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/pdf_pages.dart';

Future<PdfImportMode?> choosePdfImport(BuildContext context, String engine) {
  final l = AppLocalizations.of(context)!;
  final host = Uri.tryParse(engine)?.host ?? '';
  final local =
      engine.startsWith('local://') ||
      ['localhost', '127.0.0.1', '::1'].contains(host);
  return _choose(
    context,
    title: l.pdfImport,
    choices: [
      (PdfImportMode.text, Icons.subject, l.pdfText),
      (PdfImportMode.layout, Icons.space_dashboard_outlined, l.pdfLayout),
      (PdfImportMode.fill, Icons.edit_note, l.pdfFill),
    ],
    remoteNotice: local ? null : l.pdfRemote(engine),
  );
}

Future<PdfImportMode?> choosePartialPdfImport(BuildContext context) {
  final l = AppLocalizations.of(context)!;
  return _choose(
    context,
    title: l.documentPartialPdfText,
    choices: [
      (PdfImportMode.fill, Icons.edit_note, l.pdfFill),
      (PdfImportMode.text, Icons.subject, l.documentImportAvailable),
    ],
  );
}

Future<PdfImportMode?> _choose(
  BuildContext context, {
  required String title,
  required List<(PdfImportMode, IconData, String)> choices,
  String? remoteNotice,
}) {
  final l = AppLocalizations.of(context)!;
  return showDialog<PdfImportMode>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(title),
      content: SizedBox(
        width: 480,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final choice in choices)
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(choice.$2),
                  title: Text(choice.$3),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => Navigator.pop(context, choice.$1),
                ),
              if (remoteNotice != null) ...[
                const Divider(),
                Text(remoteNotice),
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
      ],
    ),
  );
}
