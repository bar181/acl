"""Optional ACL text check, version 1.8. Standard library only. Same results as acl_check.rs.

Use:  python3 acl_check.py SOURCE OUTPUT
Exit: 0 PASS (no finding), 1 HOLD (any finding, a warning too), 2 wrong use.
It fails closed: when in doubt, it does not pass. Meaning is never assessed.
Copyright (c) 2026 Bradley Ross. MIT License.
"""
import sys

NEGATIONS = set(
    "not no never none nobody nothing neither nor without cannot unless until til "
    "dont doesnt didnt isnt wasnt hasnt havent wont cant".split()
)
HEDGES = set(
    "may might could about approximately roughly probably possibly "
    "likely perhaps maybe seems estimated around".split()
)
MONTHS = "January February March April May June July August September October November December".split()
UNITS = set(
    "% ‰ ° °C °F K s ms µs ns min h d wk yr m cm mm µm nm km ft mi g mg µg ng kg lb oz "
    "L mL µL l ml mol mmol µmol M mM µM nM Pa kPa MPa GPa bar mbar atm psi J kJ MJ cal kcal "
    "W kW MW GW Wh kWh MWh V mV kV A mA Hz kHz MHz GHz N kN B KB MB GB TB bit ppm ppb x "
    "thousand million billion trillion USD EUR GBP CAD JPY seconds minutes hours days weeks months years".split()
    + MONTHS
)
SIGNS = "-−+"
OPS = {"<": "<", ">": ">", "<=": "<=", ">=": ">=", "≤": "<=", "≥": ">=", "≠": "!=", "≈": "~", "~": "~"}
PHRASES = {
    "no more than": "<=", "no less than": ">=", "at least": ">=", "at most": "<=",
    "more than": ">", "greater than": ">", "less than": "<", "fewer than": "<", "up to": "<=",
    "above": ">", "over": ">", "below": "<", "under": "<",
    "about": "~", "approximately": "~", "around": "~", "roughly": "~",
    "max": "<=", "maximum": "<=", "min": ">=", "minimum": ">=",
}
SKIP = set("is was were are be been has had have of at in on for to by the a an and equals".split())
SUPER = "⁰¹²³⁴⁵⁶⁷⁸⁹"


def split(text):
    """Separate prose from code. Returns (prose, code, all fences closed). Code stays exact."""
    prose, code, size, body = [], [], 0, []
    for line in text.split("\n"):
        line = line.removesuffix("\r")
        t = line.strip()
        run = len(t) - len(t.lstrip("`"))
        if size:
            if run >= size and run == len(t):
                code.append("\n".join(body))
                size, body = 0, []
            else:
                body.append(line)
        elif run >= 3 and "`" not in t[run:]:
            size = run
        else:
            parts = line.split("`")
            for i, part in enumerate(parts):
                is_code = i % 2 == 1 and i + 1 < len(parts)
                if is_code:
                    code.append(part)
                prose.append(" " if is_code else part + " ")
            prose.append("\n")
    return "".join(prose), code, size == 0


def digit(c):
    return len(c) == 1 and "0" <= c <= "9"


def power(t, i):
    """`^-3` or `⁻³` at t[i]. Returns (exponent, end) or None."""
    sign, j = 1, i
    if t[j : j + 1] == "^":
        j += 1
        if t[j : j + 1] in ("-", "−", "+"):
            sign, j = (1 if t[j] == "+" else -1), j + 1
        k = j
        while k < len(t) and digit(t[k]):
            k += 1
        return (sign * int(t[j:k]), k) if j < k <= j + 6 else None
    if t[j : j + 1] == "⁻":
        sign, j = -1, j + 1
    k = j
    while k < len(t) and t[k] in SUPER:
        k += 1
    if not j < k <= j + 6:
        return None
    return sign * int("".join(str(SUPER.index(c)) for c in t[j:k])), k


def number(t):
    """One number at the start of t: (negative, digits, exponent, place, rest) or None."""
    i, negative = 0, False
    if t[:1] and t[0] in SIGNS:
        negative, i = t[0] != "+", 1
    whole, fraction = "", ""
    while i < len(t):
        if digit(t[i]):
            whole, i = whole + t[i], i + 1
        elif t[i] == "," and whole and all(digit(c) for c in t[i + 1 : i + 4]) and len(t) >= i + 4 and not digit(t[i + 4 : i + 5]):
            i += 1
        else:
            break
    if t[i : i + 1] == "." and digit(t[i + 1 : i + 2]):
        i += 1
        while i < len(t) and digit(t[i]):
            fraction, i = fraction + t[i], i + 1
    if not whole and not fraction:
        return None
    exponent = 0
    if t[i : i + 1] in ("e", "E"):
        j, sign = i + 1, 1
        if t[j : j + 1] in ("-", "−", "+"):
            sign, j = (1 if t[j] == "+" else -1), j + 1
        k = j
        while k < len(t) and digit(t[k]):
            k += 1
        if j < k <= j + 6 and not (t[k : k + 1].isalpha()):
            exponent, i = sign * int(t[j:k]), k
    for mark in ("×10", "x10", "*10", "·10"):
        found = power(t, i + 3) if t.startswith(mark, i) else None
        if found:
            exponent, i = found
            break
    place = exponent - len(fraction)
    digits = (whole + fraction).lstrip("0")
    kept = digits.rstrip("0")
    size = place + len(digits) - len(kept) if kept else 0
    return negative and kept != "", kept, size, place, t[i:]


def clean(word):
    while word and word[0] in "([{\"'“‘":
        word = word[1:]
    while word and word[-1] in ".,;:!?)]}\"'”’":
        word = word[:-1]
    return word


def unit(word):
    word = word.replace("μ", "µ").replace("^2", "²").replace("^3", "³")
    if word.lower() == "percent":
        return "%"
    if word and not any(digit(c) for c in word) and (word in UNITS or any(c in word for c in "/°µΩ²³%")):
        return word
    return None


def values(prose):
    """Numbers as (key, place, unit, operator, subject, text), and identifiers that hold a digit."""
    found, names = [], []
    for line in prose.split("\n"):
        words = line.split()
        if words and words[0][-1:] in ".)" and 0 < len(words[0]) <= 4 and all(digit(c) for c in words[0][:-1]):
            words = words[1:]  # a list number is not a value
        before, op, k, waiting = [], "", 0, []
        while k < len(words):
            raw = words[k]
            w = clean(raw)
            start, k = k, k + 1
            if w in OPS or w == "=":
                op = OPS.get(w, "")
                continue
            for mark in ("<=", ">=", "<", ">", "≤", "≥", "≠", "≈", "~"):
                if w.startswith(mark) and number(w[len(mark) :]):
                    op, w = OPS[mark], w[len(mark) :]
                    break
            money = w[0] if w[:1] and w[0] in "$€£¥" else ""
            read = number(w[len(money) :])
            if read is None or digit(read[4][:1]) or (read[4][:1] not in SIGNS + "–" and any(digit(c) for c in read[4])):
                if any(digit(c) for c in w):
                    names.append(w)
                else:
                    before.append(w.lower())
                if raw[-1:] in ".;!?":
                    before, op = [], ""
                continue
            parts, rest = [read], read[4]
            if rest[:1] in SIGNS + "–" and number(rest[1:]):
                second = number(rest[1:])
                if any(digit(c) for c in second[4]):
                    names.append(w)
                    continue
                parts, rest = [read, second], second[4]
            if not rest and k + 1 < len(words) and words[k] in ("×", "x", "·", "*") and clean(words[k + 1]).startswith("10"):
                ten = clean(words[k + 1])
                found_power = power(ten, 2)
                if found_power and found_power[1] == len(ten):
                    n = parts[-1]
                    place = found_power[0] + n[3]
                    parts[-1] = (n[0], n[1], n[2] + found_power[0], place, "")
                    k += 2
            if rest:
                name = unit(rest) or rest
            elif k < len(words) and unit(clean(words[k])):
                name = unit(clean(words[k]))
                k += 1
            else:
                name = ""
            name = (money + " " + name).strip()
            if not op:
                for size in (3, 2, 1):
                    phrase = " ".join(before[-size:])
                    if len(before) >= size and phrase in PHRASES:
                        op, before = PHRASES[phrase], before[:-size]
                        break
            subject = next((b for b in reversed(before) if b not in SKIP), "")
            subject = subject if subject.isalpha() else ""
            text = clean(" ".join(words[start:k]))
            if name:  # `12 to 15 m` and `5, 10 and 15 mg`: the unit belongs to every number
                for j in waiting:
                    found[j] = found[j][:2] + (name,) + found[j][3:]
            waiting = [] if name else waiting
            for n in parts:
                found.append(((n[0], n[1], n[2]), n[3], name, op, subject, text))
            after = [clean(x) for x in words[k : k + 2]] + ["", ""]
            joined = after[0] in ("to", "and", "or", "-", "–") and number(after[1])
            listed = words[k - 1][-1:] == "," and number(after[0])
            if not name and (joined or listed):
                waiting += range(len(found) - len(parts), len(found))
            else:
                waiting = []
            before, op = [], ""
    return found, names


def flat(text):
    return " ".join(text.replace("\u201c", '"').replace("\u201d", '"').replace("\u2019", "'").split())


def count(prose, words):
    text = prose.lower().replace("\u2019", "'")
    found = "".join(c if c.isalnum() or c == "'" else " " for c in text).split()
    return sum(w in words or ("not" in words and w.endswith("n't")) for w in found)


def brief(text):
    one = " ".join(text.split())
    return one if len(one) <= 40 else one[:37] + "..."


def compare(source, output):
    """Compare ACL output with its source. Lines start with "error" or "warning"."""
    src, source_code, _ = split(source)
    out, code, closed = split(output)
    found = [] if closed else ["error FENCE_UNCLOSED"]
    found += [f"error PROTECTED_MISMATCH `{brief(c)}`" for c in code if c not in source_code]
    found += [f"warning PROTECTED_MISSING `{brief(c)}`" for c in source_code if c not in code]
    text = flat(src)
    quotes = text.split('"')[1:-1:2]
    for q in flat(out).split('"')[1:-1:2]:
        # A quotation copies a whole source quotation, or source words that no quotation holds.
        if q not in quotes and (q not in text or any(q in x for x in quotes)):
            found.append(f'error PROTECTED_MISMATCH "{brief(q)}"')
    (have, names), (new, new_names) = values(src), values(out)
    if len(have) * len(new) > 4_000_000:
        found.append("warning TOO_LONG too many values to pair; compare shorter parts")
        have, new = [], []
    subjects = {v[4] for v in have if v[4]}
    used = [False] * len(have)
    same = lambda a, b: a[:4] == b[:4]
    for o in new:
        exact = [k for k, s in enumerate(have) if same(o, s)]
        fit = [k for k in exact if not o[4] or not have[k][4] or have[k][4] == o[4] or o[4] not in subjects]
        if fit or exact:
            used[(fit or exact)[0]] = True
            mine = [] if fit else [s for s in have if s[4] == o[4]]  # the source values for this name
            moved = any(s[0] != o[0] for s in mine)
            if moved and not any(same(s, n) and n[4] == o[4] for s in mine for n in new):
                found.append(f'error ASSOCIATION_CHANGED {o[5]}: the source gives it to "{have[exact[0]][4]}"')
            continue
        free = [k for k in range(len(have)) if not used[k]]
        pick = next((k for k in free if o[4] and have[k][4] == o[4]), None)
        if pick is None:
            pick = next((k for k in free if have[k][0][1:] == o[0][1:]), None)
        if pick is None:
            pick = next((k for k in free if o[2] and have[k][2] == o[2]), None)
        if pick is None:
            found.append(f"error VALUE_ADDED {o[5]}")
            continue
        s, used[pick] = have[pick], True
        if s[0][1:] != o[0][1:]:
            found.append(f"error VALUE_CHANGED {s[5]} -> {o[5]}")
        elif s[0] != o[0]:
            found.append(f"error SIGN_CHANGED {s[5]} -> {o[5]}")
        elif s[1] != o[1]:
            found.append(f"error PRECISION_CHANGED {s[5]} -> {o[5]}")
        if s[2] != o[2]:
            kind = "PERCENTAGE_CHANGED" if "%" in s[2] + o[2] else "UNIT_CHANGED"
            kind = "DATE_CHANGED" if s[2] in MONTHS and o[2] in MONTHS else kind
            found.append(f"error {kind} {s[5]} -> {o[5]}")
        if s[3] != o[3]:
            level = "warning" if "~" in (s[3] + o[3]) and "" in (s[3], o[3]) else "error"
            found.append(f"{level} OPERATOR_CHANGED {s[3] or '='} {s[5]} -> {o[3] or '='} {o[5]}")
    for k, s in enumerate(have):
        if not used[k] and not any(same(s, o) for o in new):
            found.append(f"warning VALUE_MISSING {s[5]}")
    known, kept = set(names), set(new_names)
    found += [f"error VALUE_ADDED {n}" for n in dict.fromkeys(new_names) if n not in known]
    found += [f"warning VALUE_MISSING {n}" for n in dict.fromkeys(names) if n not in kept]
    for name, words in (("NEGATION_DROP", NEGATIONS), ("HEDGE_DROP", HEDGES)):
        a, b = count(src, words), count(out, words)
        if b < a:
            found.append(f"warning {name} source {a}, output {b}")
    return found


if __name__ == "__main__":
    try:
        source, output = (open(p, encoding="utf-8", newline="").read() for p in sys.argv[1:3])
        assert len(sys.argv) == 3
    except (OSError, ValueError, AssertionError):
        print("use: acl_check.py SOURCE OUTPUT (two readable UTF-8 files)", file=sys.stderr)
        sys.exit(2)
    findings = compare(source, output)
    print(*findings, "verdict " + ("HOLD" if findings else "PASS"), "meaning UNASSESSED", sep="\n")
    sys.exit(1 if findings else 0)
