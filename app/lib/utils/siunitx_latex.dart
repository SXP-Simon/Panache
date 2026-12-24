// The supported siunitx grammar accepts decimal numbers, explicit +- / \pm
// uncertainties, macro units (including common shorthand aliases), and bounded
// slash-separated ASCII literal units.
final _plainSiNumber = RegExp(
  r'^([+-]?(?:\d+(?:\.\d*)?|\.\d+))(?:[eE]([+-]?\d{1,3}))?$',
);
final _uncertaintySiNumber = RegExp(
  r'^([+-]?(?:\d+(?:\.\d*)?|\.\d+))\s*(?:\+-|\\pm(?![A-Za-z]))\s*'
  r'(\d+(?:\.\d*)?|\.\d+)(?:[eE]([+-]?\d{1,3}))?$',
);
final _groupedUncertaintySiNumber = RegExp(
  r'^\(\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+))\s*(?:\+-|\\pm(?![A-Za-z]))\s*'
  r'(\d+(?:\.\d*)?|\.\d+)\s*\)[eE]([+-]?\d{1,3})$',
);

String? normalizeSiNumber(String value) {
  final trimmed = value.trim();
  final plain = _plainSiNumber.firstMatch(trimmed);
  if (plain != null) {
    return plain[2] == null
        ? plain[1]
        : '${plain[1]}\\times10^{${int.parse(plain[2]!)}}';
  }
  final uncert =
      _uncertaintySiNumber.firstMatch(trimmed) ??
      _groupedUncertaintySiNumber.firstMatch(trimmed);
  if (uncert != null) {
    final core = '${uncert[1]}\\pm${uncert[2]}';
    final exp = uncert[3];
    return exp == null ? core : '($core)\\times10^{${int.parse(exp)}}';
  }
  return null;
}

const _prefixes = {
  'femto': 'f',
  'pico': 'p',
  'nano': 'n',
  'micro': 'μ',
  'milli': 'm',
  'centi': 'c',
  'deci': 'd',
  'hecto': 'h',
  'kilo': 'k',
  'mega': 'M',
  'giga': 'G',
  'tera': 'T',
};

const _units = {
  'metre': 'm',
  'meter': 'm',
  'second': 's',
  'ampere': 'A',
  'kelvin': 'K',
  'mole': 'mol',
  'candela': 'cd',
  'gram': 'g',
  'hertz': 'Hz',
  'newton': 'N',
  'pascal': 'Pa',
  'joule': 'J',
  'watt': 'W',
  'coulomb': 'C',
  'volt': 'V',
  'farad': 'F',
  'ohm': 'Ω',
  'siemens': 'S',
  'weber': 'Wb',
  'tesla': 'T',
  'henry': 'H',
  'radian': 'rad',
  'steradian': 'sr',
  'liter': 'L',
  'litre': 'L',
  'electronvolt': 'eV',
  'bit': 'bit',
  'byte': 'B',
  // Common single-unit shorthand macros combinable with prefixes.
  'm': 'm',
  's': 's',
  'A': 'A',
  'K': 'K',
  'mol': 'mol',
  'cd': 'cd',
  'g': 'g',
  'Hz': 'Hz',
  'N': 'N',
  'Pa': 'Pa',
  'J': 'J',
  'W': 'W',
  'C': 'C',
  'V': 'V',
  'F': 'F',
  'S': 'S',
  'Wb': 'Wb',
  'T': 'T',
  'H': 'H',
  'L': 'L',
  'l': 'L',
  'eV': 'eV',
  'B': 'B',
  'rad': 'rad',
  'sr': 'sr',
  'bar': 'bar',
  'Da': 'Da',
  'bel': 'B',
  'neper': 'Np',
  'lux': 'lx',
  'lumen': 'lm',
  'becquerel': 'Bq',
  'gray': 'Gy',
  'sievert': 'Sv',
  'katal': 'kat',
};

// Pre-prefixed or non-prefixable units cannot follow a prefix macro (e.g. \kilo\kohm, \kilo\kilogram).
const _standaloneShorthandUnits = {
  'kilogram': 'kg',
  'degree': '°',
  'degreeCelsius': '°C',
  'decibel': 'dB',
  'percent': r'\%',
  'dB': 'dB',
  'celsius': '°C',
  'angstrom': 'Å',
  'min': 'min',
  'hour': 'h',
  'day': 'd',
  'atm': 'atm',
  'fm': 'fm',
  'pm': 'pm',
  'nm': 'nm',
  'um': 'μm',
  'mm': 'mm',
  'cm': 'cm',
  'dm': 'dm',
  'km': 'km',
  'fs': 'fs',
  'ps': 'ps',
  'ns': 'ns',
  'us': 'μs',
  'ms': 'ms',
  'ng': 'ng',
  'ug': 'μg',
  'mg': 'mg',
  'kg': 'kg',
  'mHz': 'mHz',
  'kHz': 'kHz',
  'MHz': 'MHz',
  'GHz': 'GHz',
  'THz': 'THz',
  'mN': 'mN',
  'kN': 'kN',
  'MN': 'MN',
  'hPa': 'hPa',
  'kPa': 'kPa',
  'MPa': 'MPa',
  'GPa': 'GPa',
  'mbar': 'mbar',
  'mJ': 'mJ',
  'kJ': 'kJ',
  'MJ': 'MJ',
  'meV': 'meV',
  'keV': 'keV',
  'MeV': 'MeV',
  'GeV': 'GeV',
  'TeV': 'TeV',
  'nW': 'nW',
  'uW': 'μW',
  'mW': 'mW',
  'kW': 'kW',
  'MW': 'MW',
  'GW': 'GW',
  'pA': 'pA',
  'nA': 'nA',
  'uA': 'μA',
  'mA': 'mA',
  'kA': 'kA',
  'nV': 'nV',
  'uV': 'μV',
  'mV': 'mV',
  'kV': 'kV',
  'MV': 'MV',
  'fF': 'fF',
  'pF': 'pF',
  'nF': 'nF',
  'uF': 'μF',
  'mF': 'mF',
  'mohm': 'mΩ',
  'kohm': 'kΩ',
  'Mohm': 'MΩ',
  'Gohm': 'GΩ',
  'uS': 'μS',
  'mS': 'mS',
  'pC': 'pC',
  'nC': 'nC',
  'uC': 'μC',
  'mC': 'mC',
  'nT': 'nT',
  'uT': 'μT',
  'mT': 'mT',
  'nH': 'nH',
  'uH': 'μH',
  'mH': 'mH',
  'mK': 'mK',
  'nmol': 'nmol',
  'umol': 'μmol',
  'mmol': 'mmol',
  'kmol': 'kmol',
  'uL': 'μL',
  'mL': 'mL',
  'cL': 'cL',
  'dL': 'dL',
  'hL': 'hL',
  'ul': 'μL',
  'ml': 'mL',
  'cl': 'cL',
  'dl': 'dL',
  'hl': 'hL',
  'mrad': 'mrad',
  'kB': 'kB',
  'MB': 'MB',
  'GB': 'GB',
  'TB': 'TB',
};

const _literalUnits = {
  'm': 'm',
  'fm': 'fm',
  'pm': 'pm',
  'nm': 'nm',
  'um': 'μm',
  'mm': 'mm',
  'cm': 'cm',
  'dm': 'dm',
  'km': 'km',
  's': 's',
  'fs': 'fs',
  'ps': 'ps',
  'ns': 'ns',
  'us': 'μs',
  'ms': 'ms',
  'min': 'min',
  'h': 'h',
  'd': 'd',
  'a': 'a',
  'Hz': 'Hz',
  'mHz': 'mHz',
  'kHz': 'kHz',
  'MHz': 'MHz',
  'GHz': 'GHz',
  'THz': 'THz',
  'g': 'g',
  'ng': 'ng',
  'ug': 'μg',
  'mg': 'mg',
  'kg': 'kg',
  'N': 'N',
  'mN': 'mN',
  'kN': 'kN',
  'MN': 'MN',
  'Pa': 'Pa',
  'hPa': 'hPa',
  'kPa': 'kPa',
  'MPa': 'MPa',
  'GPa': 'GPa',
  'bar': 'bar',
  'mbar': 'mbar',
  'atm': 'atm',
  'J': 'J',
  'mJ': 'mJ',
  'kJ': 'kJ',
  'MJ': 'MJ',
  'eV': 'eV',
  'meV': 'meV',
  'keV': 'keV',
  'MeV': 'MeV',
  'GeV': 'GeV',
  'TeV': 'TeV',
  'W': 'W',
  'nW': 'nW',
  'uW': 'μW',
  'mW': 'mW',
  'kW': 'kW',
  'MW': 'MW',
  'GW': 'GW',
  'A': 'A',
  'pA': 'pA',
  'nA': 'nA',
  'uA': 'μA',
  'mA': 'mA',
  'kA': 'kA',
  'V': 'V',
  'nV': 'nV',
  'uV': 'μV',
  'mV': 'mV',
  'kV': 'kV',
  'MV': 'MV',
  'F': 'F',
  'fF': 'fF',
  'pF': 'pF',
  'nF': 'nF',
  'uF': 'μF',
  'mF': 'mF',
  'S': 'S',
  'uS': 'μS',
  'mS': 'mS',
  'C': 'C',
  'pC': 'pC',
  'nC': 'nC',
  'uC': 'μC',
  'mC': 'mC',
  'Wb': 'Wb',
  'T': 'T',
  'nT': 'nT',
  'uT': 'μT',
  'mT': 'mT',
  'H': 'H',
  'nH': 'nH',
  'uH': 'μH',
  'mH': 'mH',
  'K': 'K',
  'mK': 'mK',
  'mol': 'mol',
  'nmol': 'nmol',
  'umol': 'μmol',
  'mmol': 'mmol',
  'kmol': 'kmol',
  'L': 'L',
  'uL': 'μL',
  'mL': 'mL',
  'cL': 'cL',
  'dL': 'dL',
  'hL': 'hL',
  'rad': 'rad',
  'mrad': 'mrad',
  'sr': 'sr',
  'dB': 'dB',
  'B': 'B',
  'kB': 'kB',
  'MB': 'MB',
  'GB': 'GB',
  'TB': 'TB',
};

String? normalizeSiQuantity(String numberSource, String unitSource) {
  final number = normalizeSiNumber(numberSource);
  final unit = normalizeSiUnit(unitSource);
  if (number == null || unit == null) return null;
  final wrapped = number.contains(r'\pm') && !number.startsWith('(')
      ? '($number)'
      : number;
  return '$wrapped\\,$unit';
}

String? normalizeSiUnit(String source) {
  final trimmed = source.trim();
  if (trimmed.isEmpty) return null;
  if (!trimmed.contains(r'\') && !trimmed.contains('.')) {
    return _normalizeLiteralUnit(trimmed);
  }
  final reader = _UnitReader(trimmed);
  final numerator = <String>[], denominator = <String>[];
  while (!reader.atEnd) {
    final target = reader.takePer() ? denominator : numerator;
    final factor = reader.readFactor();
    if (factor == null) return null;
    target.add(factor);
  }
  if (numerator.isEmpty && denominator.isEmpty) return null;
  final top = numerator.isEmpty ? '1' : numerator.join(r'\,');
  if (denominator.isEmpty) return top;
  final bottom = denominator.join(r'\,');
  return '$top/${denominator.length > 1 ? '($bottom)' : bottom}';
}

final _literalFactor = RegExp(
  r'^([A-Za-z]+)(?:\^(?:\{([+-]?\d{1,2})\}|([+-]?\d)))?$',
);

String? _normalizeLiteralUnit(String source) {
  final slashParts = source.split('/');
  if (slashParts.length > 2) return null;
  final topRaw = slashParts[0].trim();
  if (topRaw.isEmpty) return null;
  if (slashParts.length == 1) {
    final top = _parseLiteralFactors(topRaw);
    return top?.join(r'\,');
  }
  var bottomRaw = slashParts[1].trim();
  if (bottomRaw.isEmpty) return null;
  if (bottomRaw.startsWith('(') && bottomRaw.endsWith(')')) {
    final inner = bottomRaw.substring(1, bottomRaw.length - 1).trim();
    if (inner.contains('(') || inner.contains(')')) return null;
    bottomRaw = inner;
  }
  final bottom = _parseLiteralFactors(bottomRaw);
  if (bottom == null || bottom.isEmpty) return null;
  final top = topRaw == '1' ? '1' : _parseLiteralFactors(topRaw)?.join(r'\,');
  if (top == null) return null;
  final den = bottom.join(r'\,');
  return '$top/${bottom.length > 1 ? '($den)' : den}';
}

List<String>? _parseLiteralFactors(String part) {
  final tokens = part
      .split(RegExp(r'\s+'))
      .where((t) => t.isNotEmpty)
      .toList();
  if (tokens.isEmpty || tokens.length > 6) return null;
  final result = <String>[];
  for (final token in tokens) {
    final match = _literalFactor.firstMatch(token);
    if (match == null) return null;
    final symbol = _literalUnits[match[1]!];
    if (symbol == null) return null;
    final rawExp = match[2] ?? match[3];
    if (rawExp == null) {
      result.add('\\mathrm{$symbol}');
    } else {
      result.add('\\mathrm{$symbol}^{${int.parse(rawExp)}}');
    }
  }
  return result;
}

// Each factor has an optional prefix, a required bare unit and an optional
// power. A preceding \per puts just this factor in the denominator.
class _UnitReader {
  _UnitReader(this.source) {
    _advance();
  }

  final String source;
  static final _command = RegExp(r'\\([A-Za-z]+)(?:\{([+-]?\d{1,3})\})?');
  static final _caretPower = RegExp(r'\^(?:\{([+-]?\d{1,3})\}|([+-]?\d))');
  int _offset = 0;
  Match? _token;

  bool get atEnd => _offset == source.length && _token == null;
  String? get _bareName {
    if (_token?[2] != null) return null;
    return _token?[1];
  }

  void _advance() {
    while (_offset < source.length && source[_offset].trim().isEmpty) {
      _offset++;
    }
    _token = _command.matchAsPrefix(source, _offset);
    if (_token != null) _offset = _token!.end;
  }

  bool takePer() {
    if (_bareName != 'per') return false;
    _advance();
    return true;
  }

  String? readFactor() {
    final prefix = _prefixes[_bareName];
    if (prefix != null) _advance();
    final name = _bareName;
    final unit =
        _units[name] ??
        (prefix == null ? _standaloneShorthandUnits[name] : null);
    if (unit == null) return null;
    _advance();

    final symbol = '\\mathrm{${prefix ?? ''}$unit}';
    final power = switch ((_token?[1], _token?[2])) {
      ('squared', null) => 2,
      ('cubed', null) => 3,
      ('tothe', final String exponent) => int.parse(exponent),
      _ => null,
    };
    if (power != null) {
      _advance();
      return '$symbol^{$power}';
    }
    if (_token == null) {
      final caret = _caretPower.matchAsPrefix(source, _offset);
      if (caret != null) {
        _offset = caret.end;
        _advance();
        return '$symbol^{${int.parse(caret[1] ?? caret[2]!)}}';
      }
    }
    return symbol;
  }
}
