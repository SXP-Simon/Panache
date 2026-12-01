import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/font_preview_loader.dart';
import '../../widgets/font_specimen_preview.dart';

Future<String?> showFontPickerDialog(
  BuildContext context, {
  required List<String> fonts,
  required String? selectedFont,
  required String? latinFont,
  required int latinScale,
  required bool latinDigits,
  required Color inkColor,
  VoidCallback? onUploadFont,
  VoidCallback? onBrowseLocalFonts,
}) => showDialog<String>(
  context: context,
  builder: (_) => FontPickerDialog(
    fonts: fonts,
    selectedFont: selectedFont,
    latinFont: latinFont,
    latinScale: latinScale,
    latinDigits: latinDigits,
    inkColor: inkColor,
    onUploadFont: onUploadFont,
    onBrowseLocalFonts: onBrowseLocalFonts,
  ),
);

class FontPickerDialog extends StatefulWidget {
  const FontPickerDialog({
    super.key,
    required this.fonts,
    required this.selectedFont,
    required this.latinFont,
    required this.latinScale,
    required this.latinDigits,
    required this.inkColor,
    this.onUploadFont,
    this.onBrowseLocalFonts,
  });
  final List<String> fonts;
  final String? selectedFont, latinFont;
  final int latinScale;
  final bool latinDigits;
  final Color inkColor;
  final VoidCallback? onUploadFont, onBrowseLocalFonts;
  @override
  State<FontPickerDialog> createState() => _FontPickerDialogState();
}

class _FontPickerDialogState extends State<FontPickerDialog> {
  String? sample;

  void closeAndRun(VoidCallback action) {
    Navigator.pop(context);
    action();
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    return Dialog(
      insetPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 16),
      constraints: const BoxConstraints(maxWidth: 760, maxHeight: 680),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: LayoutBuilder(
          builder: (context, box) => CustomScrollView(
            slivers: [
              SliverToBoxAdapter(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        CircleAvatar(
                          backgroundColor: theme.colorScheme.secondaryContainer,
                          child: Icon(
                            Icons.font_download_outlined,
                            color: theme.colorScheme.onSecondaryContainer,
                          ),
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            l.fontPickerTitle,
                            style: theme.textTheme.titleLarge,
                          ),
                        ),
                        CloseButton(onPressed: () => Navigator.pop(context)),
                      ],
                    ),
                    const SizedBox(height: 6),
                    Text(l.fontPickerSubtitle),
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 12),
                      child: TextFormField(
                        key: const ValueKey('font-picker-sample-input'),
                        initialValue: l.fontSpecimenDefault,
                        decoration: InputDecoration(
                          labelText: l.fontSampleText,
                          prefixIcon: const Icon(Icons.edit_outlined),
                        ),
                        onChanged: (value) => setState(() => sample = value),
                      ),
                    ),
                  ],
                ),
              ),
              SliverGrid.builder(
                gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                  crossAxisCount: box.maxWidth >= 540 ? 2 : 1,
                  crossAxisSpacing: 10,
                  mainAxisSpacing: 10,
                  mainAxisExtent:
                      110 + MediaQuery.textScalerOf(context).scale(40),
                ),
                itemCount: widget.fonts.length,
                itemBuilder: (_, index) {
                  final font = widget.fonts[index];
                  return FontSpecimenCard(
                    key: ValueKey('font-picker-item-$font'),
                    font: font,
                    selected: widget.selectedFont == font,
                    sample: sample ?? l.fontSpecimenDefault,
                    latinFont: widget.latinFont,
                    latinScale: widget.latinScale,
                    latinDigits: widget.latinDigits,
                    inkColor: widget.inkColor,
                    onTap: () => Navigator.pop(context, font),
                  );
                },
              ),
              if (widget.onBrowseLocalFonts != null ||
                  widget.onUploadFont != null)
                SliverToBoxAdapter(
                  child: Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Wrap(
                      spacing: 8,
                      runSpacing: 4,
                      children: [
                        if (widget.onBrowseLocalFonts case final browse?)
                          OutlinedButton.icon(
                            icon: const Icon(Icons.folder_outlined),
                            label: Text(l.localFonts),
                            onPressed: () => closeAndRun(browse),
                          ),
                        if (widget.onUploadFont case final upload?)
                          OutlinedButton.icon(
                            icon: const Icon(Icons.file_open_outlined),
                            label: Text(l.importFontFile),
                            onPressed: () => closeAndRun(upload),
                          ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class FontSpecimenCard extends StatelessWidget {
  const FontSpecimenCard({
    super.key,
    required this.font,
    required this.selected,
    required this.sample,
    required this.latinFont,
    required this.latinScale,
    required this.latinDigits,
    required this.inkColor,
    required this.onTap,
  });
  final String font, sample;
  final bool selected, latinDigits;
  final String? latinFont;
  final int latinScale;
  final Color inkColor;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Semantics(
      button: true,
      selected: selected,
      child: Material(
        color: theme.colorScheme.surface,
        clipBehavior: Clip.antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(16),
          side: BorderSide(
            width: selected ? 2 : 1,
            color: selected
                ? theme.colorScheme.primary
                : theme.colorScheme.outlineVariant,
          ),
        ),
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.all(10),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        formatFontDisplayName(font),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.titleSmall,
                      ),
                    ),
                    if (selected)
                      Icon(
                        Icons.check_circle,
                        size: 18,
                        color: theme.colorScheme.primary,
                      ),
                  ],
                ),
                const SizedBox(height: 6),
                Expanded(
                  child: PreviewFontFamilies(
                    fontName: font,
                    latinFont: latinFont,
                    builder: (primary, latin, loading) => SpecimenSlip(
                      loading: loading,
                      text: sample,
                      primaryFamily: primary,
                      latinFamily: latin,
                      latinScale: latinScale,
                      latinDigits: latinDigits,
                      baseFontSize: 22,
                      inkColor: inkColor,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
