#!/usr/bin/env python3
"""Generate a realistic state machine of N states for benchmarking.
   usage: gen_state.py N [seed] > out.mmd

   Roughly the shape of real ones: composite states (some nested) that each have a start, a chain
   of states with event labels, a few loops and an end; top-level states and transitions between
   them and the composites; forks and joins, choices with guards, descriptions, a few notes."""
import random, sys

n = int(sys.argv[1])
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
EVENTS = ['start', 'stop', 'timeout', 'retry', 'ack', 'fail', 'done', 'cancel', 'resume', 'tick', 'open', 'close', 'login', 'logout', 'submit', 'approve']
WORDS = ['Idle', 'Loading', 'Ready', 'Running', 'Paused', 'Waiting', 'Syncing', 'Parsing', 'Active', 'Closing', 'Checking', 'Queued', 'Pending', 'Failed', 'Retrying']
GUARDS = ['n > 0', 'ok', 'error', 'cached', 'empty', 'retries < 3', 'valid']
made = 0


def new_state():
    global made
    made += 1
    return f'{random.choice(WORDS)}{made}'


def label(p=0.6):
    return f' : {random.choice(EVENTS)}' if random.random() < p else ''


out = ['stateDiagram-v2']


def composite(depth, size, ind):
    """a composite state of about `size` states; returns (name, lines)"""
    global made
    name = f'Group{made + 1}'
    made += 1
    lines = [f'{ind}state {name} {{']
    inner = ind + '    '
    members = []
    remaining = size
    nested = depth < 2 and size >= 10 and random.random() < 0.5
    if nested:
        sub_size = max(3, size // 3)
        sub, sub_lines = composite(depth + 1, sub_size, inner)
        lines += sub_lines
        remaining -= sub_size
        members.append(sub)
    while remaining > 0:
        members.append(new_state())
        remaining -= 1
    lines.append(f'{inner}[*] --> {members[0]}')
    for a, b in zip(members, members[1:]):
        lines.append(f'{inner}{a} --> {b}{label()}')
    if len(members) > 3:
        for _ in range(max(1, len(members) // 6)):
            a, b = random.sample(members, 2)
            lines.append(f'{inner}{a} --> {b}{label(0.9)}')
        if random.random() < 0.4:
            m = random.choice(members)
            lines.append(f'{inner}{m} --> {m} : {random.choice(EVENTS)}')
    lines.append(f'{inner}{members[-1]} --> [*]')
    lines.append(f'{ind}}}')
    return name, lines


tops = []
body = []
budget = n
while budget > 0:
    r = random.random()
    if budget >= 12 and r < 0.35:
        size = min(budget, random.randint(6, 14))
        before = made
        name, lines = composite(0, size, '  ')
        body += lines
        tops.append(name)
        budget -= made - before
    elif budget >= 6 and r < 0.5:
        # a fork into a few states and a join
        fk, jn = f'fork{made + 1}', f'join{made + 1}'
        made += 2
        k = random.randint(2, 3)
        branch = [new_state() for _ in range(k)]
        body += [f'  state {fk} <<fork>>', f'  state {jn} <<join>>']
        for b in branch:
            body.append(f'  {fk} --> {b}')
            body.append(f'  {b} --> {jn}{label(0.3)}')
        tops.append(fk)
        tops.append(jn)
        budget -= k + 2
    elif budget >= 4 and r < 0.6:
        ch = f'choice{made + 1}'
        made += 1
        a, b = new_state(), new_state()
        body += [f'  state {ch} <<choice>>', f'  {ch} --> {a} : {random.choice(GUARDS)}', f'  {ch} --> {b} : {random.choice(GUARDS)}']
        tops += [ch, a, b]
        budget -= 3
    else:
        s = new_state()
        body.append(f'  {s}{" : " + random.choice(WORDS) + " the " + random.choice(WORDS).lower() if random.random() < 0.2 else ""}')
        tops.append(s)
        budget -= 1
# the top level: a chain through everything, with some extra links
out.append('  [*] --> ' + tops[0])
out += body
for a, b in zip(tops, tops[1:]):
    out.append(f'  {a} --> {b}{label()}')
for _ in range(len(tops) // 5):
    a, b = random.sample(tops, 2)
    out.append(f'  {a} --> {b}{label(0.9)}')
for _ in range(max(1, len(tops) // 40)):
    out.append(f'  note right of {random.choice(tops)} : remember this')
out.append(f'  {tops[-1]} --> [*]')
print('\n'.join(out))
