import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/models/png_blur.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:http/http.dart' as http;

class _Api extends HandwritingApi {
  _Api() : super('http://example.invalid');

  bool advertised = true, offline = false;
  List<String> fontList = ['sample.ttf'];
  Uint8List output = utf8.encode('{"format":"writerstudio-project"}');
  final submissions = <Map<String, String>>[];
  final cancelled = <String>[];
  Map<String, Upload>? uploaded;
  Completer<String>? submission;
  Completer<void>? downloading;
  Completer<void>? deliver;

  @override
  Future<dynamic> getJson(String path) async {
    if (path == '/api/fonts_info') return fontList;
    if (offline) throw ApiException('offline');
    return {
      'version': 'test',
      'capabilities': {
        if (advertised) 'writerstudio': true,
        'fine_edit': true,
        'preview_page': true,
        'export_blur': true,
        'task_cancellation': true,
      },
    };
  }

  @override
  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async {
    submissions.add(fields);
    uploaded = files;
    return submission == null ? 'job' : await submission!.future;
  }

  @override
  Future<Map<String, dynamic>> status(String id) async => {
    'task_status': 'completed',
    'pages_completed': 1,
  };

  @override
  Future<http.Response> result(String id) async {
    downloading?.complete();
    await deliver?.future;
    return http.Response.bytes(output, 200);
  }

  @override
  Future<void> cancelTask(String id) async => cancelled.add(id);
}

Future<Uint8List?> _plot(Workspace w, {int? page}) => w.generateWriterStudio(
  widthMm: 148,
  penMm: 0.35,
  mode: 'hybrid',
  compensation: 'light',
  page: page,
);

void main() {
  late _Api api;
  late Workspace w;
  setUp(() async {
    api = _Api();
    w = Workspace(api: api)
      ..text = '甲\n---\n乙'
      ..initialized = true;
    await w.connect();
    addTearDown(w.dispose);
  });

  test('a reconnect must explicitly advertise WriterStudio again', () async {
    expect(w.supportsWriterStudio, isTrue);
    api.offline = true;
    await w.connect();
    expect(w.supportsWriterStudio, isFalse);
    api
      ..offline = false
      ..advertised = false;
    await w.connect();
    expect(await _plot(w), isNull);
    expect(api.submissions, isEmpty);
  });

  test('submits a complete snapshot without modifying previews or previous exports', () async {
    final fine = FinePage('a' * 64, Uint8List(0), const []);
    final paper = Uint8List.fromList([2, 3]);
    w.fineEnabled = true;
    w.generation
      ..pages = [paper]
      ..inkPages = [InkPage(paper, null, fine: fine)]
      ..previewTaskId = 'prior'
      ..previewRevision = w.editRevision;
    final edit = FineEdits.fromJson({
      'key': fine.key,
      'glyphs': [
        {'id': 1, 'dx': 20, 'dy': 8, 'scale': 110, 'angle': 7, 'opacity': 100},
      ],
    });
    w.applyFineEdits(fine, edit.glyphs.values.toList());
    final zip = Uint8List.fromList([80, 75]);
    w
      ..exportBytes = zip
      ..exportExtension = 'zip';
    final data = Uint8List.fromList([1, 5]);
    w.background = Upload('paper.png', data);
    w.backgroundRuled = true;
    w.fontFile = Upload('font.ttf', data);
    w.settings
      ..handDrawnTables = true
      ..latinFont = 'kalam'
      ..latinDigits = true
      ..hanThickness = -0.6
      ..latinThickness = 2
      ..digitThickness = -1;
    w.settings.pngBlur
      ..mode = PngBlurMode.gradient
      ..to = BlurAnchor(.5, 0, .1);
    expect(w.settings.pngBlur.valid, isFalse);
    final before = w.writerStudioRevision;
    final future = _plot(w, page: 2);
    data[0] = 4;
    expect(await future, orderedEquals(api.output));
    final request = api.submissions.single;
    expect(jsonDecode(request['writerstudio']!), {
      'width_mm': 148,
      'pen_mm': 0.35,
      'mode': 'hybrid',
      'compensation': 'light',
      'page': 2,
    });
    expect(request['text'], w.text);
    expect(request['seed'], '0');
    expect(request['preview'], 'false');
    expect(request['pdf_save'], 'false');
    expect(request['fine_edit'], 'true');
    expect(jsonDecode(request['fine_edits']!), edit.toJson());
    expect(request['background_ruled'], 'true');
    expect(request.containsKey('width'), isFalse);
    expect(request.containsKey('height'), isFalse);
    expect(request['hand_drawn_tables'], 'true');
    expect(request['latin_font_option'], 'kalam');
    expect(request['digit_font'], 'latin');
    expect(double.parse(request['han_thickness']!), -0.6);
    expect(double.parse(request['digit_thickness']!), -1);
    expect(double.parse(request['latin_thickness']!), 2);
    expect(request.containsKey('export_blur_gradient'), isFalse);
    for (final key in ['font_file', 'background_image']) {
      expect(api.uploaded![key]!.bytes, [1, 5]);
    }
    expect(w.writerStudioRevision, before);
    expect(w.pages.single, same(paper));
    expect(w.inkPages.single!.fine, same(fine));
    expect(w.previewTaskId, 'prior');
    expect(w.exportBytes, same(zip));
    expect(w.exportExtension, 'zip');
    expect(w.busy, isFalse);
    expect(await _plot(w), isNotNull);
    expect(
      (jsonDecode(api.submissions.last['writerstudio']!) as Map).containsKey(
        'page',
      ),
      isFalse,
    );
  });

  test('ZIP, PDF and empty replies cannot become plotter downloads', () async {
    final pdf = utf8.encode('%PDF-');
    w
      ..exportBytes = pdf
      ..exportExtension = 'pdf';
    for (final data in [utf8.encode('PK'), pdf, Uint8List(0)]) {
      api.output = data;
      expect(await _plot(w), isNull);
      expect(w.generation.errorCode, 'writerstudio_format');
      expect(w.exportBytes, same(pdf));
      expect(w.exportExtension, 'pdf');
      expect(w.busy, isFalse);
    }
  });

  test(
    'an ink-only change invalidates a project even if layout is fresh',
    () async {
      final initial = w.editRevision;
      final submitted = w.writerStudioRevision;
      api.downloading = Completer<void>();
      api.deliver = Completer<void>();
      final pending = _plot(w);
      await api.downloading!.future;
      w.edit(inkOnly: true);
      expect(w.editRevision, initial);
      expect(w.writerStudioRevision, isNot(submitted));
      api.deliver!.complete();
      expect(await pending, isNull);
      expect(w.exportBytes, isNull);
    },
  );

  test(
    'a cancelled submission uses the same queue slot and discards the result',
    () async {
      api.submission = Completer<String>();
      final pending = _plot(w);
      expect(w.busy, isTrue);
      expect(await _plot(w), isNull);
      final stopped = w.cancel();
      expect(w.stopping, isTrue);
      api.submission!.complete('queued');
      await stopped;
      expect(await pending, isNull);
      expect(api.cancelled, ['queued']);
      expect(w.phase, 'cancelled');
      expect(w.busy, isFalse);
    },
  );

  test(
    'connect skips leading single-line SVG plotter fonts unless no outline font exists',
    () async {
      api.fontList = ['AVHershey.svg', 'EMSReadability.svg', 'sample.ttf'];
      w.settings.font = null;
      await w.connect();
      expect(w.settings.font, 'sample.ttf');

      api.fontList = ['AVHershey.svg', 'EMSReadability.svg'];
      w.settings.font = null;
      await w.connect();
      expect(w.settings.font, 'AVHershey.svg');

      api.fontList = ['AVHershey.svg', 'sample.ttf'];
      w.settings.font = null;
      w.legacyFontIndex = 1;
      await w.connect();
      expect(w.settings.font, 'sample.ttf');
    },
  );

  test(
    'generation.plotting is true only while a WriterStudio export runs',
    () async {
      api.submission = Completer<String>();
      expect(w.generation.plotting, isFalse);
      final pendingPlot = _plot(w);
      expect(w.busy, isTrue);
      expect(w.generation.plotting, isTrue);
      api.submission!.complete('plot-job');
      expect(await pendingPlot, orderedEquals(api.output));
      expect(w.busy, isFalse);
      expect(w.generation.plotting, isFalse);

      api.submission = Completer<String>();
      final pendingPdf = w.generate(preview: false, pdf: true);
      expect(w.busy, isTrue);
      expect(w.generation.plotting, isFalse);
      api.submission!.complete('pdf-job');
      expect(await pendingPdf, isTrue);
      expect(w.busy, isFalse);
      expect(w.generation.plotting, isFalse);
    },
  );
}
