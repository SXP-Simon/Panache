import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/engine_gateway.dart';
import 'package:handwriting_app/services/handwriting_measurement.dart';
import 'package:handwriting_app/services/mobile_api.dart';
import 'package:handwriting_app/services/profile_preview.dart';
import 'package:handwriting_app/utils/image_data.dart';

void main() {
  final sheet = Platform.environment['PANACHE_SHEET'];
  final base = Platform.environment['PANACHE_MEASURE_HTTP'];
  final library = Platform.environment['PANACHE_MEASURE_LIBRARY'];
  for (final mobile in [false, true]) {
    test(
      'measure a sheet and preview candidates over ${mobile ? 'FFI' : 'HTTP'}',
      () async {
        HttpOverrides.global = null;
        final root = await Directory.systemTemp.createTemp('measure-');
        final api = mobile
            ? await MobileHandwritingApi.open(
                dataDirectory: root.path,
                fontDirectory: Directory('../assets/font_assets').absolute.path,
                libraryPath: library,
              )
            : HandwritingApi(base!);
        try {
          final gateway = ApiEngineGateway(api);
          gateway.configure(await gateway.loadInfo());
          expect(api.supportsMeasurement, isTrue);
          final fonts = await gateway.loadFonts();
          final bytes = await normalizedImagePng(
            await File(sheet!).readAsBytes(),
          );
          final result = await MeasurementRequest(api)
              .run(bytes, SampleSource.sheet, 48);
          final report = HandwritingMeasurement.parse(
            result,
            SampleSource.sheet,
            fonts,
            '试写',
          );
          expect(report.candidates, isNotEmpty);
          for (final profile in report.candidates.take(2)) {
            final page = await renderProfilePreview(
              gateway,
              profile,
              Settings(),
              '明月照山河，天地入画。',
              () => true,
            );
            expect(page!.take(4), [137, 80, 78, 71]);
          }
          if (mobile) {
            expect(
              await Directory('${root.path}/uploads').list().isEmpty,
              isTrue,
            );
          }
        } finally {
          api.close();
          await root.delete(recursive: true);
        }
      },
      skip: sheet == null || (mobile ? library == null : base == null),
    );
  }
}
