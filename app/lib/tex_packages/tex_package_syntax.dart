import '../utils/verb_literal.dart';

final texToken = RegExp(r'\\(?:[A-Za-z]+|[\s\S])');
final parameter = RegExp(r'#([1-9])');
final _spaces = RegExp(r'\s*');
final protectedTexCommands = {
  for (final command in latexTextBoxCommands) '\\$command',
  r'\verb',
  r'\begin',
  r'\end',
  r'\ce',
};

typedef TexArgument = ({String body, int end});

TexArgument? readTexArgument(String source, int offset, {bool optional = false}) {
  final start = _spaces.matchAsPrefix(source, offset)!.end;
  if (start == source.length || source[start] != (optional ? '[' : '{')) {
    return null;
  }
  var braces = 0, brackets = 1;
  for (var i = start + 1; i < source.length; i++) {
    switch (source[i]) {
      case r'\':
        i++;
      case '{':
        braces++;
      case '}':
        if (braces == 0) {
          return optional ? null : (body: source.substring(start + 1, i), end: i + 1);
        }
        braces--;
      case '[':
        if (optional && braces == 0) brackets++;
      case ']':
        if (optional && braces == 0 && --brackets == 0) {
          return (body: source.substring(start + 1, i), end: i + 1);
        }
    }
  }
  return null;
}

Iterable<RegExpMatch> expandableCommands(String source, {bool enterChemistry = false}) sync* {
  var skip = 0;
  for (final token in texToken.allMatches(source)) {
    if (token.start < skip) continue;
    if (protectedTexCommands.contains(token[0]) && !(enterChemistry && token[0] == r'\ce')) {
      skip = token[0] == r'\verb'
          ? skipProtectedVerbEnd(source, token.start) ??
                readTexArgument(source, token.end)?.end ??
                token.end
          : readTexArgument(source, token.end)?.end ?? token.end;
    } else {
      yield token;
    }
  }
}

const arrowSymbols = {
  '->': r'\rightarrow', '<-': r'\leftarrow', '<->': r'\leftrightarrow',
  '<=>': r'\rightleftharpoons', 'rev<=>': r'\leftrightharpoons',
  '=>': r'\Rightarrow', '<=': r'\Leftarrow', '<==>': r'\Leftrightarrow',
  '|->': r'\mapsto', 'hook->': r'\hookrightarrow', '<-hook': r'\hookleftarrow',
  '==': '=',
};
