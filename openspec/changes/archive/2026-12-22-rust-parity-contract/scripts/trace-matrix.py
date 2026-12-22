#!/usr/bin/env python3
"""Check and (re)generate the rust-parity-contract traceability matrix.

Usage: trace-matrix.py [--write]   (run from the repo root)

Reads the active change specs while openspec/changes/rust-parity-contract/specs
exists; after archive it reads the canonical openspec/specs/rust-parity-*/spec.md
and writes the matrix to openspec/specs/rust-parity-traceability/spec.md.
"""
import os, re, sys, glob

ACTIVE_ROOT = 'openspec/changes/rust-parity-contract/specs'
CANONICAL_ROOT = 'openspec/specs'
ROOT = ACTIVE_ROOT if os.path.isdir(ACTIVE_ROOT) else CANONICAL_ROOT
files = sorted(glob.glob(f'{ROOT}/rust-parity-*/spec.md'))
if not files:
    sys.exit(f'ERROR no rust-parity specs found under {ROOT} (run from the repo root)')
req_re = re.compile(r'^### Requirement: (R-[A-Z]+-\d+) (.+)$', re.M)
test_re = re.compile(r'^- ((?:T|NG)-[A-Z]*-?\d+[a-z]?) · (.+?) · (.+)$')
errors, rows, all_tests = [], [], {}
registry_text = ''
for f in files:
    s = re.sub(r'<!-- matrix:start -->.*?<!-- matrix:end -->', '', open(f).read(), flags=re.S)
    registry_text += s
    parts = req_re.split(s)
    for i in range(1, len(parts), 3):
        rid, title, body = parts[i], parts[i + 1], parts[i + 2]
        body = re.split(r'^### Requirement:', body, flags=re.M)[0]
        m = re.search(r'^Status: (.+)$', body, re.M)
        status = m.group(1) if m else ''
        if not status: errors.append(f'{rid}: missing Status')
        if '#### Scenario:' not in body: errors.append(f'{rid}: no scenario')
        if not re.search(r'\bSHALL\b', body): errors.append(f'{rid}: no SHALL')
        ver = []
        m = re.search(r'^Verification:\n((?:- .*\n?)+)', body, re.M)
        if not m: errors.append(f'{rid}: missing Verification')
        else:
            for line in m.group(1).splitlines():
                t = test_re.match(line)
                if not t: errors.append(f'{rid}: bad verification line: {line}'); continue
                tid, st, desc = t.groups()
                if tid.startswith('NG-'):
                    if st != 'non-goal': errors.append(f'{rid}: {tid} status must be non-goal')
                else:
                    if not re.match(r'^(existing|planned #\d+|blocked #\d+ .+|retired)$', st):
                        errors.append(f'{rid}: {tid} bad status {st!r}')
                    area = rid.split('-')[1]
                    if not tid.startswith(f'T-{area}-'): errors.append(f'{rid}: {tid} wrong area')
                key = tid
                if key in all_tests and tid.startswith('T-') and all_tests[key] != (desc, st):
                    errors.append(f'{rid}: duplicate test ID {tid} with different content')
                all_tests[key] = (desc, st)
                ver.append(tid + ('' if tid.startswith('NG-') else f' ({st})'))
        if not ver: errors.append(f'{rid}: no test or non-goal')
        refs = sorted(set(re.findall(r'\b(D\d+a?|OQ-[A-Z]+-\d+|DIV-[A-Za-z0-9]+)\b', title + body)))
        rows.append((rid, title, status, ', '.join(refs) or '—', '; '.join(ver)))
# cross-reference checks
ngs = set(re.findall(r'^\| (NG-\d+) \|', registry_text, re.M))
for ng in set(re.findall(r'\b(NG-\d+)\b', registry_text)):
    if ng not in ngs: errors.append(f'{ng} cited but not in non-goals register')
oqs = set(re.findall(r'^\| (OQ-[A-Z]+-\d+) \|', registry_text, re.M))
for oq in set(re.findall(r'\b(OQ-[A-Z]+-\d+)\b', registry_text)):
    if oq not in oqs: errors.append(f'{oq} cited but not in open-question register')
reg = {m.group(1): m.group(0) for m in re.finditer(r'^\| (D\d+) \|.*$', registry_text, re.M)}
for d in [f'D{i}' for i in range(1, 11)]:
    if d not in reg: errors.append(f'{d} missing from register')
approved = sorted((d for d, l in reg.items() if 'OWNER APPROVED' in l), key=lambda d: int(d[1:]))
expected_approved = ['D1'] + [f'D{i}' for i in range(3, 11)]
if approved != expected_approved: errors.append(f'approved decisions must be exactly {expected_approved}, got {approved}')
if 'OWNER DIRECTIVE' not in reg.get('D2', '') or 'OWNER APPROVED' in reg.get('D2', ''):
    errors.append('D2 must be an OWNER DIRECTIVE (not OWNER APPROVED)')
for d, l in reg.items():
    if 'PENDING' in l or 'PROVISIONAL' in l: errors.append(f'{d} must not read PENDING or PROVISIONAL: every decision is approved or a directive')
if 'PROVISIONAL' in registry_text or re.search(r'\bPENDING\b', registry_text):
    errors.append('PROVISIONAL/PENDING wording is stale: all decisions D1-D10 are owner approved or a directive')
# no open question remains: OQ-JSON-1 is resolved by D8a, OQ-SAF-1 by D1a, OQ-SES-1 by D2a
dec04 = registry_text.split('### Requirement: R-DEC-04')[1].split('### Requirement:')[0]
open_part, _, resolved_part = dec04.partition('are RESOLVED and are kept only for traceability')
open_ids = set(re.findall(r'^\| (OQ-[A-Z]+-\d+) \|', open_part, re.M))
resolved_ids = set(re.findall(r'^\| (OQ-[A-Z]+-\d+) \|', resolved_part, re.M))
if open_ids:
    errors.append(f'R-DEC-04 open list must be empty (no open questions remain), got {sorted(open_ids)}')
if not re.search(r'^\| — \| No open questions remain \| — \|$', open_part, re.M):
    errors.append('R-DEC-04 must show an explicit empty open-question table row')
if resolved_ids != {'OQ-JSON-1', 'OQ-SAF-1', 'OQ-SES-1'}:
    errors.append(f'R-DEC-04 resolved list must be exactly OQ-JSON-1, OQ-SAF-1 and OQ-SES-1, got {sorted(resolved_ids)}')
if not re.search(r'^\| OQ-SES-1 \|.*RESOLVED by D2a', resolved_part, re.M):
    errors.append('OQ-SES-1 must be RESOLVED by D2a in the R-DEC-04 resolved list')
if not re.search(r'^\| OQ-SAF-1 \|.*RESOLVED by D1a', resolved_part, re.M):
    errors.append('OQ-SAF-1 must be RESOLVED by D1a in the R-DEC-04 resolved list')
if not re.search(r'^\| OQ-JSON-1 \|.*RESOLVED by D8a.*`\\u00xx`', resolved_part, re.M):
    errors.append('OQ-JSON-1 must be RESOLVED by D8a in the R-DEC-04 resolved list and state the `\\u00xx` escape')
if not re.search(r'^Status: NO OPEN QUESTIONS: OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 is RESOLVED by D1a, and OQ-SES-1 is RESOLVED by D2a', dec04, re.M):
    errors.append('R-DEC-04 status must say NO OPEN QUESTIONS with OQ-JSON-1 RESOLVED by D8a, OQ-SAF-1 by D1a, and OQ-SES-1 by D2a')
for tid in ('T-DEL-07c', 'T-DEL-07d'):
    if all_tests.get(tid, ('', ''))[1] != 'planned #14':
        errors.append(f'{tid} must be planned #14 (OQ-SES-1 is resolved by D2a)')
dec02 = registry_text.split('### Requirement: R-DEC-02')[1].split('### Requirement:')[0]
if re.search(r'\bOQ-[A-Z]+-\d+\b', dec02) or re.search(r'blocked #\d+ OQ-', registry_text):
    errors.append('R-DEC-02 and test statuses must not reference any OQ-* as a blocker (all resolved)')
if 'No open question remains' not in dec02: errors.append('R-DEC-02 must state that no open question remains')
for word in ('D8a', 'formal #8 tracker recording of D2–D10, D1a, D2a, and D8a', 'full contract sign-off', '#13 also depends on #9 and #12', '#14 also depends on #10 and #13'):
    if word not in dec02: errors.append(f'R-DEC-02 must state {word!r}')
for oq in ('OQ-SAF-1', 'OQ-JSON-1', 'OQ-SES-1'):
    if oq not in oqs: errors.append(f'{oq} must remain in the open-question register (open or resolved, for traceability)')
if all_tests.get('T-SAF-02d', ('', ''))[1] != 'planned #14':
    errors.append('T-SAF-02d must be planned #14 (OQ-SAF-1 is resolved by D1a)')
if all_tests.get('T-JSN-04b', ('', ''))[1] != 'planned #13':
    errors.append('T-JSN-04b must be planned #13 (OQ-JSON-1 is resolved by D8a)')
if any(st.startswith('blocked') for _, st in all_tests.values()):
    errors.append('no test may be blocked while no open question remains')
for tid, (desc, st) in all_tests.items():
    if st.startswith('blocked') and not re.search(r'OQ-[A-Z]+-\d+$', st):
        errors.append(f'{tid}: blocked status must name an open question (OQ-...), not an approved decision: {st!r}')
# post-cutover follow-ups (Rex, Windows) are non-goals only; no Phase 1 test may assert them
for ng in ('NG-10', 'NG-11'):
    if ng not in ngs: errors.append(f'{ng} (post-cutover follow-up) missing from non-goals register')
for tid, (desc, st) in all_tests.items():
    if tid.startswith('T-') and tid != 'T-DEC-06a' and re.search(r'\b(Rex|rex|Windows)\b', desc):
        errors.append(f'{tid}: Phase 1 test must not assert Rex or Windows behavior: {desc}')
if re.search(r'^\| (OQ|DIV)-REX', registry_text, re.M): errors.append('Rex open question or divergence rows are out of scope')
cited_ng = set(re.findall(r'^- (NG-\d+) ·', registry_text, re.M))
for ng in ('NG-10', 'NG-11'):
    if ng not in cited_ng: errors.append(f'{ng} is registered but no requirement cites it')
# D2a is the owner-approved clarification of D2 (OQ-SES-1 resolution); D2 stays the exact directive
d2a = re.search(r'^\| D2a \|.*$', registry_text, re.M)
if not d2a: errors.append('D2a clarification row missing from register')
elif 'OWNER CLARIFICATION' not in d2a.group(0) or 'OWNER APPROVED' in d2a.group(0) or 'OWNER DIRECTIVE' in d2a.group(0):
    errors.append('D2a must be an OWNER CLARIFICATION (not OWNER APPROVED or OWNER DIRECTIVE)')
# D2a prompt semantics: answering y creates the session, then attaches (or switches inside tmux); explicit --tmux stays detached
if d2a:
    for word in ('attach', 'switch', '--tmux', 'default no'):
        if word not in d2a.group(0): errors.append(f'D2a row must state {word!r} (prompt y attaches/switches; explicit --tmux detached)')
# D1a is the owner-approved clarification of D1 (OQ-SAF-1 resolution); D1 stays OWNER APPROVED and is about -y only
d1a = re.search(r'^\| D1a \|.*$', registry_text, re.M)
if not d1a: errors.append('D1a clarification row missing from register')
elif 'OWNER CLARIFICATION' not in d1a.group(0) or 'OWNER APPROVED' in d1a.group(0) or 'OWNER DIRECTIVE' in d1a.group(0):
    errors.append('D1a must be an OWNER CLARIFICATION (not OWNER APPROVED or OWNER DIRECTIVE)')
if d1a:
    for word in ('Abandon this worktree anyway?', 'default no', '`y`/`yes`', 'empty answer', 'end of input', '`-y` alone', '`-f` is explicit force', 'not recorded on #8'):
        if word not in d1a.group(0): errors.append(f'D1a row must state {word!r}')
if 'D1a' not in reg.get('D1', '') or 'not authorize abandoning' not in reg.get('D1', ''):
    errors.append('D1 row must say -y does not authorize abandoning risky work and point to D1a for the interactive confirmation')
saf01 = registry_text.split('### Requirement: R-SAF-01')[1].split('### Requirement:')[0]
for word in ('does not authorize abandoning risky work', 'D1a', '`-f` remains the explicit force'):
    if word not in saf01: errors.append(f'R-SAF-01 must state {word!r}')
saf02 = registry_text.split('### Requirement: R-SAF-02')[1].split('### Requirement:')[0]
for word in ('Abandon this worktree anyway?', 'D1a', 'default no', '`y`/`yes`', 'empty answer', 'end of input', 'Close aborted.', '`-f` is explicit force'):
    if word not in saf02: errors.append(f'R-SAF-02 must state {word!r}')
if not re.search(r'T-SAF-02d · planned #14 · .*Abandon this worktree anyway\?.*(`n`, `no`, an empty answer, and end of input abort)', saf02):
    errors.append('T-SAF-02d must cover the Abandon prompt: y/yes proceed; n/no/empty/EOF abort')
if not re.search(r'^\| OQ-SAF-1 \|.*Abandon this worktree anyway\?', resolved_part, re.M):
    errors.append('OQ-SAF-1 resolution must state the retained Abandon this worktree anyway? prompt')
d2_row = reg.get('D2', '')
if 'not recorded on #8' not in d2_row or '(recorded;' in d2_row:
    errors.append('D2 status must say it is not recorded on #8 (recorded in this contract only), never a bare "recorded"')
del07 = registry_text.split('### Requirement: R-DEL-07')[1].split('### Requirement:')[0]
for word in ('tmux attach-session', 'tmux switch-client', 'stays detached'):
    if word not in del07: errors.append(f'R-DEL-07 must state {word!r}')
if not re.search(r'T-DEL-07d · planned #14 · .*attaches.*switches', del07):
    errors.append('T-DEL-07d must assert that prompt y attaches (or switches when TMUX is set)')
if not re.search(r'^\| DIV-D2 \|.*attaches or switches', registry_text, re.M):
    errors.append('DIV-D2 must state that the prompt y attaches or switches')
if not re.search(r'^\| OQ-SES-1 \|.*attaches to it', resolved_part, re.M):
    errors.append('OQ-SES-1 resolution must state that prompt y attaches')
tty04 = registry_text.split('### Requirement: R-TTY-04')[1].split('### Requirement:')[0]
if 'attaches or switches' not in tty04: errors.append('R-TTY-04 must state that the session prompt y attaches or switches')
# D8a is the owner-approved clarification of D8 (OQ-JSON-1 resolution); D8 stays OWNER APPROVED
d8a = re.search(r'^\| D8a \|.*$', registry_text, re.M)
if not d8a: errors.append('D8a clarification row missing from register')
elif 'OWNER CLARIFICATION' not in d8a.group(0) or 'OWNER APPROVED' in d8a.group(0) or 'OWNER DIRECTIVE' in d8a.group(0):
    errors.append('D8a must be an OWNER CLARIFICATION (not OWNER APPROVED or OWNER DIRECTIVE)')
if d8a:
    for word in ('`\\\\`', '`\\"`', '`\\t`', '`\\r`', '`\\n`', 'U+0000 through U+001F', '`\\u00xx`', 'lowercase', 'valid JSON', 'original value', 'not recorded on #8'):
        if word not in d8a.group(0): errors.append(f'D8a row must state {word!r}')
jsn04 = registry_text.split('### Requirement: R-JSN-04')[1].split('### Requirement:')[0]
for word in ('`\\\\`, `\\"`, `\\t`, `\\r`, `\\n`', 'U+0000 through U+001F', '`\\u00xx`', 'lowercase', 'original value', 'DIV-D8a', 'D8a', 'OWNER CLARIFICATION'):
    if word not in jsn04: errors.append(f'R-JSN-04 must state {word!r}')
if 'OPEN' in jsn04 or 'OQ-' in jsn04.split('Verification:')[1]:
    errors.append('R-JSN-04 must not be OPEN or blocked on an open question')
if not re.search(r'T-JSN-04b · planned #13 · .*U\+0000.*U\+001F.*valid JSON.*\\u00xx.*round trip', jsn04):
    errors.append('T-JSN-04b must cover all remaining control values with valid JSON, lowercase \\u00xx escapes, and round-trip parse')
if not re.search(r'^\| DIV-D8a \|.*raw.*\\u00xx', registry_text, re.M):
    errors.append('DIV-D8a must state that the shell emits control characters raw and Rust encodes them as \\u00xx')
div_d8a = re.search(r'^\| DIV-D8a \|.*$', registry_text, re.M)
if div_d8a:
    for word in ('only `\\\\ \\" \\t \\r`', 'raw', 'embedded newline', 'NUL', 'T-JSN-04b', 'T-JSN-04c'):
        if word not in div_d8a.group(0): errors.append(f'DIV-D8a must state {word!r}')
if not re.search(r'T-JSN-04c · planned #10 · shell oracle characterization.*raw.*newline.*NUL', jsn04):
    errors.append('T-JSN-04c must be planned #10 and characterize raw non-newline controls, newline loss/splitting, and NUL impossibility')
if 'Use the canonical short JSON escapes' not in (d8a.group(0) if d8a else ''):
    errors.append('D8a must describe the short escapes as the contract canonical forms, not current shell behavior')
dec01 = registry_text.split('### Requirement: R-DEC-01')[1].split('### Requirement:')[0]
for word in ('D8a', 'OQ-JSON-1 is RESOLVED by D8a', 'No open questions remain'):
    if word not in dec01: errors.append(f'R-DEC-01 must state {word!r}')
dec05 = registry_text.split('### Requirement: R-DEC-05')[1].split('### Requirement:')[0]
for word in ('D8a', 'No open question remains', 'formal #8 tracker recording of D2–D10, D1a, D2a, and D8a', 'full contract sign-off', 'no open questions remain'):
    if word not in dec05: errors.append(f'R-DEC-05 must state {word!r}')
if 'until the owner makes a decision' not in dec04 or 'separate step (R-DEC-05)' not in dec04:
    errors.append('R-DEC-04 must say questions stay open until the owner decides, with #8 recording a separate step (R-DEC-05)')
for d in set(re.findall(r'OWNER APPROVED \((D\d+)\b', registry_text)):
    if 'OWNER APPROVED' not in reg.get(d, ''): errors.append(f'{d} labelled OWNER APPROVED in a requirement but not in the register')
bats = open('test/wto.bats').read()
for tid, (desc, st) in all_tests.items():
    if st == 'existing':
        m = re.match(r'"([^"]+)"', desc)
        if not m or f'@test "{m.group(1)}"' not in bats:
            errors.append(f'{tid}: existing test name not found in test/wto.bats: {desc}')

lines = ['| Requirement | Title | Status | Decisions / open items | Verification |', '|---|---|---|---|---|']
for rid, title, status, refs, ver in rows:
    esc = lambda x: x.replace('|', '\\|')
    lines.append(f'| {rid} | {esc(title)} | {esc(status)} | {refs} | {ver} |')
matrix = '\n'.join(lines)

tp = f'{ROOT}/rust-parity-traceability/spec.md'
t = open(tp).read()
pat = re.compile(r'<!-- matrix:start -->.*?<!-- matrix:end -->', re.S)
new = f'<!-- matrix:start -->\n{matrix}\n<!-- matrix:end -->'
if '--write' in sys.argv:
    # idempotent: statuses of TRC rows don't depend on the matrix text
    open(tp, 'w').write(pat.sub(lambda m: new, t))
elif pat.search(t).group(0) != new:
    errors.append('matrix out of date (run with --write)')
for e in errors: print('ERROR', e)
print(f'{len(rows)} requirements, {len(all_tests)} verification IDs, {len(errors)} errors')
sys.exit(1 if errors else 0)
