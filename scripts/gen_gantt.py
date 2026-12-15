#!/usr/bin/env python3
"""A generated gantt chart with N tasks over sections of ten, dependencies, excluded weekends and a milestone per section.
   usage: gen_gantt.py N"""
import sys
n = int(sys.argv[1])
out = ["gantt", "  title Generated plan", "  dateFormat YYYY-MM-DD", "  excludes weekends"]
for i in range(n):
    if i % 10 == 0:
        out.append(f"  section Phase {i // 10}")
    tags = ["", "done, ", "active, ", "crit, "][i % 4]
    start = f"after t{i - 1}" if i % 3 and i else f"2024-{1 + (i // 30) % 12:02d}-{1 + i % 28:02d}"
    out.append(f"  Task number {i} :{tags}t{i}, {start}, {1 + i % 9}d")
    if i % 10 == 9:
        out.append(f"  Gate {i // 10} :milestone, g{i // 10}, after t{i}, 0d")
print("\n".join(out))
