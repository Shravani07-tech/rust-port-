# Generates a differential-test corpus from the ORIGINAL Python implementation.
#
# Runs every candidate string through semantic_version.base.Version and records
# the observed behavior, so the Rust port can be asserted against upstream's
# actual output rather than against someone's reading of base.py.
#
# Output is TSV with hex-encoded strings (avoids tab/newline/unicode escaping):
#   P <hex input> <kind> <hex str(version), empty on error>
#   C <hex a> <hex b> <6 chars of 0/1: eq ne lt le gt ge>
#
# Usage: python tools/gen_corpus.py <path-to-source-original> <out.tsv>

import sys
import os
import importlib.util

# Load base.py directly by path. Going through the package would execute
# semantic_version/__init__.py, which calls importlib.metadata.version() and
# fails unless the distribution is pip-installed. base.py itself imports only
# functools/re/warnings, so it loads standalone.
_BASE = os.path.join(os.path.abspath(sys.argv[1]), "semantic_version", "base.py")
_spec = importlib.util.spec_from_file_location("_upstream_base", _BASE)
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)
Version = _mod.Version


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


# Strings exercised for parse behavior. Mixes well-formed input with every
# rejection path in Version.parse, plus the two known Rust divergences.
PARSE_CASES = [
    # well-formed
    "0.0.0", "0.0.1", "0.1.0", "1.0.0", "1.0.1", "1.1.0", "2.0.0", "2.1.0", "2.1.1",
    "10.20.30", "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta",
    "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0-0", "1.0.0-1", "1.0.0-A",
    "1.0.0-a", "1.0.0-Alpha", "1.0.0-alpha1", "1.0.0-0.3.7", "1.0.0-x.7.z.92",
    "1.0.0-x-y-z.-", "1.0.0-99999", "1.0.0-alpha.1.2.3", "1.0.0-2", "1.0.0-100",
    "1.0.0-alpha.9", "1.0.0-alpha.10", "1.0.0-0alpha", "1.0.0+a", "1.0.0+b",
    "1.0.0+build.1", "1.0.0+01", "1.0.0+1", "1.0.0+2", "1.0.0+11", "1.0.0+00",
    "1.0.0-alpha+a", "1.0.0-alpha+b", "1.0.0-beta+exp.sha.5114f85",
    "1.0.0+21AF26D3-117B344092BD", "1.2.3+01.007", "1.0.0-a-b.c-d", "1.0.0+a-b",
    "0.0.0-0", "1.0.0--", "1.0.0-a.-", "1.0.0+-",
    # malformed shape
    "", "1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1.2.3 ", " 1.2.3", "1.2.-3",
    "1.2.3-", "1.2.3+", "1.2.3+a+b", "1.2.3-alpha+", "+1.2.3", "-1.2.3", "1.2.3.",
    ".1.2.3", "1..3", "1.2.3-alphä", "1.2.3+alphä", "1_2_3", "1.2.3\t",
    "1.2.3\n", "*", "x.y.z", "1.2.3-a+b+c",
    # Python's `$` matches before ONE trailing newline; these pin the boundary.
    "1.2.3\n\n", "1.2.3\r\n", "\n1.2.3", "1.2.3\nx", "\n", "1.2.3-alpha\n",
    "1.2.3+b\n", "01.2.3\n", "1.2.3-a..b\n", "1.2.3 \n", "1.2.3-\n",
    # leading zeros
    "01.2.3", "1.02.3", "1.2.03", "00.1.2", "0.0.0", "1.2.3-alpha.01", "1.2.3-01",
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

# Versions used for the pairwise comparison matrix. Every one must parse.
CMP_CASES = [
    "0.0.0", "0.0.1", "0.1.0", "1.0.0", "1.0.1", "1.1.0", "2.0.0", "2.1.1",
    "10.20.30", "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta",
    "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0-0", "1.0.0-1", "1.0.0-2",
    "1.0.0-100", "1.0.0-A", "1.0.0-a", "1.0.0-Alpha", "1.0.0-alpha1",
    "1.0.0-0.3.7", "1.0.0-x.7.z.92", "1.0.0-99999", "1.0.0-alpha.1.2.3",
    "1.0.0-alpha.9", "1.0.0-alpha.10", "1.0.0+a", "1.0.0+b", "1.0.0+1", "1.0.0+2",
    "1.0.0+11", "1.0.0+01", "1.0.0-alpha+a", "1.0.0-alpha+b", "1.0.0-0alpha",
    "1.0.0--", "0.0.0-0",
]


def main():
    out = []

    for s in PARSE_CASES:
        try:
            v = Version(s)
            out.append("P\t%s\t%s\t%s" % (hx(s), "OK", hx(str(v))))
        except ValueError as exc:
            out.append("P\t%s\t%s\t" % (hx(s), kind_of(exc)))

    parsed = [(s, Version(s)) for s in CMP_CASES]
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

    print("wrote %d rows to %s" % (len(out), sys.argv[2]))


if __name__ == "__main__":
    main()
