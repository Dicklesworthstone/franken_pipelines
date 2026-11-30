#!/usr/bin/env python3
"""Dispatch bead-polishing briefs to the review panes, one batch per fresh agent context.

Usage: polish_dispatch.py --round=N [--working=<pane>:<batch> ...] [--retire=<pane> ...] [--skip=Bnn,Bnn]

Briefs are read from planning/beads/polish/PR<N>/briefs/pr<N>_Bnn.txt. Codex panes (0-2) take the shared queue.
The agy pane (3) takes its own queue and never takes B10. A pane that hits a quota error is retired and its batch
goes back to the front of the queue; the other family's queue absorbs a retired family's batches. The script
exits when every batch is done, or when no live pane can take the remaining work. It logs to
planning/beads/polish/PR<N>/dispatch.log, and the worker's own DONE line is the completion signal.
"""
import datetime
import re
import subprocess
import sys
import time

ROOT = '/Users/jemanuel/projects/franken_pipelines'
S = 'franken_pipelines--review'
PANES = {0: 'cod', 1: 'cod', 2: 'cod', 3: 'agy'}
FATAL = re.compile(r"(Individual quota reached|hit your usage limit|usage limit reached|You've reached your|"
                   r"exceeded your (current )?quota|out of credits|weekly limit reached)", re.I)
TIMEOUT_S = 5 * 3600
POLL_S = 60

N = None
working = []
retired = []
skipped = []
for a in sys.argv[1:]:
    if a.startswith('--round='):
        N = int(a.split('=', 1)[1])
    elif a.startswith('--working='):
        wp, wb = a.split('=', 1)[1].split(':')
        working.append((int(wp), wb))
    elif a.startswith('--skip='):
        skipped = a.split('=', 1)[1].split(',')
    elif a.startswith('--retire='):
        retired.append(int(a.split('=', 1)[1]))
if N is None:
    sys.exit('usage: polish_dispatch.py --round=N [--working=<pane>:<batch> ...]')
TAG = f'PR{N}'
LOG = f'{ROOT}/planning/beads/polish/{TAG}/dispatch.log'
Q = {'agy': ['B01', 'B04', 'B07'], 'cod': ['B02', 'B03', 'B05', 'B06', 'B08', 'B09', 'B10']}


def log(msg):
    line = f'{datetime.datetime.now():%Y-%m-%d %H:%M:%S} {msg}'
    with open(LOG, 'a') as f:
        f.write(line + '\n')
    print(line, flush=True)


def tmux(*a):
    return subprocess.run(['tmux', *a], capture_output=True, text=True).stdout


def capture(p, lines=400):
    return tmux('capture-pane', '-p', '-J', '-S', f'-{lines}', '-t', f'{S}:0.{p}')


def keys(p, *k):
    tmux('send-keys', '-t', f'{S}:0.{p}', *k)


def send(p, text):
    keys(p, '-l', text)
    time.sleep(1.5)
    keys(p, 'Enter')


def prompt(b):
    return (f'Read the file {ROOT}/planning/beads/polish/{TAG}/briefs/pr{N}_{b}.txt. '
            f'It is your complete task brief ({TAG} bead polishing, batch {b}). Follow it exactly.')


def fresh_context(p, fam):
    keys(p, 'Escape')
    time.sleep(1)
    send(p, '/clear' if fam == 'agy' else '/new')
    time.sleep(4)
    if 'Use current Git worktree' in '\n'.join(capture(p, 40).splitlines()[-8:]):
        keys(p, 'Enter')  # option 1: keep the current worktree
    time.sleep(8)


def start(p, fam, b):
    fresh_context(p, fam)
    send(p, prompt(b))
    if fam == 'cod':
        # A prompt typed while a new Codex session is still loading is dropped; confirm it started.
        brief = f'pr{N}_{b}.txt'
        for _ in range(6):
            time.sleep(15)
            lines = [x for x in capture(p, 200).splitlines() if x.strip()]  # drop the pane's blank rows
            tail = '\n'.join(lines[-6:])
            if 'Working' in tail or 'esc to interrupt' in tail:
                break
            composer = [x for x in lines[-6:] if x.lstrip().startswith('›')]
            if composer and brief in composer[-1]:
                keys(p, 'Enter')  # typed but not submitted
                log(f'pane {p} {b} prompt submitted with Enter')
            elif any(brief in x for x in lines):
                continue  # submitted; the turn is still starting, so never send a second copy
            else:
                send(p, prompt(b))
                log(f'pane {p} {b} prompt resent (it was dropped)')


state = {p: {'s': 'dead' if p in retired else 'idle'} for p in PANES}
for wp, wb in working:
    state[wp] = {'s': 'working', 'b': wb, 't': time.time()}
    for q in Q.values():
        if wb in q:
            q.remove(wb)
for q in Q.values():
    q[:] = [b for b in q if b not in skipped]  # batches finished by an earlier run
done = {}
remaining = []
log(f'dispatch start {TAG} ' + ' '.join(sys.argv[1:]))
while True:
    for p, fam in PANES.items():
        st = state[p]
        if st['s'] == 'working':
            b = st['b']
            txt = capture(p)
            m = re.search(rf'DONE BEADS-POLISH-{TAG}-{b} [0-9]+[^\n]*(\n[^\n]*){{0,5}}', txt)
            if m:
                done[b] = m.group(0).strip()
                log(f'pane {p} {fam} {b} DONE :: ' + ' | '.join(x.strip() for x in m.group(0).splitlines() if x.strip()))
                st.update(s='idle')
                continue
            # The pane's blank rows would push a quota error out of a raw 25-line window.
            tail = '\n'.join([x for x in txt.splitlines() if x.strip()][-25:])
            if FATAL.search(tail):
                log(f'pane {p} {fam} {b} QUOTA: {FATAL.search(tail).group(0)}; requeued, pane retired')
                st.update(s='dead')
                (Q['agy'] if fam == 'agy' else Q['cod']).insert(0, b)
                continue
            if time.time() - st['t'] > TIMEOUT_S:
                log(f'pane {p} {fam} {b} TIMEOUT; pane left alone, batch not requeued')
                st.update(s='stuck')
        if st['s'] == 'idle' and Q[fam]:
            b = Q[fam].pop(0)
            start(p, fam, b)
            st.update(s='working', b=b, t=time.time())
            log(f'pane {p} {fam} {b} dispatched')
    live = {fam for p, fam in PANES.items() if state[p]['s'] in ('idle', 'working')}
    if 'agy' not in live and Q['agy']:
        log(f'agy retired; moving {Q["agy"]} to the Codex queue')
        Q['cod'].extend(Q['agy'])
        Q['agy'] = []
    if 'cod' not in live and Q['cod'] and 'agy' in live:
        movable = [b for b in Q['cod'] if b != 'B10']
        if movable:
            log(f'Codex retired; moving {movable} to the agy queue')
            Q['agy'].extend(movable)
            Q['cod'] = [b for b in Q['cod'] if b == 'B10']
    remaining = Q['agy'] + Q['cod']
    working_now = [p for p in PANES if state[p]['s'] == 'working']
    takeable = ('agy' in live and Q['agy']) or ('cod' in live and Q['cod'])
    if not working_now and not takeable:
        break
    time.sleep(POLL_S)

log(f'dispatch end {TAG}: {len(done)} done {sorted(done)}; not done {remaining}; '
    f'pane states {[(p, state[p]["s"]) for p in PANES]}')
