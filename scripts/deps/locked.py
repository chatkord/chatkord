"""Runs a command while holding an exclusive lock on a file, waiting for it first. The lock is the kernel's (flock, or
a byte range on Windows), so it is let go when its holder ends however it ends: a killed build never wedges the next.

Usage: locked.py LOCKFILE COMMAND...   (exits with the command's code)
"""
import subprocess
import sys
import time


def lock(file):
    """Takes the exclusive lock on `file`, waiting for it."""
    if sys.platform == "win32":
        import msvcrt

        file.seek(0)
        while True:
            try:
                msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
                return
            except OSError:
                time.sleep(0.2)
    else:
        import fcntl

        fcntl.flock(file, fcntl.LOCK_EX)


def main(args):
    if len(args) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    with open(args[0], "a+b") as file:
        lock(file)
        return subprocess.run(args[1:], check=False).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
