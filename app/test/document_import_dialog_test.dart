import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/document_import_dialog.dart';
import 'package:handwriting_app/screens/dialogs/pdf_import_dialog.dart';
import 'package:handwriting_app/services/pdf_pages.dart';

void main() {
  testWidgets('PDF choices fit a narrow screen without helper text', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(320, 640);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    PdfImportMode? selected;
    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Builder(
          builder: (context) => Scaffold(
            body: TextButton(
              onPressed: () async =>
                  selected = await choosePdfImport(context, 'local://engine'),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.byType(ListTile), findsNWidgets(3));
    for (final tile in tester.widgetList<ListTile>(find.byType(ListTile))) {
      expect(tile.subtitle, isNull);
    }
    expect(tester.takeException(), isNull);
    await tester.tap(find.text('在原页上填字'));
    await tester.pumpAndSettle();
    expect(selected, PdfImportMode.fill);
  });

  for (final accept in [false, true]) {
    testWidgets('partial import confirmation returns $accept', (tester) async {
      bool? result;
      await tester.pumpWidget(
        MaterialApp(
          locale: const Locale('en'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: Builder(
            builder: (context) => Scaffold(
              body: TextButton(
                onPressed: () async {
                  final l = AppLocalizations.of(context)!;
                  result = await confirmDocumentImport(
                    context,
                    title: l.documentMissingImages,
                    action: l.documentImportAvailable,
                    icon: Icons.image_not_supported_outlined,
                  );
                },
                child: const Text('open'),
              ),
            ),
          ),
        ),
      );
      await tester.tap(find.text('open'));
      await tester.pumpAndSettle();
      expect(
        find.text('Some illustrations could not be imported'),
        findsOneWidget,
      );
      await tester.tap(
        find.text(accept ? 'Import available content' : 'Cancel'),
      );
      await tester.pumpAndSettle();
      expect(result, accept);
    });
  }
}
