#!/usr/bin/env python3
"""Dispatch PR6 bead-polishing briefs to the review panes, one batch per fresh context.

Codex panes take the shared queue. The agy pane takes its own queue and never takes B10, because Gemini did
B10 in PR4. A pane that hits a quota error is retired and its batch goes back to the front of the queue.
The script exits when every batch is done, or when no live pane can take the remaining work.
Log: planning/beads/polish/PR6/dispatch.log.
"""
import datetime
import re
import subprocess
import time

S = 'franken_pipelines--review'
ROOT = '/Users/jemanuel/projects/franken_pipelines'
LOG = f'{ROOT}/planning/beads/polish/PR6/dispatch.log'
PANES = {0: 'cod', 1: 'cod', 2: 'cod', 3: 'agy'}
Q = {'agy': ['B01', 'B04', 'B07'], 'cod': ['B02', 'B03', 'B05', 'B06', 'B08', 'B09', 'B10']}
FATAL = re.compile(r"(Individual quota reached|hit your usage limit|usage limit reached|You've reached your|"
                   r"exceeded your (current )?quota|out of credits|weekly limit reached)", re.I)
TIMEOUT_S = 5 * 3600
POLL_S = 60


def log(msg):
    line = f'{datetime.datetime.now():%Y-%m-%d %H:%M:%S} {msg}'
    with open(LOG, 'a') as f:
        f.write(line + '\n')
    print(line, flush=True)


def tmux(*a):
    return subprocess.run(['tmux', *a], capture_output=True, text=True).stdout


def capture(p, lines=400):
    return tmux('capture-pane', '-p', '-J', '-S', f'-{lines}', '-t', f'{S}:0.{p}')


def send(p, text):
    tmux('send-keys', '-t', f'{S}:0.{p}', '-l', text)
    time.sleep(1.5)
    tmux('send-keys', '-t', f'{S}:0.{p}', 'Enter')


def prompt(b):
    return (f'Read the file {ROOT}/planning/beads/polish/PR6/briefs/pr6_{b}.txt. '
            f'It is your complete task brief (PR6 bead polishing, batch {b}). Follow it exactly.')


state = {p: {'s': 'idle'} for p in PANES}
done = {}
# Resume: --working=<pane>:<batch> marks a batch already running in a pane.
import sys
for a in sys.argv[1:]:
    if a.startswith('--working='):
        wp, wb = a.split('=', 1)[1].split(':')
        state[int(wp)] = {'s': 'working', 'b': wb, 't': time.time(), 'nudges': 3}
        for q in Q.values():
            if wb in q:
                q.remove(wb)
log('dispatch start ' + ' '.join(sys.argv[1:]))
while True:
    for p, fam in PANES.items():
        st = state[p]
        if st['s'] == 'working':
            b = st['b']
            txt = capture(p)
            m = re.search(rf'DONE BEADS-POLISH-PR6-{b} [0-9]+[^\n]*(\n[^\n]*){{0,5}}', txt)
            if m:
                done[b] = m.group(0).strip()
                log(f'pane {p} {fam} {b} DONE :: ' + ' | '.join(x.strip() for x in m.group(0).splitlines() if x.strip()))
                st.update(s='idle')
                continue
            tail = '\n'.join(txt.splitlines()[-25:])
            if FATAL.search(tail):
                log(f'pane {p} {fam} {b} QUOTA: {FATAL.search(tail).group(0)}; requeued, pane retired')
                st.update(s='dead')
                (Q['agy'] if fam == 'agy' else Q['cod']).insert(0, b)
                continue
            age = time.time() - st['t']
            if age < 240 and st.get('nudges', 0) < 3 and 'Read the file' in '\n'.join(txt.splitlines()[-6:]):
                tmux('send-keys', '-t', f'{S}:0.{p}', 'Enter')
                st['nudges'] = st.get('nudges', 0) + 1
                log(f'pane {p} {b} nudged Enter (prompt still in composer)')
            if age > TIMEOUT_S:
                log(f'pane {p} {fam} {b} TIMEOUT after {age/3600:.1f}h; pane left alone, batch not requeued')
                st.update(s='stuck')
        if st['s'] == 'idle':
            queue = Q[fam]
            if not queue and fam == 'cod':
                continue
            if not queue and fam == 'agy':
                continue
            b = queue.pop(0)
            tmux('send-keys', '-t', f'{S}:0.{p}', 'Escape')
            time.sleep(1)
            send(p, '/clear' if fam == 'agy' else '/new')
            time.sleep(4)
            if 'Use current Git worktree' in '\n'.join(capture(p, 40).splitlines()[-8:]):
                tmux('send-keys', '-t', f'{S}:0.{p}', 'Enter')  # option 1, the current worktree
                time.sleep(4)
            send(p, prompt(b))
            if fam == 'cod':
                # A prompt typed while a new Codex session is still loading is dropped; confirm it started.
                for _ in range(4):
                    time.sleep(15)
                    tail = '\n'.join(capture(p, 30).splitlines()[-6:])
                    if 'Working' in tail or 'esc to interrupt' in tail:
                        break
                    if 'Read the file' in tail:
                        tmux('send-keys', '-t', f'{S}:0.{p}', 'Enter')
                    else:
                        send(p, prompt(b))
                    log(f'pane {p} {b} prompt retried')
            st.update(s='working', b=b, t=time.time(), nudges=0)
            log(f'pane {p} {fam} {b} dispatched')
    live = {fam for p, fam in PANES.items() if state[p]['s'] in ('idle', 'working')}
    if 'agy' not in live and Q['agy']:
        log(f'agy retired; moving {Q["agy"]} to the Codex queue')
        Q['cod'].extend(Q['agy'])
        Q['agy'] = []
    if 'cod' not in live and Q['cod']:
        movable = [b for b in Q['cod'] if b != 'B10']
        if movable and 'agy' in live:
            log(f'Codex retired; moving {movable} to the agy queue')
            Q['agy'].extend(movable)
            Q['cod'] = [b for b in Q['cod'] if b == 'B10']
    working = [p for p in PANES if state[p]['s'] == 'working']
    remaining = Q['agy'] + Q['cod']
    takeable = ('agy' in live and Q['agy']) or ('cod' in live and Q['cod'])
    if not working and not takeable:
        break
    time.sleep(POLL_S)

log(f'dispatch end: {len(done)} done {sorted(done)}; not done {remaining}; '
    f'pane states {[(p, state[p]["s"]) for p in PANES]}')
