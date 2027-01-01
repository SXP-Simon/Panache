import 'dart:convert';
import 'dart:typed_data';

import 'package:handwriting_app/models/writerstudio_project.dart';

const WriterStudioRequest testPlot = (
  widthMm: 210.0,
  penMm: 0.35,
  mode: 'hybrid',
  compensation: 'off',
  page: 1,
);

Map<String, dynamic> plotSheet(double width) => {
  'page': <String, dynamic>{'width': width, 'height': 297, 'margin': 0},
  'objects': [
    {
      'source': {'kind': 'static', 'data': {}},
      'visible': true,
      'locked': false,
      'transform': [1, 0, 0, 1, 0, 0],
      'strokes': [
        {
          'closed': false,
          'pts': [
            [10, 277],
            [13, 273],
          ],
        },
        {
          'closed': false,
          'pts': [
            [13, 270],
            [20, 270],
          ],
        },
      ],
    },
  ],
};

Uint8List projectBytes(
  WriterStudioRequest request, {
  void Function(dynamic)? change,
}) {
  final count = request.page == null ? 2 : 1;
  final data = {
    'format': 'writerstudio-project',
    'version': 1,
    'doc': count == 1
        ? plotSheet(request.widthMm)
        : {
            'pages': [plotSheet(request.widthMm), plotSheet(request.widthMm)],
            'current_page_index': 0,
          },
    'metadata': {
      'panache': {
        'compensation': request.compensation,
        'mode': request.mode,
        'pen_mm': request.penMm,
        'pages': [
          for (var i = 0; i < count; i++)
            <String, dynamic>{
              'page': request.page ?? i + 1,
              'strokes': 2,
              'native_strokes': 1,
              'extra_strokes': 0,
              'pen_down_mm': 12,
            },
        ],
      },
    },
  };
  change?.call(data);
  return utf8.encode(jsonEncode(data));
}
