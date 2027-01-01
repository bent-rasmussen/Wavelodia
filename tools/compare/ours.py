"""Finds our own programs, and lets the comparisons use the makers of test songs."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, "../testsongs"))

def target():
    """Where cargo builds."""
    return os.environ.get("CARGO_TARGET_DIR") or os.path.join(HERE, "../../target")

def program(name):
    """Built with: cargo build --release -p wavelodia-tools"""
    return os.path.join(target(), "release", name + (".exe" if os.name == "nt" else ""))
