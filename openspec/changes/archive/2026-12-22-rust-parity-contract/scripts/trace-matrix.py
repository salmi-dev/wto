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
        refs = sorted(set(re.findall(r'\b(D\d+|OQ-[A-Z]+-\d+|DIV-[A-Z0-9]+)\b', title + body)))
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
# the residual open questions stay open with no inferred answer
for oq in ('OQ-SES-1', 'OQ-SAF-1', 'OQ-JSON-1'):
    if oq not in oqs: errors.append(f'{oq} must remain in the open-question register')
if not re.search(r'^Status: OPEN\.$', registry_text.split('### Requirement: R-DEC-04')[1].split('### Requirement:')[0], re.M):
    errors.append('R-DEC-04 open questions must stay OPEN')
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
