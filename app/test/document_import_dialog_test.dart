import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/document_import_dialog.dart';
import 'package:handwriting_app/screens/dialogs/pdf_import_dialog.dart';
import 'package:handwriting_app/services/pdf_pages.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';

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
      final capture = GlobalKey();
      final gallery = Platform.environment['PANACHE_IMPORT_GALLERY'];
      if (gallery != null) {
        await tester.runAsync(() async {
          await (FontLoader('MaterialIcons')
                ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf')))
              .load();
          await (FontLoader('packages/handwriting_assets/LXGW WenKai')..addFont(
                rootBundle.load(
                  'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
                ),
              ))
              .load();
          await (FontLoader('Playfair Display')
                ..addFont(rootBundle.load('assets/fonts/PlayfairDisplay.ttf')))
              .load();
        });
      }
      await tester.pumpWidget(
        MaterialApp(
          theme: handwritingTheme(Brightness.light),
          debugShowCheckedModeBanner: false,
          builder: (_, child) => RepaintBoundary(key: capture, child: child),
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
      if (gallery != null && accept) {
        await tester.runAsync(() async {
          final image =
              await (capture.currentContext!.findRenderObject()!
                      as RenderRepaintBoundary)
                  .toImage();
          try {
            final bytes = (await image.toByteData(
              format: ui.ImageByteFormat.png,
            ))!;
            File('$gallery/ui-partial-import.png')
                .writeAsBytesSync(bytes.buffer.asUint8List());
          } finally {
            image.dispose();
          }
        });
      }
      await tester.tap(
        find.text(accept ? 'Import available content' : 'Cancel'),
      );
      await tester.pumpAndSettle();
      expect(result, accept);
    });
  }
}
