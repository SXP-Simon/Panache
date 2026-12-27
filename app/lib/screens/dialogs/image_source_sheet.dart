import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/image_picker.dart';

Future<ImageSource?> chooseImageSource(
  BuildContext context, {
  required String title,
}) async {
  if (!usesMobileImagePicker) return ImageSource.files;
  final l = AppLocalizations.of(context)!;
  return showModalBottomSheet<ImageSource>(
    context: context,
    showDragHandle: true,
    useSafeArea: true,
    isScrollControlled: true,
    builder: (context) {
      final theme = Theme.of(context);
      final colors = theme.colorScheme;
      return SafeArea(
        top: false,
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                title,
                textAlign: TextAlign.center,
                style: theme.textTheme.titleMedium,
              ),
              const SizedBox(height: 12),
              ListTile(
                tileColor: colors.primaryContainer,
                textColor: colors.onPrimaryContainer,
                iconColor: colors.onPrimaryContainer,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(18),
                ),
                leading: const Icon(Icons.photo_library_outlined),
                title: Text(l.chooseFromGallery),
                subtitle: Text(l.galleryHint),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => Navigator.pop(context, ImageSource.gallery),
              ),
              ListTile(
                leading: const Icon(Icons.folder_open_outlined),
                title: Text(l.chooseFromFiles),
                subtitle: Text(l.imageFilesHint),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => Navigator.pop(context, ImageSource.files),
              ),
              const Divider(),
              TextButton(
                onPressed: () => Navigator.pop(context),
                child: Text(l.cancel),
              ),
            ],
          ),
        ),
      );
    },
  );
}
