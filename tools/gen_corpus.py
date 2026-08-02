# Generates a differential-test corpus from the ORIGINAL Python implementation.
#
# Runs every candidate string through semantic_version.base.Version and records
# the observed behavior, so the Rust port can be asserted against upstream's
# actual output rather than against someone's reading of base.py.
#
# Fixtures from the upstream test suite are copied verbatim below and then
# VERIFIED against the upstream source by verify_fixtures(), which AST-parses
# the original test files and compares literal-for-literal. A transcription
# error, or upstream drift, fails generation loudly rather than silently
# weakening the corpus.
#
# Output is TSV with hex-encoded strings (avoids tab/newline/unicode escaping):
#   P <hex input> <kind> <hex str(version), empty on error>
#   F <hex input> <major> <minor> <patch> <hex,hex,... prerelease> <hex,... build>
#   C <hex a> <hex b> <6 chars of 0/1: eq ne lt le gt ge>
#   U <hex file> <hex class> <hex attr> <hex fixture string>
#
# Usage: python tools/gen_corpus.py <path-to-source-original> <out.tsv>

import ast
import os
import sys
import importlib.util

# Load base.py directly by path. Going through the package would execute
# semantic_version/__init__.py, which calls importlib.metadata.version() and
# fails unless the distribution is pip-installed. base.py itself imports only
# functools/re/warnings, so it loads standalone.
_ROOT = os.path.abspath(sys.argv[1])
_BASE = os.path.join(_ROOT, "semantic_version", "base.py")
_spec = importlib.util.spec_from_file_location("_upstream_base", _BASE)
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)
Version = _mod.Version


# ---------------------------------------------------------------------------
# Fixtures copied VERBATIM from the upstream test suite.
#
# Each entry is (file, class, attribute, copy). Do not tidy these: they are
# compared byte-for-byte against the originals by verify_fixtures().
# ---------------------------------------------------------------------------

# tests/test_base.py :: TopLevelTestCase.versions (lines 24-30)
TB_TOPLEVEL_VERSIONS = (
    ('0.1.0', '0.1.1', -1),
    ('0.1.1', '0.1.1', 0),
    ('0.1.1', '0.1.0', 1),
    ('0.1.0-alpha', '0.1.0', -1),
    ('0.1.0-alpha+2', '0.1.0-alpha', NotImplemented),
)

# tests/test_base.py :: TopLevelTestCase.valid_strings (lines 54-71)
TB_VALID_STRINGS = (
    '1.0.0-alpha',
    '1.0.0-alpha.1',
    '1.0.0-beta.2',
    '1.0.0-beta.11',
    '1.0.0-rc.1',
    '1.0.0-rc.1+build.1',
    '1.0.0',
    '1.0.0+0.3.7',
    '1.3.7+build',
    '1.3.7+build.2.b8f12d7',
    '1.3.7+build.11.e0f985a',
    '1.1.1',
    '1.1.2',
    '1.1.3-rc4.5',
    '1.1.3-rc42.3-14-15.24+build.2012-04-13.223',
    '1.1.3+build.2012-04-13.HUY.alpha-12.1',
)

# tests/test_base.py :: TopLevelTestCase.invalid_strings (lines 80-89)
TB_INVALID_STRINGS = (
    '1',
    'v1',
    '1.2.3.4',
    '1.2',
    '1.2a3',
    '1.2.3a4',
    'v12.34.5',
    '1.2.3+4+5',
)

# tests/test_base.py :: VersionTestCase.versions (lines 107-126)
TB_VERSION_FIELDS = {
    '1.0.0-alpha': (1, 0, 0, ('alpha',), ()),
    '1.0.0-alpha.1': (1, 0, 0, ('alpha', '1'), ()),
    '1.0.0-beta.2': (1, 0, 0, ('beta', '2'), ()),
    '1.0.0-beta.11': (1, 0, 0, ('beta', '11'), ()),
    '1.0.0-rc.1': (1, 0, 0, ('rc', '1'), ()),
    '1.0.0-rc.1+build.1': (1, 0, 0, ('rc', '1'), ('build', '1')),
    '1.0.0': (1, 0, 0, (), ()),
    '1.0.0+0.3.7': (1, 0, 0, (), ('0', '3', '7')),
    '1.3.7+build': (1, 3, 7, (), ('build',)),
    '1.3.7+build.2.b8f12d7': (1, 3, 7, (), ('build', '2', 'b8f12d7')),
    '1.3.7+build.11.e0f985a': (1, 3, 7, (), ('build', '11', 'e0f985a')),
    '1.1.1': (1, 1, 1, (), ()),
    '1.1.2': (1, 1, 2, (), ()),
    '1.1.3-rc4.5': (1, 1, 3, ('rc4', '5'), ()),
    '1.1.3-rc42.3-14-15.24+build.2012-04-13.223':
        (1, 1, 3, ('rc42', '3-14-15', '24'), ('build', '2012-04-13', '223')),
    '1.1.3+build.2012-04-13.HUY.alpha-12.1':
        (1, 1, 3, (), ('build', '2012-04-13', 'HUY', 'alpha-12', '1')),
}

# tests/test_parsing.py :: ParsingTestCase.invalids (lines 21-29)
TP_INVALIDS = [
    None,
    '',
    '0',
    '0.1',
    '0.1.4a',
    '0.1.1.1',
    '0.1.2-rc23,1',
]

# tests/test_parsing.py :: ParsingTestCase.valids (lines 31-37)
TP_VALIDS = [
    '0.1.1',
    '0.1.2-rc1',
    '0.1.2-rc1.3.4',
    '0.1.2+build42-12.2012-01-01.12h23',
    '0.1.2-rc1.3-14.15+build.2012-01-01.11h34',
]

# tests/test_parsing.py :: ParsingTestCase.valid_fields (lines 39-49)
TP_VALID_FIELDS = [
    ('0.1.1', [0, 1, 1, (), ()]),
    ('0.1.1', [0, 1, 1, None, None]),
    ('0.1.2-rc1', [0, 1, 2, ('rc1',), ()]),
    ('0.1.2-rc1.3.4', [0, 1, 2, ('rc1', '3', '4'), ()]),
    ('0.1.2+build42-12.2012-01-01.12h23', [0, 1, 2, (), ('build42-12', '2012-01-01', '12h23')]),
    (
        '0.1.2-rc1.3-14.15+build.2012-01-01.11h34',
        [0, 1, 2, ('rc1', '3-14', '15'), ('build', '2012-01-01', '11h34')],
    ),
]

# tests/test_parsing.py :: ComparisonTestCase.order (lines 84-92)
TP_ORDER = [
    '1.0.0-alpha',
    '1.0.0-alpha.1',
    '1.0.0-beta.2',
    '1.0.0-beta.11',
    '1.0.0-rc.1',
    '1.0.0',
    '1.3.7+build',
]

# tests/test_parsing.py :: ComparisonTestCase.unordered (lines 110-125)
TP_UNORDERED = [
    [
        '1.0.0-rc.1',
        '1.0.0-rc.1+build.1',
    ],
    [
        '1.0.0',
        '1.0.0+0.3.7',
    ],
    [
        '1.3.7',
        '1.3.7+build',
        '1.3.7+build.2.b8f12d7',
        '1.3.7+build.11.e0f985a',
    ],
]

# (file, class, attribute, verbatim copy)
UPSTREAM_ATTRS = [
    ("test_base.py", "TopLevelTestCase", "versions", TB_TOPLEVEL_VERSIONS),
    ("test_base.py", "TopLevelTestCase", "valid_strings", TB_VALID_STRINGS),
    ("test_base.py", "TopLevelTestCase", "invalid_strings", TB_INVALID_STRINGS),
    ("test_base.py", "VersionTestCase", "versions", TB_VERSION_FIELDS),
    ("test_parsing.py", "ParsingTestCase", "invalids", TP_INVALIDS),
    ("test_parsing.py", "ParsingTestCase", "valids", TP_VALIDS),
    ("test_parsing.py", "ParsingTestCase", "valid_fields", TP_VALID_FIELDS),
    ("test_parsing.py", "ComparisonTestCase", "order", TP_ORDER),
    ("test_parsing.py", "ComparisonTestCase", "unordered", TP_UNORDERED),
]

# tests/test_base.py :: VersionTestCase.test_stable_ordering (lines 232-244).
# These live inside a method body rather than a class attribute, so they are
# verified by extracting every string constant from that function.
TB_STABLE_ORDERING = ('0.1.0', '0.1.0+a', '0.1.0+a.1', '0.1.1-a1')

# tests/test_base.py :: VersionTestCase.test_bump_clean_versions (lines 246-321)
TB_BUMP_CLEAN = (
    '1.0.0+build', '1.0.0+build', '1.0.0+build',
    '1.1.0+build', '1.1.0+build', '1.1.0+build',
    '1.0.1+build', '1.0.1+build', '1.0.1+build',
)

# tests/test_base.py :: VersionTestCase.test_bump_prerelease_versions (322-397)
TB_BUMP_PRERELEASE = (
    '1.0.0-pre+build', '1.0.0-pre+build', '1.0.0-pre+build',
    '1.1.0-pre+build', '1.1.0-pre+build', '1.1.0-pre+build',
    '1.0.1-pre+build', '1.0.1-pre+build', '1.0.1-pre+build',
)

# tests/test_base.py :: VersionTestCase.test_truncate (lines 398-406).
# Mixed: version strings and truncation level names, in source order.
TB_TRUNCATE = (
    '3.2.1-pre+build', 'build', 'build', 'prerelease', '3.2.1-pre',
    'patch', '3.2.1', '3.2.1', 'minor', '3.2.0', 'major', '3.0.0',
)

UPSTREAM_FUNC_STRINGS = [
    ("test_base.py", "VersionTestCase", "test_stable_ordering", TB_STABLE_ORDERING),
    ("test_base.py", "VersionTestCase", "test_bump_clean_versions", TB_BUMP_CLEAN),
    ("test_base.py", "VersionTestCase", "test_bump_prerelease_versions", TB_BUMP_PRERELEASE),
    ("test_base.py", "VersionTestCase", "test_truncate", TB_TRUNCATE),
]

# The truncation levels upstream accepts (base.py:181-222), in the order the
# corpus records them.
TRUNCATE_LEVELS = ('build', 'prerelease', 'patch', 'minor', 'major')

U64_MAX = 18446744073709551615

# Upstream fixtures deliberately NOT ported, with the reason. Recorded here so
# the exclusions are reviewable rather than invisible.
#
#   test_base.py VersionTestCase.partial_versions  -- partial=True, deprecated
#       upstream and out of Phase 1 scope.
#   test_base.py VersionTestCase.test_hash         -- exercises partial=True.
#   test_base.py VersionTestCase.test_invalid_comparisons -- compares Version
#       to str. Rust rejects that at compile time; there is no runtime TypeError
#       to reproduce.
#   test_base.py TopLevelTestCase.matches          -- Spec matching, Phase 2.
#   test_base.py SpecItemTestCase/CoerceTestCase/SpecTestCase -- Phase 2.
#   test_parsing.py ParsingTestCase.invalids[0] is None -- Version(None) hits
#       the "Call either Version('1.2.3') or Version(major=1, ...)" branch,
#       which has no FromStr equivalent. Skipped explicitly in parse_cases().
#   test_parsing.py ParsingTestCase.valid_fields kwargs construction -- the
#       kwargs constructor is not part of Phase 1; only the text side is used.


def _literal(node):
    """Evaluate a literal AST node.

    ast.literal_eval is not enough: the upstream fixtures contain
    `NotImplemented` (a Name node) and negative numbers (a UnaryOp).
    """
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.Tuple):
        return tuple(_literal(e) for e in node.elts)
    if isinstance(node, ast.List):
        return [_literal(e) for e in node.elts]
    if isinstance(node, ast.Dict):
        return {_literal(k): _literal(v) for k, v in zip(node.keys, node.values)}
    if isinstance(node, ast.Name):
        if node.id == "NotImplemented":
            return NotImplemented
        raise ValueError("unexpected name in fixture: %r" % node.id)
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -_literal(node.operand)
    raise ValueError("unexpected node in fixture: %r" % ast.dump(node))


def _load_tree(filename):
    path = os.path.join(_ROOT, "tests", filename)
    with open(path, "rb") as fh:
        return ast.parse(fh.read().decode("utf-8"), filename=path)


def _find_class(tree, class_name):
    for node in tree.body:
        if isinstance(node, ast.ClassDef) and node.name == class_name:
            return node
    raise LookupError("class %s not found" % class_name)


def _find_attr(cls, attr):
    for node in cls.body:
        if isinstance(node, ast.Assign):
            for target in node.targets:
                if isinstance(target, ast.Name) and target.id == attr:
                    return node.value
    raise LookupError("attribute %s.%s not found" % (cls.name, attr))


def _find_func(cls, func):
    for node in cls.body:
        if isinstance(node, ast.FunctionDef) and node.name == func:
            return node
    raise LookupError("function %s.%s not found" % (cls.name, func))


def verify_fixtures():
    """Prove every copied fixture is identical to the upstream source.

    Raises SystemExit on any mismatch. This is what makes the verbatim copies
    above trustworthy.
    """
    problems = []
    verified = 0

    for filename, class_name, attr, copy in UPSTREAM_ATTRS:
        tree = _load_tree(filename)
        cls = _find_class(tree, class_name)
        actual = _literal(_find_attr(cls, attr))
        if actual != copy:
            problems.append(
                "%s::%s.%s differs\n  upstream: %r\n  copy    : %r"
                % (filename, class_name, attr, actual, copy)
            )
        else:
            verified += 1

    for filename, class_name, func, copy in UPSTREAM_FUNC_STRINGS:
        tree = _load_tree(filename)
        cls = _find_class(tree, class_name)
        fn = _find_func(cls, func)
        nodes = [
            n for n in ast.walk(fn)
            if isinstance(n, ast.Constant) and isinstance(n.value, str)
        ]
        # ast.walk is breadth-first; sort to source order so the comparison is
        # against what a reader of the file would see.
        nodes.sort(key=lambda n: (n.lineno, n.col_offset))
        actual = tuple(n.value for n in nodes)
        if actual != copy:
            problems.append(
                "%s::%s.%s string constants differ\n  upstream: %r\n  copy    : %r"
                % (filename, class_name, func, actual, copy)
            )
        else:
            verified += 1

    if problems:
        sys.stderr.write("FIXTURE VERIFICATION FAILED\n\n")
        sys.stderr.write("\n\n".join(problems) + "\n")
        raise SystemExit(2)

    return verified


def kind_of(exc):
    """Map upstream's ValueError message onto a stable kind tag.

    base.py raises a bare ValueError for everything, so the message is the only
    discriminator available. These prefixes come from Version.parse and
    _validate_identifiers.
    """
    m = str(exc)
    if m.startswith("Invalid empty version string"):
        return "Empty"
    if m.startswith("Invalid version string"):
        return "Invalid"
    if m.startswith("Invalid leading zero in major"):
        return "LeadingZeroMajor"
    if m.startswith("Invalid leading zero in minor"):
        return "LeadingZeroMinor"
    if m.startswith("Invalid leading zero in patch"):
        return "LeadingZeroPatch"
    if m.startswith("Invalid empty identifier"):
        return "EmptyIdentifier"
    if m.startswith("Invalid leading zero in identifier"):
        return "LeadingZeroIdentifier"
    return "Unknown:" + m


def hx(s):
    return s.encode("utf-8").hex()


def hxlist(items):
    return ",".join(hx(i) for i in items)


def dedupe(seq):
    """Order-preserving dedupe."""
    return list(dict.fromkeys(seq))


# Hand-authored edge cases. These probe rejection paths and quirks the upstream
# suite does not reach; they supplement the upstream fixtures, never replace them.
EXTRA_PARSE_CASES = [
    "0.0.0", "0.0.1", "0.1.0", "1.0.1", "1.1.0", "2.0.0", "2.1.0", "2.1.1",
    "10.20.30", "1.0.0-0", "1.0.0-1", "1.0.0-A", "1.0.0-a", "1.0.0-Alpha",
    "1.0.0-alpha1", "1.0.0-0.3.7", "1.0.0-x.7.z.92", "1.0.0-x-y-z.-",
    "1.0.0-99999", "1.0.0-alpha.1.2.3", "1.0.0-2", "1.0.0-100", "1.0.0-alpha.9",
    "1.0.0-alpha.10", "1.0.0-0alpha", "1.0.0+a", "1.0.0+b", "1.0.0+build.1",
    "1.0.0+01", "1.0.0+1", "1.0.0+2", "1.0.0+11", "1.0.0+00", "1.0.0-alpha+a",
    "1.0.0-alpha+b", "1.0.0-beta+exp.sha.5114f85", "1.0.0+21AF26D3-117B344092BD",
    "1.2.3+01.007", "1.0.0-a-b.c-d", "1.0.0+a-b", "0.0.0-0", "1.0.0--",
    "1.0.0-a.-", "1.0.0+-",
    # malformed shape
    "", "1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1.2.3 ", " 1.2.3", "1.2.-3",
    "1.2.3-", "1.2.3+", "1.2.3+a+b", "1.2.3-alpha+", "+1.2.3", "-1.2.3", "1.2.3.",
    ".1.2.3", "1..3", "1.2.3-alphä", "1.2.3+alphä", "1_2_3", "1.2.3\t",
    "1.2.3\n", "*", "x.y.z", "1.2.3-a+b+c",
    # Python's `$` matches before ONE trailing newline; these pin the boundary.
    "1.2.3\n\n", "1.2.3\r\n", "\n1.2.3", "1.2.3\nx", "\n", "1.2.3-alpha\n",
    "1.2.3+b\n", "01.2.3\n", "1.2.3-a..b\n", "1.2.3 \n", "1.2.3-\n",
    # leading zeros
    "01.2.3", "1.02.3", "1.2.03", "00.1.2", "1.2.3-alpha.01", "1.2.3-01",
    "1.2.3-00", "1.2.3-0", "1.2.3+01", "1.2.3+00",
    # empty identifiers
    "1.2.3-alpha..1", "1.2.3-.alpha", "1.2.3-alpha.", "1.2.3+build..1",
    "1.2.3+.build", "1.2.3+build.",
    # error-precedence: multiple defects in one string
    "01.2.3-a..b", "1.2.3-01.", "01.02.03", "1.02.3-a..b", "01.2.3+a..b",
    # known Rust divergences (X2 unicode digits, X3 u64 bounds)
    "١.٢.٣",
    "18446744073709551615.0.0",
    "18446744073709551616.0.0",
    "99999999999999999999999999.0.0",
]

EXTRA_CMP_CASES = [
    "0.0.0", "0.0.1", "0.1.0", "1.0.0", "1.0.1", "1.1.0", "2.0.0", "2.1.1",
    "10.20.30", "1.0.0-0", "1.0.0-1", "1.0.0-2", "1.0.0-100", "1.0.0-A",
    "1.0.0-a", "1.0.0-Alpha", "1.0.0-alpha1", "1.0.0-0.3.7", "1.0.0-x.7.z.92",
    "1.0.0-99999", "1.0.0-alpha.1.2.3", "1.0.0-alpha.9", "1.0.0-alpha.10",
    "1.0.0+a", "1.0.0+b", "1.0.0+1", "1.0.0+2", "1.0.0+11", "1.0.0+01",
    "1.0.0-alpha+a", "1.0.0-alpha+b", "1.0.0-0alpha", "1.0.0--", "0.0.0-0",
]


def upstream_rows():
    """Every upstream fixture string, tagged with its provenance.

    Emitted as `U` rows so the Rust side can prove the corpus covers all of them.
    """
    rows = []

    def add(filename, class_name, attr, values):
        for v in values:
            if isinstance(v, str):
                rows.append((filename, class_name, attr, v))

    add("test_base.py", "TopLevelTestCase", "valid_strings", TB_VALID_STRINGS)
    add("test_base.py", "TopLevelTestCase", "invalid_strings", TB_INVALID_STRINGS)
    add("test_base.py", "VersionTestCase", "versions", TB_VERSION_FIELDS.keys())
    add("test_base.py", "VersionTestCase", "test_stable_ordering", TB_STABLE_ORDERING)
    add("test_base.py", "VersionTestCase", "test_bump_clean_versions", TB_BUMP_CLEAN)
    add("test_base.py", "VersionTestCase", "test_bump_prerelease_versions", TB_BUMP_PRERELEASE)
    # Only the version strings; the rest of TB_TRUNCATE are level names.
    add("test_base.py", "VersionTestCase", "test_truncate",
        [s for s in TB_TRUNCATE if s not in TRUNCATE_LEVELS])
    for a, b, _ in TB_TOPLEVEL_VERSIONS:
        rows.append(("test_base.py", "TopLevelTestCase", "versions", a))
        rows.append(("test_base.py", "TopLevelTestCase", "versions", b))
    # None is excluded here; see the exclusion notes above.
    add("test_parsing.py", "ParsingTestCase", "invalids", TP_INVALIDS)
    add("test_parsing.py", "ParsingTestCase", "valids", TP_VALIDS)
    add("test_parsing.py", "ParsingTestCase", "valid_fields", [t for t, _ in TP_VALID_FIELDS])
    add("test_parsing.py", "ComparisonTestCase", "order", TP_ORDER)
    for group in TP_UNORDERED:
        add("test_parsing.py", "ComparisonTestCase", "unordered", group)

    return dedupe(rows)


def parse_cases():
    """All strings fed through the parser, upstream fixtures first."""
    cases = [v for _, _, _, v in upstream_rows()]
    return dedupe(cases + EXTRA_PARSE_CASES)


def cmp_cases():
    """All strings used in the pairwise comparison matrix. Every one must parse."""
    candidates = [v for _, _, _, v in upstream_rows()] + EXTRA_CMP_CASES
    out = []
    for s in dedupe(candidates):
        try:
            Version(s)
        except ValueError:
            continue
        out.append(s)
    return out


def main():
    verified = verify_fixtures()

    out = []

    for filename, class_name, attr, value in upstream_rows():
        out.append("U\t%s\t%s\t%s\t%s" % (hx(filename), hx(class_name), hx(attr), hx(value)))

    for s in parse_cases():
        try:
            v = Version(s)
            out.append("P\t%s\t%s\t%s" % (hx(s), "OK", hx(str(v))))
            out.append(
                "F\t%s\t%d\t%d\t%d\t%s\t%s"
                % (hx(s), v.major, v.minor, v.patch, hxlist(v.prerelease), hxlist(v.build))
            )
        except ValueError as exc:
            out.append("P\t%s\t%s\t" % (hx(s), kind_of(exc)))

    # N/T rows: bump and truncate results, recorded from upstream.
    #
    # next_major() on a version whose major is u64::MAX would produce a value
    # the Rust port cannot represent, so those rows are skipped rather than
    # emitted as a false expectation. This is X3 propagating into next_*; see
    # DECISIONS.md.
    skipped_overflow = 0
    for s in parse_cases():
        try:
            v = Version(s)
        except ValueError:
            continue

        bumps = (v.next_major(), v.next_minor(), v.next_patch())
        if any(b.major > U64_MAX or b.minor > U64_MAX or b.patch > U64_MAX for b in bumps):
            skipped_overflow += 1
        else:
            out.append("N\t%s\t%s" % (hx(s), "\t".join(hx(str(b)) for b in bumps)))

        truncations = [v.truncate(level) for level in TRUNCATE_LEVELS]
        out.append("T\t%s\t%s" % (hx(s), "\t".join(hx(str(t)) for t in truncations)))

    parsed = [(s, Version(s)) for s in cmp_cases()]
    for sa, a in parsed:
        for sb, b in parsed:
            bits = "".join(
                "1" if x else "0"
                for x in (a == b, a != b, a < b, a <= b, a > b, a >= b)
            )
            out.append("C\t%s\t%s\t%s" % (hx(sa), hx(sb), bits))

    os.makedirs(os.path.dirname(os.path.abspath(sys.argv[2])), exist_ok=True)
    with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(out) + "\n")

    print("verified %d upstream fixture groups against source" % verified)
    print("wrote %d rows to %s" % (len(out), sys.argv[2]))
    print("  U (upstream fixtures) : %d" % sum(1 for r in out if r[0] == "U"))
    print("  P (parse)             : %d" % sum(1 for r in out if r[0] == "P"))
    print("  F (fields)            : %d" % sum(1 for r in out if r[0] == "F"))
    print("  N (next_major/minor/patch): %d" % sum(1 for r in out if r[0] == "N"))
    print("  T (truncate)          : %d" % sum(1 for r in out if r[0] == "T"))
    print("  C (comparisons)       : %d" % sum(1 for r in out if r[0] == "C"))
    if skipped_overflow:
        print("  (%d N rows skipped: next_* would exceed u64::MAX -- X3)" % skipped_overflow)


if __name__ == "__main__":
    main()
