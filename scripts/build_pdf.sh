#!/usr/bin/env bash
# Build rust-mastery-curriculum.pdf from the curriculum markdown.
#
# Requirements: pandoc (3.x), Google Chrome (headless), python3. No LaTeX needed.
# Usage: scripts/build_pdf.sh            (from anywhere)
# Env overrides: PANDOC=/path/to/pandoc CHROME=/path/to/chrome
#
# Pipeline: markdown files -> build/combined.md (python preprocess)
#           -> build/curriculum.html (pandoc, standalone HTML5 + TOC + build/style.css)
#           -> rust-mastery-curriculum.pdf (headless Chrome print-to-pdf)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="$ROOT/build"
OUT="$ROOT/rust-mastery-curriculum.pdf"
PANDOC="${PANDOC:-$(command -v pandoc || echo /opt/homebrew/bin/pandoc)}"
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"

[ -x "$PANDOC" ] || { echo "pandoc not found ($PANDOC)" >&2; exit 1; }
[ -x "$CHROME" ] || { echo "Chrome not found ($CHROME)" >&2; exit 1; }

mkdir -p "$BUILD"

# ---------------------------------------------------------------------------
# 1. Stylesheet
# ---------------------------------------------------------------------------
cat > "$BUILD/style.css" <<'CSS'
@page {
  size: A4;
  margin: 18mm 16mm 20mm 16mm;
  @bottom-center {
    content: counter(page);
    font-family: "Helvetica Neue", Helvetica, Arial, sans-serif;
    font-size: 8.5pt;
    color: #777;
  }
}
@page cover {
  margin: 0;
  @bottom-center { content: none; }
}

html { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
body {
  font-family: Charter, "Iowan Old Style", Georgia, "Times New Roman", serif;
  font-size: 10.5pt;
  line-height: 1.45;
  color: #1d1d1f;
  margin: 0;
  padding: 0;
  max-width: none;
  hyphens: auto;
  orphans: 3;
  widows: 3;
}

/* ---------- cover ---------- */
.cover {
  page: cover;
  height: 297mm;
  box-sizing: border-box;
  padding: 70mm 22mm 0 22mm;
  background: linear-gradient(160deg, #2b1a12 0%, #5a2d17 55%, #b7410e 100%);
  color: #fff;
  break-after: page;
  font-family: "Helvetica Neue", Helvetica, Arial, sans-serif;
}
.cover .kicker { font-size: 12pt; letter-spacing: 0.25em; text-transform: uppercase; opacity: 0.8; }
.cover h1.cover-title {
  font-size: 40pt; line-height: 1.1; margin: 8mm 0 4mm 0; border: none; color: #fff;
  break-before: avoid; padding: 0;
}
.cover .subtitle { font-size: 18pt; font-weight: 300; opacity: 0.95; margin-bottom: 20mm; }
.cover .meta { font-size: 11pt; opacity: 0.85; line-height: 1.7; }
.cover .rule { width: 40mm; height: 3px; background: #f4a261; margin: 10mm 0; }

/* ---------- TOC ---------- */
nav#TOC { break-after: page; font-family: "Helvetica Neue", Helvetica, Arial, sans-serif; font-size: 9.5pt; }
nav#TOC::before {
  content: "Contents"; display: block; font-size: 22pt; font-weight: 700;
  color: #b7410e; margin-bottom: 4mm; border-bottom: 2px solid #b7410e; padding-bottom: 2mm;
}
nav#TOC ul { list-style: none; padding-left: 0; margin: 0; }
nav#TOC > ul > li { margin-top: 2.2mm; font-weight: 600; break-inside: avoid; }
nav#TOC ul ul { padding-left: 6mm; font-weight: 400; }
nav#TOC ul ul li { margin: 0.4mm 0; }
nav#TOC a { color: #1d1d1f; text-decoration: none; }

/* ---------- headings ---------- */
h1, h2, h3, h4, h5, h6 {
  font-family: "Helvetica Neue", Helvetica, Arial, sans-serif;
  line-height: 1.2;
  break-after: avoid;
  page-break-after: avoid;
  break-inside: avoid;
}
h1 {
  font-size: 22pt; color: #b7410e; margin: 0 0 5mm 0;
  padding-bottom: 2mm; border-bottom: 2px solid #b7410e;
}
h2 { font-size: 15pt; color: #3a2418; margin: 7mm 0 3mm 0; padding-bottom: 1mm; border-bottom: 1px solid #e3d5cc; }
h3 { font-size: 12.5pt; color: #3a2418; margin: 5mm 0 2mm 0; }
h4 { font-size: 11pt; margin: 4mm 0 1.5mm 0; }
h5, h6 { font-size: 10.5pt; margin: 3mm 0 1mm 0; }
.pagebreak { break-before: page; page-break-before: always; height: 0; }
.pagebreak + h1, .pagebreak + h2 { margin-top: 0; }

p { margin: 0 0 2.4mm 0; }
a { color: #9c3a0c; text-decoration: none; }
strong { color: #111; }
blockquote {
  margin: 3mm 0; padding: 2mm 4mm; border-left: 3px solid #e0a07a;
  background: #fbf5f1; color: #333;
}
blockquote p:last-child { margin-bottom: 0; }
hr { border: none; border-top: 1px solid #e3d5cc; margin: 5mm 0; }
ul, ol { padding-left: 6mm; margin: 0 0 2.4mm 0; }
li { margin: 0.6mm 0; }
li > p { margin-bottom: 1mm; }
input[type="checkbox"] { margin: 0 1.5mm 0 0; vertical-align: -1px; }

/* ---------- code ---------- */
code, pre, kbd {
  font-family: "SF Mono", Menlo, "JetBrains Mono", Consolas, "DejaVu Sans Mono", monospace;
}
code { font-size: 8.7pt; background: #f4f1ee; padding: 0.1em 0.3em; border-radius: 3px; overflow-wrap: anywhere; }
pre, div.sourceCode {
  font-size: 8.5pt;
  line-height: 1.38;
  background: #f7f5f2;
  border: 1px solid #e6dfd8;
  border-left: 3px solid #d9a07c;
  border-radius: 3px;
}
div.sourceCode { margin: 2mm 0 3mm 0; overflow: visible; }
div.sourceCode pre { border: none; background: transparent; margin: 0; }
pre { padding: 2.2mm 3mm; margin: 2mm 0 3mm 0; white-space: pre-wrap; word-wrap: break-word; overflow-wrap: anywhere; overflow: visible; }
pre code, div.sourceCode code {
  font-size: inherit; background: none; padding: 0; border-radius: 0;
  white-space: pre-wrap !important; word-wrap: break-word; overflow-wrap: anywhere;
}
pre > code.sourceCode > span { display: inline; padding-left: 0 !important; text-indent: 0 !important; }
code, pre, kbd, .path { hyphens: manual; -webkit-hyphens: manual; }
pre > code.sourceCode { white-space: pre-wrap !important; }
pre.wide, div.sourceCode.wide { font-size: 7pt; }
/* Small code blocks stay on one page; long ones may split. */
pre.small, div.sourceCode.small { break-inside: avoid; page-break-inside: avoid; }
pre, div.sourceCode { orphans: 4; widows: 4; }

/* ---------- answer boxes (former <details>) ---------- */
div.answer {
  margin: 2.5mm 0 4mm 0;
  padding: 2mm 3.5mm 1mm 3.5mm;
  border: 1px solid #b9d3c2;
  border-left: 4px solid #3f8f5f;
  background: #f3f9f5;
  border-radius: 3px;
}
div.answer-label {
  font-family: "Helvetica Neue", Helvetica, Arial, sans-serif;
  font-size: 8pt; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;
  color: #2f6e48; margin-bottom: 1.5mm; break-after: avoid;
}
div.answer-label p { margin: 0; display: inline; }
div.answer-label code { text-transform: none; letter-spacing: 0; }
div.answer pre, div.answer div.sourceCode { background: #fff; }

/* ---------- tables ---------- */
table {
  border-collapse: collapse; width: 100%; margin: 2mm 0 4mm 0;
  font-size: 9pt; line-height: 1.3; break-inside: auto;
}
thead { display: table-header-group; }
tr { break-inside: avoid; page-break-inside: avoid; }
th, td { border: 1px solid #cfc4bb; padding: 1.2mm 2mm; vertical-align: top; text-align: left; }
th { background: #efe6df; font-family: "Helvetica Neue", Helvetica, Arial, sans-serif; font-weight: 600; }
tbody tr:nth-child(even) td { background: #faf7f5; }
td code, th code { font-size: 8pt; }

/* ---------- misc ---------- */
.path { font-family: "SF Mono", Menlo, monospace; font-size: 8.7pt; color: #555; }
div.exindex td:first-child { white-space: nowrap; }
div.exindex td:first-child code { font-size: 7.8pt; }
div.exindex table { font-size: 8.8pt; }
img { max-width: 100%; }
CSS

# ---------------------------------------------------------------------------
# 2. Combine + preprocess markdown
# ---------------------------------------------------------------------------
python3 -I - "$ROOT" "$BUILD" <<'PY'
import os, re, sys, glob, datetime

root, build = sys.argv[1], sys.argv[2]
modules = sorted(d for d in os.listdir(os.path.join(root, "modules"))
                 if re.match(r"\d\d-", d) and os.path.isdir(os.path.join(root, "modules", d)))

# ---- document parts: (relpath, key, role) -------------------------------
parts = [("README.md", "readme", "top"), ("ROADMAP.md", "roadmap", "top")]
for m in modules:
    n = m[:2]
    for f, role in (("README.md", "mod-readme"), ("drills.md", "mod-sub"), ("project.md", "mod-sub")):
        p = f"modules/{m}/{f}"
        if os.path.exists(os.path.join(root, p)):
            key = f"module-{n}" if f == "README.md" else f"module-{n}-{f[:-3]}"
            parts.append((p, key, role))
# extra projects: index as a top-level chapter, each project one level below it
if os.path.exists(os.path.join(root, "projects", "README.md")):
    parts.append(("projects/README.md", "projects", "top"))
    for f in sorted(glob.glob(os.path.join(root, "projects", "[0-9][0-9]-*.md"))):
        rel = "projects/" + os.path.basename(f)
        parts.append((rel, "project-" + os.path.basename(f)[:2], "mod-sub"))
# design reference: index as a top-level chapter, each document one level below it
if os.path.exists(os.path.join(root, "design", "README.md")):
    parts.append(("design/README.md", "design", "top"))
    for f in sorted(glob.glob(os.path.join(root, "design", "[0-9][0-9]-*.md"))):
        parts.append(("design/" + os.path.basename(f), "design-" + os.path.basename(f)[:2], "mod-sub"))
parts += [("CHEATSHEET.md", "cheatsheet", "top"), ("PROGRESS.md", "progress", "top")]
key_of = {p: k for p, k, _ in parts}

def slug(text):
    """Approximate pandoc's auto_identifiers algorithm."""
    t = re.sub(r"\{#[^}]*\}\s*$", "", text)
    t = re.sub(r"`|\*|_(?=\W)|(?<=\W)_", "", t)
    t = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", t)
    t = t.lower()
    t = "".join(c for c in t if c.isalnum() or c in " _-.")
    t = re.sub(r"\s+", "-", t.strip())
    t = re.sub(r"^[^a-z]+", "", t)
    return t or "section"

FENCE = re.compile(r"^(\s*)(`{3,}|~{3,})")

def split_fences(lines):
    """Yield (line, in_code) pairs."""
    fence = None
    for ln in lines:
        m = FENCE.match(ln)
        if fence is None and m:
            fence = m.group(2)
            yield ln, True
            continue
        if fence is not None:
            if m and m.group(2)[0] == fence[0] and len(m.group(2)) >= len(fence) and ln.strip() == m.group(2):
                fence = None
            yield ln, True
            continue
        yield ln, False

# ---- pass 1: collect anchor targets (file -> set(anchor)) ---------------
LINK = re.compile(r"(?<!\!)\[((?:[^\[\]]|\[[^\]]*\])*)\]\(([^)\s]+)\)")
anchors = {}
def resolve(src, target):
    """Return (kind, value): ('anchor', '#id') | ('text', None) | ('keep', None)."""
    if re.match(r"^(https?:|mailto:)", target):
        return ("keep", None)
    path, _, frag = target.partition("#")
    if path == "":
        dest = src
    else:
        dest = os.path.normpath(os.path.join(os.path.dirname(src), path))
    if dest in key_of:
        if frag:
            anchors.setdefault(dest, set()).add(frag)
            return ("anchor", f"#{key_of[dest]}--{frag}")
        return ("anchor", f"#{key_of[dest]}")
    return ("text", None)

texts = {}
for p, _, _ in parts:
    with open(os.path.join(root, p), encoding="utf-8") as fh:
        texts[p] = fh.read().splitlines()
    for ln, code in split_fences(texts[p]):
        if not code:
            for mm in LINK.finditer(ln):
                resolve(p, mm.group(2))

# ---- pass 2: transform each file ----------------------------------------
HEAD = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
DET_OPEN = re.compile(r"^(\s*)(.*?)<details[^>]*>\s*(?:<summary>(.*?)</summary>)?(.*)$")

def fix_links(ln, src):
    def rep(mm):
        text, target = mm.group(1), mm.group(2)
        kind, val = resolve(src, target)
        if kind == "keep":
            return mm.group(0)
        if kind == "anchor":
            return f"[{text}]({val})"
        # relative file link -> plain text path
        clean = text.strip("`")
        if clean == target or clean.rstrip("/") == target.rstrip("/"):
            return f"`{target}`"
        return f"{text} (`{target}`)"
    return LINK.sub(rep, ln)

def escape_table_code_pipes(ln):
    """In table rows, a '|' inside `code` must be escaped or GFM splits the cell."""
    if not ln.lstrip().startswith("|"):
        return ln
    out, i, tick = [], 0, 0
    while i < len(ln):
        if ln[i] == "`":
            j = i
            while j < len(ln) and ln[j] == "`":
                j += 1
            run = j - i
            tick = 0 if tick == run else (run if tick == 0 else tick)
            out.append(ln[i:j]); i = j; continue
        if ln[i] == "|" and tick and (i == 0 or ln[i - 1] != "\\"):
            out.append("\\|")
        else:
            out.append(ln[i])
        i += 1
    return "".join(out)

def answer_open(indent, label):
    label = (label or "Answer").strip()
    return [f'{indent}<div class="answer">', "",
            f'{indent}<div class="answer-label">', "", f"{indent}{label}", "",
            f"{indent}</div>", ""]

def transform(p, key, role):
    out = []
    first_h1_done = False
    det_indent = []
    want = anchors.get(p, set())
    lines = texts[p]
    for ln, code in split_fences(lines):
        if code:
            # "```rust,ignore" -> "```rust" so pandoc highlights it
            ln = re.sub(r"^(\s*(?:`{3,}|~{3,})\s*)([A-Za-z0-9_+-]+),[^\s`]*\s*$", r"\1\2", ln)
            out.append(ln)
            continue
        ln = escape_table_code_pipes(fix_links(ln, p))
        # raw <code>..</code>: stop markdown from reading * or _ inside as emphasis
        ln = re.sub(r"<code>(.*?)</code>", lambda m: "<code>" + m.group(1).replace("*", "&#42;").replace("_", "&#95;") + "</code>", ln)
        hm = HEAD.match(ln)
        if hm:
            level, text = len(hm.group(1)), hm.group(2)
            ids = []
            if level == 1 and not first_h1_done:
                ids.append(key)
                first_h1_done = True
            s = slug(text)
            if s in want:
                ids.append(f"{key}--{s}")
            if role == "top":
                new = level
            elif role == "mod-readme":
                new = level if level == 1 else min(level + 1, 6)
            else:  # drills / project
                new = min(level + 1, 6)
            attr = ""
            if ids:
                attr = " {#" + ids[0] + "}"
                # extra ids become empty spans so every anchor resolves
                text = "".join(f'<span id="{i}"></span>' for i in ids[1:]) + text
            out.append("#" * new + " " + text + attr)
            if role == "mod-readme" and level == 1 and ids and ids[0] == key:
                out += ["", "## Lesson {#" + key + "-lesson}"]
            continue
        # <details>/<summary> -> always-visible answer box
        while "<details" in ln:
            dm = DET_OPEN.match(ln)
            if not dm:
                break
            indent, before, label, rest = dm.groups()
            if before.strip():
                out.append(indent + before)
            ind = indent if not before.strip() else indent + "   "
            det_indent.append(ind)
            out += answer_open(ind, label)
            ln = ind + rest.strip() if rest.strip() else ""
            if not ln:
                break
        if "<summary>" in ln:  # summary on its own line after <details>
            sm = re.match(r"^\s*<summary>(.*?)</summary>(.*)$", ln)
            if sm and out[-1] == "" and out[-3].strip() == "Answer":
                out[-3] = (det_indent[-1] if det_indent else "") + sm.group(1)
                ln = sm.group(2)
        if "</details>" in ln:
            pieces = ln.split("</details>")
            for i, piece in enumerate(pieces):
                if piece.strip():
                    out.append(piece if i == 0 else (det_indent[-1] if det_indent else "") + piece.strip())
                if i < len(pieces) - 1:
                    ind = det_indent.pop() if det_indent else ""
                    out += ["", f"{ind}</div>", ""]
            continue
        out.append(ln)
    if det_indent:
        print(f"warning: unclosed <details> in {p}", file=sys.stderr)
    return out

# ---- exercise index appendix --------------------------------------------
def doc_header(path):
    docs = []
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            if ln.startswith("//!"):
                docs.append(ln[3:].rstrip("\n")[1:] if ln[3:4] == " " else ln[3:].rstrip("\n"))
            elif docs or ln.strip():
                if not ln.startswith("//!") and docs:
                    break
    return docs

def para(docs, label):
    for i, d in enumerate(docs):
        if d.startswith(f"**{label}:**"):
            buf = [d[len(label) + 5:].strip()]
            for d2 in docs[i + 1:]:
                if not d2.strip() or re.match(r"^\*\*[A-Z][^*]*:\*\*", d2):
                    break
                buf.append(d2.strip())
            return " ".join(buf).strip()
    return ""

def first_sentence(s, limit=260):
    m = re.search(r"(?<=[.!?])\s+(?=[A-Z(*`])", s)
    if m and m.start() > 25:
        s = s[:m.start()]
    if len(s) > limit:
        cut = s[:limit].rsplit(" ", 1)[0]
        if cut.count("`") % 2:
            cut += "`"
        s = cut + " …"
    return s

def cell(s):
    return s.replace("|", "\\|")

idx = ["", '<div class="pagebreak"></div>', "", "# Appendix A — Exercise index {#appendix-exercise-index}", "",
       "Every exercise file in `modules/NN-*/exercises/src/`, with its one-line goal (from the file's `//!` "
       "doc comment). Run one with `cargo test -p mNN-exercises exNN`. Reference solutions live only in each "
       "module's `solutions/` directory, deliberately not reproduced in this book: attempt first, peek last.", ""]
total = 0
for m in modules:
    files = sorted(glob.glob(os.path.join(root, "modules", m, "exercises", "src", "ex*.rs")))
    if not files:
        continue
    mtitle = None
    for ln in texts.get(f"modules/{m}/README.md", []):
        if ln.startswith("# "):
            mtitle = ln[2:].strip()
            break
    idx += [f"## {mtitle or m} — exercises", "", '<div class="exindex">', "", "| File | Exercise | Goal |", "|:--|:--|:----------|"]
    for f in files:
        docs = doc_header(f)
        title = next((d[2:].strip() for d in docs if d.startswith("# ")), os.path.basename(f))
        title = re.sub(r"^(ex\d+|Exercise \d+)\s*[:—–-]+\s*", "", title)
        diff = para(docs, "Difficulty")
        if diff and "★" not in title:
            title += f" ({diff.split()[0]})" if diff.split() else ""
        goal = para(docs, "Goal") or para(docs, "Concepts") or ""
        idx.append(f"| `{os.path.basename(f)}` | {cell(title)} | {cell(first_sentence(goal))} |")
        total += 1
    idx += ["", "</div>", ""]
print(f"exercise index: {total} exercises", file=sys.stderr)

# ---- assemble ------------------------------------------------------------
combined = []
for p, key, role in parts:
    combined += ["", '<div class="pagebreak"></div>', ""]
    combined += transform(p, key, role)
    combined.append("")
combined += idx

with open(os.path.join(build, "combined.md"), "w", encoding="utf-8") as fh:
    fh.write("\n".join(combined) + "\n")

today = datetime.date.today().strftime("%B %Y")
cover = f"""<section class="cover">
<div class="kicker">A practice-first curriculum</div>
<h1 class="cover-title">Rust Mastery: From Zero to Elite</h1>
<div class="subtitle">A Deep, Practice-First Curriculum</div>
<div class="rule"></div>
<div class="meta">{len(modules)} modules &middot; exercises &middot; drills &middot; projects &middot; six capstones<br>
Roadmap, cheat sheet, progress tracker and exercise index included<br>
Built {today}</div>
</section>
"""
with open(os.path.join(build, "cover.html"), "w", encoding="utf-8") as fh:
    fh.write(cover)
PY

# ---------------------------------------------------------------------------
# 3. Markdown -> HTML
# ---------------------------------------------------------------------------
HL_FLAG="--syntax-highlighting=tango"
"$PANDOC" --help 2>/dev/null | grep -q -- '--syntax-highlighting' || HL_FLAG="--highlight-style=tango"

"$PANDOC" "$BUILD/combined.md" \
  --from=gfm+attributes-tex_math_dollars-tex_math_gfm \
  --to=html5 --standalone \
  --toc --toc-depth=2 \
  $HL_FLAG \
  --metadata pagetitle="Rust Mastery: From Zero to Elite — A Deep, Practice-First Curriculum" \
  --metadata lang=en \
  --css=style.css \
  --include-before-body="$BUILD/cover.html" \
  --output="$BUILD/curriculum.html" 2> "$BUILD/pandoc.log" || { cat "$BUILD/pandoc.log" >&2; exit 1; }

# Tag small code blocks (<= 30 lines) so CSS keeps them on one page.
python3 -I - "$BUILD/curriculum.html" <<'PY'
import re, sys, html as htmllib
path = sys.argv[1]
html = open(path, encoding="utf-8").read()
def tag(m):
    block = m.group(0)
    text = htmllib.unescape(re.sub(r"<[^>]+>", "", block))
    width = max((len(l) for l in text.split("\n")), default=0)
    if width > 100:
        block = re.sub(r'^<(div|pre)( class=")?', lambda m: f'<{m.group(1)} class="wide ' if m.group(2) else f'<{m.group(1)} class="wide"', block, count=1)
    if block.count("\n") <= 30:
        block = re.sub(r'^<(div|pre) class="', r'<\1 class="small ', block, count=1) if 'class="' in block[:40] \
            else re.sub(r"^<pre", '<pre class="small"', block, count=1)
    return block
html = re.sub(r'<div class="sourceCode"[^>]*>.*?</pre></div>', tag, html, flags=re.S)
html = re.sub(r'<pre(?: class="(?![^"]*sourceCode)[^"]*")?>(?:(?!</pre>).)*</pre>', tag, html, flags=re.S)
# report unresolved internal anchors
ids = set(re.findall(r'\sid="([^"]+)"', html))
bad = sorted({h for h in re.findall(r'href="#([^"]+)"', html) if h not in ids})
if bad:
    print("warning: unresolved anchors: " + ", ".join(bad), file=sys.stderr)
open(path, "w", encoding="utf-8").write(html)
PY

# ---------------------------------------------------------------------------
# 4. HTML -> PDF
# ---------------------------------------------------------------------------
TMPPROFILE="$(mktemp -d)"
trap 'rm -rf "$TMPPROFILE"' EXIT
"$CHROME" --headless --disable-gpu --no-sandbox --user-data-dir="$TMPPROFILE" \
  --no-pdf-header-footer --run-all-compositor-stages-before-draw --virtual-time-budget=20000 \
  --print-to-pdf="$OUT" "file://$BUILD/curriculum.html" 2> "$BUILD/chrome.log" >/dev/null || {
    cat "$BUILD/chrome.log" >&2; exit 1; }

PAGES="$(python3 -I -c 'import re,sys; d=open(sys.argv[1],"rb").read(); print(len(re.findall(rb"/Type\s*/Page[^s]", d)))' "$OUT")"
echo "Wrote $OUT ($PAGES pages)"
