import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';

Future<bool> confirmDocumentImport(
  BuildContext context, {
  required String title,
  required String action,
  required IconData icon,
}) async =>
    await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        icon: Icon(icon),
        title: Text(title),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(AppLocalizations.of(context)!.cancel),
          ),
          FilledButton.icon(
            onPressed: () => Navigator.pop(context, true),
            icon: Icon(icon),
            label: Text(action),
          ),
        ],
      ),
    ) ??
    false;
