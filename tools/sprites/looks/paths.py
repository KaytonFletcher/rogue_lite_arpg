"""Puts ../mend and ../../art on the path."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "mend"), os.path.join(HERE, "..", "..", "art")]
