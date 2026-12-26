"""Finds our own programs, and lets the comparisons use the makers of test songs."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, "../testsongs"))

def program(name):
    """Built with: cargo build --release -p wavelodia-tools"""
    return os.path.join(HERE, "../../target/release", name + (".exe" if os.name == "nt" else ""))
