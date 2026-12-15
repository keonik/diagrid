#!/usr/bin/env python3
import sys, runpy
sys.argv = [sys.argv[0], "timeline"] + sys.argv[1:]
runpy.run_path("scripts/fuzz_sources_board.py", run_name="__main__")
